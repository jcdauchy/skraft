//! The methods an [`Editor`] answers alone (docs/control-protocol.md): the model and
//! the active tool. The window answers them through here, and so will a headless session.

use std::collections::HashMap;

use glam::{DMat3, DVec2, DVec3};
use serde_json::{Value, json};
use skraft_model::{
    Asset, Id, Material, Operation, PlacedPart, Refusal, TenonDirection, TenonFault, TenonJoint, TenonRole, TenonShape, TenonTarget,
};
use skraft_model::{Biscuit, GrooveKind, LooseKind, PegShape, PegSpec};
use skraft_tools::{Editor, Key, Modifiers, OptionValue, Projection, StandardView, ToolInput, ToolKind};

use crate::json::{self, v3};
use crate::params::{
    CameraParams, ComponentParams, DocumentParams, GeometryParams, Input, KeyName, NoParams, PickParams, Pointer, ProjectParams,
    ToolInputParams, ViewName,
};
use crate::params::{CloseParams, OpenParams, OptionInput, OptionSetting, SelectParams, SignName, SignParams};
use crate::params::{FailuresParams, LogParams, RecordAction, RecordParams};
use crate::params::{GrooveKindName, GrooveParams};
use crate::params::{JointParams, TenonDirectionName, TenonParams, TenonShapeName};
use crate::params::{KindName, MaterialAddParams, MaterialChooseParams, MaterialEditParams, MaterialParams, TextureInput};
use crate::params::{LooseKindName, LooseParams};
use crate::params::{PegParams, PegRemoveParams, PegShapeName};
use crate::{Answer, Call, Error, Outcome};

/// Answers `call` if it is one of the editor's methods (`model.*`, `tool.*`, `view.*`,
/// `context.*`…); `None` for the others.
pub fn call(e: &mut Editor, call: &Call) -> Option<Outcome> {
    if !is_editors(&call.method) {
        return None;
    }
    // What the kernel finished (a window does it every frame; a headless session has none):
    // the meshes picks and inferences need.
    e.poll();
    Some(match call.method.as_str() {
        "model.document" => call.params().and_then(|p| document(e, &p)),
        "model.geometry" => call.params().and_then(|p| geometry(e, &p)),
        "model.components" => call.params::<NoParams>().map(|_| components(e)),
        "components.place" => call.params().and_then(|p| place(e, &p)),
        "components.select" => call.params().and_then(|p| library(e, &p, Library::Select)),
        "components.replace" => call.params().and_then(|p| library(e, &p, Library::Replace)),
        "components.delete" => call.params().and_then(|p| library(e, &p, Library::Delete)),
        "components.purge" => call.params::<NoParams>().and_then(|_| purge(e)),
        "model.materials" => call.params::<NoParams>().map(|_| Answer::Json(materials(e))),
        "materials.add" => call.params().and_then(|p| material_add(e, &p)),
        "materials.edit" => call.params().and_then(|p| material_edit(e, &p)),
        "materials.choose" => call.params().and_then(|p| material_choose(e, &p)),
        "materials.delete" => call.params().and_then(|p| material_delete(e, &p)),
        "materials.purge" => call.params::<NoParams>().and_then(|_| material_purge(e)),
        "context.open" => call.params().and_then(|p| open(e, &p)),
        "context.close" => call.params().map(|p| close(e, &p)),
        "context.select" => call.params().and_then(|p| select(e, &p)),
        "context.sign" => call.params().map(|p| sign(e, &p)),
        "joint.inspect" => call.params().and_then(|p| joint_inspect(e, &p)),
        "joint.tenon_mortise" => call.params().and_then(|p| tenon_mortise(e, &p)),
        "joint.remove" => call.params().and_then(|p| joint_remove(e, &p)),
        "joint.peg" => call.params().and_then(|p| joint_peg(e, &p)),
        "joint.loose" => call.params().and_then(|p| joint_loose(e, &p)),
        "joint.groove" => call.params().and_then(|p| joint_groove(e, &p)),
        "joint.groove_remove" => call.params().and_then(|p| groove_remove(e, &p)),
        "joint.loose_remove" => call.params().and_then(|p| loose_remove(e, &p)),
        "joint.peg_remove" => call.params().and_then(|p| peg_remove(e, &p)),
        "tool.state" => call.params::<NoParams>().map(|_| tool_state(e)),
        "tool.input" => call.params().and_then(|p| tool_input(e, &p)),
        "view.camera" => call.params().and_then(|p| camera(e, &p)),
        "view.project" => call.params().map(|p| project(e, &p)),
        "view.pick" => call.params().map(|p| pick(e, &p)),
        "journal.log" => call.params().map(|p| log(e, &p)),
        "journal.failures" => call.params().and_then(|p| failures(e, &p)),
        "journal.record" => call.params().and_then(|p| record(e, &p)),
        m => Err(Error::UnknownMethod(m.into())),
    })
}

/// Is `method` one the editor answers (an open document's)?
pub fn is_editors(method: &str) -> bool {
    ["model.", "tool.", "view.", "journal.", "components.", "materials.", "context.", "joint."].iter().any(|p| method.starts_with(p))
}

/// The editor's part of `app.state`: the tool, the level open (context, part, composition), the
/// selection, the sign of the bodies drawn, the status, busy, idle, the revision. The window
/// and a headless session add theirs.
pub fn state(e: &Editor) -> Value {
    json!({
        "tool": e.tool_kind().id(),
        "context": json::ids(e.context()),
        "open_part": e.open_part().map(|i| i.0),
        "open_composition": json::ids(e.open_composition()),
        "body_sign": e.body_sign(),
        "selection": json::ids(e.selection()),
        "status": e.status(),
        "busy": e.busy(),
        "idle": idle(e),
        "revision": e.history().revision(),
        "links": links(e),
    })
}

/// What the links need the user to see (docs/model/bodies.md#links).
fn links(e: &Editor) -> Value {
    let status = e.link_status();
    json!({
        "off": status.off.iter().map(|s| json!({ "module": s.module.0, "occurrence": s.occurrence.0 })).collect::<Vec<_>>(),
        "broken": status.broken.iter().map(|(part, body)| json!({ "part": part.0, "body": body.0 })).collect::<Vec<_>>(),
        "overlaps": e.link_overlaps().pairs().iter().map(|o| json!({
            "first": { "module": o.first.module.0, "occurrence": o.first.occurrence.0 },
            "second": { "module": o.second.module.0, "occurrence": o.second.occurrence.0 },
            "receiver": o.receiver.0,
        })).collect::<Vec<_>>(),
    })
}

// ---- context.* -------------------------------------------------------------------------------

/// The level the editor is at: the context's depth, the part open, the composition's depth, and
/// whether a body is open (its profile edited).
fn level(e: &Editor) -> (usize, Option<Id>, usize, bool) {
    (e.context().len(), e.open_part(), e.open_composition().len(), e.tool_kind() == ToolKind::Profile)
}

/// `context.open`: each id opened in turn, as a double-click does.
fn open(e: &mut Editor, p: &OpenParams) -> Outcome {
    for (i, &id) in p.ids.iter().enumerate() {
        let before = level(e);
        e.enter(Id(id));
        if level(e) == before {
            return Err(Error::Failed(format!(
                "ids {i}: {id} cannot be opened here (an occurrence of the module edited, a group or a body node of the part open)"
            )));
        }
    }
    Ok(Answer::Json(state(e)))
}

/// `context.close`: levels left as Esc leaves them (a body open, a composition, the part, a
/// module), what was left selected.
fn close(e: &mut Editor, p: &CloseParams) -> Answer {
    let n = if p.all { u32::MAX } else { p.levels.unwrap_or(1) };
    for _ in 0..n {
        let before = level(e);
        e.exit();
        if level(e) == before {
            break;
        }
    }
    Answer::Json(state(e))
}

/// What can be selected at the level open: the bodies of the part or composition open, else the
/// occurrences of the module edited; its guides shown.
fn selectable(e: &Editor) -> Vec<Id> {
    let doc = e.document();
    let mut ids = e.shown_guides();
    match e.open_part_path() {
        Some(path) => {
            if let Ok((_, p, _)) = doc.resolve_container(&path) {
                ids.extend(p.bodies.iter().map(|b| b.id));
            }
        }
        None => {
            if let Ok(a) = doc.module(e.context_definition()) {
                ids.extend(a.occurrences().iter().map(|o| o.id));
            }
        }
    }
    ids
}

/// `context.select`: entities of the level open, by id; refused (nothing changed) naming the
/// first that is not one.
fn select(e: &mut Editor, p: &SelectParams) -> Outcome {
    let here = selectable(e);
    if let Some((i, id)) = p.ids.iter().enumerate().find(|(_, id)| !here.contains(&Id(**id))) {
        return Err(Error::Failed(format!("ids {i}: {id} is not selectable at the level open")));
    }
    let mut ids: Vec<Id> = if p.add { e.selection().to_vec() } else { Vec::new() };
    for id in p.ids.iter().map(|&i| Id(i)) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    e.select(ids);
    Ok(Answer::Json(state(e)))
}

/// `context.sign`: the sign of the bodies the drawing tools add to an open part.
fn sign(e: &mut Editor, p: &SignParams) -> Answer {
    e.set_body_sign(match p.sign {
        SignName::Positive => skraft_model::Sign::Positive,
        SignName::Negative => skraft_model::Sign::Negative,
        SignName::Intersect => skraft_model::Sign::Intersect,
    });
    Answer::Json(state(e))
}

/// Is the editor idle: no kernel job — an operation or a preview, an Enter waiting for its
/// preview —, no mesh on its way, no load, no import?
pub fn idle(e: &Editor) -> bool {
    !e.busy() && !e.previewing() && !e.meshing() && e.loading().is_none() && !e.is_importing()
}

