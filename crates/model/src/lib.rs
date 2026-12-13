//! Skraft's document: components — parts (positive and negative bodies) and modules —
//! placed by occurrences, the operations that change it, its undo history and its file
//! format. See docs/model/data-model.md–docs/model/undo.md and docs/io/file-format.md.

mod axes;
mod boolean;
mod clipboard;
pub mod cutlist;
pub mod cutting;
mod dimensions;
mod document;
pub mod drawing;
pub mod expr;
mod fast_hash;
mod generators;
mod history;
mod io;
mod joinery;
mod links;
pub mod measure;
mod moves;
mod ops;
mod paint;
mod profile;
pub mod props;
mod settings;
mod stretch;
mod twins;
mod weld;

#[cfg(test)]
mod tests;

pub use clipboard::BodyFragment;
pub use dimensions::{Anchor, DIM_TEXT_MM, DIM_TEXT_RANGE, DimArrows, DimKind, DimPlace, Dimension, Entity, Found, Orient, part_names};
pub use document::{
    Allowance2, Allowance3, AtStd, Behavior, BlendMode, Body, BodyComposition, BodyDef, BodySource, Catalog, Component, ComponentKind,
    CoveringSpec, Density, Document, EntityPath, Family, FinishSpec, Fit, Guide, GuidePath, GuideShape, Id, Listed, MAX_DEPTH, MassUnit,
    Material, MaterialKind, MaterialSpec, Module, Nature, Occurrence, Part, Per, PlacedGuide, PlacedPart, Price, Rated, Rates, RawCache,
    RawCell, Seen, Sign, Source, Spec, Std, StdDim, StretchMask, Texture, TypeSpec, name_base,
};
pub use drawing::{
    Border, Container, Corner, Crop, Direction, Drawing, Element, ElementComposition, ElementKind, FieldOn, Frame, Look, Paper,
    Perspective, Place, Placed, Presentation, Projection, Resolved, Sheet, Side, Subject, View, ViewKind, ViewStyle, field_key,
    text_fields,
};
pub use fast_hash::{FastBuild, FastHasher, FastMap, FastSet};
pub use generators::{
    Generator, GeneratorKind, GeneratorOutput, OutputKey, Paneling, Slice, SourceStretched, frame_across, slab_names, source_face_tags,
};
pub use history::History;
pub use io::assets::{Asset, ImageKind};
pub use io::export::{ExportFormat, ExportPlan};
pub use io::file::{Content, EXTENSION, FORMAT, FileView, SeenBoard, SeenCamera, SeenProjection, VERSION};
pub use io::skp::ImportReport;
pub use io::step::StepReport;
pub use joinery::Apart;
pub use joinery::follow::{Carried, Follow};
pub use joinery::groove::{GrooveFault, GrooveJoint, GrooveKind, GrooveRecipe, GrooveSpec};
pub use joinery::loose::{Biscuit, LooseContact, LooseFault, LooseJoint, LooseKind, LooseRecipe, LooseSpec, MAX_LOOSE};
pub use joinery::peg::{PegFault, PegLine, PegRecipe, PegShape, PegSpec};
pub use joinery::tenon::{
    MAX_TENONS, TenonDirection, TenonFace, TenonFault, TenonJoint, TenonRecipe, TenonRole, TenonShape, TenonSpec, TenonTarget,
};
pub use links::imprints::{ImprintPair, ImprintPlan, ImprintProbe, ImprintRecipe};
pub use links::overlaps::{LinkOverlap, LinkOverlaps, OverlapMemo, OverlapProbe};
pub use links::{Followed, Link, LinkMap, LinkSource, LinkState, LinkStatus};
pub use ops::{
    Applied, BodiesTo, Boolean, MAX_ARRAY, NodeRaw, Operation, Outcome, Prepared, Previewed, RawAsk, Scope, SlabOf, Warning,
    remember_panel, remember_slab,
};
pub use paint::{Coat, compose};
pub use profile::BodyProfile;
pub use props::{EntityKind, PropDef, PropTarget, Props, Value, ValueKind};
pub use settings::{APPROX, Currency, Display, LengthUnit, Section, Settings, Units};
use skraft_i18n::t;
pub use skraft_kernel as kernel;
pub use skraft_kernel::Primitive;
pub use skraft_kernel::topo::ChamferSize;
pub use stretch::StretchedPart;
pub use stretch::{BodyStretch, DefChange};
pub use weld::{WELD, Weld};

