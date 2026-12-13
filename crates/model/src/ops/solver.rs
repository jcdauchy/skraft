//! The kernel as an operation sees it: a [`Solver`] that records the calls ([`Recorder`]),
//! another that hands out their results ([`Replayer`]).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use glam::DAffine3;
use skraft_kernel::names::{FaceMap, NodeOp, RecipeNames, TreeBody};
use skraft_kernel::paneling::{PanelMade, PanelTask};
use skraft_kernel::{Bound, Display, EARLIER, Job, Output, Primitive, SlabNames, Solid, Stretch, Task};

use crate::{Error, Refusal, Result};

use super::NodeOutcome;

/// The kernel, as an operation sees it.
pub(crate) trait Solver {
    fn primitive(&mut self, primitive: &Primitive) -> Result<Arc<Solid>>;
    /// The union of the placed `positives` minus each placed negative, intersected with each
    /// placed intersection, joined to `base` when given ([`Task::Recipe`]); the solid, and the bodies
    /// (by index, positives, negatives then intersections) that failed.
    fn recipe(
        &mut self,
        base: Option<&Arc<Solid>>,
        positives: &[(Arc<Solid>, DAffine3)],
        negatives: &[(Arc<Solid>, DAffine3)],
        intersects: &[(Arc<Solid>, DAffine3)],
    ) -> Result<(Arc<Solid>, Vec<usize>)>;
    /// A recipe, its inputs named ([`Task::Recipe`]'s `names`; a part's base too): the solid,
    /// the bodies that failed, its face map when the kernel gives one.
    fn named_recipe(
        &mut self,
        base: Option<&Arc<Solid>>,
        positives: &[(Arc<Solid>, DAffine3)],
        negatives: &[(Arc<Solid>, DAffine3)],
        intersects: &[(Arc<Solid>, DAffine3)],
        names: Option<RecipeNames>,
    ) -> Result<(Arc<Solid>, Vec<usize>, Option<FaceMap>)>;
    /// `solid` stretched.
    fn stretch(&mut self, solid: &Arc<Solid>, stretch: &Stretch) -> Result<Arc<Solid>>;
    /// `solid` moved by the rigid `transform`, its faces in the same order.
    fn transform(&mut self, solid: &Arc<Solid>, transform: &DAffine3) -> Result<Arc<Solid>>;
    /// The tool `source`, placed by `placed` in `receiver`'s axes, cuts in it, in the axes `frame`
    /// takes them to; `previous` when they no longer meet ([`Task::Imprint`]).
    fn imprint(
        &mut self,
        source: &Arc<Solid>,
        receiver: &Arc<Solid>,
        placed: &DAffine3,
        previous: Option<&Arc<Solid>>,
        clearance: &skraft_kernel::Clearance,
    ) -> Result<Arc<Solid>>;
    /// What of `solid` lies between `lower` and `upper` along the Z of `frame` ([`Task::Slab`]);
    /// with `names` (how its faces are named), its face map too when the kernel gives one.
    fn slab(
        &mut self,
        solid: &Arc<Solid>,
        frame: &DAffine3,
        lower: Bound,
        upper: Bound,
        names: Option<&SlabNames>,
    ) -> Result<(Arc<Solid>, Option<FaceMap>)>;
    /// A panel of `solid`, its faces named by `names` ([`Task::Panel`]): its solid in its own
    /// axes, its face map, where it lies and which of its candidates it is equal to. Recorded,
    /// its axes the identity and equal to none.
    fn panel(&mut self, solid: &Arc<Solid>, names: &SlabNames, task: &PanelTask) -> Result<(Arc<Solid>, Option<FaceMap>, PanelMade)>;
    /// The first of `candidates` equal to `solid`, by its rank, and the motion taking it onto
    /// `solid` ([`Task::Congruent`]). Recorded, none.
    fn congruent(&mut self, solid: &Arc<Solid>, candidates: &[Arc<Solid>]) -> Result<Option<(usize, DAffine3)>>;
    /// A body node: `children` (their leaves `leaves[i]`) computed, then `op` ([`Task::Node`]).
    fn node(&mut self, leaves: &[Arc<Solid>], children: &[TreeBody], op: &NodeOp, picks: &[[f64; 3]]) -> Result<NodeOutcome>;
    /// Is `solid` what a node task of this job will give, its face map with it — a node above,
    /// in the same operation, then starts from it ([`TreeNode::Earlier`]) rather than computing
    /// it again from its leaves.
    ///
    /// [`TreeNode::Earlier`]: skraft_kernel::names::TreeNode::Earlier
    fn named_later(&self, _solid: &Arc<Solid>) -> bool {
        false
    }
}