/// The components library (docs/ui/components-library.md).
fn components(e: &Editor) -> Answer {
    let doc = e.document();
    let counts = doc.counts_in_model();
    let list: Vec<Value> = doc
        .components()
        .map(|c| {
            let count = counts.get(&c.id).copied();
            json!({
                "id": c.id.0,
                "name": c.name,
                "kind": if c.is_part() { "part" } else { "module" },
                "named": c.named,
                "source": c.source,
                "count": count.unwrap_or(0),
                "unused": count.is_none(),
            })
        })
        .collect();
    Answer::Json(json!({
        "revision": e.history().revision(),
        "disabled": e.library_disabled(),
        "chosen": e.chosen_component().map(|c| c.0),
        "components": list,
    }))
}

/// What `components.*` does to one component.
enum Library {
    Select,
    Replace,
    Delete,
}

/// The library's answer: the revision, the selection, whether something is carried.
fn library_state(e: &Editor) -> Answer {
    let deep: Vec<Value> = e
        .deep_selection()
        .iter()
        .map(|p| json!({ "occurrences": p.occurrences.iter().map(|i| i.0).collect::<Vec<_>>(), "entity": p.entity.0 }))
        .collect();
    Answer::Json(json!({
        "revision": e.history().revision(),
        "busy": e.busy(),
        "carrying": e.carrying(),
        "selection": e.selection().iter().map(|i| i.0).collect::<Vec<_>>(),
        "deep_selection": deep,
    }))
}

fn place(e: &mut Editor, p: &ComponentParams) -> Outcome {
    let c = Id(p.component);
    if !e.place_component(c) {
        return Err(Error::Failed(format!(
            "component {} cannot be placed now (a part open, the module edited or one above it, busy, or unknown)",
            p.component
        )));
    }
    Ok(library_state(e))
}

fn library(e: &mut Editor, p: &ComponentParams, what: Library) -> Outcome {
    let c = Id(p.component);
    if e.document().component(c).is_err() || c == e.document().root() {
        return Err(Error::Failed(format!("no component {}", p.component)));
    }
    match what {
        Library::Select => {
            if e.occurrences_under_context(c).is_empty() || e.library_disabled() {
                return Err(Error::Failed(format!("component {} has no occurrence under the active context", p.component)));
            }
            e.select_occurrences_of(c);
        }
        Library::Replace => {
            if !e.can_replace_selection(c) {
                return Err(Error::Failed(format!("the selection cannot be replaced by component {}", p.component)));
            }
            e.replace_selection(c);
        }
        Library::Delete => {
            if !e.can_delete_component(c) {
                return Err(Error::Failed(format!(
                    "component {} cannot be deleted now (the module edited or one above it, or a part open)",
                    p.component
                )));
            }
            e.delete_component(c);
        }
    }
    Ok(library_state(e))
}

fn purge(e: &mut Editor) -> Outcome {
    if e.library_disabled() || e.unused_components().is_empty() {
        return Err(Error::Failed("nothing to purge".into()));
    }
    e.purge_unused();
    Ok(library_state(e))
}

// ---- joint.* ----------------------------------------------------------------------------------

fn ids(path: &[u64]) -> Vec<Id> {
    path.iter().map(|i| Id(*i)).collect()
}

/// The joint the parameters name.
fn target(tenon: &Option<Vec<u64>>, mortise: &Option<Vec<u64>>, at: Option<[f64; 3]>) -> Result<TenonTarget, Error> {
    let at = at.map(DVec3::from_array);
    match (tenon, mortise, at) {
        (Some(t), Some(m), None) => Ok(TenonTarget::Both { tenon: ids(t), mortise: ids(m) }),
        (Some(t), None, Some(at)) => Ok(TenonTarget::Tenon { part: ids(t), at }),
        (None, Some(m), Some(at)) => Ok(TenonTarget::Mortise { part: ids(m), at }),
        _ => Err(Error::BadParams("give `tenon` and `mortise`, or one of them with `at`".into())),
    }
}

/// The joint there, or why there can be none.
fn joint(e: &Editor, target: &TenonTarget) -> Result<TenonJoint, Error> {
    e.document().tenon_joint(target).map_err(|err| Error::Failed(err.to_string()))
}

/// The face the joint stands on, the settings of the joint there, and whether copies of the two
/// parts are left without their match.
fn joint_json(j: &TenonJoint) -> Value {
    json!({
        "end": {
            "width": j.face.width,
            "thickness": j.face.thickness,
            "origin": v3(j.face.origin),
            "width_axis": v3(j.face.u),
            "thickness_axis": v3(j.face.v),
            "normal": v3(j.face.n),
            // The end is cut aslant: `direction: along` sends the tenon along the sides; an end
            // aslant both ways takes it only so (`square` false).
            "aslant": j.is_aslant(),
            "square": j.square,
        },
        "tenon_mortise": j.current,
        "lonely_copies": j.lonely,
    })
}

/// `joint.inspect`.
fn joint_inspect(e: &Editor, p: &JointParams) -> Outcome {
    Ok(Answer::Json(joint_json(&joint(e, &target(&p.tenon, &p.mortise, p.at)?)?)))
}

/// What a joint's operation answers: the revision, and whether the kernel still computes it.
fn started(e: &mut Editor, op: Operation) -> Result<(u64, bool), Error> {
    let done = e.apply(op).map_err(Error::Failed)?;
    Ok((e.history().revision(), done.is_none()))
}

/// `joint.tenon_mortise`.
fn tenon_mortise(e: &mut Editor, p: &TenonParams) -> Outcome {
    let target = target(&p.tenon, &p.mortise, p.at)?;
    let there = joint(e, &target)?;
    let mut spec = there.current.unwrap_or_default();
    if let Some(shape) = p.shape {
        spec.shape = match shape {
            TenonShapeName::Straight => TenonShape::Straight,
            TenonShapeName::Round => TenonShape::Round,
        };
    }
    if let Some(direction) = p.direction {
        spec.direction = match direction {
            TenonDirectionName::Square => TenonDirection::Square,
            TenonDirectionName::Along => TenonDirection::Along,
        };
    }
    // A thickness or an offset given means them, not the third.
    if p.offset.is_some() || p.thickness.is_some() {
        spec.third = false;
    }
    spec.third = p.third.unwrap_or(spec.third);
    for (value, given) in [
        (&mut spec.offset, p.offset),
        (&mut spec.thickness, p.thickness),
        (&mut spec.length, p.length),
        (&mut spec.shoulder1, p.shoulder1),
        (&mut spec.shoulder2, p.shoulder2),
        (&mut spec.haunch1, p.haunch1),
        (&mut spec.haunch2, p.haunch2),
        (&mut spec.spacing, p.spacing),
        (&mut spec.run, p.run),
        (&mut spec.clearance, p.clearance),
        (&mut spec.gap, p.gap),
    ] {
        if let Some(given) = given {
            *value = given;
        }
    }
    spec.count = p.count.unwrap_or(spec.count);
    // An end aslant both ways takes a tenon along its sides alone.
    if there.current.is_none() && p.direction.is_none() && !there.square {
        spec.direction = TenonDirection::Along;
    }
    let face = match there.role {
        TenonRole::Mortise => Ok(there.face),
        TenonRole::Tenon => there.frame(spec.direction),
    };
    let face = face
        .and_then(|f| f.rectangles(&spec, there.role).map(|_| f))
        .map_err(|f| Error::Failed(skraft_model::Error::Invalid(Refusal::Tenon(f)).to_string()))?;
    let (revision, pending) = started(e, Operation::TenonMortise { target, spec })?;
    Ok(Answer::Json(json!({
        "revision": revision,
        // The kernel still computes it: `app.wait` with `idle`, then read the model.
        "pending": pending,
        "tenon_mortise": spec,
        "end": { "width": face.width, "thickness": face.thickness },
        "lonely_copies": there.lonely,
    })))
}

/// `joint.remove`.
fn joint_remove(e: &mut Editor, p: &JointParams) -> Outcome {
    let target = target(&p.tenon, &p.mortise, p.at)?;
    if !joint(e, &target)?.exists() {
        return Err(Error::Failed(skraft_model::Error::Invalid(Refusal::Tenon(TenonFault::Nothing)).to_string()));
    }
    let (revision, pending) = started(e, Operation::RemoveTenon { target })?;
    Ok(Answer::Json(json!({ "revision": revision, "pending": pending })))
}

/// `joint.peg`.
fn joint_peg(e: &mut Editor, p: &PegParams) -> Outcome {
    let mut spec = PegSpec::default();
    spec.diameter = p.diameter.unwrap_or(spec.diameter);
    spec.protrusion = p.protrusion.unwrap_or(spec.protrusion);
    spec.taper = p.taper.unwrap_or(spec.taper);
    spec.shape = match p.shape {
        None | Some(PegShapeName::Square) => PegShape::Square,
        Some(PegShapeName::Round) => PegShape::Round,
        Some(PegShapeName::Hexagon) => PegShape::Hexagon,
        Some(PegShapeName::Octagon) => PegShape::Octagon,
    };
    let at = DVec3::from_array(p.at);
    let line = e.document().peg_line(at, p.into.map(DVec3::from_array)).map_err(|err| Error::Failed(err.to_string()))?;
    let (revision, pending) = started(e, Operation::Peg { at, into: line.into, spec })?;
    Ok(Answer::Json(json!({ "revision": revision, "pending": pending, "peg": spec, "reach": line.reach })))
}

/// `joint.peg_remove`.
fn peg_remove(e: &mut Editor, p: &PegRemoveParams) -> Outcome {
    let (revision, pending) = started(e, Operation::RemovePeg { peg: ids(&p.peg) })?;
    Ok(Answer::Json(json!({ "revision": revision, "pending": pending })))
}

