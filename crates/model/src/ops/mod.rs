//! Operations: every change to a document (docs/README.md).
//!
//! An operation is plain, serialisable data. Applying it never changes the document it is
//! called on: it gives a new one that shares everything the operation left alone.
//!
//! The kernel runs elsewhere (docs/model/kernel.md), so an operation applies in two
//! steps: [`Document::prepare`] validates it and gathers the kernel calls it needs into a
//! [`Job`] — or, needing none, is already done; [`Document::commit`] applies it with the job's
//! outputs. Both run the same code (`apply_in_place`) over a [`Solver`]: one records the calls,
//! the other hands out their results in order.
//!
//! Moving, copying, arraying and grouping never need the kernel: they only change occurrences
//! (docs/model/data-model.md, docs/model/data-model.md). Building a part and cutting it do.

use std::sync::Arc;

use skraft_i18n::t;
use skraft_kernel::{Display, Job, Output, Solid};

use std::collections::BTreeMap;

use crate::document::{Document, Id};
use crate::{Error, Refusal, Result};

mod apply;
mod bodies;
mod nodes;
mod occurrences;
mod operation;
mod paste;
mod solver;
mod stretch;

pub(crate) use bodies::relocate;
pub(crate) use nodes::{InnerRefusals, NodeOutcome, note_refused};
pub use nodes::{NodeRaw, RawAsk};
pub(crate) use occurrences::is_rigid;
pub use operation::{BodiesTo, Boolean, MAX_ARRAY, Operation, Scope};
pub use solver::{Previewed, SlabOf, remember_panel, remember_slab};
pub(crate) use solver::{Recorder, Solver};

use solver::Replayer;

/// What an operation did, for the caller to update its selection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Occurrences created, in the operation's context (the target's, for a boolean).
    pub created: Vec<Id>,
    /// Bodies (and guides, pasted with them) created, in the target's part (as it is after
    /// the operation).
    pub bodies: Vec<Id>,
    /// The material created.
    pub material: Option<Id>,
    /// The guide created, in the operation's component.
    pub guide: Option<Id>,
    /// The parts a stretch changed, and how (docs/tools/stretch.md).
    pub stretched: Vec<crate::StretchedPart>,
    /// Done, but the user should know something about it (the status bar says it).
    pub warning: Option<Warning>,
    /// The faces put onto others after it (docs/model/bodies.md's welding), for the journal.
    pub welds: Vec<crate::Weld>,
    /// Bodies moved in the tree of the bodies it edited, by their paths from there, old →
    /// new (grouped, ungrouped, wrapped by a node, renamed in a copy): the names of the nodes
    /// above follow them (docs/decisions/0042-body-nodes-operators.md).
    pub relocated: Vec<(Vec<Id>, Vec<Id>)>,
    /// The sheet added (docs/ui/drawing.md).
    pub sheet: Option<Id>,
    /// The element added to a sheet or a composition, or the occurrence a composition became.
    pub element: Option<Id>,
    /// The presentation added.
    pub presentation: Option<Id>,
    /// The composition an occurrence was given.
    pub composition: Option<Id>,
    /// The elements an occurrence was ungrouped into.
    pub elements: Vec<Id>,
    /// What the linked bodies did after it (docs/decisions/0055-linked-bodies-through-imprints.md).
    pub links: crate::Followed,
    /// « Empreindre »: the machinings it added, the links it made.
    pub imprinted: (usize, usize),
}

/// What an operation done has to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Warning {
    /// Properties pasted or imported renamed, old → new: here, their key was defined otherwise
    /// (docs/model/properties.md).
    PropsRenamed(Vec<(String, String)>),
    /// Bodies moved in the tree (decision 0044): the shared compositions made unique on the way, the
    /// nodes left in error (their edges on a body gone), by name.
    Moved { made_unique: Vec<String>, in_error: Vec<String> },
    /// Sources not put back: their links ask for places `gap` apart
    /// (docs/decisions/0055-linked-bodies-through-imprints.md).
    NotReseated { names: Vec<String>, gap: String },
}