/// Slabs already computed (a preview of « Trancher », docs/decisions/0078-generators-parts-made-from-a-source.md),
/// with their displays: a slab asked again of a solid the operation did not make is taken from
/// here, with no kernel task. Filled by the app's previews at any time: what an operation's first
/// pass took from here is handed to its second ([`Previewed`]), so both read the same, whatever is
/// remembered or forgotten meanwhile. Each with its source: the key's fingerprint reads only the
/// counts and the vertices, so a source of the same vertices but other curves (a bulge turned
/// over keeps its ends) is told apart by its whole record ([`same_source`]).
type KnownSlab = (SlabKey, Arc<Solid>, Arc<Solid>, std::result::Result<Display, String>, Option<FaceMap>);
static KNOWN_SLABS: std::sync::Mutex<Vec<KnownSlab>> = std::sync::Mutex::new(Vec::new());
/// How many slabs are kept known: a preview's both sides, of a few parts.
const KNOWN_SLABS_MAX: usize = 32;

/// A slab by what makes it: its solid's fingerprint, the frame and the bounds, bit for bit, and
/// how the solid's faces are named.
#[derive(Clone, Debug, PartialEq)]
struct SlabKey(u64, [u64; 12], [u64; 6], Option<SlabNames>);

fn slab_key(solid: &Solid, frame: &DAffine3, lower: Bound, upper: Bound, names: Option<&SlabNames>) -> SlabKey {
    let bits = |b: Bound| match b {
        Bound::Open => [0, 0, 0],
        Bound::At(z) => [1, z.to_bits(), 0],
        Bound::Extent { fraction, offset } => [2, fraction.to_bits(), offset.to_bits()],
    };
    let (l, u) = (bits(lower), bits(upper));
    SlabKey(
        skraft_kernel::names::fingerprint(solid.record()),
        frame.to_cols_array().map(f64::to_bits),
        [l[0], l[1], l[2], u[0], u[1], u[2]],
        names.cloned(),
    )
}

/// Is `known`, the source an entry was made of, `source`: the same, or an equal record.
fn same_source(known: &Arc<Solid>, source: &Solid) -> bool {
    std::ptr::eq(Arc::as_ptr(known), source) || **known == *source
}

/// What makes a slab: its source, its frame, its bounds, how its source's faces are named.
pub struct SlabOf<'a> {
    pub source: &'a Arc<Solid>,
    pub frame: &'a DAffine3,
    pub lower: Bound,
    pub upper: Bound,
    pub names: Option<&'a SlabNames>,
}

/// Remembers the slab `of` makes: `slab`, its display and its face map
/// (docs/decisions/0078-generators-parts-made-from-a-source.md).
pub fn remember_slab(of: SlabOf<'_>, slab: Arc<Solid>, display: std::result::Result<Display, String>, faces: Option<FaceMap>) {
    let key = slab_key(of.source, of.frame, of.lower, of.upper, of.names);
    let Ok(mut known) = KNOWN_SLABS.lock() else { return };
    known.retain(|(k, source, ..)| !(*k == key && same_source(source, of.source)));
    if known.len() >= KNOWN_SLABS_MAX {
        drop(known.remove(0));
    }
    known.push((key, of.source.clone(), slab, display, faces));
}

/// The slab of these among `entries`, if any.
fn find_slab<'k>(
    entries: &'k [KnownSlab],
    source: &Solid,
    frame: &DAffine3,
    lower: Bound,
    upper: Bound,
    names: Option<&SlabNames>,
) -> Option<&'k KnownSlab> {
    let key = slab_key(source, frame, lower, upper, names);
    entries.iter().find(|(k, of, ..)| *k == key && same_source(of, source))
}

/// The slab remembered for these, if any.
fn known_slab(source: &Solid, frame: &DAffine3, lower: Bound, upper: Bound, names: Option<&SlabNames>) -> Option<KnownSlab> {
    find_slab(&KNOWN_SLABS.lock().ok()?, source, frame, lower, upper, names).cloned()
}