/// `joint.loose`.
fn joint_loose(e: &mut Editor, p: &LooseParams) -> Outcome {
    let (first, second) = (ids(&p.first), ids(&p.second));
    let there = e.document().loose_joint(&first, &second).map_err(|err| Error::Failed(err.to_string()))?;
    let mut spec = there.current.unwrap_or_default();
    if let Some(kind) = p.kind {
        spec.kind = match kind {
            LooseKindName::Dowel => LooseKind::Dowel,
            LooseKindName::Domino => LooseKind::Domino,
            LooseKindName::Biscuit => LooseKind::Biscuit,
        };
    }
    if let Some(number) = p.biscuit {
        spec.biscuit = match number {
            0 => Biscuit::No0,
            10 => Biscuit::No10,
            20 => Biscuit::No20,
            _ => return Err(Error::BadParams("joint.loose: `biscuit` is 0, 10 or 20".into())),
        };
    }
    for (value, given) in [
        (&mut spec.thickness, p.thickness),
        (&mut spec.width, p.width),
        (&mut spec.length, p.length),
        (&mut spec.margin, p.margin),
        (&mut spec.spacing, p.spacing),
        (&mut spec.share, p.share),
        (&mut spec.clearance, p.clearance),
        (&mut spec.play, p.play),
        (&mut spec.gap, p.gap),
    ] {
        if let Some(given) = given {
            *value = given;
        }
    }
    spec.count = p.count.unwrap_or(spec.count);
    if let Some(offset) = p.offset {
        (spec.centred, spec.offset) = (false, offset);
    }
    // A new joint whose places are not asked for takes those fitting the contact.
    if there.current.is_none() && p.margin.is_none() && p.count.is_none() && p.spacing.is_none() {
        spec = there.contact.fitted(spec);
    }
    there.contact.places(&spec).map_err(|f| Error::Failed(skraft_model::Error::Invalid(Refusal::Loose(f)).to_string()))?;
    let (revision, pending) = started(e, Operation::Loose { first, second, spec })?;
    Ok(Answer::Json(json!({
        "revision": revision,
        "pending": pending,
        "loose": spec,
        "contact": { "length": there.contact.length, "width": there.contact.width },
        "lonely_copies": there.lonely,
    })))
}

/// `joint.loose_remove`.
fn loose_remove(e: &mut Editor, p: &LooseParams) -> Outcome {
    let (first, second) = (ids(&p.first), ids(&p.second));
    let (revision, pending) = started(e, Operation::RemoveLoose { first, second })?;
    Ok(Answer::Json(json!({ "revision": revision, "pending": pending })))
}

/// `joint.groove`.
fn joint_groove(e: &mut Editor, p: &GrooveParams) -> Outcome {
    let (groove, tongue) = (ids(&p.groove), ids(&p.tongue));
    let there = e.document().groove_joint(&groove, &tongue).map_err(|err| Error::Failed(err.to_string()))?;
    let mut spec = there.current.unwrap_or_default();
    if let Some(kind) = p.kind {
        spec.kind = match kind {
            GrooveKindName::Tongue => GrooveKind::Tongue,
            GrooveKindName::Spline => GrooveKind::Spline,
            GrooveKindName::Dovetail => GrooveKind::Dovetail,
            GrooveKindName::Teeth => GrooveKind::Teeth,
        };
    }
    // A thickness given means it, not the third.
    if p.thickness.is_some() {
        spec.third = false;
    }
    spec.third = p.third.unwrap_or(spec.third);
    if let Some(offset) = p.offset {
        (spec.centred, spec.offset) = (false, offset);
    }
    for (value, given) in [
        (&mut spec.thickness, p.thickness),
        (&mut spec.depth, p.depth),
        (&mut spec.shoulder1, p.shoulder1),
        (&mut spec.shoulder2, p.shoulder2),
        (&mut spec.angle, p.angle),
        (&mut spec.pitch, p.pitch),
        (&mut spec.tip, p.tip),
        (&mut spec.clearance, p.clearance),
        (&mut spec.gap, p.gap),
    ] {
        if let Some(given) = given {
            *value = given;
        }
    }
    let contact = there.contact;
    spec.check(contact.length, contact.width).map_err(|f| Error::Failed(skraft_model::Error::Invalid(Refusal::Groove(f)).to_string()))?;
    let (revision, pending) = started(e, Operation::Groove { groove, tongue, spec })?;
    Ok(Answer::Json(json!({
        "revision": revision,
        "pending": pending,
        "groove": spec,
        "contact": { "length": contact.length, "width": contact.width },
        "lonely_copies": there.lonely,
    })))
}

/// `joint.groove_remove`.
fn groove_remove(e: &mut Editor, p: &GrooveParams) -> Outcome {
    let (groove, tongue) = (ids(&p.groove), ids(&p.tongue));
    let (revision, pending) = started(e, Operation::RemoveGroove { groove, tongue })?;
    Ok(Answer::Json(json!({ "revision": revision, "pending": pending })))
}

// ---- model.materials, materials.* -------------------------------------------------------------

/// `model.materials`: the catalog (docs/ui/catalog.md), family by family, each item with how
/// many placed parts show it; the one « Peindre » lays.
fn materials(e: &Editor) -> Value {
    let d = e.document();
    let counts = d.material_counts();
    let list: Vec<Value> = d
        .materials()
        .map(|(id, m)| {
            json!({
                "id": id.0,
                "name": m.name,
                "family": m.family(),
                "kind": m.kind(),
                "color": m.color,
                "texture": m.texture().map(|t| json!({
                    "image": t.image,
                    "size": t.size,
                    "rotation_deg": t.rotation.to_degrees(),
                })),
                "description": m.description,
                "url": m.url,
                "count": counts.get(&id).copied().unwrap_or(0),
            })
        })
        .collect();
    json!({ "revision": e.history().revision(), "chosen": e.paint_material().map(|m| m.0), "materials": list })
}

/// Applies `op` as the user's actions do (one undo, the journal's): its outcome.
fn apply(e: &mut Editor, op: Operation) -> Result<skraft_model::Outcome, Error> {
    match e.apply(op) {
        Ok(Some(outcome)) => Ok(outcome),
        Ok(None) => Err(Error::Failed("the kernel is busy: try again once idle".into())),
        Err(msg) => Err(Error::Failed(msg)),
    }
}

/// The item `id`, or the error naming it.
fn material(e: &Editor, id: u64) -> Result<&Material, Error> {
    e.document().material(Id(id)).map_err(|_| Error::Failed(format!("no material {id} (model.materials lists them)")))
}

/// What `materials.*` answers after a change: the revision, the item, the one chosen.
fn material_state(e: &Editor, id: Option<Id>) -> Answer {
    Answer::Json(json!({
        "revision": e.history().revision(),
        "material": id.map(|i| i.0),
        "chosen": e.paint_material().map(|m| m.0),
    }))
}

fn material_add(e: &mut Editor, p: &MaterialAddParams) -> Outcome {
    if p.name.trim().is_empty() {
        return Err(Error::BadParams("materials.add: `name` is empty".into()));
    }
    let kind = p.kind.unwrap_or(KindName::Generic).into();
    let op = Operation::AddMaterial { name: p.name.clone(), color: p.color.unwrap_or(Material::NEW_COLOR), kind: Some(kind), spec: None };
    let id = apply(e, op)?.material.ok_or_else(|| Error::Failed("no material added".into()))?;
    Ok(material_state(e, Some(id)))
}

fn material_edit(e: &mut Editor, p: &MaterialEditParams) -> Outcome {
    let id = Id(p.material);
    let m = material(e, p.material)?.clone();
    let mut ops = Vec::new();
    if let Some(kind) = p.kind {
        let kind: skraft_model::MaterialKind = kind.into();
        if kind.family() != m.family() {
            return Err(Error::Failed(format!("{kind:?} is not a type of the {:?} family", m.family())));
        }
        if kind != m.kind() {
            ops.push(Operation::SetMaterialKind { material: id, kind, defaults: None });
        }
    }
    // The texture first: a textured material keeps its image's colour, so a colour given with
    // the texture taken off goes on after it (docs/render/look.md#textures).
    match &p.texture {
        None => {}
        Some(None) => ops.push(Operation::SetTexture { material: id, texture: None, image: None, color: None }),
        Some(Some(t)) => ops.push(texture(e, id, &m, t)?),
    }
    if p.name.is_some() || p.color.is_some() {
        let textured = match &p.texture {
            Some(t) => t.is_some(),
            None => m.texture().is_some(),
        };
        if p.color.is_some() && textured {
            return Err(Error::Failed(
                "a textured material takes its image's mean colour: take its texture off (`texture: null`) to colour it".into(),
            ));
        }
        let name = p.name.clone().unwrap_or_else(|| m.name.clone());
        if name.trim().is_empty() {
            return Err(Error::BadParams("materials.edit: `name` is empty".into()));
        }
        ops.push(Operation::EditMaterial { material: id, name, color: p.color.unwrap_or(m.color) });
    }
    if p.description.is_some() || p.url.is_some() {
        let description = p.description.clone().unwrap_or_else(|| m.description.clone());
        let url = p.url.clone().unwrap_or_else(|| m.url.clone());
        ops.push(Operation::SetMaterialNotes { material: id, description, url });
    }
    match ops.len() {
        0 => return Err(Error::BadParams("materials.edit: nothing to change".into())),
        1 => apply(e, ops.pop().unwrap())?,
        _ => apply(e, Operation::Batch(ops))?,
    };
    Ok(material_state(e, Some(id)))
}