impl Warning {
    /// The warning of keys `renamed`, if any.
    fn renamed(renamed: BTreeMap<String, String>) -> Option<Warning> {
        (!renamed.is_empty()).then(|| Warning::PropsRenamed(renamed.into_iter().collect()))
    }
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Warning::PropsRenamed(keys) => {
                let keys: Vec<String> = keys.iter().map(|(old, new)| format!("{old} → {new}")).collect();
                f.write_str(&t!("warning.props_renamed", keys = keys.join(", ")))
            }
            Warning::Moved { made_unique, in_error } => {
                let mut said = Vec::new();
                if !made_unique.is_empty() {
                    said.push(t!("warning.made_unique", names = made_unique.join(", ")));
                }
                if !in_error.is_empty() {
                    said.push(t!("warning.nodes_lost_edges", names = in_error.join(", ")));
                }
                f.write_str(&said.join(" · "))
            }
            Warning::NotReseated { names, gap } => f.write_str(&t!("warning.not_reseated", names = names.join(", "), gap = gap)),
        }
    }
}

/// An operation applied: the new document, what it created, and the displays the kernel made
/// of the solids it produced (to feed the display scene's cache).
#[derive(Clone, Debug)]
pub struct Applied {
    pub document: Document,
    pub outcome: Outcome,
    pub displays: Vec<(Arc<Solid>, std::result::Result<Display, String>)>,
}

/// The first step of applying an operation.
#[derive(Clone, Debug)]
pub enum Prepared {
    /// The operation needs no kernel: here is the result (boxed: far larger than a job).
    Done(Box<Applied>),
    /// Run this job, then [`Document::commit`] its outputs, with what its first pass took from
    /// the slabs and panels previewed.
    Kernel(Job, Previewed),
}

/// What [`Outcome::relocated`] holds.
type Relocated = Vec<(Vec<Id>, Vec<Id>)>;

impl Document {
    /// Validates `op` and gathers the kernel calls it needs. On error the document is unchanged.
    pub fn prepare(&self, op: &Operation) -> Result<Prepared> {
        let mut recorder = Recorder::default();
        let mut doc = self.clone();
        let mut outcome = doc.apply_in_place(op, &mut recorder)?;
        outcome.welds = doc.weld(self, &mut recorder)?;
        doc.settle_generated(self);
        doc.update_generators(self, &mut recorder)?;
        doc.update_imprints(self, &mut recorder)?;
        outcome.links = doc.follow_links(self, &mut recorder)?;
        doc.follow_joints(self, &mut recorder)?;
        doc.drop_dead_links();
        doc.settle_link_names();
        if recorder.job.tasks.is_empty() {
            doc.settle_names(Some(self));
            doc.drop_unused_empty_modules();
            let displays = std::mem::take(&mut recorder.displays);
            return Ok(Prepared::Done(Box::new(Applied { document: doc, outcome, displays })));
        }
        Ok(Prepared::Kernel(recorder.job, recorder.previewed))
    }

    /// Applies `op` with the outputs of the job [`Document::prepare`] gave for it, and what its
    /// first pass took from the slabs and panels previewed, on this same document.
    pub fn commit(&self, op: &Operation, outputs: Vec<Output>, previewed: Previewed) -> Result<Applied> {
        let mut replayer = Replayer { outputs: outputs.into_iter(), displays: Vec::new(), made: Default::default(), previewed };
        let mut doc = self.clone();
        let mut outcome = doc.apply_in_place(op, &mut replayer)?;
        outcome.welds = doc.weld(self, &mut replayer)?;
        doc.settle_generated(self);
        doc.update_generators(self, &mut replayer)?;
        doc.update_imprints(self, &mut replayer)?;
        outcome.links = doc.follow_links(self, &mut replayer)?;
        doc.follow_joints(self, &mut replayer)?;
        doc.drop_dead_links();
        doc.settle_link_names();
        if replayer.outputs.next().is_some() {
            return Err(Error::Invalid(Refusal::OutOfStep));
        }
        doc.settle_names(Some(self));
        doc.drop_unused_empty_modules();
        Ok(Applied { document: doc, outcome, displays: replayer.displays })
    }

    /// Applies `op` to a copy of this document, running the kernel here. On error the
    /// document is unchanged.
    #[cfg(any(test, feature = "engine"))]
    pub fn apply(&self, op: &Operation) -> Result<(Document, Outcome)> {
        let applied = match self.prepare(op)? {
            Prepared::Done(a) => *a,
            Prepared::Kernel(job, previewed) => self.commit(op, skraft_kernel::run(&job)?, previewed)?,
        };
        Ok((applied.document, applied.outcome))
    }
}
