//! A part's bodies and their definitions: a sign, a solid or a composition — a node when an
//! operator rounds it (docs/model/bodies.md, docs/decisions/0042-body-nodes-operators.md).

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::DAffine3;
use serde::{Deserialize, Serialize};

use crate::props::Props;
use skraft_i18n::t;

use skraft_kernel::Solid;

use super::Id;

/// Whether a body adds material to its part, takes it away, or keeps only what lies inside it (∩, an intersection: what lies outside
/// it is taken away, docs/decisions/0045-intersection-a-third-sign.md) (docs/model/bodies.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    Positive,
    Negative,
    Intersect,
}

/// The shape of bodies of a part (docs/model/bodies.md): `solid`, in its own axes — a body's. A leaf holds its
/// shape (a free one, or built from its profile); a composition (docs/model/bodies.md#compositions) holds bodies,
/// `solid` then only their result cached: `(∪ positive children) − (∪ negative children)`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodyDef {
    pub id: Id,
    /// Its name (docs/model/bodies.md#body-names), every body of it showing it: given by the user
    /// (`named`), kept when its shape changes (a stretch, a boolean, a new profile) and by its
    /// copies; else automatic, its nature's numbered among its part's (« Extrusion#2 »),
    /// settled after each operation ([`Part::settle_names`]).
    #[serde(default)]
    pub name: String,
    /// The name given by the user, not automatic.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub named: bool,
    #[serde(with = "crate::io::file::solid")]
    pub solid: Arc<Solid>,
    /// The profile `solid` is built from (docs/tools/prism.md), in its axes: the solid is then its
    /// cache. None for a free shape (imported, a boolean's result, stretched askew) and a composition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<crate::BodyProfile>,
    #[serde(default)]
    pub source: BodySource,
    /// The bodies a composition is made of, placed in its axes; none for a leaf.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<BodyComposition>,
    /// A free shape flattened from a composition (docs/model/bodies.md#flattening): the names its
    /// faces had, for a node above to find its edges again; held only for the solid whose
    /// fingerprint is `kept_faces_of` ([`BodyDef::face_map`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_faces: skraft_kernel::names::FaceMap,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub kept_faces_of: u64,
    /// A linked body made by « Empreindre », from its source's final solid
    /// (docs/decisions/0055-linked-bodies-through-imprints.md): its solid is then a cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imprint: Option<crate::ImprintRecipe>,
    /// A tenon made by « Tenon et mortaise » (docs/tools/tenon-mortise.md): what it was made
    /// from, for the joint to be changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenon: Option<crate::TenonRecipe>,
    /// A peg, or one of its holes (docs/tools/peg.md): what was placed, for both to be taken
    /// away together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peg: Option<crate::PegRecipe>,
    /// A dowel, a domino or a biscuit, or one of its housings (docs/tools/loose-tenons.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loose: Option<crate::LooseRecipe>,
    /// On a housing of a peg or of loose tenons: what it moves with, or what moves with it
    /// (docs/tools/loose-tenons.md#following).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow: Option<crate::Follow>,
    /// A tongue, or a spline's groove (docs/tools/tongue-groove.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub groove: Option<crate::GrooveRecipe>,
    /// Its typed properties (docs/model/properties.md).
    #[serde(default, skip_serializing_if = "Props::is_empty")]
    pub props: Props,
}

impl BodyDef {
    /// A free shape (no profile), local.
    pub fn new(id: Id, solid: Arc<Solid>) -> Self {
        BodyDef {
            id,
            name: String::new(),
            named: false,
            solid,
            profile: None,
            source: BodySource::Local,
            composition: None,
            kept_faces: Vec::new(),
            kept_faces_of: 0,
            imprint: None,
            tenon: None,
            peg: None,
            loose: None,
            follow: None,
            groove: None,
            props: Props::default(),
        }
    }

    /// A composition of `children`, `solid` their result, `failed` those whose boolean failed.
    pub fn composition(id: Id, solid: Arc<Solid>, children: Vec<Body>, failed: BTreeSet<Id>) -> Self {
        BodyDef { composition: Some(BodyComposition::plain(children, failed)), ..BodyDef::new(id, solid) }
    }

    /// The bodies of a composition, none for a leaf.
    pub fn children(&self) -> &[Body] {
        self.composition.as_ref().map_or(&[], |g| &g.children)
    }

    pub fn is_composition(&self) -> bool {
        self.composition.is_some()
    }