/// Why an operation (or a file) was refused. Shown to the user: each kind has its text in
/// the catalog (`error.model.*`, `error.file.*`).
#[derive(Clone, Debug)]
pub enum Error {
    NotFound(Id),
    NotAPart(Id),
    NotAModule(Id),
    /// A module would contain itself.
    Cycle,
    Invalid(Refusal),
    Kernel(kernel::Error),
    File(FileError),
    /// Refused in this part (by its name), of a module being changed.
    InPart {
        part: String,
        error: Box<Error>,
    },
    /// A round or a chamfer the kernel does not build (docs/decisions/0042-body-nodes-operators.md).
    Blend(kernel::names::NodeRefusal),
}

/// An operation that cannot be done as asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The kernel's outputs do not match the operation.
    OutOfStep,
    /// A placement is a move and a rotation.
    PlacementNotRigid,
    /// Only moves, rotations and mirrors place an occurrence.
    NotRigid,
    /// The model has no axes of its own to change.
    RootAxes,
    /// New axes are a move and a rotation, never a mirror.
    AxesNotDirect,
    ArrayCount,
    RootRenamed,
    /// The model is neither made nor bought: its parts are.
    RootSource,
    /// Another part or module has that name.
    NameTaken,
    /// Nothing to put in the module.
    EmptyModule,
    /// Only a module or a composition is ungrouped.
    NotUngrouped,
    /// A tenon and its mortise cannot be made (docs/tools/tenon-mortise.md).
    Tenon(TenonFault),
    /// Nothing can be pegged (docs/tools/peg.md).
    Peg(PegFault),
    /// Dowels, dominos or biscuits cannot be placed (docs/tools/loose-tenons.md).
    Loose(LooseFault),
    /// A tongue and groove cannot be made (docs/tools/tongue-groove.md).
    Groove(GrooveFault),
    RootPlaced,
    RootDeleted,
    /// A part is not combined with itself.
    SelfBoolean,
    /// A boolean names no target or no tool.
    NoOperand,
    /// A union joins its tools to one target.
    UnionTargets,
    /// No tool of a difference or an intersection reaches a target.
    NothingReached,
    /// A face index past the part's faces (docs/render/look.md).
    NoSuchFace,
    /// A material laid where its kind does not go: a part's material on a face, a veneer on a
    /// part, a finish as what a part is made of (docs/render/look.md).
    MaterialLayer,
    /// A type's value that is not one: a standard length not positive, an allowance negative
    /// (docs/decisions/0064-material-standards-and-parts-list-groups.md).
    BadMaterialSpec,
    /// A texture given to a finish, which has its colour alone
    /// (docs/decisions/0057-materials-on-the-definition-typed-sources.md).
    FinishTexture,
    /// A change to bodies names none.
    NoBodies,
    /// A guide with no length or direction, or not finite.
    BadGuide,
    /// A stretch names no occurrence.
    NothingStretched,
    /// A behavior with an unknown mask, or cutters not increasing inside ]0, 1[.
    BadBehavior,
    /// A body's profile that crosses itself or has no height, or a body without one.
    BadProfile,
    /// A paste with nothing in it.
    NothingPasted,
    /// A negative composition holding a negative body ungrouped: it would add material.
    UngroupNegative,
    /// Several ∩ bodies grouped (their union would limit, not each), or a ∩ composition of several
    /// bodies ungrouped (each would limit, not their union): the shape would change
    /// (docs/decisions/0045-intersection-a-third-sign.md).
    IntersectsRegrouped,
    /// A body or part flattened while it failed, or empty: its result is not what it should be.
    FlattenFailed,
    /// A turned body stretched across its axis, or across an arc of its half profile (docs/tools/turned-bodies.md).
    TurnedAcross,
    /// Only an operation on occurrences of a context is applied at a path.
    NotAtPath,
    /// A property's key not `<namespace>.<name>` (docs/model/properties.md).
    BadPropKey,
    /// A property's value not well formed, or not as its definition says.
    BadPropValue,
    /// A property's definition not well formed.
    BadPropDef,
    /// A property's definition that values of it do not fit.
    PropDefContradicted,
    /// A texture without its image, or of a size not positive (docs/render/look.md#textures).
    BadTexture,
    /// A change to a body node's operation on a body that is none, or a size not positive.
    NotANode,
    /// A sheet's paper not between 1 mm and 10 m (docs/ui/drawing.md).
    BadPaper,
    /// An element of a sheet not well formed: not finite, a scale not positive, a view of a
    /// component gone, a change of its kind.
    BadElement,
    /// A view projected from itself, or from one projected from it.
    ProjectionLoop,
    /// A view projected from a perspective view.
    ProjectedFromPerspective,
    /// A composition made to hold itself, at any depth (decision 0049).
    CompositionLoop,
    /// Nothing left to paste from another document: only views and dimensions were copied.
    NothingToPaste,
    /// A view, its projections and its dimensions parted: they stay in one container.
    SplitView,
    /// An occurrence turned, ungrouped over what has no rotation of its own.
    TurnedOccurrence,
    /// A link needs a path to each of its parts
    /// (docs/decisions/0055-linked-bodies-through-imprints.md).
    BadLink,
    /// A linked body edited: it follows its source.
    LinkedBody,
    /// A generated body edited, or its part stretched: it follows its generator's source
    /// (docs/decisions/0078-generators-parts-made-from-a-source.md).
    GeneratedBody,
    /// A generator's parameters not well formed (« Trancher » with no plane, a plane not finite,
    /// every slab dropped), of another kind than the generator changed, or on a part already a
    /// generator's source.
    BadGenerator,
    /// « Détacher » a part no generator made.
    NotGenerated,
    /// A source's links ask one linked body for two places.
    LinkConflict,
    /// « Empreindre » with no body reaching into another part.
    NothingToImprint,
    /// A clearance not finite, or on a body that is not imprinted by a source seated in it.
    BadClearance,
}