/// Panels already computed (a preview of « Panneauter », docs/decisions/0078-generators-parts-made-from-a-source.md),
/// with their displays, face maps and axes: a panel asked again of a solid the operation did not
/// make is taken from here, built no more — which candidate it is equal to, depending on the
/// operation, still asked of the kernel ([`Task::PanelMade`]) when it has candidates. Filled by
/// the app's previews at any time, an operation's second pass reading what its first took
/// ([`Previewed`]). Each with its source, told apart by its whole record as a slab's
/// ([`KnownSlab`]).
type KnownPanel = (PanelKey, Arc<Solid>, Arc<Solid>, std::result::Result<Display, String>, Option<FaceMap>, DAffine3);
static KNOWN_PANELS: std::sync::Mutex<Vec<KnownPanel>> = std::sync::Mutex::new(Vec::new());
/// How many panels are kept known: a preview's, of a few sources.
const KNOWN_PANELS_MAX: usize = 64;

/// Held by the tests that fill or read [`KNOWN_PANELS`]: one memory for the whole process, and
/// `cargo test` runs them side by side, one forgetting or replacing the panels another reads.
#[cfg(test)]
pub(crate) fn previews_alone() -> std::sync::MutexGuard<'static, ()> {
    static HELD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A panel by what makes it: its source's fingerprint, how its faces are named, its task but
/// for its candidates (they decide only which panel it is equal to).
#[derive(Clone, Debug, PartialEq)]
struct PanelKey(u64, SlabNames, PanelTask);

/// The key of the panel `task` makes of `source`; none when its faces are named by a task of the
/// same job (never known).
fn panel_key(source: &Solid, names: &SlabNames, task: &PanelTask) -> Option<PanelKey> {
    if matches!(names, SlabNames::Earlier | SlabNames::EarlierBody(_)) {
        return None;
    }
    let task = PanelTask { candidates: Vec::new(), ..task.clone() };
    Some(PanelKey(skraft_kernel::names::fingerprint(source.record()), names.clone(), task))
}

/// Remembers the panel `task` makes of `source`, its faces named by `names`: `panel`, its
/// display, its face map, its axes (docs/decisions/0078-generators-parts-made-from-a-source.md).
pub fn remember_panel(
    source: &Arc<Solid>,
    names: &SlabNames,
    task: &PanelTask,
    panel: Arc<Solid>,
    display: std::result::Result<Display, String>,
    faces: Option<FaceMap>,
    frame: DAffine3,
) {
    let Some(key) = panel_key(source, names, task) else { return };
    let Ok(mut known) = KNOWN_PANELS.lock() else { return };
    known.retain(|(k, of, ..)| !(*k == key && same_source(of, source)));
    if known.len() >= KNOWN_PANELS_MAX {
        drop(known.remove(0));
    }
    known.push((key, source.clone(), panel, display, faces, frame));
}

/// The panel of these among `entries`, if any.
fn find_panel<'k>(entries: &'k [KnownPanel], source: &Solid, names: &SlabNames, task: &PanelTask) -> Option<&'k KnownPanel> {
    let key = panel_key(source, names, task)?;
    entries.iter().find(|(k, of, ..)| *k == key && same_source(of, source))
}

/// The panel remembered for these, if any.
fn known_panel(source: &Solid, names: &SlabNames, task: &PanelTask) -> Option<KnownPanel> {
    find_panel(&KNOWN_PANELS.lock().ok()?, source, names, task).cloned()
}

/// The slabs and panels an operation's first pass took from those remembered
/// ([`remember_slab`], [`remember_panel`]): its second pass ([`crate::Document::commit`]) takes
/// them from here, never from what is remembered then — another document's preview may have
/// remembered or forgotten some meanwhile, and the two passes must make the same calls.
#[derive(Clone, Debug, Default)]
pub struct Previewed {
    slabs: Vec<KnownSlab>,
    panels: Vec<KnownPanel>,
}