    /// Its composition's face map, or those a flattened composition kept, when it is that of its solid as
    /// it is (docs/decisions/0042-body-nodes-operators.md).
    pub fn face_map(&self) -> Option<&skraft_kernel::names::FaceMap> {
        let (faces, of) = self.composition.as_ref().map_or((&self.kept_faces, self.kept_faces_of), |g| (&g.faces, g.faces_of));
        (!faces.is_empty() && of == skraft_kernel::names::fingerprint(self.solid.record())).then_some(faces)
    }

    /// Its node's operation, when it is a body node (docs/decisions/0042-body-nodes-operators.md).
    pub fn op(&self) -> Option<&skraft_kernel::names::NodeOp> {
        self.composition.as_ref().and_then(|g| g.op.as_ref())
    }

    /// A generated body (docs/model/generators.md): its automatic name its generator's.
    pub fn is_generated(&self) -> bool {
        self.source == BodySource::Generated
    }

    /// What it is, which its automatic name and its icon tell.
    pub fn nature(&self) -> Nature {
        use skraft_kernel::names::{Blend, NodeOp};
        match (self.op(), &self.profile) {
            _ if self.source == BodySource::Generated => Nature::Source,
            (Some(NodeOp::Blend(b)), _) => match b.kind {
                Blend::Round => Nature::Round,
                Blend::Chamfer => Nature::Chamfer,
            },
            (Some(NodeOp::Taper(_)), _) => Nature::Taper,
            _ if self.is_composition() => Nature::Composition,
            (_, Some(f)) if f.is_turned() => Nature::Revolution,
            (_, Some(_)) => Nature::Extrusion,
            (_, None) => Nature::Solid,
        }
    }

    /// Takes the name `name` from the user, or (`None`) an automatic one again.
    pub fn set_name(&mut self, name: Option<String>) {
        (self.name, self.named) = match name {
            Some(n) => (n, true),
            None => (String::new(), false),
        };
    }
}

/// What a body definition is (docs/model/bodies.md#body-names): a composition, a body of a profile extruded or
/// turned, else a free solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Nature {
    Extrusion,
    Revolution,
    Solid,
    Composition,
    /// A body node rounding edges of its children's result.
    Round,
    /// A body node chamfering them.
    Chamfer,
    /// A body node tapering faces of its children's result.
    Taper,
    /// What a generator made of its source, in a part made
    /// (docs/decisions/0078-generators-parts-made-from-a-source.md): named by its generator's
    /// kind (`GeneratorKind::body_name`), not by its nature.
    Source,
}

impl Nature {
    /// The base of its automatic names: « Extrusion » of « Extrusion#2 »; none for a generated
    /// body, named by its generator ([`Document::settle_names`]).
    pub fn base(self) -> String {
        match self {
            Nature::Extrusion => t!("default_name.extrusion"),
            Nature::Revolution => t!("default_name.revolution"),
            Nature::Solid => t!("default_name.solid"),
            Nature::Composition => t!("default_name.composition"),
            Nature::Round => t!("default_name.round"),
            Nature::Chamfer => t!("default_name.chamfer"),
            Nature::Taper => t!("default_name.taper"),
            Nature::Source => String::new(),
        }
    }
}