/// A file that cannot be opened.
#[derive(Clone, Debug, PartialEq)]
pub enum FileError {
    /// Not JSON, or not the document's shape: the parser's message.
    Unreadable(String),
    /// Not a ZIP (docs/io/file-format.md).
    NotZip,
    /// An entry the file must have, missing (its path in the ZIP).
    MissingEntry(String),
    /// Expanding past what a file of its size may (docs/io/file-format.md#untrusted-files).
    TooLarge,
    /// Another `format` than Skraft's.
    NotSkraft(String),
    TooNew(u32),
    /// A revision of the format newer than this build's (docs/io/file-format.md#revisions).
    TooNewRevision(u32),
    RootNotModule,
    BadComponentId(Id),
    BadBodyId(Id),
    BadOccurrenceId(Id),
    /// A guide's id taken twice in its component, past the counter, or a guide not well formed.
    BadGuide(Id),
    /// A component filed under another id than its own.
    Misfiled {
        id: Id,
        key: Id,
    },
    /// A part without a body, whose shape is missing when needed, or failed bodies unknown.
    ShapeOutOfStep(Id),
    DuplicateOccurrence {
        occurrence: Id,
        module: Id,
    },
    BadMaterialId(Id),
    /// Something painted with a material the document does not have.
    UnknownMaterial(Id),
    /// A component's behavior not well formed.
    BadBehavior(Id),
    /// A link with an id taken or past the counter, a path empty, or a seat not rigid.
    BadLink(Id),
    /// A generator with an id taken or past the counter, its source or a part it made not a
    /// part, a generated body not there, or its slice malformed
    /// (docs/decisions/0078-generators-parts-made-from-a-source.md).
    BadGenerator(Id),
    /// A property, or its definition, not well formed, or a value not as its definition says
    /// (its key).
    BadProp(String),
    /// A material's texture without its image, or not well formed.
    BadTexture(Id),
    /// A presentation, sheet, composition or element of the drawing whose id is taken, or naming what
    /// is not there or is not beside it (docs/ui/drawing.md).
    BadDrawing(Id),
    /// Materials alone (a `.skraftmat`): imported into a model, not opened as one.
    MaterialsOnly,
    /// A sheet template (a `.skrafttpl`): new sheets are made from it, it is not opened.
    TemplateOnly,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Error::NotFound(id) => t!("error.model.not_found", id = id),
            Error::NotAPart(id) => t!("error.model.not_a_part", id = id),
            Error::NotAModule(id) => t!("error.model.not_a_module", id = id),
            Error::Cycle => t!("error.model.cycle"),
            Error::Invalid(r) => r.to_string(),
            Error::Kernel(e) => e.to_string(),
            Error::File(e) => e.to_string(),
            Error::InPart { part, error } => t!("error.model.in_part", part = part, error = error),
            Error::Blend(r) => blend_refusal(r),
        };
        f.write_str(&text)
    }
}