/// The operation giving `m` (`id`) the texture `t`: a new image (`path` or `data`), else its
/// own with another size or rotation.
fn texture(e: &Editor, id: Id, m: &Material, t: &TextureInput) -> Result<Operation, Error> {
    let bytes = match (&t.path, &t.data) {
        (Some(_), Some(_)) => return Err(Error::BadParams("materials.edit: `texture` takes `path` or `data`, not both".into())),
        (Some(path), None) => Some(read_image(path)?),
        (None, Some(data)) => Some(
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data.trim())
                .map_err(|err| Error::BadParams(format!("materials.edit: `texture.data` is not base64: {err}")))?,
        ),
        (None, None) => None,
    };
    if let Some([w, h]) = t.size
        && !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0)
    {
        return Err(Error::BadParams("materials.edit: `texture.size` must be positive".into()));
    }
    let rotation = |op: Operation| match (op, t.rotation_deg) {
        (Operation::SetTexture { material, texture: Some(tex), image, color }, Some(deg)) => {
            Operation::SetTexture { material, texture: Some(skraft_model::Texture { rotation: deg.to_radians(), ..tex }), image, color }
        }
        (op, _) => op,
    };
    match bytes {
        Some(bytes) => {
            let image = Asset::new(bytes).ok_or_else(|| Error::Failed("not an image: a PNG or a JPEG".into()))?;
            if skraft_tools::texture::image_size(&image.bytes).is_none() {
                return Err(Error::Failed("not an image: a PNG or a JPEG".into()));
            }
            Ok(rotation(skraft_tools::texture::texture_op(e.document(), id, image, t.size)))
        }
        None => {
            let Some(current) = m.texture() else {
                return Err(Error::BadParams("materials.edit: the material has no texture yet: give its image (`path` or `data`)".into()));
            };
            let texture = skraft_model::Texture { size: t.size.unwrap_or(current.size), ..current.clone() };
            Ok(rotation(Operation::SetTexture { material: id, texture: Some(texture), image: None, color: None }))
        }
    }
}

/// The bytes of the image at `path`, absolute (desktop).
#[cfg(not(target_arch = "wasm32"))]
fn read_image(path: &str) -> Result<Vec<u8>, Error> {
    if !std::path::Path::new(path).is_absolute() {
        return Err(Error::BadParams(format!("materials.edit: `texture.path` must be absolute: {path:?}")));
    }
    std::fs::read(path).map_err(|err| Error::Failed(format!("{path}: {err}")))
}

#[cfg(target_arch = "wasm32")]
fn read_image(_: &str) -> Result<Vec<u8>, Error> {
    Err(Error::BadParams("materials.edit: no files on the web: give the image as `texture.data`".into()))
}

fn material_choose(e: &mut Editor, p: &MaterialChooseParams) -> Outcome {
    if let Some(id) = p.material {
        material(e, id)?;
    }
    e.set_paint_material(p.material.map(Id));
    Ok(material_state(e, p.material.map(Id)))
}

fn material_delete(e: &mut Editor, p: &MaterialParams) -> Outcome {
    material(e, p.material)?;
    apply(e, Operation::DeleteMaterial { material: Id(p.material) })?;
    Ok(material_state(e, None))
}

fn material_purge(e: &mut Editor) -> Outcome {
    let referenced = e.document().materials_referenced();
    if e.document().materials().all(|(id, _)| referenced.contains(&id)) {
        return Err(Error::Failed("nothing to purge".into()));
    }
    apply(e, Operation::PurgeMaterials)?;
    Ok(material_state(e, None))
}

fn document(e: &Editor, p: &DocumentParams) -> Outcome {
    let text = e.document().to_json().map_err(|e| Error::Failed(e.to_string()))?;
    let mut v: Value = serde_json::from_str(&text).map_err(|e| Error::Failed(e.to_string()))?;
    if !p.brep {
        json::sum_up_breps(&mut v);
    }
    Ok(Answer::Json(json!({ "revision": e.history().revision(), "busy": e.busy(), "file": v })))
}

fn geometry(e: &Editor, p: &GeometryParams) -> Outcome {
    let doc = e.document();
    let filter: Option<Vec<Id>> = match (&p.ids, p.selection) {
        (_, true) => Some(e.selection().to_vec()),
        (Some(ids), false) => Some(ids.iter().map(|i| Id(*i)).collect()),
        (None, false) => None,
    };
    let placed: Vec<PlacedPart> = doc
        .placed_parts()
        .into_iter()
        .filter(|pp| filter.as_ref().is_none_or(|ids| pp.path.occurrences.iter().chain([&pp.path.entity]).any(|i| ids.contains(i))))
        .collect();
    let mut volumes = HashMap::new();
    let parts: Vec<Value> = placed.iter().skip(p.offset).take(p.limit()).map(|pp| part(e, pp, p, &mut volumes)).collect();
    Ok(Answer::Json(json!({
        "revision": e.history().revision(),
        // The kernel is computing: what follows is the document before its result.
        "stale": e.busy(),
        "total": placed.len(),
        "offset": p.offset,
        "count": parts.len(),
        "parts": parts,
    })))
}

/// The box of `solid` in its own axes: the exact one the scene has from the kernel, else the
/// kernel's (engine), else its vertices'; and which.
fn local_bounds(e: &Editor, pp: &PlacedPart) -> Option<((DVec3, DVec3), &'static str)> {
    if let Some(b) = e.scene().bounds_of(&pp.shape) {
        return Some((b, "exact"));
    }
    #[cfg(any(test, feature = "engine"))]
    if let Ok(b) = pp.shape.bounds() {
        return Some((b, "exact"));
    }
    pp.shape.vertex_bounds().map(|b| (b, "vertices"))
}

fn part(e: &Editor, pp: &PlacedPart, p: &GeometryParams, volumes: &mut HashMap<usize, Option<f64>>) -> Value {
    let doc = e.document();
    let occurrence = doc.resolve(&pp.path).ok();
    let component = doc.component(pp.part).ok();
    let part = doc.part(pp.part).ok();
    let mut out = json!({
        "path": json::path(&pp.path),
        "part": pp.part.0,
        "name": component.map(|c| c.name.as_str()),
        "occurrence_name": occurrence.map(|o| o.name.as_str()).filter(|n| !n.is_empty()),
        "hidden": pp.hidden_at.is_some(),
        "material": pp.material.map(|m| m.0),
        "finish": pp.finish.map(|m| m.0),
        "transform": json::affine(&pp.transform),
        "pieces": pp.shape.pieces(),
    });
    let (faces, edges, vertices) = pp.shape.topology_counts();
    out["topology"] = json!({ "faces": faces, "edges": edges, "vertices": vertices });
    if let Some(((lo, hi), source)) = local_bounds(e, pp) {
        let size = hi - lo;
        let corners = (0..8).map(|i| {
            pp.transform.transform_point3(DVec3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            ))
        });
        let world = corners.fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(a, b), c| (a.min(c), b.max(c)));
        out["bounds"] = json!({ "local": json::bounds((lo, hi)), "world": json::bounds(world), "source": source });
        out["size"] = v3(size);
        // Length, width, thickness: the part's box along its red, green and blue axes.
        out["dims"] = json!(size.to_array());
    }
    if p.volume.unwrap_or(true) {
        let key = std::sync::Arc::as_ptr(&pp.shape) as usize;
        let volume = *volumes.entry(key).or_insert_with(|| volume(&pp.shape));
        out["volume"] = json!(volume);
    }
    if let Some(part) = part {
        out["bodies"] = Value::Array(
            part.bodies
                .iter()
                .map(|b| {
                    let d = part.def_of(b);
                    let mut v = json!({
                        "id": b.id.0,
                        "def": b.def.0,
                        "name": (!d.name.is_empty()).then_some(d.name.as_str()),
                        "nature": format!("{:?}", d.nature()).to_lowercase(),
                        "sign": b.sign,
                        "placement": json::affine(&b.placement),
                        "profiled": d.profile.is_some(),
                        "failed": part.is_failed(b.id),
                        "linked": d.source == skraft_model::BodySource::Linked,
                    });
                    // A composition's children (opened by `context.open`); a node's operation, and why
                    // it is in error (docs/model/bodies.md#body-nodes).
                    if d.is_composition() {
                        v["children"] = json::ids(&d.children().iter().map(|c| c.id).collect::<Vec<_>>());
                    }
                    if let Some(op) = d.op() {
                        let mut node = match op {
                            skraft_model::kernel::names::NodeOp::Blend(o) => {
                                json!({ "blend": o.kind, "size": o.size, "edges": o.edges.len() })
                            }
                            skraft_model::kernel::names::NodeOp::Taper(o) => {
                                json!({ "taper": o.angle, "fixed": o.fixed.is_some(), "faces": o.faces.len() })
                            }
                        };
                        node["refused"] = json!(part.refusal_of(b.id));
                        v["node"] = node;
                    }
                    v
                })
                .collect(),
        );
    }
    if p.brep {
        out["brep"] = serde_json::to_value(&*pp.shape).unwrap_or(Value::Null);
    }
    if p.mesh {
        out["mesh"] = e.scene().part_at(&pp.path).map_or(Value::Null, |(_, m)| serde_json::to_value(&*m.mesh).unwrap_or(Value::Null));
    }
    out
}

#[cfg(any(test, feature = "engine"))]
fn volume(solid: &skraft_model::kernel::Solid) -> Option<f64> {
    solid.volume().ok()
}

#[cfg(not(any(test, feature = "engine")))]
fn volume(_: &skraft_model::kernel::Solid) -> Option<f64> {
    None
}