/// Records the calls into a job and answers with stand-ins (the operation only stores them,
/// or hands them to a later call: they then name that task's output, [`EARLIER`]).
#[derive(Default)]
pub(crate) struct Recorder {
    pub(super) job: Job,
    /// Inputs already in the job, and the stand-ins handed out (as `EARLIER | task`), by
    /// `Arc` address.
    inputs: HashMap<*const Solid, u32>,
    /// Held so their addresses stay theirs.
    stand_ins: Vec<Arc<Solid>>,
    /// The stand-ins for nodes' results, by `Arc` address ([`Solver::named_later`]).
    nodes: HashSet<*const Solid>,
    /// The solids known already (slabs previewed), with their displays: no task for them.
    pub(super) displays: Vec<(Arc<Solid>, std::result::Result<Display, String>)>,
    /// What it took from the slabs and panels remembered, for the second pass.
    pub(super) previewed: Previewed,
}

impl Recorder {
    /// Asks whether `source`, placed by `placed`, and `receiver` share material: the index of
    /// the task answering ([`Task::Contact`]).
    pub(crate) fn contact(&mut self, source: &Arc<Solid>, receiver: &Arc<Solid>, placed: DAffine3) -> usize {
        let (source, receiver) = (self.input(source), self.input(receiver));
        self.job.tasks.push(Task::Contact { source, receiver, placed });
        self.job.tasks.len() - 1
    }

    /// The job recorded.
    pub(crate) fn into_job(self) -> Job {
        self.job
    }

    fn input(&mut self, s: &Arc<Solid>) -> u32 {
        *self.inputs.entry(Arc::as_ptr(s)).or_insert_with(|| {
            self.job.inputs.push(s.clone());
            (self.job.inputs.len() - 1) as u32
        })
    }

    fn task(&mut self, task: Task) -> Result<Arc<Solid>> {
        let at = self.job.tasks.len() as u32;
        self.job.tasks.push(task);
        let stand_in = Arc::new(Solid::empty());
        self.inputs.insert(Arc::as_ptr(&stand_in), EARLIER | at);
        self.stand_ins.push(stand_in.clone());
        Ok(stand_in)
    }
}

impl Solver for Recorder {
    fn primitive(&mut self, primitive: &Primitive) -> Result<Arc<Solid>> {
        self.task(Task::Primitive { primitive: primitive.clone(), placement: DAffine3::IDENTITY })
    }

    fn recipe(
        &mut self,
        base: Option<&Arc<Solid>>,
        positives: &[(Arc<Solid>, DAffine3)],
        negatives: &[(Arc<Solid>, DAffine3)],
        intersects: &[(Arc<Solid>, DAffine3)],
    ) -> Result<(Arc<Solid>, Vec<usize>)> {
        let base = base.map(|b| self.input(b));
        let positives = positives.iter().map(|(s, p)| (self.input(s), *p)).collect();
        let negatives = negatives.iter().map(|(s, p)| (self.input(s), *p)).collect();
        let intersects = intersects.iter().map(|(s, p)| (self.input(s), *p)).collect();
        Ok((self.task(Task::Recipe { base, positives, negatives, intersects, names: None })?, Vec::new()))
    }

    fn named_recipe(
        &mut self,
        base: Option<&Arc<Solid>>,
        positives: &[(Arc<Solid>, DAffine3)],
        negatives: &[(Arc<Solid>, DAffine3)],
        intersects: &[(Arc<Solid>, DAffine3)],
        names: Option<RecipeNames>,
    ) -> Result<(Arc<Solid>, Vec<usize>, Option<FaceMap>)> {
        let base = base.map(|b| self.input(b));
        let positives = positives.iter().map(|(s, p)| (self.input(s), *p)).collect();
        let negatives = negatives.iter().map(|(s, p)| (self.input(s), *p)).collect();
        let intersects = intersects.iter().map(|(s, p)| (self.input(s), *p)).collect();
        let named = names.is_some();
        let solid = self.task(Task::Recipe { base, positives, negatives, intersects, names })?;
        // Its face map comes with it: what is cut from it in this job is named by it.
        if named {
            self.nodes.insert(Arc::as_ptr(&solid));
        }
        Ok((solid, Vec::new(), None))
    }

    /// Refused here already when the record cannot be stretched: the operation is refused when
    /// prepared, not when the kernel answers.
    fn stretch(&mut self, solid: &Arc<Solid>, stretch: &Stretch) -> Result<Arc<Solid>> {
        stretch.apply(solid).map_err(skraft_kernel::Error::from)?;
        let solid = self.input(solid);
        self.task(Task::Stretch { solid, stretch: stretch.clone() })
    }