/// Why a body node was refused, for the user.
pub fn blend_refusal(r: &kernel::names::NodeRefusal) -> String {
    use kernel::names::NodeRefusal as R;
    match r {
        R::Lost(names) => skraft_i18n::tp!("error.model.blend_lost", names.len()),
        R::NoEdge => t!("error.model.blend_no_edge"),
        R::TooLarge { size: Some(size) } => {
            let size = format!("{size:.2}");
            let size = size.trim_end_matches('0').trim_end_matches('.');
            t!("error.model.blend_too_large", size = skraft_i18n::number(size))
        }
        R::TooLarge { size: None } => t!("error.model.blend_no_room"),
        R::Kernel(e) => t!("error.model.blend_failed", error = e),
        R::LostFaces(names) => skraft_i18n::tp!("error.model.taper_lost", names.len()),
        R::NoFace => t!("error.model.taper_no_face"),
        R::NotFlat => t!("error.model.taper_not_flat"),
        R::Inclined => t!("error.model.taper_inclined"),
        R::TooSteep { angle: Some(angle) } => {
            let angle = format!("{angle:.1}");
            let angle = angle.trim_end_matches('0').trim_end_matches('.');
            t!("error.model.taper_too_steep", angle = skraft_i18n::number(angle))
        }
        R::TooSteep { angle: None } => t!("error.model.taper_closes"),
    }
}