fn tool_state(e: &Editor) -> Answer {
    let preview = e.preview();
    let options: Vec<Value> = e
        .tool_options()
        .into_iter()
        .map(|o| {
            json!({
                "key": o.key,
                "label": o.label,
                "value": o.value,
                "choices": o.choices.iter().map(|c| c.value).collect::<Vec<_>>(),
            })
        })
        .collect();
    Answer::Json(json!({
        "tool": e.tool_kind().id(),
        "status": e.status(),
        "busy": e.busy(),
        "revision": e.history().revision(),
        "copying": e.tool_copying(),
        // The tool's own cursor at its step (docs/ui/cursors.md); null: the system's.
        "cursor": e.tool_cursor().map(|c| format!("{c:?}")),
        "vcb": e.vcb().map(|(label, shown)| json!({ "label": label, "shown": shown })),
        "takes_typing": e.takes_typing(),
        "axis_lock": e.axis_lock(),
        "face_lock": e.face_lock().map(v3),
        "options": options,
        // The steps bar and the validation buttons (docs/ui/interface.md#steps-bar).
        "steps": e.tool_steps().map(|s| json!({ "count": s.count, "index": s.index, "text": s.text, "names": (0..s.count).map(|k| s.name(k)).collect::<Vec<_>>() })),
        "awaits_validation": e.tool_awaits_validation(),
        "selection": json::ids(e.selection()),
        "inference": preview.inference.as_ref().map(json::inference),
        "preview": json::preview(&preview),
    }))
}

// ---- tool.input ------------------------------------------------------------------------------

/// The pixel `p` lands on: its world point projected, or its pixel.
fn pixel(e: &Editor, p: &Pointer) -> Result<DVec2, Error> {
    let offset = p.offset_px.map_or(DVec2::ZERO, DVec2::from_array);
    Ok(offset
        + match (p.at, p.px) {
            (Some(at), None) => e
                .camera
                .project(DVec3::from_array(at), e.viewport_size())
                .ok_or_else(|| Error::Failed(format!("{at:?} is behind the camera"))),
            (None, Some(px)) => Ok(DVec2::from_array(px)),
            _ => Err(Error::BadParams("a pointer is `at` (a world point) or `px` (a pixel), one of them".into())),
        }?)
}

fn mods(toggle: bool, copy: bool) -> Modifiers {
    Modifiers { toggle, copy }
}

fn key(k: KeyName) -> Key {
    match k {
        KeyName::Escape => Key::Escape,
        KeyName::Delete => Key::Delete,
        KeyName::Enter => Key::Enter,
        KeyName::Left => Key::Left,
        KeyName::Right => Key::Right,
        KeyName::Up => Key::Up,
        KeyName::Down => Key::Down,
        KeyName::Copy => Key::Copy,
        KeyName::Shift => Key::Shift,
        KeyName::Alt => Key::Alt,
        KeyName::Tab => Key::Tab,
        KeyName::More => Key::More,
        KeyName::Fewer => Key::Fewer,
    }
}

/// The editor's inputs one input gives, the cursor's pixels resolved now (an input before may
/// have moved the camera… it does not, but the tool may have changed the scene).
fn expand(e: &Editor, input: &Input) -> Result<Vec<ToolInput>, Error> {
    Ok(match input {
        Input::Hover(p) => vec![ToolInput::Hover { px: pixel(e, p)? }],
        Input::Click(p) => {
            let px = pixel(e, p)?;
            vec![ToolInput::Hover { px }, ToolInput::Click { px, mods: mods(p.toggle, p.copy) }]
        }
        Input::DoubleClick(p) => {
            let px = pixel(e, p)?;
            vec![ToolInput::Hover { px }, ToolInput::DoubleClick { px, mods: mods(p.toggle, p.copy) }]
        }
        Input::Drag(d) => {
            let (from, to) = (pixel(e, &d.from)?, pixel(e, &d.to)?);
            let steps = d.steps.unwrap_or(8).clamp(1, 1000);
            let mut out = vec![ToolInput::Hover { px: from }, ToolInput::DragStart { px: from, mods: mods(d.from.toggle, d.from.copy) }];
            out.extend((1..=steps).map(|k| ToolInput::Drag { px: from.lerp(to, k as f64 / steps as f64) }));
            out.push(ToolInput::DragEnd { px: to, mods: mods(d.to.toggle, d.to.copy) });
            out
        }
        Input::Key(k) => vec![ToolInput::Key { key: key(k.name), mods: mods(k.toggle, k.copy) }],
        Input::Vcb(text) => vec![ToolInput::Vcb(text.clone())],
        Input::Tool(_) | Input::Option(_) => Vec::new(),
    })
}

/// The world points `input` gives (`at`), with their pixels: inferred there, they are taken
/// exactly, not as the pixel's round trip gives them back (docs/control-protocol.md).
fn pilot_points(e: &Editor, input: &Input) -> Vec<(DVec2, DVec3)> {
    let pointers: Vec<&Pointer> = match input {
        Input::Hover(p) | Input::Click(p) | Input::DoubleClick(p) => vec![p],
        Input::Drag(d) => vec![&d.from, &d.to],
        _ => Vec::new(),
    };
    pointers.into_iter().filter_map(|p| Some((pixel(e, p).ok()?, DVec3::from_array(p.at?)))).collect()
}

/// An option of the active tool set, as its bar does: refused when the tool has no such
/// option, or the value is not one of its kind (a choice not among its choices).
fn set_option(e: &mut Editor, o: &OptionInput) -> Result<(), Error> {
    let options = e.tool_options();
    let Some(option) = options.iter().find(|x| x.key == o.key) else {
        let keys: Vec<&str> = options.iter().map(|x| x.key).collect();
        return Err(Error::BadParams(format!("the tool has no option {:?} (its options: {keys:?})", o.key)));
    };
    let value = match (&o.value, &option.value) {
        (OptionSetting::Choice(c), OptionValue::Choice(_)) => {
            if !option.choices.iter().any(|x| x.value == c) {
                let choices: Vec<&str> = option.choices.iter().map(|x| x.value).collect();
                return Err(Error::BadParams(format!("{:?} is not a choice of {:?} (its choices: {choices:?})", c, o.key)));
            }
            OptionValue::Choice(c.clone())
        }
        (OptionSetting::Toggle(b), OptionValue::Toggle(_)) => OptionValue::Toggle(*b),
        (OptionSetting::Length(l), OptionValue::Length(_)) if l.is_finite() => OptionValue::Length(*l),
        (OptionSetting::Angle(a), OptionValue::Angle(_)) if a.is_finite() => OptionValue::Angle(*a),
        _ => return Err(Error::BadParams(format!("{:?} takes a value like {}", o.key, json!(option.value)))),
    };
    e.set_tool_option(&o.key, value);
    Ok(())
}

fn tool_input(e: &mut Editor, p: &ToolInputParams) -> Outcome {
    let mut done = Vec::new();
    for (i, input) in p.inputs.iter().enumerate() {
        let refused = |err: Error| Error::Failed(format!("input {i}: {}", err.message()));
        if let Input::Tool(id) = input {
            let kind = ToolKind::from_id(id).ok_or_else(|| refused(Error::BadParams(format!("no tool {id:?}"))))?;
            e.set_tool(kind);
            done.push(json!({ "tool": id }));
            continue;
        }
        if let Input::Option(o) = input {
            set_option(e, o).map_err(refused)?;
            done.push(json!({ "option": o.key, "status": e.status() }));
            continue;
        }
        let inputs = expand(e, input).map_err(refused)?;
        e.set_pilot_points(pilot_points(e, input));
        let px = inputs.iter().find_map(|t| match t {
            ToolInput::Hover { px } => Some(json::v2(*px)),
            _ => None,
        });
        for t in inputs {
            e.input(t);
        }
        done.push(json!({ "px": px, "status": e.status() }));
    }
    let mut v = match tool_state(e) {
        Answer::Json(v) => v,
        Answer::Png(_) => unreachable!(),
    };
    v["inputs"] = Value::Array(done);
    Ok(Answer::Json(v))
}

// ---- view.* ------------------------------------------------------------------------------------

/// Steepest pitch a camera takes (as `Camera`'s).
const MAX_PITCH: f64 = 89.99 * std::f64::consts::PI / 180.0;

fn camera(e: &mut Editor, p: &CameraParams) -> Outcome {
    if let Some(perspective) = p.perspective {
        e.set_parallel(!perspective);
    }
    if let Some(v) = p.view {
        e.standard_view(match v {
            ViewName::Top => StandardView::Top,
            ViewName::Front => StandardView::Front,
            ViewName::Right => StandardView::Right,
            ViewName::Back => StandardView::Back,
            ViewName::Left => StandardView::Left,
            ViewName::Iso => StandardView::Iso,
        });
    }
    match (p.eye, p.target) {
        (Some(eye), Some(target)) => {
            let (eye, target) = (DVec3::from_array(eye), DVec3::from_array(target));
            let d = target - eye;
            let length = d.length();
            if length < 1e-9 {
                return Err(Error::BadParams("`eye` and `target` are the same point".into()));
            }
            // Yaw and pitch in the camera's frame (its Z up on screen).
            let local = e.camera.frame.inverse() * (d / length);
            e.camera.eye = eye;
            e.camera.yaw = local.y.atan2(local.x);
            e.camera.pitch = local.z.clamp(-1.0, 1.0).asin().clamp(-MAX_PITCH, MAX_PITCH);
            e.camera.focus = length;
        }
        (None, None) => {}
        _ => return Err(Error::BadParams("`eye` and `target` go together".into())),
    }
    match (&mut e.camera.projection, p.fov_deg, p.height) {
        (Projection::Perspective { fov_y }, Some(fov), _) if fov > 0.0 && fov < 180.0 => *fov_y = fov.to_radians(),
        (Projection::Parallel { height }, _, Some(h)) if h > 0.0 => *height = h,
        (_, None, None) => {}
        _ => return Err(Error::BadParams("`fov_deg` (0..180) goes with a perspective, `height` (> 0) with a parallel view".into())),
    }
    if p.fit {
        e.zoom_extents();
    }
    Ok(Answer::Json(camera_json(e)))
}

