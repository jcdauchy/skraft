//! « Cheviller » (docs/tools/peg.md): an assembly pegged, typically a tenon in its mortise. A
//! line goes into the wood from the point clicked, square to the face; every part it crosses
//! without a break is drilled, and a peg standing out on both sides is placed, a part of its own
//! bought in. The holes are machinings of each part, the peg's shape kept on them
//! ([`PegRecipe`]), so that both are taken away together.

use glam::{DAffine3, DMat3, DVec2, DVec3};
use serde::{Deserialize, Serialize};
use skraft_i18n::t;
use skraft_kernel::Primitive;
use skraft_kernel::profile::Corner;
use skraft_kernel::topo::PlanarFace;

use super::faces::face_at;
use super::follow::{Carried, Follow};
use crate::document::{Body, BodyDef, ComponentKind, Document, EntityPath, Id, Occurrence, Part, Sign, Source};
use crate::ops::{Operation, Outcome, Scope, Solver};
use crate::{Error, Props, Refusal, Result};

/// How far a point may lie from a face and be on it (mm).
const TOUCH: f64 = 0.01;
/// The widest gap the line crosses from one part to the next (mm): a mortise's clearance.
const GAP: f64 = 2.0;
/// How far a hole goes past the faces it goes through (mm).
const PAST: f64 = 0.5;

/// A peg's section.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PegShape {
    /// A square as wide as the hole: its corners bite into the wood.
    #[default]
    Square,
    Round,
    Hexagon,
    Octagon,
}

impl PegShape {
    fn sides(self) -> Option<u32> {
        match self {
            PegShape::Square => Some(4),
            PegShape::Hexagon => Some(6),
            PegShape::Octagon => Some(8),
            PegShape::Round => None,
        }
    }
}

/// What a peg is made of: the box's settings. Lengths in mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PegSpec {
    /// The hole's diameter; the peg's width across its flats.
    pub diameter: f64,
    /// How far the peg stands out of the wood at each end.
    pub protrusion: f64,
    pub shape: PegShape,
    /// The far end's size, the head's being 1.
    pub taper: f64,
}

impl Default for PegSpec {
    fn default() -> Self {
        PegSpec { diameter: 5.0, protrusion: 2.0, shape: PegShape::Square, taper: 0.9 }
    }
}

impl PegSpec {
    pub fn is_valid(&self) -> bool {
        let finite = self.diameter.is_finite() && self.protrusion.is_finite() && self.taper.is_finite();
        finite && self.diameter > 0.0 && self.protrusion >= 0.0 && self.taper > 0.2 && self.taper <= 1.0
    }
}

/// On the holes of a peg and on the peg itself: what was placed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PegRecipe {
    pub spec: PegSpec,
    /// The peg's length.
    pub length: f64,
    /// On a hole: the peg's occurrence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peg: Option<Id>,
}

/// Why nothing can be pegged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PegFault {
    /// No face of a part at the point.
    NoFace,
    /// The line crosses one part alone: no assembly.
    NoAssembly,
    /// A diameter, a protrusion or a taper out of range.
    Size,
    /// Not a peg.
    NotAPeg,
}

/// A hole to drill: its part, its place in the part's axes, how long, where it lies in the
/// leading hole's axes, the pairs of occurrences (leading, this part's) placed so.
struct Hole {
    part: Id,
    at: DAffine3,
    span: f64,
    offset: DAffine3,
    pairs: Vec<[Id; 2]>,
}

/// A part the line meets: where it lies, itself, the stretches of the line inside it.
type Crossed = (Vec<Id>, Id, Vec<(f64, f64)>);
/// A part drilled: where it lies, itself, and how far along the line its wood goes.
pub type Drilled = (Vec<Id>, Id, f64, f64);

/// Where a peg goes: what it crosses, from the face clicked.
#[derive(Clone, Debug)]
pub struct PegLine {
    /// The point on the face (world), and the way into the wood.
    pub at: DVec3,
    pub into: DVec3,
    /// The face's long side (world): the square peg's sides follow it.
    pub side: DVec3,
    /// How far the wood goes along the line.
    pub reach: f64,
    /// Each part drilled.
    pub drilled: Vec<Drilled>,
}

fn fault(f: PegFault) -> Error {
    Error::Invalid(Refusal::Peg(f))
}