/// `message`, and how far apart the two parts it is about are.
fn with_gap(message: String, apart: Option<Apart>) -> String {
    match apart {
        Some(a) => t!("error.model.apart", message = message, gap = a.text()),
        None => message,
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self {
            Refusal::OutOfStep => t!("error.model.out_of_step"),
            Refusal::PlacementNotRigid => t!("error.model.placement_not_rigid"),
            Refusal::NotRigid => t!("error.model.not_rigid"),
            Refusal::RootAxes => t!("error.model.root_axes"),
            Refusal::AxesNotDirect => t!("error.model.axes_not_direct"),
            Refusal::ArrayCount => t!("error.model.array_count"),
            Refusal::RootRenamed => t!("error.model.root_renamed"),
            Refusal::RootSource => t!("error.model.root_source"),
            Refusal::NameTaken => t!("error.model.name_taken"),
            Refusal::EmptyModule => t!("error.model.empty_module"),
            Refusal::NotUngrouped => t!("error.model.not_ungrouped"),
            Refusal::RootPlaced => t!("error.model.root_placed"),
            Refusal::RootDeleted => t!("error.model.root_deleted"),
            Refusal::SelfBoolean => t!("error.model.self_boolean"),
            Refusal::NoOperand => t!("error.model.no_operand"),
            Refusal::UnionTargets => t!("error.model.union_targets"),
            Refusal::NothingReached => t!("error.model.nothing_reached"),
            Refusal::NoSuchFace => t!("error.model.no_such_face"),
            Refusal::MaterialLayer => t!("error.model.material_layer"),
            Refusal::BadMaterialSpec => t!("error.model.bad_material_spec"),
            Refusal::FinishTexture => t!("error.model.finish_texture"),
            Refusal::NoBodies => t!("error.model.no_bodies"),
            Refusal::BadGuide => t!("error.model.bad_guide"),
            Refusal::NothingStretched => t!("error.model.nothing_stretched"),
            Refusal::BadBehavior => t!("error.model.bad_behavior"),
            Refusal::BadProfile => t!("error.model.bad_profile"),
            Refusal::NothingPasted => t!("error.model.nothing_pasted"),
            Refusal::TurnedAcross => t!("error.model.turned_across"),
            Refusal::UngroupNegative => t!("error.model.ungroup_negative"),
            Refusal::IntersectsRegrouped => t!("error.model.intersects_regrouped"),
            Refusal::BadLink => t!("error.model.bad_link"),
            Refusal::LinkedBody => t!("error.model.linked_body"),
            Refusal::GeneratedBody => t!("error.model.generated_body"),
            Refusal::BadGenerator => t!("error.model.bad_generator"),
            Refusal::NotGenerated => t!("error.model.not_generated"),
            Refusal::LinkConflict => t!("error.model.link_conflict"),
            Refusal::NothingToImprint => t!("error.model.nothing_to_imprint"),
            Refusal::BadClearance => t!("error.model.bad_clearance"),
            Refusal::Groove(f) => match f {
                GrooveFault::SamePart => t!("error.model.loose_same_part"),
                GrooveFault::NoContact(apart) => with_gap(t!("error.model.loose_no_contact"), *apart),
                GrooveFault::Size => t!("error.model.loose_size"),
                GrooveFault::Thickness => t!("error.model.groove_thickness"),
                GrooveFault::Length => t!("error.model.groove_length"),
                GrooveFault::Neck => t!("error.model.groove_neck"),
                GrooveFault::Nothing => t!("error.model.tenon_nothing"),
            },
            Refusal::Loose(f) => match f {
                LooseFault::SamePart => t!("error.model.loose_same_part"),
                LooseFault::NoContact(apart) => with_gap(t!("error.model.loose_no_contact"), *apart),
                LooseFault::Size => t!("error.model.loose_size"),
                LooseFault::Room => t!("error.model.loose_room"),
                LooseFault::Count => t!("error.model.loose_count", max = MAX_LOOSE),
                LooseFault::Nothing => t!("error.model.tenon_nothing"),
            },
            Refusal::Peg(f) => match f {
                PegFault::NoFace => t!("error.model.peg_no_face"),
                PegFault::NoAssembly => t!("error.model.peg_no_assembly"),
                PegFault::Size => t!("error.model.peg_size"),
                PegFault::NotAPeg => t!("error.model.peg_not_a_peg"),
            },
            Refusal::Tenon(f) => match f {
                TenonFault::SamePart => t!("error.model.tenon_same_part"),
                TenonFault::NoContact(apart) => with_gap(t!("error.model.tenon_no_contact"), *apart),
                TenonFault::EndNotRectangular => t!("error.model.tenon_end"),
                TenonFault::Size => t!("error.model.tenon_size"),
                TenonFault::Thickness => t!("error.model.tenon_thickness"),
                TenonFault::Width => t!("error.model.tenon_width"),
                TenonFault::Round => t!("error.model.tenon_round"),
                TenonFault::NoFace => t!("error.model.tenon_no_face"),
                TenonFault::RoundOnly => t!("error.model.tenon_round_only"),
                TenonFault::Haunch => t!("error.model.tenon_haunch"),
                TenonFault::Sides => t!("error.model.tenon_sides"),
                TenonFault::Nothing => t!("error.model.tenon_nothing"),
                TenonFault::Count => t!("error.model.tenon_count", max = MAX_TENONS),
            },
            Refusal::FlattenFailed => t!("error.model.flatten_failed"),
            Refusal::NotAtPath => t!("error.model.not_at_path"),
            Refusal::BadPropKey => t!("error.model.bad_prop_key"),
            Refusal::BadPropValue => t!("error.model.bad_prop_value"),
            Refusal::BadPropDef => t!("error.model.bad_prop_def"),
            Refusal::PropDefContradicted => t!("error.model.prop_def_contradicted"),
            Refusal::BadTexture => t!("error.model.bad_texture"),
            Refusal::NotANode => t!("error.model.not_a_node"),
            Refusal::BadPaper => t!("error.model.bad_paper"),
            Refusal::BadElement => t!("error.model.bad_element"),
            Refusal::ProjectionLoop => t!("error.model.projection_loop"),
            Refusal::ProjectedFromPerspective => t!("error.model.projected_from_perspective"),
            Refusal::CompositionLoop => t!("error.model.composition_loop"),
            Refusal::NothingToPaste => t!("error.model.nothing_to_paste"),
            Refusal::SplitView => t!("error.model.split_view"),
            Refusal::TurnedOccurrence => t!("error.model.turned_occurrence"),
        })
    }
}