fn camera_json(e: &Editor) -> Value {
    let c = &e.camera;
    let size = e.viewport_size();
    let frame: DMat3 = c.frame;
    json!({
        "eye": v3(c.eye),
        "target": v3(c.eye + c.forward() * c.focus),
        "forward": v3(c.forward()),
        "up": v3(c.up()),
        "right": v3(c.right()),
        "focus": c.focus,
        "yaw_deg": c.yaw.to_degrees(),
        "pitch_deg": c.pitch.to_degrees(),
        "frame": { "x_axis": v3(frame.x_axis), "y_axis": v3(frame.y_axis), "z_axis": v3(frame.z_axis) },
        "projection": match c.projection {
            Projection::Perspective { fov_y } => json!({ "perspective": true, "fov_deg": fov_y.to_degrees() }),
            Projection::Parallel { height } => json!({ "perspective": false, "height": height }),
        },
        "viewport": json::v2(size),
        "free_area": e.free_area().map(|(lo, hi)| json!({ "min": json::v2(lo), "max": json::v2(hi) })),
    })
}

fn project(e: &Editor, p: &ProjectParams) -> Answer {
    let size = e.viewport_size();
    let points: Vec<Value> = p
        .points
        .iter()
        .map(|q| match e.camera.project(DVec3::from_array(*q), size) {
            Some(px) => json!({ "px": json::v2(px), "in_view": px.x >= 0.0 && px.y >= 0.0 && px.x <= size.x && px.y <= size.y }),
            None => json!({ "px": null, "in_view": false }),
        })
        .collect();
    Answer::Json(json!({ "viewport": json::v2(size), "points": points }))
}

fn pick(e: &Editor, p: &PickParams) -> Answer {
    let size = e.viewport_size();
    let pixels = p.px.iter().map(|q| Some(DVec2::from_array(*q))).chain(p.at.iter().map(|q| e.camera.project(DVec3::from_array(*q), size)));
    let doc = e.document();
    let hits: Vec<Value> = pixels
        .map(|px| {
            let Some(px) = px else { return json!({ "px": null, "hit": null }) };
            let ray = e.camera.ray(px, size);
            let hit = e.scene().pick(&ray, |_| true).map(|h| {
                let part = doc.resolve_part(&h.path).ok();
                json!({
                    "path": json::path(&h.path),
                    "part": part.map(|(id, _, _)| id.0),
                    "name": part.and_then(|(id, _, _)| doc.component(id).ok()).map(|c| c.name.as_str()),
                    "face": h.face,
                    "point": v3(h.point),
                    "normal": v3(h.normal),
                    "distance": h.t,
                })
            });
            json!({ "px": json::v2(px), "hit": hit })
        })
        .collect();
    Answer::Json(json!({ "hits": hits }))
}

// ---- journal.* ---------------------------------------------------------------------------------

fn log(e: &Editor, p: &LogParams) -> Answer {
    let j = e.journal();
    let all: Vec<_> = j.since(p.since.unwrap_or(0)).collect();
    let limit = p.limit.unwrap_or(crate::params::LOG_DEFAULT_LIMIT);
    let entries: Vec<Value> = all[all.len().saturating_sub(limit)..].iter().map(|en| json::entry(en)).collect();
    Answer::Json(json!({
        "entries": entries,
        "left_out": all.len().saturating_sub(limit),
        // The `since` that gives what comes after these.
        "last": j.next_seq() - 1,
    }))
}

fn failures(e: &Editor, p: &FailuresParams) -> Outcome {
    let j = e.journal();
    match p.seq {
        Some(seq) => j
            .failures()
            .find(|f| f.seq == seq)
            .map(|f| Answer::Json(json::failure(f, true)))
            .ok_or_else(|| Error::Failed(format!("no failure {seq} (kept: the last {})", skraft_tools::journal::FAILURES_LEN))),
        None => Ok(Answer::Json(json!({ "failures": j.failures().map(|f| json::failure(f, false)).collect::<Vec<_>>() }))),
    }
}

