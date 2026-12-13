//! Pegs and loose tenons follow their parts (docs/tools/loose-tenons.md#following). As the
//! linked machinings do, one part leads: the one the elements are held by (the first of two,
//! the one a peg goes into). After each operation, its housings having moved (the part moved,
//! stretched, turned), the elements go with them, and so do the housings of the other parts
//! that were in line with them before.

use std::collections::{BTreeMap, BTreeSet};

use glam::DAffine3;
use serde::{Deserialize, Serialize};

use crate::document::{ComponentKind, Document, Id, MAX_DEPTH};
use crate::links::imprints::{boxes_meet, placed_box};
use crate::ops::Solver;
use crate::{Error, Result};

/// How far two poses may differ and be one.
const SAME: f64 = 1e-4;

/// On a housing's definition: what it moves with, or what moves with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "side", rename_all = "snake_case")]
pub enum Follow {
    /// A housing of the leading part: the elements in it, each with the leading occurrence it
    /// belongs to and its pose in the housing's axes.
    Lead { key: Id, index: u32, carried: Vec<Carried> },
    /// A housing of another part: where it lies in the leading housing's axes, and the pairs of
    /// occurrences (leading, this part's) placed so.
    Led { key: Id, index: u32, offset: DAffine3, pairs: Vec<[Id; 2]> },
}

/// An element held by a leading housing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Carried {
    pub lead: Id,
    pub element: Id,
    pub offset: DAffine3,
}

/// An occurrence of a part, where it lies: the module holding it, that module's place, its own.
#[derive(Clone, Copy)]
struct Place {
    module: Id,
    above: DAffine3,
    world: DAffine3,
    part: Id,
    /// The occurrence is placed once: it says where it is.
    single: bool,
}

/// Every occurrence of a part, by its id.
fn places(doc: &Document) -> BTreeMap<Id, Place> {
    fn walk(doc: &Document, module: Id, above: DAffine3, depth: usize, out: &mut BTreeMap<Id, Place>) {
        if depth > MAX_DEPTH {
            return;
        }
        let Ok(a) = doc.module(module) else { return };
        for o in a.occurrences() {
            let world = above * o.transform;
            if doc.part(o.component).is_ok() {
                out.entry(o.id).and_modify(|p| p.single = false).or_insert(Place { module, above, world, part: o.component, single: true });
            } else {
                walk(doc, o.component, world, depth + 1, out);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(doc, doc.root(), DAffine3::IDENTITY, 0, &mut out);
    out
}

/// A leading housing: its part, its body, what it holds.
struct Lead {
    part: Id,
    body: Id,
    carried: Vec<Carried>,
}

/// A housing that is led.
struct Led {
    part: Id,
    body: Id,
    key: Id,
    index: u32,
    offset: DAffine3,
    pairs: Vec<[Id; 2]>,
}

impl Document {
    /// Where the body `body` of the part placed at `place` lies in the world.
    fn housing(&self, place: &Place, body: Id) -> Option<DAffine3> {
        let p = self.part(place.part).ok()?;
        Some(place.world * p.body(body)?.placement)
    }

    /// Moves what follows the housings `before` had and this document has elsewhere. Decided on
    /// placements and on the solids before the operation, so the job records and replays alike.
    pub(crate) fn follow_joints(&mut self, before: &Document, solver: &mut dyn Solver) -> Result<()> {
        let mut leads: BTreeMap<(Id, u32), Lead> = BTreeMap::new();
        let mut led: Vec<Led> = Vec::new();
        for (id, c) in &self.components {
            let ComponentKind::Part(p) = &c.kind else { continue };
            for b in &p.bodies {
                match &p.def_of(b).follow {
                    Some(Follow::Lead { key, index, carried }) => {
                        leads.insert((*key, *index), Lead { part: *id, body: b.id, carried: carried.clone() });
                    }
                    Some(Follow::Led { key, index, offset, pairs }) => {
                        led.push(Led { part: *id, body: b.id, key: *key, index: *index, offset: *offset, pairs: pairs.clone() })
                    }
                    None => {}
                }
            }
        }
        if leads.is_empty() {
            return Ok(());
        }
        let (now, was) = (places(self), places(before));
        // Where a leading housing lies for the occurrence `lead`, now and before.
        let ends = |doc: &Document, lead: &Lead, id: Id| {
            let (n, w) = (now.get(&id)?, was.get(&id)?);
            if !n.single || !w.single || n.part != lead.part {
                return None;
            }
            Some((doc.housing(n, lead.body)?, before.housing(w, lead.body)?))
        };

        // The elements, and those of leading parts taken away.
        let mut moves: Vec<(Id, DAffine3)> = Vec::new();
        let mut gone: BTreeSet<Id> = BTreeSet::new();
        for lead in leads.values() {
            for c in &lead.carried {
                if !now.contains_key(&c.lead) && was.contains_key(&c.lead) {
                    gone.insert(c.element);
                    continue;
                }
                let Some((at, at_before)) = ends(self, lead, c.lead) else { continue };
                if !at.abs_diff_eq(at_before, SAME) && now.contains_key(&c.element) {
                    moves.push((c.element, at * c.offset));
                }
            }
        }

        // The housings led: those in line before go on being so.
        let mut placements: Vec<(Id, Id, DAffine3)> = Vec::new();
        for h in &led {
            let Some(lead) = leads.get(&(h.key, h.index)) else { continue };
            let mut wants: Vec<DAffine3> = Vec::new();
            let mut moved = false;
            for [from, to] in &h.pairs {
                let Some((at, at_before)) = ends(self, lead, *from) else { continue };
                let (Some(n), Some(w)) = (now.get(to), was.get(to)) else { continue };
                if !n.single || n.part != h.part {
                    continue;
                }
                let Some(own_before) = before.housing(w, h.body) else { continue };
                if !own_before.abs_diff_eq(at_before * h.offset, SAME) {
                    continue;
                }
                moved |= !at.abs_diff_eq(at_before, SAME);
                wants.push(n.world.inverse() * at * h.offset);
            }
            let Some(want) = wants.first().copied() else { continue };
            // Asked different places, or nothing moved: left where it is.
            if !moved || !wants.iter().all(|w| w.abs_diff_eq(want, SAME)) {
                continue;
            }
            let Ok(part) = self.part(h.part) else { continue };
            let Some(body) = part.body(h.body) else { continue };
            // Out of the part: it stays, to be met again when its leader comes back.
            let reaches = before
                .component_bounds(h.part)
                .zip(part.solid_of(body).vertex_bounds())
                .is_some_and(|(whole, own)| boxes_meet(&placed_box(&want, own), &whole));
            if reaches && !body.placement.abs_diff_eq(want, SAME) {
                placements.push((h.part, h.body, want));
            }
        }

        for (element, world) in moves {
            let Some(place) = now.get(&element).filter(|p| p.single) else { continue };
            let local = place.above.inverse() * world;
            let module = self.module_mut(place.module)?;
            if let Some(o) = module.occurrences_mut().iter_mut().find(|o| o.id == element) {
                o.transform = local;
            }
        }
        for element in gone {
            let Some(place) = now.get(&element) else { continue };
            self.module_mut(place.module)?.occurrences_mut().retain(|o| o.id != element);
        }
        let mut changed: BTreeSet<Id> = BTreeSet::new();
        for (part, body, placement) in placements {
            let p = self.part_mut(part)?;
            let b = p.bodies.iter_mut().find(|b| b.id == body).ok_or(Error::NotFound(body))?;
            b.placement = placement;
            changed.insert(part);
        }
        for part in changed {
            self.recompute(part, None, solver)?;
        }
        Ok(())
    }
}