impl std::fmt::Display for FileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self {
            FileError::Unreadable(e) => t!("error.file.unreadable", error = e),
            FileError::NotZip => t!("error.file.not_zip"),
            FileError::MissingEntry(entry) => t!("error.file.missing_entry", entry = entry),
            FileError::TooLarge => t!("error.file.too_large"),
            FileError::NotSkraft(format) => t!("error.file.not_skraft", format = format),
            FileError::TooNew(version) => t!("error.file.too_new", version = version, supported = io::file::VERSION),
            FileError::TooNewRevision(revision) => {
                t!("error.file.too_new_revision", revision = revision, supported = io::catch_up::REVISION)
            }
            FileError::RootNotModule => t!("error.file.root_not_module"),
            FileError::BadComponentId(id) => t!("error.file.bad_component_id", id = id),
            FileError::BadBodyId(id) => t!("error.file.bad_body_id", id = id),
            FileError::BadOccurrenceId(id) => t!("error.file.bad_occurrence_id", id = id),
            FileError::BadGuide(id) => t!("error.file.bad_guide", id = id),
            FileError::Misfiled { id, key } => t!("error.file.misfiled", id = id, key = key),
            FileError::ShapeOutOfStep(id) => t!("error.file.shape_out_of_step", id = id),
            FileError::BadMaterialId(id) => t!("error.file.bad_material_id", id = id),
            FileError::UnknownMaterial(id) => t!("error.file.unknown_material", id = id),
            FileError::BadBehavior(id) => t!("error.file.bad_behavior", id = id),
            FileError::BadLink(id) => t!("error.file.bad_link", id = id),
            FileError::BadGenerator(id) => t!("error.file.bad_generator", id = id),
            FileError::BadProp(key) => t!("error.file.bad_prop", key = key),
            FileError::BadTexture(id) => t!("error.file.bad_texture", id = id),
            FileError::BadDrawing(id) => t!("error.file.bad_drawing", id = id),
            FileError::MaterialsOnly => t!("error.file.materials_only"),
            FileError::TemplateOnly => t!("error.file.template_only"),
            FileError::DuplicateOccurrence { occurrence, module } => {
                t!("error.file.duplicate_occurrence", occurrence = occurrence, module = module)
            }
        })
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Kernel(e) => Some(e),
            _ => None,
        }
    }
}

impl From<kernel::Error> for Error {
    fn from(e: kernel::Error) -> Self {
        Error::Kernel(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