/// The base of a name numbered as automatic names are: `base` of `base#3`, else the name.
pub fn name_base(name: &str) -> &str {
    match name.rsplit_once('#') {
        Some((base, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => base,
        _ => name,
    }
}

/// The first of `base#first`, `base#first+1`, … not `taken`.
pub(crate) fn numbered_name(base: &str, first: u32, taken: impl Fn(&str) -> bool) -> String {
    (first..).map(|i| format!("{base}#{i}")).find(|n| !taken(n)).unwrap_or_default()
}

/// The content of a composition (docs/model/bodies.md#compositions): its bodies, each an occurrence of a
/// definition of the same part, placed in the composition's axes. Its negatives cut its positives
/// only. Body ids are unique in the whole part, compositions included.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BodyComposition {
    pub children: Vec<Body>,
    /// The children whose boolean failed when the composition was computed (skipped).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub failed: BTreeSet<Id>,
    /// What a body node does to its children's result (a round, a chamfer, of edges named in
    /// it: docs/decisions/0042-body-nodes-operators.md); none for a plain composition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub op: Option<skraft_kernel::names::NodeOp>,
    /// Why the node last left its children's result as it was (its names lost, its size too
    /// large): the node is in error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<skraft_kernel::names::NodeRefusal>,
    /// Its result's faces' names (relative to it), for a node above it not to compute it again
    /// from its leaves (docs/decisions/0042-body-nodes-operators.md); held only for the solid
    /// whose fingerprint is `faces_of` ([`BodyDef::face_map`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faces: skraft_kernel::names::FaceMap,
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub faces_of: u64,
    /// A body node's children's result as last computed, in memory only: what the node starts
    /// from next time its children are the same (its size or edges changed, a preview) or only
    /// cutters were added (docs/model/bodies.md#body-nodes).
    #[serde(skip)]
    pub raw: RawCell,
}

/// A body node's children's result, before its operation, and its face map (relative to the
/// node), for the children `tree` whose leaves are `leaves` (the same `Arc`s: held, so their
/// addresses stay theirs).
#[derive(Debug)]
pub struct RawCache {
    pub tree: Vec<skraft_kernel::names::TreeBody>,
    pub leaves: Vec<Arc<Solid>>,
    pub solid: Arc<Solid>,
    pub faces: skraft_kernel::names::FaceMap,
}

impl RawCache {
    /// Does it hold for the children `tree` of leaves `leaves`?
    pub fn holds(&self, tree: &[skraft_kernel::names::TreeBody], leaves: &[Arc<Solid>]) -> bool {
        self.tree == tree && self.leaves.len() == leaves.len() && self.leaves.iter().zip(leaves).all(|(a, b)| Arc::ptr_eq(a, b))
    }

    /// The children of `tree` (leaves `leaves`) added after those it holds for, when they are
    /// all it lacks (the first ones as it holds them, the leaves too) and all cutters or intersections:
    /// what the node can cut or intersect it with, rather than computing its children again.
    pub fn cutters<'a>(
        &self,
        tree: &'a [skraft_kernel::names::TreeBody],
        leaves: &[Arc<Solid>],
    ) -> Option<&'a [skraft_kernel::names::TreeBody]> {
        let n = self.tree.len();
        let added = tree.get(n..).filter(|a| !a.is_empty())?;
        (tree[..n] == self.tree[..]
            && leaves.len() >= self.leaves.len()
            && self.leaves.iter().zip(leaves).all(|(a, b)| Arc::ptr_eq(a, b))
            && added.iter().all(|b| b.negative || b.intersect))
        .then_some(added)
    }
}

/// A [`RawCache`], or none: a cache, which a document's equality ignores.
#[derive(Clone, Debug, Default)]
pub struct RawCell(pub Option<Arc<RawCache>>);

impl PartialEq for RawCell {
    fn eq(&self, _: &RawCell) -> bool {
        true
    }
}

pub(super) fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

impl BodyComposition {
    /// A plain composition of `children`, `failed` those whose boolean failed.
    pub fn plain(children: Vec<Body>, failed: BTreeSet<Id>) -> BodyComposition {
        BodyComposition { children, failed, op: None, refused: None, faces: Vec::new(), faces_of: 0, raw: RawCell::default() }
    }

    /// The face map `faces` of the solid `solid` (none: forgotten).
    pub fn with_faces(self, solid: &Solid, faces: Option<skraft_kernel::names::FaceMap>) -> BodyComposition {
        match faces {
            Some(faces) if faces.len() == solid.record().faces.len() && !faces.is_empty() => {
                BodyComposition { faces, faces_of: skraft_kernel::names::fingerprint(solid.record()), ..self }
            }
            _ => BodyComposition { faces: Vec::new(), faces_of: 0, ..self },
        }
    }
}

/// A solid of a part: an occurrence of the definition `def`, placed by `placement` in the part's
/// axes, adding material or taking it away (`sign`; a negative body is a machining, docs/model/data-model.md).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Body {
    pub id: Id,
    /// Its own name, as an occurrence's (« Haut <Trou charnière#1> », docs/model/bodies.md#body-names):
    /// empty for none; kept by its copies.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub def: Id,
    pub sign: Sign,
    pub placement: DAffine3,
    /// Its typed properties (docs/model/properties.md).
    #[serde(default, skip_serializing_if = "Props::is_empty")]
    pub props: Props,
}

impl Body {
    pub fn new(id: Id, def: Id, sign: Sign, placement: DAffine3) -> Self {
        Body { id, name: String::new(), def, sign, placement, props: Props::default() }
    }
}

/// Where a body's shape comes from: its own, the imprint of another part (docs/decisions/0055-linked-bodies-through-imprints.md),
/// or what a generator made of its source (docs/decisions/0078-generators-parts-made-from-a-source.md),
/// its solid then a cache.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodySource {
    #[default]
    Local,
    Linked,
    Generated,
}

impl BodySource {
    /// Does the body follow another part: never edited, stretched nor welded itself?
    pub fn follows(self) -> bool {
        self != BodySource::Local
    }
}