fn record(e: &mut Editor, p: &RecordParams) -> Outcome {
    match p.action {
        RecordAction::Status => {
            let r = e.journal().recording();
            Ok(Answer::Json(json!({ "recording": r.is_some(), "steps": r.map(|r| r.steps.len()) })))
        }
        RecordAction::Start => {
            e.record(true);
            Ok(Answer::Json(json!({ "recording": true, "revision": e.history().revision() })))
        }
        RecordAction::Stop => {
            let name = p.name.clone().unwrap_or_else(|| "recorded".into());
            if !crate::record::valid_name(&name) {
                return Err(Error::BadParams(format!("{name:?}: a test's name is a Rust identifier in lower case")));
            }
            let r = e.record(false).ok_or_else(|| Error::Failed("no recording under way (`\"action\": \"start\"` first)".into()))?;
            let reached = crate::record::Reached { revision: e.history().revision(), parts: e.document().placed_parts().len() };
            Ok(Answer::Json(json!({
                "steps": r.steps.len(),
                "test_file": format!("crates/tools/tests/{name}.rs"),
                "test": crate::record::test_file(&r, &name, &reached),
                "document_file": format!("crates/tools/tests/{name}.skraft"),
                "document": r.document,
            })))
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{DVec2, DVec3};
    use skraft_model::Document;
    use skraft_tools::{StandardView, ToolInput, ToolKind};

    use super::*;

    fn editor() -> Editor {
        let mut e = Editor::new(Document::new(), Box::new(skraft_kernel::Inline::default()));
        e.set_viewport_size(DVec2::new(1000.0, 1000.0));
        e.set_parallel(true);
        e.camera.set_standard_view(
            StandardView::Top,
            glam::DMat3::IDENTITY,
            Some((DVec3::splat(-1000.0), DVec3::splat(1000.0))),
            skraft_tools::ViewArea::full(e.viewport_size()),
        );
        e
    }

    fn click(e: &mut Editor, p: DVec3) {
        let at = e.camera.project(p, e.viewport_size()).unwrap();
        e.input(ToolInput::Hover { px: at });
        e.input(ToolInput::Click { px: at, mods: Default::default() });
    }

    fn json_of(e: &mut Editor, method: &str, params: Value) -> Value {
        match call(e, &Call::new(method, params)).expect("an editor method") {
            Ok(Answer::Json(v)) => v,
            other => panic!("{other:?}"),
        }
    }

    /// A box of 600 × 400 × 18 drawn with the tool.
    fn draw_box(e: &mut Editor) {
        e.set_tool(ToolKind::Cuboid);
        click(e, DVec3::ZERO);
        click(e, DVec3::new(600.0, 400.0, 0.0));
        e.input(ToolInput::Vcb("18".into()));
        e.set_tool(ToolKind::Select);
    }

    fn refused(e: &mut Editor, method: &str, params: Value) -> String {
        match call(e, &Call::new(method, params)).expect("an editor method") {
            Err(err) => err.message().to_string(),
            other => panic!("{method} not refused: {other:?}"),
        }
    }

    #[test]
    fn context_opens_selects_signs_and_closes() {
        let mut e = editor();
        draw_box(&mut e);
        e.poll();
        let part = json_of(&mut e, "model.geometry", json!({}))["parts"][0].clone();
        let occ = part["path"]["entity"].as_u64().unwrap();
        let body = part["bodies"][0]["id"].as_u64().unwrap();
        assert_eq!(part["bodies"][0]["nature"], json!("extrusion"));
        // The part opened by its occurrence; an id that is not there refused.
        let s = json_of(&mut e, "context.open", json!({ "ids": [occ] }));
        assert_eq!((s["open_part"].clone(), s["open_composition"].clone()), (json!(occ), json!([])));
        assert!(refused(&mut e, "context.open", json!({ "ids": [987654] })).contains("ids 0"));
        // Its body selected; the occurrence is not selectable in it.
        assert_eq!(json_of(&mut e, "context.select", json!({ "ids": [body] }))["selection"], json!([body]));
        assert!(refused(&mut e, "context.select", json!({ "ids": [occ] })).contains("not selectable"));
        assert_eq!(e.selection(), &[Id(body)], "a refusal changes nothing");
        // The sign of the bodies drawn.
        assert_eq!(json_of(&mut e, "context.sign", json!({ "sign": "positive" }))["body_sign"], json!("positive"));
        assert_eq!(e.body_sign(), skraft_model::Sign::Positive);
        // An option of the tool's bar; a choice it has not, an option it has not, refused.
        let v = json_of(
            &mut e,
            "tool.input",
            json!({ "inputs": [{ "tool": "cylinder" }, { "option": { "key": "measure", "value": { "choice": "radius" } } }] }),
        );
        let measure = v["options"].as_array().unwrap().iter().find(|o| o["key"] == "measure").unwrap().clone();
        assert_eq!(measure["value"], json!({ "choice": "radius" }));
        let bad = |e: &mut Editor, option: Value| refused(e, "tool.input", json!({ "inputs": [{ "option": option }] }));
        assert!(bad(&mut e, json!({ "key": "measure", "value": { "choice": "side" } })).contains("not a choice"));
        assert!(bad(&mut e, json!({ "key": "measure", "value": { "toggle": true } })).contains("takes a value like"));
        assert!(bad(&mut e, json!({ "key": "colour", "value": { "toggle": true } })).contains("no option"));
        // Closed: back to the model, nothing selected.
        e.set_tool(ToolKind::Select);
        let s = json_of(&mut e, "context.close", json!({}));
        assert_eq!((s["open_part"].clone(), s["selection"].clone()), (Value::Null, json!([])));
    }

    #[test]
    fn geometry_shows_a_body_node_and_context_opens_it() {
        let mut e = editor();
        draw_box(&mut e);
        e.poll();
        // The box's edge along y = 0, at its top, rounded 5.
        e.set_tool(ToolKind::Round);
        click(&mut e, DVec3::new(300.0, 0.0, 18.0));
        e.input(ToolInput::Vcb("5".into()));
        e.input(ToolInput::Key { key: Key::Enter, mods: Default::default() });
        e.poll();
        e.set_tool(ToolKind::Select);
        let part = json_of(&mut e, "model.geometry", json!({}))["parts"][0].clone();
        let node = &part["bodies"][0];
        assert_eq!(node["nature"], json!("round"), "{node}");
        assert_eq!(node["name"], json!("Arrondi#1"));
        assert_eq!(node["node"], json!({ "blend": "round", "size": 5.0, "edges": 1, "refused": null }));
        assert_eq!(node["children"].as_array().map(Vec::len), Some(1));
        // Opened down to the node in one call.
        let (occ, id) = (part["path"]["entity"].as_u64().unwrap(), node["id"].as_u64().unwrap());
        let s = json_of(&mut e, "context.open", json!({ "ids": [occ, id] }));
        assert_eq!(s["open_composition"], json!([id]));
        let s = json_of(&mut e, "context.close", json!({ "all": true }));
        assert_eq!((s["open_part"].clone(), s["open_composition"].clone(), s["context"].clone()), (Value::Null, json!([]), json!([])));
    }

    #[test]
    fn geometry_gives_sizes_bounds_and_volume() {
        let mut e = editor();
        assert_eq!(json_of(&mut e, "model.geometry", Value::Null)["total"], 0);
        draw_box(&mut e);
        let g = json_of(&mut e, "model.geometry", Value::Null);
        assert_eq!(g["total"], 1, "{g}");
        let part = &g["parts"][0];
        let dims: Vec<f64> = serde_json::from_value(part["dims"].clone()).unwrap();
        // Clicked at world points: exactly there (the projection is f64, the inverse of the ray).
        assert!((dims[0] - 600.0).abs() < 1e-9 && (dims[1] - 400.0).abs() < 1e-9 && (dims[2] - 18.0).abs() < 1e-9, "{part}");
        let volume = part["volume"].as_f64().unwrap();
        assert!((volume - 600.0 * 400.0 * 18.0).abs() < 1.0, "{volume}");
        assert_eq!(part["pieces"], 1);
        assert_eq!(part["topology"]["faces"], 6);
        assert_eq!(part["bodies"][0]["sign"], "positive");
        assert!(part.get("brep").is_none() && part.get("mesh").is_none());
        // Filtered: by an id that places nothing, nothing.
        assert_eq!(json_of(&mut e, "model.geometry", json!({ "ids": [999_999] }))["total"], 0);
        // Its B-rep on demand, without the volume.
        let g = json_of(&mut e, "model.geometry", json!({ "brep": true, "volume": false }));
        assert_eq!(g["parts"][0]["brep"]["faces"].as_array().unwrap().len(), 6);
        assert!(g["parts"][0].get("volume").is_none());
    }

    #[test]
    fn the_document_sums_up_its_solids_unless_asked() {
        let mut e = editor();
        draw_box(&mut e);
        let d = json_of(&mut e, "model.document", Value::Null);
        let text = d["file"].to_string();
        assert!(text.contains("\"brep\":{\"edges\":12,\"faces\":6,\"vertices\":8}"), "{text}");
        let full = json_of(&mut e, "model.document", json!({ "brep": true }))["file"].to_string();
        assert!(full.len() > text.len());
        assert!(!full.contains("\"brep\":{"));
    }

    #[test]
    fn tool_state_shows_the_tool_at_work() {
        let mut e = editor();
        e.set_tool(ToolKind::Cuboid);
        click(&mut e, DVec3::ZERO);
        let at = e.camera.project(DVec3::new(300.0, 200.0, 0.0), e.viewport_size()).unwrap();
        e.input(ToolInput::Hover { px: at });
        let s = json_of(&mut e, "tool.state", Value::Null);
        assert_eq!(s["tool"], "cuboid", "{s}");
        assert!(s["vcb"].is_object(), "{s}");
        // The rectangle being drawn, its sides written.
        let drawing = &s["preview"]["drawing"];
        let labels: Vec<&str> = drawing["lengths"].as_array().unwrap().iter().map(|l| l["text"].as_str().unwrap()).collect();
        assert_eq!(labels, ["300", "200"], "{s}");
        assert_eq!(drawing["lines"].as_array().unwrap().len(), 4, "{s}");
        assert!(s["preview"].as_object().is_some_and(|p| !p.is_empty()), "{s}");
    }

    #[test]
    fn other_methods_are_not_the_editors() {
        let mut e = editor();
        assert!(call(&mut e, &Call::new("app.state", Value::Null)).is_none());
        let bad = call(&mut e, &Call::new("tool.state", json!({ "x": 1 }))).unwrap();
        assert!(matches!(bad, Err(Error::BadParams(_))));
        assert!(idle(&e));
    }
    #[test]
    fn a_box_drawn_by_inputs_alone_then_picked() {
        let mut e = editor();
        let r = json_of(
            &mut e,
            "tool.input",
            json!({ "inputs": [
                { "tool": "cuboid" },
                { "click": { "at": [0, 0, 0] } },
                { "click": { "at": [600, 400, 0] } },
                { "vcb": "18" },
                { "tool": "select" },
            ] }),
        );
        assert_eq!(r["tool"], "select", "{r}");
        assert_eq!(r["inputs"].as_array().unwrap().len(), 5);
        assert_eq!(r["revision"], 1, "{r}");
        let g = json_of(&mut e, "model.geometry", json!({ "volume": false }));
        assert_eq!(g["total"], 1, "{g}");
        // Seen from above: the box's top face, 18 above the ground, facing up (the pixels first,
        // then the points).
        let p = json_of(&mut e, "view.pick", json!({ "at": [[300, 200, 18]], "px": [[1, 1]] }));
        let hit = &p["hits"][1]["hit"];
        let point: Vec<f64> = serde_json::from_value(hit["point"].clone()).unwrap();
        assert!((point[0] - 300.0).abs() < 1e-9 && (point[1] - 200.0).abs() < 1e-9 && (point[2] - 18.0).abs() < 1e-9, "{p}");
        assert!((hit["normal"][2].as_f64().unwrap() - 1.0).abs() < 1e-6, "{p}");
        assert_eq!(hit["path"], g["parts"][0]["path"]);
        // The corner pixel sees nothing.
        assert!(p["hits"][0]["hit"].is_null(), "{p}");
        // In perspective, a point behind the eye is no pixel: the input says which one.
        json_of(&mut e, "view.camera", json!({ "perspective": true, "eye": [0, -1000, 1000], "target": [0, 0, 0] }));
        let behind = call(&mut e, &Call::new("tool.input", json!({ "inputs": [{ "hover": { "at": [0, -2000, 2000] } }] }))).unwrap();
        assert!(matches!(&behind, Err(Error::Failed(m)) if m.starts_with("input 0")), "{behind:?}");
        let both = call(&mut e, &Call::new("tool.input", json!({ "inputs": [{ "hover": { "at": [0, 0, 0], "px": [1, 1] } }] }))).unwrap();
        assert!(both.is_err());
        let tool = call(&mut e, &Call::new("tool.input", json!({ "inputs": [{ "tool": "hammer" }] }))).unwrap();
        assert!(tool.is_err());
    }

    #[test]
    fn the_camera_is_read_set_and_projects() {
        let mut e = editor();
        let c = json_of(&mut e, "view.camera", Value::Null);
        assert_eq!(c["projection"]["perspective"], false, "{c}");
        assert_eq!(c["viewport"], json!([1000.0, 1000.0]));
        // Set by its eye and target, in perspective.
        let c =
            json_of(&mut e, "view.camera", json!({ "perspective": true, "eye": [2000, -2000, 1000], "target": [0, 0, 0], "fov_deg": 40 }));
        let target: Vec<f64> = serde_json::from_value(c["target"].clone()).unwrap();
        assert!(target.iter().all(|t| t.abs() < 1e-6), "{c}");
        assert!((c["projection"]["fov_deg"].as_f64().unwrap() - 40.0).abs() < 1e-9, "{c}");
        // What it looks at is in the middle of the view.
        let p = json_of(&mut e, "view.project", json!({ "points": [[0, 0, 0], [-2.0e4, 2.0e4, -1.0e4]] }));
        let px: Vec<f64> = serde_json::from_value(p["points"][0]["px"].clone()).unwrap();
        assert!((px[0] - 500.0).abs() < 1e-6 && (px[1] - 500.0).abs() < 1e-6, "{p}");
        assert_eq!(p["points"][0]["in_view"], true);
        // A standard view, framed.
        let c = json_of(&mut e, "view.camera", json!({ "view": "front", "fit": true }));
        assert!(c["pitch_deg"].as_f64().unwrap().abs() < 1e-9, "{c}");
        // Refused: a height for a perspective, an eye alone.
        assert!(call(&mut e, &Call::new("view.camera", json!({ "height": 100 }))).unwrap().is_err());
        assert!(call(&mut e, &Call::new("view.camera", json!({ "eye": [0, 0, 1] }))).unwrap().is_err());
    }

    #[test]
    fn every_tool_is_found_by_its_id() {
        for k in ToolKind::ALL {
            assert_eq!(ToolKind::from_id(k.id()), Some(k));
        }
    }
    #[test]
    fn the_journal_tells_what_happened() {
        let mut e = editor();
        let first = json_of(&mut e, "journal.log", Value::Null)["last"].as_u64().unwrap();
        draw_box(&mut e);
        let log = json_of(&mut e, "journal.log", json!({ "since": first }));
        let events: Vec<&Value> = log["entries"].as_array().unwrap().iter().map(|en| &en["event"]).collect();
        assert_eq!(events[0], &json!({ "tool": "cuboid" }), "{log}");
        assert!(events.iter().any(|ev| ev["click"].is_object()), "{log}");
        assert!(events.iter().any(|ev| ev["vcb"] == "18"), "{log}");
        assert!(events.iter().any(|ev| ev["job"]["for"] == "operation" && ev["job"]["error"].is_null()), "{log}");
        assert!(events.iter().any(|ev| ev["applied"]["revision"] == 1), "{log}");
        // Nothing after the last one.
        let last = log["last"].as_u64().unwrap();
        assert!(json_of(&mut e, "journal.log", json!({ "since": last }))["entries"].as_array().unwrap().is_empty());
        assert_eq!(json_of(&mut e, "journal.log", json!({ "since": first, "limit": 2 }))["entries"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn a_kernel_failure_keeps_its_job_which_fails_again() {
        use skraft_model::{Operation, Primitive};
        let mut e = editor();
        let root = e.document().root();
        // A box of no height: the kernel refuses it.
        let primitive = Primitive::Box { origin: DVec3::ZERO, size: DVec3::new(10.0, 10.0, 0.0) };
        let op = Operation::AddPrimitive { context: root, primitive, placement: glam::DAffine3::IDENTITY, material: None };
        assert!(e.apply(op).is_err());
        let all = json_of(&mut e, "journal.failures", Value::Null);
        let failures = all["failures"].as_array().unwrap();
        assert_eq!(failures.len(), 1, "{all}");
        assert!(failures[0].get("job").is_none());
        let seq = failures[0]["seq"].as_u64().unwrap();
        let full = json_of(&mut e, "journal.failures", json!({ "seq": seq }));
        assert!(full["operation"].is_object(), "{full}");
        // Its job, read back and run again: the same failure, headless.
        let job: skraft_kernel::Job = serde_json::from_value(full["job"].clone()).unwrap();
        assert!(matches!(job.tasks.as_slice(), [skraft_kernel::Task::Primitive { .. }]), "{:?}", job.tasks);
        assert!(skraft_kernel::run(&job).is_err());
        assert!(call(&mut e, &Call::new("journal.failures", json!({ "seq": 999_999 }))).unwrap().is_err());
    }

    #[test]
    fn a_recording_is_a_test_of_the_inputs() {
        let mut e = editor();
        let started = json_of(&mut e, "journal.record", json!({ "action": "start" }));
        assert_eq!(started["recording"], true);
        draw_box(&mut e);
        // What the editor does itself (its own hovers, the tool it goes back to) is not the
        // recording's: only the calls from outside.
        let status = json_of(&mut e, "journal.record", Value::Null);
        let steps = status["steps"].as_u64().unwrap();
        assert!((6..=9).contains(&steps), "{status}");
        let bad = call(&mut e, &Call::new("journal.record", json!({ "action": "stop", "name": "Bad Name" }))).unwrap();
        assert!(bad.is_err());
        let done = json_of(&mut e, "journal.record", json!({ "action": "stop", "name": "a_box" }));
        let test = done["test"].as_str().unwrap();
        assert!(test.contains("fn a_box()") && test.contains("include_str!(\"a_box.skraft\")"), "{test}");
        assert!(test.contains("ToolInput::Vcb(\"18\".into())"), "{test}");
        assert!(test.contains("assert_eq!(e.history().revision(), 1"), "{test}");
        assert!(skraft_model::Document::from_json(done["document"].as_str().unwrap()).is_ok());
        assert_eq!(json_of(&mut e, "journal.record", Value::Null)["recording"], false);
    }

    #[test]
    fn the_library_lists_places_and_purges() {
        let mut e = editor();
        draw_box(&mut e);
        let list = json_of(&mut e, "model.components", Value::Null);
        let first = &list["components"][0];
        assert_eq!((first["kind"].as_str(), first["count"].as_u64(), first["unused"].as_bool()), (Some("part"), Some(1), Some(false)));
        let id = first["id"].as_u64().unwrap();

        // Placed at the cursor: carried, then put down by a click.
        let placed = json_of(&mut e, "components.place", json!({ "component": id }));
        assert_eq!(placed["carrying"], json!(true));
        json_of(&mut e, "tool.input", json!({ "inputs": [{ "click": { "at": [800.0, 0.0, 0.0] } }] }));
        let list = json_of(&mut e, "model.components", Value::Null);
        assert_eq!(list["components"][0]["count"].as_u64(), Some(2));

        // Its occurrences selected; nothing to purge, nor an unknown component.
        let selected = json_of(&mut e, "components.select", json!({ "component": id }));
        assert_eq!(selected["selection"].as_array().map(Vec::len), Some(2));
        assert!(matches!(call(&mut e, &Call::new("components.purge", Value::Null)), Some(Err(Error::Failed(_)))));
        assert!(matches!(call(&mut e, &Call::new("components.delete", json!({ "component": 999 }))), Some(Err(Error::Failed(_)))));
        json_of(&mut e, "components.delete", json!({ "component": id }));
        assert_eq!(json_of(&mut e, "model.components", Value::Null)["components"], json!([]));
    }

    /// A PNG of `w` × `h`, its left half black, its right half white: a mean of 188.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, _| if x < w / 2 { image::Rgb([0, 0, 0]) } else { image::Rgb([255, 255, 255]) });
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        png
    }

    fn failed(e: &mut Editor, method: &str, params: Value) -> bool {
        matches!(call(e, &Call::new(method, params)), Some(Err(Error::Failed(_) | Error::BadParams(_))))
    }

    #[test]
    fn materials_are_added_edited_and_textured_without_a_dialog() {
        let mut e = editor();
        assert_eq!(json_of(&mut e, "model.materials", Value::Null)["materials"], json!([]));
        let id = json_of(&mut e, "materials.add", json!({ "name": "Chêne", "kind": "sheet" }))["material"].as_u64().unwrap();
        let listed = &json_of(&mut e, "model.materials", Value::Null)["materials"][0];
        assert_eq!(
            (&listed["id"], &listed["name"], &listed["family"], &listed["kind"], &listed["color"], &listed["texture"]),
            (&json!(id), &json!("Chêne"), &json!("material"), &json!("sheet"), &json!(Material::NEW_COLOR), &Value::Null)
        );
        assert!(failed(&mut e, "materials.add", json!({ "name": " " })));

        // Several fields, one undo.
        let before = e.history().revision();
        json_of(&mut e, "materials.edit", json!({ "material": id, "name": "Chêne clair", "color": [200, 170, 120], "url": "https://x" }));
        assert_eq!(e.history().revision(), before + 1);
        e.undo();
        assert_eq!(e.document().material(Id(id)).unwrap().name, "Chêne");
        json_of(&mut e, "materials.edit", json!({ "material": id, "kind": "solid" }));
        assert!(failed(&mut e, "materials.edit", json!({ "material": id, "kind": "veneer" })), "another family");
        assert!(failed(&mut e, "materials.edit", json!({ "material": id })), "nothing to change");
        assert!(failed(&mut e, "materials.edit", json!({ "material": 999, "name": "x" })));

        // A texture from base64: 600 mm wide, its height the image's, its colour the mean.
        let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, png(64, 32));
        json_of(&mut e, "materials.edit", json!({ "material": id, "texture": { "data": data } }));
        let m = e.document().material(Id(id)).unwrap().clone();
        assert_eq!((m.texture().unwrap().size, m.color), ([600.0, 300.0], [188, 188, 188]));
        assert!(failed(&mut e, "materials.edit", json!({ "material": id, "color": [1, 2, 3] })), "colour locked by the image");
        // Its size and rotation alone, the image kept.
        let image = m.texture().unwrap().image.clone();
        json_of(&mut e, "materials.edit", json!({ "material": id, "texture": { "size": [1000, 250], "rotation_deg": 90 } }));
        let t = e.document().material(Id(id)).unwrap().texture().unwrap().clone();
        assert_eq!((&t.image, t.size), (&image, [1000.0, 250.0]));
        assert!((t.rotation - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        // From a file: an absolute path only.
        let file = std::env::temp_dir().join(format!("skraft-control-texture-{}.png", std::process::id()));
        std::fs::write(&file, png(32, 32)).unwrap();
        json_of(&mut e, "materials.edit", json!({ "material": id, "texture": { "path": file } }));
        assert_ne!(e.document().material(Id(id)).unwrap().texture().unwrap().image, t.image);
        assert!(failed(&mut e, "materials.edit", json!({ "material": id, "texture": { "path": "oak.png" } })));
        let _ = std::fs::remove_file(&file);
        assert!(failed(&mut e, "materials.edit", json!({ "material": id, "texture": { "data": "bm90IGFuIGltYWdl" } })), "not an image");
        // Taken off, and coloured in the same call.
        json_of(&mut e, "materials.edit", json!({ "material": id, "texture": null, "color": [1, 2, 3] }));
        let m = e.document().material(Id(id)).unwrap();
        assert_eq!((m.texture(), m.color), (None, [1, 2, 3]));

        // Chosen for « Peindre », then « Aucune ».
        assert_eq!(json_of(&mut e, "materials.choose", json!({ "material": id }))["chosen"], json!(id));
        assert_eq!(e.paint_material(), Some(Id(id)));
        assert!(failed(&mut e, "materials.choose", json!({ "material": 999 })));
        json_of(&mut e, "materials.choose", json!({}));
        assert_eq!(e.paint_material(), None);

        // Nothing refers to it: purged; then nothing to purge.
        json_of(&mut e, "materials.purge", Value::Null);
        assert_eq!(json_of(&mut e, "model.materials", Value::Null)["materials"], json!([]));
        assert!(failed(&mut e, "materials.purge", Value::Null));
        let other = json_of(&mut e, "materials.add", json!({ "name": "Noyer", "kind": "coat" }))["material"].as_u64().unwrap();
        assert_eq!(json_of(&mut e, "model.materials", Value::Null)["materials"][0]["family"], "finish");
        json_of(&mut e, "materials.delete", json!({ "material": other }));
        assert!(failed(&mut e, "materials.delete", json!({ "material": other })));
    }
}