    fn transform(&mut self, solid: &Arc<Solid>, transform: &DAffine3) -> Result<Arc<Solid>> {
        let solid = self.input(solid);
        self.task(Task::Transform { solid, transform: *transform })
    }

    fn imprint(
        &mut self,
        source: &Arc<Solid>,
        receiver: &Arc<Solid>,
        placed: &DAffine3,
        previous: Option<&Arc<Solid>>,
        clearance: &skraft_kernel::Clearance,
    ) -> Result<Arc<Solid>> {
        let (source, receiver) = (self.input(source), self.input(receiver));
        let previous = previous.map(|p| self.input(p));
        self.task(Task::Imprint { source, receiver, placed: *placed, previous, clearance: *clearance })
    }

    fn slab(
        &mut self,
        solid: &Arc<Solid>,
        frame: &DAffine3,
        lower: Bound,
        upper: Bound,
        names: Option<&SlabNames>,
    ) -> Result<(Arc<Solid>, Option<FaceMap>)> {
        // A solid this operation made is a stand-in here: never known (the replay does the same).
        let made = self.inputs.get(&Arc::as_ptr(solid)).is_some_and(|i| i & EARLIER != 0);
        if !made && let Some(known) = known_slab(solid, frame, lower, upper, names) {
            let (.., s, d, f) = known.clone();
            self.previewed.slabs.push(known);
            self.displays.push((s.clone(), d));
            return Ok((s, f));
        }
        let solid = self.input(solid);
        let s = self.task(Task::Slab { solid, frame: *frame, lower, upper, names: names.cloned() })?;
        // Named, its face map comes with it: a node over it in this job names it so.
        if names.is_some() {
            self.nodes.insert(Arc::as_ptr(&s));
        }
        Ok((s, None))
    }

    fn panel(&mut self, solid: &Arc<Solid>, names: &SlabNames, task: &PanelTask) -> Result<(Arc<Solid>, Option<FaceMap>, PanelMade)> {
        // A solid this operation made is a stand-in here: never known (the replay does the same).
        let made = self.inputs.get(&Arc::as_ptr(solid)).is_some_and(|i| i & EARLIER != 0);
        if !made && let Some(known) = known_panel(solid, names, task) {
            let (.., s, d, f, frame) = known.clone();
            self.previewed.panels.push(known);
            self.displays.push((s.clone(), d));
            if !task.candidates.is_empty() {
                let solid = self.input(solid);
                self.job.tasks.push(Task::PanelMade { solid, names: names.clone(), panel: Box::new(task.clone()) });
            }
            return Ok((s, f, PanelMade { frame, equal: None }));
        }
        let solid = self.input(solid);
        let s = self.task(Task::Panel { solid, names: names.clone(), panel: Box::new(task.clone()) })?;
        // Named, its face map comes with it: a node over it in this job names it so.
        self.nodes.insert(Arc::as_ptr(&s));
        Ok((s, None, PanelMade::default()))
    }

    fn congruent(&mut self, solid: &Arc<Solid>, candidates: &[Arc<Solid>]) -> Result<Option<(usize, DAffine3)>> {
        let solid = self.input(solid);
        let candidates = candidates.iter().map(|c| self.input(c)).collect();
        self.job.tasks.push(Task::Congruent { solid, candidates });
        Ok(None)
    }

    fn node(&mut self, leaves: &[Arc<Solid>], children: &[TreeBody], op: &NodeOp, picks: &[[f64; 3]]) -> Result<NodeOutcome> {
        let inputs: Vec<u32> = leaves.iter().map(|s| self.input(s)).collect();
        let mut children = children.to_vec();
        skraft_kernel::names::map_leaves(&mut children, &mut |i| inputs[i as usize]);
        let solid = self.task(Task::Node { children, op: op.clone(), picks: picks.to_vec() })?;
        self.nodes.insert(Arc::as_ptr(&solid));
        Ok(NodeOutcome { solid, faces: Vec::new(), op: op.clone(), failed: Vec::new(), refusal: None, inner: Vec::new(), raw: None })
    }

    fn named_later(&self, solid: &Arc<Solid>) -> bool {
        self.nodes.contains(&Arc::as_ptr(solid))
    }
}