/// Is `q`, in the plane of the face whose normal is `n`, inside it: a ray from it crosses its
/// edges an odd number of times.
fn inside(f: &PlanarFace, n: DVec3, q: DVec3) -> bool {
    let x = n.any_orthonormal_vector();
    let y = n.cross(x);
    let flat = |p: DVec3| DVec2::new((p - q).dot(x), (p - q).dot(y));
    let mut crossings = 0;
    for (a, b) in &f.edges {
        let (a, b) = (flat(*a), flat(*b));
        // A ray a hair off the axis: through no vertex of a rectangle.
        let tilt = 1.234e-4;
        if (a.y - tilt * a.x > 0.0) != (b.y - tilt * b.x > 0.0) {
            let t = (a.y - tilt * a.x) / ((a.y - tilt * a.x) - (b.y - tilt * b.x));
            if a.x + t * (b.x - a.x) > 0.0 {
                crossings += 1;
            }
        }
    }
    crossings % 2 == 1
}

/// The stretches of the line `o + s·d` (a part's axes) lying in the part, by its planar faces.
fn stretches(faces: &[PlanarFace], o: DVec3, d: DVec3) -> Vec<(f64, f64)> {
    let mut hits: Vec<f64> = faces
        .iter()
        .filter_map(|f| {
            let p0 = *f.points.first()?;
            let across = d.dot(f.normal);
            if across.abs() < 1e-6 {
                return None;
            }
            let s = (p0 - o).dot(f.normal) / across;
            inside(f, f.normal, o + d * s).then_some(s)
        })
        .collect();
    hits.sort_by(f64::total_cmp);
    hits.dedup_by(|a, b| (*a - *b).abs() < TOUCH);
    hits.chunks_exact(2).map(|c| (c[0], c[1])).collect()
}

/// The peg's outline, `sides` sides, `width` across its flats, its X along a side.
fn polygon(sides: u32, width: f64) -> Vec<Corner> {
    let half = std::f64::consts::PI / f64::from(sides);
    let r = width / 2.0 / half.cos();
    (0..sides)
        .map(|k| {
            let a = half * (2.0 * f64::from(k) + 1.0) - std::f64::consts::FRAC_PI_2;
            Corner::new(DVec2::new(r * a.cos(), r * a.sin()))
        })
        .collect()
}

impl Document {
    /// What a peg put in at `at` (world) would cross: `into` the way into the wood, else
    /// square to the face at the point.
    pub fn peg_line(&self, at: DVec3, into: Option<DVec3>) -> Result<PegLine> {
        let placed = self.placed_under(self.root());
        // The face clicked: its long side orients the peg.
        let mut face = None;
        for p in &placed {
            let part = self.part(p.part)?;
            let t = p.t.inverse();
            let local = t.transform_point3(at);
            let faces = part.shape().planar_faces();
            if let Some(rect) = face_at(&faces, &part.shape().vertex_points(), local) {
                let n = p.t.transform_vector3(rect.n).normalize_or_zero();
                // Of the faces at the point, the one looking against the way in.
                if into.is_none_or(|d| n.dot(d) < -0.5) {
                    face = Some((-n, p.t.transform_vector3(rect.u).normalize_or_zero()));
                    break;
                }
            }
        }
        let (along, side) = face.ok_or(fault(PegFault::NoFace))?;
        let into = into.map_or(along, |d| d.normalize_or_zero());

        let mut found: Vec<Crossed> = Vec::new();
        for p in &placed {
            let part = self.part(p.part)?;
            let t = p.t.inverse();
            let (o, d) = (t.transform_point3(at), t.transform_vector3(into));
            let inside = stretches(&part.shape().planar_faces(), o, d);
            if !inside.is_empty() {
                found.push((p.path.clone(), p.part, inside));
            }
        }
        // The wood met without a break from the face.
        let mut all: Vec<(f64, f64)> = found.iter().flat_map(|(_, _, s)| s.iter().copied()).filter(|(_, e)| *e > TOUCH).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut reach = 0.0;
        for (from, to) in all {
            if from > reach + GAP {
                break;
            }
            reach = f64::max(reach, to);
        }
        let drilled: Vec<Drilled> = found
            .into_iter()
            .filter_map(|(path, part, s)| {
                let within: Vec<&(f64, f64)> = s.iter().filter(|(from, to)| *to > TOUCH && *from < reach - TOUCH).collect();
                let low = within.iter().map(|w| w.0).fold(f64::INFINITY, f64::min);
                let high = within.iter().map(|w| w.1).fold(f64::NEG_INFINITY, f64::max);
                (!within.is_empty()).then_some((path, part, low.max(0.0), high))
            })
            .collect();
        if drilled.len() < 2 {
            return Err(fault(PegFault::NoAssembly));
        }
        Ok(PegLine { at, into, side, reach, drilled })
    }

    /// The recipe of the peg `path` leads to: none when it is no peg.
    pub fn peg_of(&self, path: &[Id]) -> Option<PegRecipe> {
        let (id, _) = self.through(self.root(), path).ok()?;
        let part = self.part(id).ok()?;
        part.bodies.iter().find_map(|b| part.def_of(b).peg.filter(|r| r.peg.is_none()))
    }

