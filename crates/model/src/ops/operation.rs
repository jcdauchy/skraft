//! The operations' data: [`Operation`], what it acts on and its label (docs/README.md).

use std::sync::Arc;

use glam::{DAffine3, DVec3};
use serde::{Deserialize, Serialize};
use skraft_i18n::t;
use skraft_kernel::names::Blend;
use skraft_kernel::{BooleanOp, Primitive};

use std::collections::BTreeMap;

use crate::clipboard::BodyFragment;
use crate::document::{
    Behavior, BlendMode, Document, EntityPath, Family, GuideShape, Id, MaterialKind, Rates, Sign, Source, StdDim, Texture, TypeSpec,
    is_identity,
};
use crate::drawing::{Border, Container, ElementKind, FieldOn, Paper, Projection};
use crate::io::assets::Asset;
use crate::props::{PropDef, PropTarget, Value};
use crate::settings::Settings;

/// What a change to a part touches (docs/model/data-model.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scope {
    /// The part itself: every occurrence of it shows the change.
    #[default]
    All,
    /// Only the occurrence picked: the modules on its way shown elsewhere, then the part,
    /// are made unique first.
    This,
}

/// A boolean operation, serialisable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Boolean {
    Union,
    Difference,
    Intersection,
}

impl From<Boolean> for BooleanOp {
    fn from(b: Boolean) -> Self {
        match b {
            Boolean::Union => BooleanOp::Union,
            Boolean::Difference => BooleanOp::Difference,
            Boolean::Intersection => BooleanOp::Intersection,
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn identity() -> DAffine3 {
    DAffine3::IDENTITY
}

/// Every change to a document. `context` is always the id of the module being edited, and
/// `entities` occurrences of it — or its guides (docs/tools/tape-measure.md), which removing, moving,
/// copying and grouping take too, as the operations on bodies take the part's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Operation {
    /// A new part built from a primitive, and its first occurrence in `context`: its positive
    /// body in the part's own axes, the occurrence placed by the rigid `placement` (a box drawn on a
    /// wall, docs/tools/inferences.md; identity for an axis-aligned one) and where the primitive stood. The
    /// part painted with `material` (« Pipette », docs/tools/draw-options.md).
    AddPrimitive {
        context: Id,
        primitive: Primitive,
        #[serde(default = "identity", skip_serializing_if = "is_identity")]
        placement: DAffine3,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        material: Option<Id>,
    },
    /// A part drawn by a tool: [`Operation::AddPrimitive`], the part born oriented, its longest
    /// dimension on red, its shortest on blue (docs/decisions/0054-changing-a-components-axes.md).
    DrawPrimitive {
        context: Id,
        primitive: Primitive,
        #[serde(default = "identity", skip_serializing_if = "is_identity")]
        placement: DAffine3,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        material: Option<Id>,
    },
    /// Gives `component` new axes, `axes` going from them to the current ones (a direct rigid
    /// transform): nothing moves in the world (docs/decisions/0054-changing-a-components-axes.md).
    ChangeAxes { component: Id, axes: DAffine3 },
    /// « Empreindre »: each source of `pairs` (from `context`) cuts its final solid in its receiver,
    /// its walls there moved by `around` (cheeks) and `deep` (bottom); the pairs are those the
    /// kernel found sharing material (docs/decisions/0055-linked-bodies-through-imprints.md).
    Imprint { context: Id, pairs: Vec<crate::ImprintPair>, around: f64, deep: f64 },
    /// « Tenon et mortaise »: the joint `target` asks for, tenons and the mortises they cut by
    /// a link, or one of the two alone; the joint already there, changed
    /// (docs/tools/tenon-mortise.md).
    TenonMortise { target: crate::TenonTarget, spec: crate::TenonSpec },
    /// The joint at `target` taken away: its bodies, and the mortises linked to its tenons.
    RemoveTenon { target: crate::TenonTarget },
    /// « Cheviller »: the parts crossed from `at` along `into` (world) drilled, a peg placed
    /// (docs/tools/peg.md).
    Peg { at: DVec3, into: DVec3, spec: crate::PegSpec },
    /// A peg and its holes taken away, the peg by its path of occurrences from the model.
    RemovePeg { peg: Vec<Id> },
    /// « Faux tenons »: dowels, dominos or biscuits where the parts `first` and `second` lead to
    /// touch, their housings in both (docs/tools/loose-tenons.md); the joint there, made again.
    Loose { first: Vec<Id>, second: Vec<Id>, spec: crate::LooseSpec },
    /// The dowels, dominos or biscuits between these two, and their housings, taken away.
    RemoveLoose { first: Vec<Id>, second: Vec<Id> },
    /// « Rainure et languette »: the parts `groove` and `tongue` lead to joined where they
    /// touch (docs/tools/tongue-groove.md); the joint there, made again.
    Groove { groove: Vec<Id>, tongue: Vec<Id>, spec: crate::GrooveSpec },
    /// The joint between these two taken away.
    RemoveGroove { groove: Vec<Id>, tongue: Vec<Id> },
    /// A generator made on each part a path leads to, of its kind, in that part's axes (« Trancher »,
    /// docs/model/generators.md): that occurrence ([`Scope::This`]) or every occurrence of the
    /// part ([`Scope::All`]) becomes a module of the parts it makes, or, one part made, the part
    /// makes it itself. Occurrences of one part made alike are twins, sharing one generator
    /// (docs/model/twins.md); `kept`, parts taken but not changed, keep their shape; `removed`,
    /// parts wholly on the side a cut leaves, are erased from the modules holding them.
    Generate {
        targets: Vec<(EntityPath, crate::GeneratorKind)>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        kept: Vec<EntityPath>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        removed: Vec<EntityPath>,
        scope: Scope,
    },
    /// A generator changed (« Modifier le tranchage »): the generator `generator` makes its parts
    /// by `kind` now, of its kind; the parts of the keys kept stay, new ones are made beside them,
    /// those gone leave.
    SetGenerator { generator: Id, kind: crate::GeneratorKind },
    /// « Détacher »: these parts, made by generators, keep their shape as a body of their own.
    Detach { parts: Vec<Id> },
    /// A linked body's clearance: on its cheeks, on its bottom.
    SetClearance { part: Id, body: Id, around: f64, deep: f64 },
    /// « Replacer »: each source goes back on its seats, when they agree
    /// (docs/decisions/0055-linked-bodies-through-imprints.md).
    ReseatSources { sources: Vec<crate::LinkSource> },
    /// « Séparer »: the parts receiving these sources become parts of their own, each linked
    /// body then back under the sources it has left.
    SeparateReceivers { sources: Vec<crate::LinkSource> },
    /// « Amener l'usinage ici »: the linked bodies of this source's links off, brought under it.
    BringLinkedBody { source: crate::LinkSource },
    /// « Rompre le lien »: the linked bodies `bodies` of `part` become plain bodies.
    Unlink { part: Id, bodies: Vec<Id> },
    /// « Retirer »: these linked bodies, each by its part and id, taken away with their links.
    RemoveLinked { bodies: Vec<(Id, Id)> },
    /// Moves (rotates, mirrors) occurrences of `context` by `transform`, in `context`'s axes.
    /// Rigid only: a scale changes a part, not its place (docs/model/data-model.md).
    Transform { context: Id, entities: Vec<Id>, transform: DAffine3 },
    /// Copies occurrences of `context`, moved by `transform`: more copies of the same parts.
    Duplicate { context: Id, entities: Vec<Id>, transform: DAffine3 },
    /// `count` copies of occurrences of `context`, the k-th moved by `step` applied k times (a
    /// linear array for a translation, a circular one for a rotation).
    Array { context: Id, entities: Vec<Id>, step: DAffine3, count: u32 },
    /// Copies of occurrences of `context` (or its guides), one set per placement: each copy at
    /// `placement · T`, `T` the source's as it was; the sources themselves moved by `moved`
    /// (identity but for Distribute, which moves them to the first slot). Copy along a line or
    /// a grid, Distribute (docs/tools/copy-array.md). Rigid placements only (isometries:
    /// a mirror is one, see `is_rigid`).
    Copies {
        context: Id,
        entities: Vec<Id>,
        #[serde(default = "identity", skip_serializing_if = "is_identity")]
        moved: DAffine3,
        placements: Vec<DAffine3>,
    },
    /// Removes occurrences from `context`.
    Delete { context: Id, entities: Vec<Id> },
    /// Names one occurrence of `context` ("Gauche"); empty to clear.
    RenameOccurrence { context: Id, occurrence: Id, name: String },
    /// Names a part or a module (no more automatic: docs/model/bodies.md#automatic-names).
    RenameComponent { component: Id, name: String },
    /// Names the body definition `def` of the part `part` (docs/model/bodies.md#body-names): every body
    /// of it, copies included, shows the name; empty to clear (named automatically again,
    /// by its nature: « Extrusion#2 »). Names given need not be unique. No scope: the shape is left alone.
    RenameBodyDef { part: Id, def: Id, name: String },
    /// Names the body `body` of the part `part` (its own, or a composition's) by itself, as an
    /// occurrence (« Haut <Trou#1> », docs/model/bodies.md#body-names); trimmed, empty to clear.
    RenameBody { part: Id, body: Id, name: String },
    /// Moves occurrences of `context` into a new module, placed by one new occurrence.
    Group { context: Id, entities: Vec<Id>, name: Option<String> },
    /// Replaces an occurrence of a module by the module's occurrences, placed by it.
    Ungroup { context: Id, occurrence: Id },
    /// Gives one occurrence a component of its own, a copy of the one it shared ("faire une
    /// pièce à part").
    MakeUnique { context: Id, occurrence: Id },
    /// Places one more occurrence of a component in `context`.
    PlaceOccurrence { context: Id, component: Id, transform: DAffine3 },
    /// Makes the occurrences `entities` of `context` occurrences of `component`, each one
    /// keeping its placement, its name and its visibility (« Remplacer la
    /// sélection », docs/ui/components-library.md#managing). The guides among them are left.
    ReplaceOccurrences { context: Id, entities: Vec<Id>, component: Id },
    /// Removes a part or a module and every occurrence of it, at any depth
    /// (docs/ui/components-library.md#managing).
    DeleteComponent { component: Id },
    /// Drops every component not in the model (placed nowhere under the root), the named ones
    /// too (« Purger les inutilisés », docs/ui/components-library.md#managing).
    PurgeUnused,
    /// `target op (∪ tools)` on each target's part, the tools brought into its axes
    /// (docs/model/kernel.md#booleans-across-contexts): on every occurrence of the part, or only the one picked
    /// (`scope`, docs/model/data-model.md). A difference adds each tool reaching the target as a negative
    /// body; a union (one target) gives it all the tools' bodies (docs/model/bodies.md); an intersection
    /// makes each target a new part of one positive body. The tools' occurrences leave the model
    /// unless `keep_tools`; `keep_targets` puts each result in a new part beside its target, left
    /// as it was; `drop_unused` drops the tools' parts left without occurrence, even named.
    Boolean {
        targets: Vec<EntityPath>,
        tools: Vec<EntityPath>,
        op: Boolean,
        #[serde(default)]
        scope: Scope,
        #[serde(default, skip_serializing_if = "is_false")]
        keep_targets: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        keep_tools: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        drop_unused: bool,
    },
    /// A primitive added to the part `target` places, as a new body of `sign` (drawn in an
    /// open part, docs/model/opening-a-part.md, docs/model/bodies.md — a negative one is a machining): built in its
    /// own axes, placed by the rigid `placement` in the part's, as [`Operation::AddPrimitive`]
    /// places a part in its context.
    AddBody {
        target: EntityPath,
        primitive: Primitive,
        #[serde(default = "identity", skip_serializing_if = "is_identity")]
        placement: DAffine3,
        sign: Sign,
        #[serde(default)]
        scope: Scope,
    },
    /// Removes bodies from the part `target` places (a positive one is left); the part is
    /// computed again.
    DeleteBodies {
        target: EntityPath,
        bodies: Vec<Id>,
        #[serde(default)]
        scope: Scope,
    },
    /// Moves (or copies, `copy`) the bodies `bodies` of the level `from` names — the part's
    /// root, or a composition or body node in it (`from.composition`) — to `to`, their world place kept
    /// (docs/model/bodies.md#moving-bodies, decision 0044): a body keeps its id and definition
    /// inside the part, the names of the nodes above follow it; a shared composition left or entered
    /// is made unique first; each body keeps what it does (adds or takes away).
    MoveBodies {
        from: EntityPath,
        bodies: Vec<Id>,
        to: BodiesTo,
        #[serde(default, skip_serializing_if = "is_false")]
        copy: bool,
        #[serde(default)]
        scope: Scope,
    },
    /// Moves (or copies, `copy`) the occurrences `occurrences` of the module `from` leads
    /// to into the part `to` (at the level its path names), as bodies — parts pasted into a part
    /// (docs/tools/copy-paste.md, decision 0044) —, their world place kept.
    MoveParts {
        from: Vec<Id>,
        occurrences: Vec<Id>,
        to: EntityPath,
        #[serde(default, skip_serializing_if = "is_false")]
        copy: bool,
    },
    /// Moves (or copies, `copy`) the occurrences `occurrences` of the module `from` leads
    /// to into the module `to` leads to (empty: the model), their world place kept (decision
    /// 0044): that module's definition changes, every copy of it. Into itself, or into a
    /// module one of them holds, refused.
    MoveOccurrences {
        from: Vec<Id>,
        occurrences: Vec<Id>,
        to: Vec<Id>,
        #[serde(default, skip_serializing_if = "is_false")]
        copy: bool,
    },
    /// Gives each of the bodies of the part `target` places that shares its definition a copy of
    /// its own (docs/model/bodies.md): a change to its shape no longer shows in the others.
    MakeBodiesUnique {
        target: EntityPath,
        bodies: Vec<Id>,
        #[serde(default)]
        scope: Scope,
    },
    /// Groups bodies of the part `target` places (docs/model/bodies.md#compositions): one body of a new
    /// composition definition takes their place, the composition's axes the part's. Their negatives then
    /// cut their positives only. Negatives alone make a negative composition of positive children
    /// (a compound machining); otherwise the composition is positive, the signs kept.
    GroupBodies {
        target: EntityPath,
        bodies: Vec<Id>,
        #[serde(default)]
        scope: Scope,
    },
    /// Ungroups compositions among bodies of the part `target` places: each one's children brought
    /// up into the part, their placements and signs composed with the composition's — the reach of
    /// their negatives widened to the part. A negative composition holding a negative is refused
    /// (it would add material).
    UngroupBodies {
        target: EntityPath,
        bodies: Vec<Id>,
        #[serde(default)]
        scope: Scope,
    },
    /// Undoes the body node `body` of the level `target` names, its last edge let go
    /// (docs/tools/rounds.md): every copy of it in the part, at any level, gives way to its
    /// children, as [`Operation::UngroupBodies`] brings them up. Refused whole if one cannot be.
    DissolveNode {
        target: EntityPath,
        body: Id,
        #[serde(default)]
        scope: Scope,
    },
    /// Flattens compositions among bodies of the part `target` places: each one becomes a free shape,
    /// its result, without its children (docs/model/bodies.md#flattening). Only the copies
    /// given: the others of a shared composition keep their tree.
    FlattenBodies {
        target: EntityPath,
        bodies: Vec<Id>,
        #[serde(default)]
        scope: Scope,
    },
    /// Flattens the part `target` places: one free shape, its result, in place of its bodies.
    FlattenPart {
        target: EntityPath,
        #[serde(default)]
        scope: Scope,
    },
    /// Gives bodies of the part `target` places the sign `sign` (a blank becomes a machining,
    /// or the reverse; a positive one is left); the part is computed again.
    SetSign {
        target: EntityPath,
        bodies: Vec<Id>,
        sign: Sign,
        #[serde(default)]
        scope: Scope,
    },
    /// Moves (rotates, mirrors) bodies of the part `target` places by `transform`, in the
    /// part's axes; the part is computed again.
    TransformBodies {
        target: EntityPath,
        bodies: Vec<Id>,
        transform: DAffine3,
        #[serde(default)]
        scope: Scope,
    },
    /// Copies bodies of the part `target` places, moved by `transform` in its axes: the
    /// copies are added to the part as it is.
    DuplicateBodies {
        target: EntityPath,
        bodies: Vec<Id>,
        transform: DAffine3,
        #[serde(default)]
        scope: Scope,
    },
    /// `count` copies of bodies of the part `target` places, the k-th moved by `step`
    /// applied k times, in its axes.
    ArrayBodies {
        target: EntityPath,
        bodies: Vec<Id>,
        step: DAffine3,
        count: u32,
        #[serde(default)]
        scope: Scope,
    },
    /// `Copies` for bodies of the part `target` places (or its guides), in its axes: one copy
    /// per placement, sharing its definition, the sources moved by `moved`.
    CopyBodies {
        target: EntityPath,
        bodies: Vec<Id>,
        #[serde(default = "identity", skip_serializing_if = "is_identity")]
        moved: DAffine3,
        placements: Vec<DAffine3>,
        #[serde(default)]
        scope: Scope,
    },
    /// Stretches what the occurrences `occurrences` of the module `context` leads into place
    /// — parts or modules — along `axis`, in the axes `frame` places in the context's (its
    /// own, the context's or the model's, docs/tools/stretch.md): the cutters at `cuts`
    /// (increasing positions along the axis, as `axis · p`) split them into sections, section
    /// `i` moved by `moves[i]` along the axis. What lies in one section is moved; a part across
    /// a cutter has each body in one section moved with it, each one across a cutter stretched
    /// in its own axes, its guides following their section, then is computed again; a
    /// module across a cutter is walked, each component stretched in its
    /// own axes (`stretch.rs`).
    ///
    /// `cutters`, with one occurrence: the cutters its component (as it is after the stretch)
    /// takes, in its own axes ([`Behavior::cutters`]) — the tool's, set again after the
    /// stretch; its locks are kept.
    Stretch {
        context: Vec<Id>,
        occurrences: Vec<Id>,
        frame: DAffine3,
        axis: DVec3,
        cuts: Vec<f64>,
        moves: Vec<f64>,
        #[serde(default)]
        scope: Scope,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cutters: Option<Box<[Vec<f64>; 3]>>,
    },
    /// Stretches bodies of the part `target` places, each in its own axes (docs/model/bodies.md, docs/tools/stretch.md),
    /// and its guides among `bodies`: along `axis`, in the axes `frame` places in the part's,
    /// the cutters at `cuts` splitting them into sections moved by `moves` (as
    /// [`Operation::Stretch`]). A body in one section is moved, one across a cutter stretched
    /// (its profile kept when it stays one); then the part is computed again.
    StretchBodies {
        target: EntityPath,
        bodies: Vec<Id>,
        frame: DAffine3,
        axis: DVec3,
        cuts: Vec<f64>,
        moves: Vec<f64>,
        #[serde(default)]
        scope: Scope,
    },
    /// Gives the body `body` of the part `target` places a new profile (docs/tools/prism.md, docs/model/bodies.md), in
    /// the body's axes: its solid is built again from it, then the part; under the scope,
    /// "only this one" making it a separate part. The body must have a profile already.
    SetProfile {
        target: EntityPath,
        body: Id,
        profile: crate::BodyProfile,
        #[serde(default)]
        scope: Scope,
    },
    /// Rounds or chamfers edges of the bodies `bodies` of the part `target` places
    /// (docs/decisions/0042-body-nodes-operators.md): a body node takes their place, where the
    /// first of them stood, they its children; its edges those nearest `picks` (points in the
    /// part's axes, on its children's result), named in its children. Negatives alone make a
    /// negative node of positive children (a machining rounded). Refused when the kernel does
    /// not build it (a size too large: [`Error::Blend`] says the largest).
    Blend {
        target: EntityPath,
        bodies: Vec<Id>,
        blend: Blend,
        size: f64,
        picks: Vec<DVec3>,
        #[serde(default)]
        scope: Scope,
    },
    /// Changes the body node `body` of the part `target` places: its kind and size, and with
    /// `picks` (not empty) its edges, taken again nearest them. Every copy of the node shows it.
    SetBlend {
        target: EntityPath,
        body: Id,
        blend: Blend,
        size: f64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        picks: Vec<DVec3>,
        #[serde(default)]
        scope: Scope,
    },
    /// Tapers faces of the bodies `bodies` of the part `target` places (docs/tools/taper.md): a
    /// body node takes their place, as [`Operation::Blend`]'s does; `picks` (points in the
    /// part's axes, on its children's result) the first on the fixed face, the others on the
    /// faces to lean by `angle` degrees along `pull`, off the fixed face into the body.
    Taper {
        target: EntityPath,
        bodies: Vec<Id>,
        angle: f64,
        pull: DVec3,
        picks: Vec<DVec3>,
        #[serde(default)]
        scope: Scope,
    },
    /// Changes the taper node `body` of the part `target` places: its angle, and with `picks`
    /// (not empty) its fixed face and faces, taken again there (`pull` given with them).
    SetTaper {
        target: EntityPath,
        body: Id,
        angle: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pull: Option<DVec3>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        picks: Vec<DVec3>,
        #[serde(default)]
        scope: Scope,
    },
    /// Sets how `component` is stretched: its locked axes and its cutters (docs/tools/stretch.md
    /// ). Every occurrence shows it; no scope. Changes in a row to one component undo
    /// in one go.
    SetBehavior { component: Id, behavior: Behavior },
    /// Where a part or a module comes from (docs/ui/parts-list.md#rows); never the model.
    SetSource { component: Id, source: Source },
    /// Whether a part or a module is its own mirror image: the parts list then counts its
    /// mirrored occurrences with the others (docs/ui/parts-list.md#rows).
    SetSymmetric { component: Id, symmetric: bool },
    /// Sets a part's or a module's description and URL, each optional (empty: none); changes
    /// in a row to one component undo in one go
    /// (docs/decisions/0069-resource-editors-in-modal-boxes.md).
    SetComponentNotes { component: Id, description: String, url: String },
    /// Replaces the document's settings (display style, units).
    SetSettings(Settings),
    /// A new item of the catalog (docs/render/look.md): a material or a covering of `kind`, a
    /// finish without one; its type's values `spec` when given (its type then `spec`'s: the
    /// defaults of the user's, docs/decisions/0064-material-standards-and-parts-list-groups.md),
    /// else empty.
    AddMaterial {
        name: String,
        color: [u8; 3],
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kind: Option<MaterialKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spec: Option<TypeSpec>,
    },
    /// Changes the type of an item, within its family: `defaults`' values for `kind` (the
    /// user's; none: empty), over which what means the same in both types is kept
    /// (docs/decisions/0064-material-standards-and-parts-list-groups.md).
    SetMaterialKind {
        material: Id,
        kind: MaterialKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        defaults: Option<TypeSpec>,
    },
    /// Sets the values of an item's type — standards, allowances, direction; a coat's blend, a
    /// sequence's coats —, of its family; changes in a row to one item undo in one go
    /// (docs/decisions/0064-material-standards-and-parts-list-groups.md).
    SetMaterialSpec { material: Id, spec: TypeSpec },
    /// Sets the prices and densities of a material or a covering, at its standards; changes in a
    /// row to one item undo in one go (docs/decisions/0064-material-standards-and-parts-list-groups.md).
    SetMaterialRates { material: Id, rates: Rates },
    /// Sets the cutting diagram settings of the group of `material` at `dim`, or takes them off
    /// (`None`: the defaults again); changes in a row to one group undo in one go
    /// (docs/decisions/0066-cutting-plans-in-the-parts-list.md).
    SetCutting { material: Id, dim: StdDim, settings: Option<crate::cutting::CuttingSettings> },
    /// Renames or recolours a material.
    EditMaterial { material: Id, name: String, color: [u8; 3] },
    /// Sets an item's description and URL, each optional (empty: none); changes in a row to one
    /// item undo in one go (docs/decisions/0069-resource-editors-in-modal-boxes.md).
    SetMaterialNotes { material: Id, description: String, url: String },
    /// Sets a coat's blend and intensity (0 to 1); changes in a row to one coat undo in one go
    /// (docs/decisions/0057-materials-on-the-definition-typed-sources.md).
    SetCoat { material: Id, blend: BlendMode, intensity: f32 },
    /// Sets the coats a sequence lays, from the bottom up: coats of the catalog, never sequences.
    SetCoats { material: Id, coats: Vec<Id> },
    /// Removes a material: what was painted with it is not any more.
    DeleteMaterial { material: Id },
    /// Drops the materials nothing refers to (docs/ui/catalog.md).
    PurgeMaterials,
    /// Gives `material` the texture `texture` (none: its colour alone, docs/render/look.md#textures),
    /// its image among the document's — `image` added to them first, when given.
    SetTexture {
        material: Id,
        texture: Option<Texture>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image: Option<Asset>,
        /// The image's mean colour, the material's from then on (docs/render/look.md#textures):
        /// given with a new image.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<[u8; 3]>,
    },
    /// Adds the materials of another document — a `.skraftmat` ([`Document::materials_fragment`])
    /// —, their images and properties' definitions: one equal to a material here is that one.
    ImportMaterials { fragment: Arc<Document> },
    /// Sets properties of the entity `target` (docs/model/properties.md): each key to its
    /// value, or removes it (`None`). Changes in a row to the same keys of one entity undo in
    /// one go.
    SetProps { target: PropTarget, props: BTreeMap<String, Option<Value>> },
    /// Defines the property `key` — the kind of its values, its label, choices, default and
    /// where it applies —, or removes its definition (`None`: its values are kept).
    SetPropDef { key: String, def: Option<PropDef> },
    /// Paints the parts `targets` lead to from the root — a module's every part below it —
    /// with `material` (`None`: removed). A material is a part's, on its definition: under
    /// « only this one » (`scope`), the parts some of whose placements are not among the
    /// targets are made unique first (docs/decisions/0057-materials-on-the-definition-typed-sources.md).
    PaintParts { targets: Vec<EntityPath>, layer: Family, material: Option<Id>, scope: Scope },
    /// Paints the part `part` itself, on `layer`, with `material` (`None`: removed): its
    /// definition, every occurrence of it showing it — placed or not (the entity info of a
    /// part chosen in the library, docs/ui/components-library.md#managing).
    PaintPart { part: Id, layer: Family, material: Option<Id> },
    /// Hides occurrences of `context`, or shows them again (docs/tools/interaction.md). A module's occurrence
    /// is hidden in every occurrence of the module.
    SetHidden { context: Id, entities: Vec<Id>, hidden: bool },
    /// Shows every occurrence hidden, in every module.
    ShowAll,
    /// Paints faces of a part's shape, by their index in its record, on `layer` — their veneer
    /// or edge, or their finish — (every occurrence of the part shows it; `None`: they show
    /// what is under again).
    PaintFaces {
        part: Id,
        faces: Vec<u32>,
        #[serde(default)]
        layer: Family,
        material: Option<Id>,
    },
    /// A construction guide added to `component` (a part or a module), in its axes
    /// (docs/tools/tape-measure.md). Every occurrence shows it; no scope.
    AddGuide { component: Id, shape: GuideShape },
    /// Places the content of another document in `context` (an imported file,
    /// docs/io/step-import.md): its components and materials copied, ids drawn afresh. What
    /// its root holds comes as one occurrence placed by the rigid `transform`: the root's
    /// single occurrence itself, else a new module named as the root.
    Insert { context: Id, fragment: Arc<Document>, transform: DAffine3 },
    /// Places what was copied ([`Document::entities_fragment`], docs/tools/copy-paste.md) in `context`, moved
    /// by the rigid `transform` from the fragment's world axes into the context's: its
    /// occurrences each on their own, its guides in the context. With `reuse` (pasting into
    /// the document it was copied from, whose ids still name the same things), the components
    /// still here are used as they are — the copies are occurrences of the same parts (docs/model/data-model.md);
    /// the others are grafted as from another document ([`Operation::Insert`]).
    Paste { context: Id, fragment: Arc<Document>, transform: DAffine3, reuse: bool },
    /// Adds to the part `target` places the bodies and guides copied from an open part
    /// ([`Document::bodies_fragment`]), moved by the rigid `transform` in the part's axes;
    /// the copies are added to the part as it is.
    PasteBodies {
        target: EntityPath,
        fragment: Arc<BodyFragment>,
        #[serde(default = "identity", skip_serializing_if = "is_identity")]
        transform: DAffine3,
        #[serde(default)]
        scope: Scope,
    },
    /// Adds to the part `target` places the parts copied ([`Document::entities_fragment`], in
    /// world axes) as bodies ([`Document::parts_as_bodies`]): one positive body per part, a
    /// composition of its bodies unless it is its single body, moved by the rigid `transform` from
    /// world axes into the part's (docs/tools/copy-paste.md, across the part's boundary).
    PasteParts {
        target: EntityPath,
        fragment: Arc<Document>,
        transform: DAffine3,
        #[serde(default)]
        scope: Scope,
    },
    /// Places in `context` a new part of the bodies copied from an open part
    /// ([`Document::bodies_fragment`]): in the axes of the part copied from, the occurrence
    /// moved by the rigid `transform` from world axes into the context's. Signs kept, unless
    /// no body is positive: then they all are.
    PasteAsPart { context: Id, fragment: Arc<BodyFragment>, transform: DAffine3 },
    /// `op` on the module the occurrences `parent` lead to from the root: its `context` is
    /// that module's definition as it is when applied (docs/tools/selection.md, parts
    /// picked at any depth). With `unique`, each module along `parent` placed more than once
    /// first gets a definition of its own (outermost first), as « make unique » does: only the
    /// copy reached by `parent` changes. Takes the operations on occurrences of a context
    /// ([`Operation::Transform`], [`Operation::Duplicate`], [`Operation::Array`],
    /// [`Operation::Copies`], [`Operation::Delete`], [`Operation::SetHidden`],
    /// [`Operation::ReplaceOccurrences`]), and the one making a part there
    /// ([`Operation::AddPrimitive`], « Dessiner dans », docs/tools/draw-options.md).
    At { parent: Vec<Id>, unique: bool, op: Box<Operation> },
    /// A presentation added last (docs/ui/drawing.md), « Présentation n » when `name` is none,
    /// with a first sheet of `paper` if given.
    AddPresentation { name: Option<String>, paper: Option<Paper> },
    /// A presentation added from a template, its sheets keeping their names.
    AddPresentationFrom { template: Arc<Document>, name: Option<String> },
    /// A presentation renamed, or where its projected views go changed.
    SetPresentation { presentation: Id, name: String, projection: Projection },
    /// A presentation deleted, with its sheets.
    DeletePresentation { presentation: Id },
    /// The drawing's dimensions' text height (paper millimetres), where one has none of its own.
    SetDimText { size: f64 },
    /// A presentation moved to `index` in their order.
    MovePresentation { presentation: Id, index: usize },
    /// A sheet added last to `presentation` (none: the first, made if there is none); named
    /// « Feuille n » when `name` is none.
    AddSheet { presentation: Option<Id>, name: Option<String>, paper: Paper },
    /// A sheet renamed, or its paper, grid or border changed.
    SetSheet {
        sheet: Id,
        name: String,
        paper: Paper,
        /// Its grid's step (paper millimetres; 0: none, at most 100).
        #[serde(default)]
        grid: f64,
        /// Its frame.
        #[serde(default)]
        border: Option<Border>,
    },
    /// A sheet deleted, with its elements.
    DeleteSheet { sheet: Id },
    /// A sheet moved to `index` of presentation `presentation` (none: its own).
    MoveSheet { sheet: Id, presentation: Option<Id>, index: usize },
    /// A copy of a sheet, with its elements, put at `index` of `presentation`.
    CopySheet { sheet: Id, presentation: Id, index: usize },
    /// An element added on top of a sheet or a composition.
    AddElement { to: Container, element: ElementKind },
    /// An element changed (moved, its view turned…), of the same kind.
    SetElement { element: Id, kind: ElementKind },
    /// Elements deleted, and what hangs on them (projected views, dimensions).
    DeleteElements { elements: Vec<Id> },
    /// Elements hidden or shown, locked or not (`None`: left as it is).
    SetElementState { elements: Vec<Id>, hidden: Option<bool>, locked: Option<bool> },
    /// An element moved to `index` in its container's order (bottom first).
    MoveElement { element: Id, index: usize },
    /// A sheet added from a template's sheet (none: its first), its compositions brought in once.
    AddSheetFrom { template: Arc<Document>, sheet: Option<Id>, presentation: Option<Id>, name: Option<String> },
    /// Elements of one container gathered into a composition placed there (decision 0049), « Groupe#n »
    /// when `name` is none.
    GroupElements { elements: Vec<Id>, name: Option<String> },
    /// A fragment of a drawing (`Document::elements_fragment`) pasted on top of `to`, moved by
    /// `offset`; `linked` when copied from this document in a state it still knows.
    PasteElements { fragment: Arc<Document>, to: Container, offset: glam::DVec2, linked: bool },
    /// Elements of a sheet, with what hangs on them, moved (or copied) onto sheet `to`.
    MoveElements { elements: Vec<Id>, to: Id, offset: glam::DVec2, copy: bool },
    /// An occurrence replaced by copies of what its composition holds.
    UngroupOccurrence { occurrence: Id },
    /// An occurrence given a composition of its own, a copy of the one it shares.
    MakeOccurrenceUnique { occurrence: Id },
    /// A composition named.
    RenameComposition { composition: Id, name: String },
    /// A composition deleted, with its occurrences.
    DeleteComposition { composition: Id },
    /// The compositions shown on no sheet deleted.
    PurgeCompositions,
    /// A field's value set on a presentation, a sheet or an occurrence, or cleared.
    SetField { on: FieldOn, key: String, value: Option<crate::Value> },
    /// Several operations in one step, applied in order: their outcomes put together.
    Batch(Vec<Operation>),
}

impl Operation {
    /// `target op tool`, the scope's, nothing kept: the boolean of one target and one tool.
    pub fn boolean(target: EntityPath, tool: EntityPath, op: Boolean, scope: Scope) -> Operation {
        Operation::Boolean {
            targets: vec![target],
            tools: vec![tool],
            op,
            scope,
            keep_targets: false,
            keep_tools: false,
            drop_unused: false,
        }
    }

    /// A short label for menus and the undo history.
    pub fn label(&self) -> String {
        match self {
            Operation::AddPrimitive { .. } | Operation::DrawPrimitive { .. } => t!("operation.add_part"),
            Operation::ChangeAxes { .. } => t!("operation.change_axes"),
            // A placement turned over (docs/tools/flip.md).
            Operation::Transform { transform, .. } | Operation::TransformBodies { transform, .. }
                if transform.matrix3.determinant() < 0.0 =>
            {
                t!("operation.flip")
            }
            Operation::Transform { .. } => t!("operation.transform"),
            Operation::Duplicate { .. } => t!("operation.duplicate"),
            Operation::Array { .. } => t!("operation.array"),
            Operation::Copies { moved, .. } | Operation::CopyBodies { moved, .. } if !is_identity(moved) => {
                t!("operation.distribute")
            }
            Operation::Copies { .. } | Operation::CopyBodies { .. } => t!("operation.copies"),
            Operation::Delete { .. } => t!("operation.delete"),
            Operation::RenameOccurrence { .. }
            | Operation::RenameComponent { .. }
            | Operation::RenameBodyDef { .. }
            | Operation::RenameBody { .. } => {
                t!("operation.rename")
            }
            Operation::Group { .. } => t!("operation.group"),
            Operation::Ungroup { .. } => t!("operation.ungroup"),
            Operation::MakeUnique { .. } | Operation::MakeBodiesUnique { .. } => t!("operation.make_unique"),
            Operation::PlaceOccurrence { .. } => t!("operation.place"),
            Operation::ReplaceOccurrences { .. } => t!("operation.replace"),
            Operation::DeleteComponent { .. } => t!("operation.delete_component"),
            Operation::PurgeUnused => t!("operation.purge_unused"),
            Operation::Boolean { op: Boolean::Union, .. } => t!("operation.union"),
            Operation::Boolean { op: Boolean::Difference, .. } => t!("operation.difference"),
            Operation::Boolean { op: Boolean::Intersection, .. } => t!("operation.intersection"),
            Operation::SetSettings(_) => t!("operation.settings"),
            Operation::AddSheet { .. } => t!("operation.add_sheet"),
            Operation::SetSheet { .. } => t!("operation.set_sheet"),
            Operation::DeleteSheet { .. } => t!("operation.delete_sheet"),
            Operation::MoveSheet { .. } => t!("operation.move_sheet"),
            Operation::CopySheet { .. } => t!("operation.copy_sheet"),
            Operation::AddElement { element: ElementKind::View(_), .. } => t!("operation.add_view"),
            Operation::AddElement { .. } => t!("operation.add_element"),
            Operation::SetElement { .. } => t!("operation.set_element"),
            Operation::DeleteElements { .. } => t!("operation.delete"),
            Operation::AddSheetFrom { .. } => t!("operation.add_sheet"),
            Operation::AddPresentation { .. } | Operation::AddPresentationFrom { .. } => t!("operation.add_presentation"),
            Operation::SetPresentation { .. } | Operation::MovePresentation { .. } => t!("operation.set_presentation"),
            Operation::DeletePresentation { .. } => t!("operation.delete_presentation"),
            Operation::SetDimText { .. } => t!("operation.set_dim_text"),
            Operation::SetElementState { .. } | Operation::MoveElement { .. } => t!("operation.set_element"),
            Operation::GroupElements { .. } => t!("operation.group"),
            Operation::UngroupOccurrence { .. } => t!("operation.ungroup"),
            Operation::MakeOccurrenceUnique { .. } => t!("operation.make_occurrence_unique"),
            Operation::RenameComposition { .. } => t!("operation.rename_composition"),
            Operation::DeleteComposition { .. } => t!("operation.delete_composition"),
            Operation::PurgeCompositions => t!("operation.purge_compositions"),
            Operation::SetField { .. } => t!("operation.set_field"),
            Operation::PasteElements { .. } => t!("operation.paste_elements"),
            Operation::MoveElements { .. } => t!("operation.move_elements"),
            Operation::AddMaterial { .. } => t!("operation.add_material"),
            Operation::EditMaterial { .. } | Operation::SetMaterialNotes { .. } => t!("operation.edit_material"),
            Operation::SetMaterialKind { .. } => t!("operation.set_material_kind"),
            Operation::SetMaterialSpec { .. } | Operation::SetMaterialRates { .. } => t!("operation.edit_material"),
            Operation::SetCutting { .. } => t!("operation.set_cutting"),
            Operation::SetCoat { .. } | Operation::SetCoats { .. } => t!("operation.edit_material"),
            Operation::DeleteMaterial { .. } => t!("operation.delete_material"),
            Operation::PurgeMaterials => t!("operation.purge_materials"),
            Operation::SetProps { .. } => t!("operation.set_props"),
            Operation::SetTexture { .. } => t!("operation.set_texture"),
            Operation::ImportMaterials { .. } => t!("operation.import_materials"),
            Operation::SetPropDef { .. } => t!("operation.set_prop_def"),
            Operation::PaintParts { .. } | Operation::PaintPart { .. } | Operation::PaintFaces { .. } => t!("operation.paint"),
            Operation::SetHidden { hidden: true, .. } => t!("operation.hide"),
            Operation::SetHidden { hidden: false, .. } => t!("operation.show"),
            Operation::ShowAll => t!("operation.show_all"),
            Operation::AddBody { sign: Sign::Negative, .. } => t!("operation.add_machining"),
            Operation::AddBody { sign: Sign::Positive, .. } => t!("operation.add_body"),
            Operation::AddBody { sign: Sign::Intersect, .. } => t!("operation.add_intersect"),
            Operation::Imprint { .. } => t!("operation.add_link"),
            Operation::SetClearance { .. } => t!("operation.set_clearance"),
            Operation::TenonMortise { .. } => t!("operation.tenon_mortise"),
            Operation::RemoveTenon { .. } => t!("operation.remove_tenon"),
            Operation::Peg { .. } => t!("operation.peg"),
            Operation::RemovePeg { .. } => t!("operation.remove_peg"),
            Operation::Loose { .. } => t!("operation.loose"),
            Operation::RemoveLoose { .. } => t!("operation.remove_loose"),
            Operation::Groove { .. } => t!("operation.groove"),
            Operation::RemoveGroove { .. } => t!("operation.remove_groove"),
            Operation::Generate { targets, .. } => match targets.first().map(|(_, k)| k) {
                // One slab kept: a trim (docs/tools/trim.md).
                Some(crate::GeneratorKind::Slice(s)) if !s.dropped.is_empty() => t!("operation.trim"),
                Some(crate::GeneratorKind::Slice(_)) | None => t!("operation.slice"),
                Some(crate::GeneratorKind::Paneling(_)) => t!("operation.panel"),
            },
            Operation::Detach { .. } => t!("operation.detach"),
            Operation::SetGenerator { kind: crate::GeneratorKind::Slice(s), .. } if !s.dropped.is_empty() => t!("operation.set_trim"),
            Operation::SetGenerator { kind: crate::GeneratorKind::Slice(_), .. } => t!("operation.set_slice"),
            Operation::SetGenerator { kind: crate::GeneratorKind::Paneling(_), .. } => t!("operation.set_panel"),
            Operation::ReseatSources { .. } => t!("operation.reseat_sources"),
            Operation::SeparateReceivers { .. } => t!("operation.separate_receivers"),
            Operation::BringLinkedBody { .. } => t!("operation.bring_linked_body"),
            Operation::Unlink { .. } => t!("operation.unlink"),
            Operation::RemoveLinked { .. } => t!("operation.remove_linked"),
            Operation::DeleteBodies { .. } => t!("operation.delete"),
            Operation::GroupBodies { .. } => t!("operation.group"),
            Operation::MoveBodies { copy: true, .. } => t!("operation.copy_bodies_to"),
            Operation::MoveBodies { .. } => t!("operation.move_bodies_to"),
            Operation::MoveParts { copy: true, .. } => t!("operation.copy_parts_into"),
            Operation::MoveParts { .. } => t!("operation.move_parts_into"),
            Operation::MoveOccurrences { copy: true, .. } => t!("operation.copy_occurrences_into"),
            Operation::MoveOccurrences { .. } => t!("operation.move_occurrences_into"),
            Operation::UngroupBodies { .. } | Operation::DissolveNode { .. } => t!("operation.ungroup"),
            Operation::FlattenBodies { .. } | Operation::FlattenPart { .. } => t!("common.flatten"),
            Operation::SetSign { sign: Sign::Positive, .. } => t!("operation.set_sign_positive"),
            Operation::SetSign { sign: Sign::Negative, .. } => t!("operation.set_sign_negative"),
            Operation::SetSign { sign: Sign::Intersect, .. } => t!("operation.set_sign_intersect"),
            Operation::TransformBodies { .. } => t!("operation.transform"),
            Operation::DuplicateBodies { .. } => t!("operation.duplicate"),
            Operation::ArrayBodies { .. } => t!("operation.array"),
            Operation::AddGuide { .. } => t!("operation.add_guide"),
            Operation::Insert { .. } => t!("operation.import"),
            Operation::Paste { .. } | Operation::PasteBodies { .. } | Operation::PasteParts { .. } | Operation::PasteAsPart { .. } => {
                t!("operation.paste")
            }
            Operation::Stretch { .. } | Operation::StretchBodies { .. } => t!("operation.stretch"),
            Operation::SetBehavior { .. } => t!("operation.stretch_behavior"),
            Operation::SetSource { .. } => t!("operation.set_source"),
            Operation::SetSymmetric { .. } => t!("operation.set_symmetric"),
            Operation::SetComponentNotes { .. } => t!("operation.set_component_notes"),
            Operation::SetProfile { .. } => t!("operation.set_profile"),
            Operation::Blend { blend: Blend::Round, .. } => t!("operation.round"),
            Operation::Blend { blend: Blend::Chamfer, .. } => t!("operation.chamfer"),
            Operation::SetBlend { blend: Blend::Round, .. } => t!("operation.set_round"),
            Operation::SetBlend { blend: Blend::Chamfer, .. } => t!("operation.set_chamfer"),
            Operation::Taper { .. } => t!("operation.taper"),
            Operation::SetTaper { .. } => t!("operation.set_taper"),
            Operation::At { op, .. } => op.label(),
            Operation::Batch(ops) => ops.first().map_or_else(|| t!("operation.batch"), |op| op.label()),
        }
    }

    /// The context an operation on occurrences of a context changes, to set; none for the
    /// others.
    pub(super) fn context_mut(&mut self) -> Option<&mut Id> {
        match self {
            Operation::Transform { context, .. }
            | Operation::Duplicate { context, .. }
            | Operation::Array { context, .. }
            | Operation::Copies { context, .. }
            | Operation::Delete { context, .. }
            | Operation::SetHidden { context, .. }
            | Operation::Group { context, .. }
            | Operation::Ungroup { context, .. }
            | Operation::MakeUnique { context, .. }
            | Operation::ReplaceOccurrences { context, .. }
            | Operation::AddPrimitive { context, .. }
            | Operation::DrawPrimitive { context, .. } => Some(context),
            _ => None,
        }
    }

    /// The part (or composition, docs/model/bodies.md#compositions) an operation on bodies changes,
    /// and what it reaches; none for the other operations.
    pub(super) fn body_target_mut(&mut self) -> Option<(&mut EntityPath, Scope)> {
        match self {
            Operation::AddBody { target, scope, .. }
            | Operation::DeleteBodies { target, scope, .. }
            | Operation::MakeBodiesUnique { target, scope, .. }
            | Operation::SetSign { target, scope, .. }
            | Operation::TransformBodies { target, scope, .. }
            | Operation::DuplicateBodies { target, scope, .. }
            | Operation::ArrayBodies { target, scope, .. }
            | Operation::CopyBodies { target, scope, .. }
            | Operation::StretchBodies { target, scope, .. }
            | Operation::SetProfile { target, scope, .. }
            | Operation::Blend { target, scope, .. }
            | Operation::SetBlend { target, scope, .. }
            | Operation::Taper { target, scope, .. }
            | Operation::SetTaper { target, scope, .. }
            | Operation::PasteBodies { target, scope, .. }
            | Operation::PasteParts { target, scope, .. }
            | Operation::GroupBodies { target, scope, .. }
            | Operation::UngroupBodies { target, scope, .. }
            | Operation::FlattenBodies { target, scope, .. } => Some((target, *scope)),
            _ => None,
        }
    }

    /// Does this step fold into the previous one `prev` in the undo history? (Settings
    /// changed in a row, e.g. while dragging a colour, undo in one go.)
    pub fn merges_into(&self, prev: &Operation) -> bool {
        match (self, prev) {
            (Operation::SetSettings(_), Operation::SetSettings(_)) => true,
            (Operation::EditMaterial { material: a, .. }, Operation::EditMaterial { material: b, .. }) => a == b,
            (Operation::SetMaterialNotes { material: a, .. }, Operation::SetMaterialNotes { material: b, .. }) => a == b,
            (Operation::SetComponentNotes { component: a, .. }, Operation::SetComponentNotes { component: b, .. }) => a == b,
            (Operation::SetCoat { material: a, .. }, Operation::SetCoat { material: b, .. }) => a == b,
            (Operation::SetMaterialSpec { material: a, .. }, Operation::SetMaterialSpec { material: b, .. }) => a == b,
            (Operation::SetMaterialRates { material: a, .. }, Operation::SetMaterialRates { material: b, .. }) => a == b,
            (Operation::SetCutting { material: a, dim: d, .. }, Operation::SetCutting { material: b, dim: e, .. }) => a == b && d == e,
            (Operation::SetElement { element: a, .. }, Operation::SetElement { element: b, .. }) => a == b,
            (Operation::SetBehavior { component: a, .. }, Operation::SetBehavior { component: b, .. }) => a == b,
            (Operation::SetProps { target: a, props: pa }, Operation::SetProps { target: b, props: pb }) => {
                a == b && pa.keys().eq(pb.keys())
            }
            _ => false,
        }
    }
}

/// Where [`Operation::MoveBodies`] puts the bodies.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodiesTo {
    /// A level of the same part: a composition or body node, by the bodies leading to it from the
    /// part's root (empty: its root).
    Level(Vec<Id>),
    /// Out of the part: a new part in the module the occurrences `occurrences` lead to (empty:
    /// the model; the part's own context: « Sortir de la pièce »), as bodies pasted out of a
    /// part (docs/tools/copy-paste.md).
    NewPart(Vec<Id>),
    /// Into another part, at the level its path names (its `composition`), as bodies pasted into it;
    /// the part's other occurrence (the same part): its level, as [`BodiesTo::Level`].
    Part(EntityPath),
}

/// The most copies an `Operation::Array` makes, the most placements of an `Operation::Copies`.
pub const MAX_ARRAY: u32 = 1000;