/// Hands out the job's outputs, in the order the calls come (the order they were recorded).
pub(super) struct Replayer {
    pub(super) outputs: std::vec::IntoIter<Output>,
    pub(super) displays: Vec<(Arc<Solid>, std::result::Result<Display, String>)>,
    /// The solids the kernel gave, by `Arc` address: what the operation made, never known.
    pub(super) made: HashSet<*const Solid>,
    /// The slabs and panels the first pass took from those remembered: taken again from here.
    pub(super) previewed: Previewed,
}

impl Replayer {
    fn next(&mut self) -> Result<Arc<Solid>> {
        match self.outputs.next() {
            Some(Output::Solid { solid, display }) => {
                let solid = Arc::new(solid);
                self.displays.push((solid.clone(), display));
                self.made.insert(Arc::as_ptr(&solid));
                Ok(solid)
            }
            _ => Err(Error::Invalid(Refusal::OutOfStep)),
        }
    }
}

impl Solver for Replayer {
    fn primitive(&mut self, _: &Primitive) -> Result<Arc<Solid>> {
        self.next()
    }

    fn recipe(
        &mut self,
        _: Option<&Arc<Solid>>,
        _: &[(Arc<Solid>, DAffine3)],
        _: &[(Arc<Solid>, DAffine3)],
        _: &[(Arc<Solid>, DAffine3)],
    ) -> Result<(Arc<Solid>, Vec<usize>)> {
        match self.outputs.next() {
            Some(Output::Recipe { solid, display, failed, .. }) => {
                let solid = Arc::new(solid);
                self.displays.push((solid.clone(), display));
                Ok((solid, failed.into_iter().map(|k| k as usize).collect()))
            }
            _ => Err(Error::Invalid(Refusal::OutOfStep)),
        }
    }

    fn named_recipe(
        &mut self,
        _: Option<&Arc<Solid>>,
        _: &[(Arc<Solid>, DAffine3)],
        _: &[(Arc<Solid>, DAffine3)],
        _: &[(Arc<Solid>, DAffine3)],
        _: Option<RecipeNames>,
    ) -> Result<(Arc<Solid>, Vec<usize>, Option<FaceMap>)> {
        match self.outputs.next() {
            Some(Output::Recipe { solid, display, failed, faces }) => {
                let solid = Arc::new(solid);
                self.displays.push((solid.clone(), display));
                Ok((solid, failed.into_iter().map(|k| k as usize).collect(), faces))
            }
            _ => Err(Error::Invalid(Refusal::OutOfStep)),
        }
    }

    fn stretch(&mut self, _: &Arc<Solid>, _: &Stretch) -> Result<Arc<Solid>> {
        self.next()
    }

    fn imprint(
        &mut self,
        _: &Arc<Solid>,
        _: &Arc<Solid>,
        _: &DAffine3,
        _: Option<&Arc<Solid>>,
        _: &skraft_kernel::Clearance,
    ) -> Result<Arc<Solid>> {
        self.next()
    }

    fn transform(&mut self, _: &Arc<Solid>, _: &DAffine3) -> Result<Arc<Solid>> {
        self.next()
    }

    fn slab(
        &mut self,
        solid: &Arc<Solid>,
        frame: &DAffine3,
        lower: Bound,
        upper: Bound,
        names: Option<&SlabNames>,
    ) -> Result<(Arc<Solid>, Option<FaceMap>)> {
        if !self.made.contains(&Arc::as_ptr(solid))
            && let Some((.., s, d, f)) = find_slab(&self.previewed.slabs, solid, frame, lower, upper, names).cloned()
        {
            self.displays.push((s.clone(), d));
            return Ok((s, f));
        }
        if names.is_none() {
            return Ok((self.next()?, None));
        }
        match self.outputs.next() {
            Some(Output::Recipe { solid, display, faces, .. }) => {
                let solid = Arc::new(solid);
                self.displays.push((solid.clone(), display));
                self.made.insert(Arc::as_ptr(&solid));
                Ok((solid, faces))
            }
            _ => Err(Error::Invalid(Refusal::OutOfStep)),
        }
    }