    /// Where the peg `path` leads to was put in (world): the point on the face, the way into
    /// the wood, its settings.
    pub fn peg_place(&self, path: &[Id]) -> Option<(DVec3, DVec3, PegSpec)> {
        let recipe = self.peg_of(path)?;
        let (_, t) = self.through(self.root(), path).ok()?;
        let into = t.transform_vector3(DVec3::Z).normalize_or_zero();
        Some((t.translation + into * recipe.spec.protrusion, into, recipe.spec))
    }

    /// [`Operation::Peg`].
    pub(crate) fn peg(&mut self, at: DVec3, into: DVec3, spec: &PegSpec, solver: &mut dyn Solver) -> Result<Outcome> {
        if !spec.is_valid() {
            return Err(fault(PegFault::Size));
        }
        let line = self.peg_line(at, Some(into))?;
        let (d, side) = (line.into, line.side);
        let x = (side - d * side.dot(d)).normalize_or_zero();
        let x = if x == DVec3::ZERO { d.any_orthonormal_vector() } else { x };
        let frame = |origin: DVec3| DAffine3::from_mat3_translation(DMat3::from_cols(x, d.cross(x), d), origin);
        let length = line.reach + 2.0 * spec.protrusion;
        let recipe = PegRecipe { spec: *spec, length, peg: None };

        // The peg: one part for those alike.
        let same = |r: PegRecipe| r.peg.is_none() && r.spec == *spec && (r.length - length).abs() < 1e-6;
        let existing = self.components.iter().find_map(|(id, c)| match &c.kind {
            ComponentKind::Part(p) if p.bodies.iter().any(|b| p.def_of(b).peg.is_some_and(same)) => Some(*id),
            _ => None,
        });
        let occurrence = self.fresh_id();
        let new = existing.is_none();
        let component = match existing {
            Some(c) => c,
            None => {
                let r = spec.diameter / 2.0;
                let primitive = match spec.shape.sides() {
                    Some(n) => Primitive::Prism { origin: DVec3::ZERO, profile: polygon(n, spec.diameter), height: length },
                    None if spec.taper < 1.0 => {
                        Primitive::Cone { origin: DVec3::ZERO, base_radius: r, top_radius: r * spec.taper, height: length }
                    }
                    None => Primitive::Cylinder { origin: DVec3::ZERO, radius: r, height: length },
                };
                let solid = solver.primitive(&primitive)?;
                let def =
                    BodyDef { profile: crate::BodyProfile::of(&primitive), peg: Some(recipe), ..BodyDef::new(self.fresh_id(), solid) };
                let body = Body::new(self.fresh_id(), def.id, Sign::Positive, DAffine3::IDENTITY);
                let part = Part::of_body(def, body);
                let id = self.insert_component(&t!("default_name.peg"), false, ComponentKind::Part(part));
                self.component_mut(id)?.source = Source::Bought;
                id
            }
        };
        let root = self.root();
        self.module_mut(root)?.occurrences_mut().push(Occurrence {
            key: None,
            id: occurrence,
            name: String::new(),
            component,
            transform: frame(at - d * spec.protrusion),
            hidden: false,
            props: Props::default(),
        });
        // A tapered polygon: its sides leaned from its head.
        if new
            && spec.taper < 1.0
            && let Some(n) = spec.shape.sides()
        {
            let apothem = spec.diameter / 2.0;
            let angle = (apothem * (1.0 - spec.taper) / length).atan().to_degrees();
            let mut picks = vec![DVec3::ZERO];
            picks.extend((0..n).map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / f64::from(n) - std::f64::consts::FRAC_PI_2;
                DVec3::new(apothem * a.cos(), apothem * a.sin(), length / 2.0)
            }));
            let body = self.part(component)?.bodies.first().map(|b| b.id).ok_or(Error::NotFound(component))?;
            let target = EntityPath::root(occurrence);
            let taper = Operation::Taper { target, bodies: vec![body], angle, pull: DVec3::Z, picks, scope: Scope::All };
            self.apply_in_place(&taper, solver)?;
            // The part's body is now the taper's node: it says it is a peg, as its blank did.
            let part = self.part_mut(component)?;
            if let Some(def) = part.bodies.first().map(|b| b.def)
                && let Some(def) = part.defs.iter_mut().find(|d| d.id == def)
            {
                def.peg = Some(recipe);
            }
        }

        // The holes: one machining per part and place along the line. The part the peg goes
        // into leads: its hole carries the peg, the others' go on lying in line with it.
        let lead = line.drilled.iter().min_by(|a, b| a.2.total_cmp(&b.2)).ok_or(fault(PegFault::NoAssembly))?.clone();
        let lead_id = *lead.0.last().ok_or(fault(PegFault::NoAssembly))?;
        let mut holes: Vec<Hole> = Vec::new();
        let mut lead_world = DAffine3::IDENTITY;
        let first = std::iter::once(&lead).chain(line.drilled.iter().filter(|d| d.0 != lead.0));
        for (path, part, low, high) in first {
            let (_, t) = self.through(root, path)?;
            let drill = Primitive::Cylinder { origin: DVec3::ZERO, radius: spec.diameter / 2.0, height: high - low + 2.0 * PAST };
            let shift = DAffine3::from_translation(drill.at_origin().1);
            let world = frame(at + d * (low - PAST)) * shift;
            let into_part = t.inverse() * frame(at + d * (low - PAST));
            let span = high - low + 2.0 * PAST;
            let id = *path.last().ok_or(fault(PegFault::NoAssembly))?;
            if holes.is_empty() {
                lead_world = world;
            }
            match holes.iter_mut().find(|h| h.part == *part && h.at.abs_diff_eq(into_part, 1e-6) && (h.span - span).abs() < 1e-6) {
                Some(h) => h.pairs.push([lead_id, id]),
                None => {
                    holes.push(Hole { part: *part, at: into_part, span, offset: lead_world.inverse() * world, pairs: vec![[lead_id, id]] })
                }
            }
        }
        let key = self.fresh_id();
        let peg_world = frame(at - d * spec.protrusion);
        let carried = vec![Carried { lead: lead_id, element: occurrence, offset: lead_world.inverse() * peg_world }];
        let mut made = Vec::new();
        let mut parts: Vec<Id> = holes.iter().map(|h| h.part).collect();
        parts.sort();
        parts.dedup();
        for part in parts {
            let mut ids = Vec::new();
            for (k, hole) in holes.iter().enumerate().filter(|(_, h)| h.part == part) {
                let drill = Primitive::Cylinder { origin: DVec3::ZERO, radius: spec.diameter / 2.0, height: hole.span };
                let (local, shift) = drill.at_origin();
                let solid = solver.primitive(&local)?;
                let recipe = PegRecipe { peg: Some(occurrence), ..recipe };
                let follow = match k {
                    0 => Follow::Lead { key, index: 0, carried: carried.clone() },
                    _ => Follow::Led { key, index: 0, offset: hole.offset, pairs: hole.pairs.clone() },
                };
                let def = BodyDef {
                    profile: crate::BodyProfile::of(&local),
                    peg: Some(recipe),
                    follow: Some(follow),
                    ..BodyDef::new(self.fresh_id(), solid)
                };
                let body = Body::new(self.fresh_id(), def.id, Sign::Negative, hole.at * DAffine3::from_translation(shift));
                ids.push(body.id);
                let p = self.part_mut(part)?;
                p.defs.push(def);
                p.bodies.push(body);
            }
            self.recompute(part, Some(&ids), solver)?;
            made.extend(ids);
        }
        Ok(Outcome { created: vec![occurrence], bodies: made, ..Outcome::default() })
    }

    /// [`Operation::RemovePeg`]: the peg's occurrence and its holes.
    pub(crate) fn remove_peg(&mut self, peg: &[Id], solver: &mut dyn Solver) -> Result<Outcome> {
        if self.peg_of(peg).is_none() {
            return Err(fault(PegFault::NotAPeg));
        }
        let (occurrence, above) = peg.split_last().ok_or(fault(PegFault::NotAPeg))?;
        let holds = |p: &Part| p.bodies.iter().any(|b| p.def_of(b).peg.is_some_and(|r| r.peg == Some(*occurrence)));
        let drilled: Vec<Id> = self
            .components
            .iter()
            .filter_map(|(id, c)| match &c.kind {
                ComponentKind::Part(p) if holds(p) => Some(*id),
                _ => None,
            })
            .collect();
        for part in drilled {
            let p = self.part_mut(part)?;
            let gone: Vec<Id> =
                p.bodies.iter().filter(|b| p.def_of(b).peg.is_some_and(|r| r.peg == Some(*occurrence))).map(|b| b.id).collect();
            p.bodies.retain(|b| !gone.contains(&b.id));
            p.drop_unused_defs();
            self.recompute(part, None, solver)?;
        }
        let mut at = self.root();
        for id in above {
            at = self.module(at)?.occurrence(*id).ok_or(Error::NotFound(*id))?.component;
        }
        let component = self.module(at)?.occurrence(*occurrence).ok_or(Error::NotFound(*occurrence))?.component;
        self.module_mut(at)?.occurrences_mut().retain(|o| o.id != *occurrence);
        if !self.counts_in_model().contains_key(&component) {
            self.components.remove(&component);
        }
        Ok(Outcome::default())
    }
}