    fn panel(&mut self, solid: &Arc<Solid>, names: &SlabNames, task: &PanelTask) -> Result<(Arc<Solid>, Option<FaceMap>, PanelMade)> {
        if !self.made.contains(&Arc::as_ptr(solid))
            && let Some((.., s, d, f, frame)) = find_panel(&self.previewed.panels, solid, names, task).cloned()
        {
            self.displays.push((s.clone(), d));
            if task.candidates.is_empty() {
                return Ok((s, f, PanelMade { frame, equal: None }));
            }
            return match self.outputs.next() {
                Some(Output::PanelMade(made)) => Ok((s, f, made)),
                _ => Err(Error::Invalid(Refusal::OutOfStep)),
            };
        }
        match self.outputs.next() {
            Some(Output::Panel { solid, display, faces, made }) => {
                let solid = Arc::new(solid);
                self.displays.push((solid.clone(), display));
                self.made.insert(Arc::as_ptr(&solid));
                Ok((solid, faces, made))
            }
            _ => Err(Error::Invalid(Refusal::OutOfStep)),
        }
    }

    fn congruent(&mut self, _: &Arc<Solid>, _: &[Arc<Solid>]) -> Result<Option<(usize, DAffine3)>> {
        match self.outputs.next() {
            Some(Output::Congruent(found)) => Ok(found.map(|(k, t)| (k as usize, t))),
            _ => Err(Error::Invalid(Refusal::OutOfStep)),
        }
    }

    fn node(&mut self, _: &[Arc<Solid>], _: &[TreeBody], _: &NodeOp, _: &[[f64; 3]]) -> Result<NodeOutcome> {
        match self.outputs.next() {
            Some(Output::Node { solid, display, faces, op, failed, refusal, inner, raw }) => {
                let solid = Arc::new(solid);
                self.displays.push((solid.clone(), display));
                let raw = raw.map(|(s, f)| (Arc::new(s), f));
                Ok(NodeOutcome { solid, faces, op, failed, refusal, inner, raw })
            }
            _ => Err(Error::Invalid(Refusal::OutOfStep)),
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use skraft_kernel::names::InputNames;
    use skraft_kernel::paneling::Joint;

    use super::*;

    /// A board's shape, and another of the same vertices but an edge's curve run otherwise (as a
    /// bulge turned over keeps its ends): one fingerprint for both.
    fn twin_shapes() -> (Arc<Solid>, Arc<Solid>) {
        let primitive = Primitive::Box { origin: DVec3::ZERO, size: DVec3::new(1000.0, 200.0, 20.0) };
        let shape = Arc::new(primitive.build().unwrap());
        let mut record = shape.record().clone();
        record.edges[0].interval[1] += 1.0;
        let other = Arc::new(Solid::from_record(record));
        let print = skraft_kernel::names::fingerprint;
        assert_eq!(print(shape.record()), print(other.record()));
        (shape, other)
    }

    #[test]
    fn a_slab_remembered_is_taken_for_its_own_source_alone() {
        let (shape, other) = twin_shapes();
        let (frame, lower, upper) = (DAffine3::IDENTITY, Bound::At(300.0), Bound::Open);
        let slab = Arc::new(Solid::empty());
        remember_slab(SlabOf { source: &shape, frame: &frame, lower, upper, names: None }, slab, Err(String::new()), None);
        assert!(known_slab(&shape, &frame, lower, upper, None).is_some());
        assert!(known_slab(&other, &frame, lower, upper, None).is_none(), "another source of the same vertices");
    }

    #[test]
    fn a_panel_remembered_is_taken_for_its_own_source_alone() {
        let (shape, other) = twin_shapes();
        let names = SlabNames::Given(InputNames::Recipe(None));
        let tags = skraft_kernel::paneling::source_tags(shape.record(), &InputNames::Recipe(None));
        let key = tags[0][0].clone();
        let task = PanelTask {
            faces: vec![key.clone()],
            thickness: 18.0,
            joint: Joint::Flat,
            joints: Vec::new(),
            key,
            candidates: Vec::new(),
            mirrored: false,
        };
        let _previews = previews_alone();
        remember_panel(&shape, &names, &task, Arc::new(Solid::empty()), Err(String::new()), None, DAffine3::IDENTITY);
        assert!(known_panel(&shape, &names, &task).is_some());
        assert!(known_panel(&other, &names, &task).is_none(), "another source of the same vertices");
    }
}
