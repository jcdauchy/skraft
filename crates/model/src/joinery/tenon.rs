//! « Tenon et mortaise » (docs/tools/tenon-mortise.md): tenons on the end of one part, as
//! positive bodies of it, and the mortises they cut in the part it touches, by a link
//! (docs/model/bodies.md#links); or one of the two alone. Nothing new in the kernel: prisms, and
//! « Empreindre ». Each body keeps what it was made from ([`TenonRecipe`]), so the joint is
//! changed, or taken away, through the same box.

use std::collections::BTreeSet;

use glam::{DAffine3, DVec2, DVec3};
use serde::{Deserialize, Serialize};
use skraft_kernel::Primitive;
use skraft_kernel::profile::Corner;
use skraft_kernel::topo::PlanarFace;

use super::Apart;
use super::faces::{Box2, covered, extent, face_at, holds, met, outward, placed_faces, rectangle_axes};
use crate::document::{Body, BodyDef, BodySource, Document, Id, Part, Sign};
use crate::links::imprints::ImprintPair;
use crate::ops::{Outcome, Solver};
use crate::{Error, Refusal, Result};

/// How far two faces may lie apart and touch (mm).
const TOUCH: f64 = 0.01;
/// How far two lengths or two places may differ and be one (mm).
const SAME: f64 = 1e-6;
/// The most tenons side by side.
pub const MAX_TENONS: u32 = 20;

/// The section of a tenon's ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TenonShape {
    /// A rectangle.
    #[default]
    Straight,
    /// Its narrow sides half circles, as a router leaves them.
    Round,
}

/// Which way a tenon goes out of its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TenonDirection {
    /// Square to the end.
    #[default]
    Square,
    /// Along the part's side edges: an end cut aslant.
    Along,
}

/// What a tenon and its mortise are made of: the box's settings. Lengths in mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TenonSpec {
    pub shape: TenonShape,
    pub direction: TenonDirection,
    /// A third of the wood's thickness, centred: `offset` and `thickness` then left aside.
    pub third: bool,
    /// From the reference face to the tenon (« Arasement »).
    pub offset: f64,
    /// The tenon's thickness.
    pub thickness: f64,
    /// How far it stands out of the end, square to it; a mortise alone, its depth.
    pub length: f64,
    /// From one edge of the end to the first tenon; a mortise alone, from the corner clicked.
    pub shoulder1: f64,
    /// From the last tenon to the other edge.
    pub shoulder2: f64,
    /// How far the haunch stands out over the first shoulder (« Renfort 1 »); 0: none.
    pub haunch1: f64,
    /// Over the second shoulder.
    pub haunch2: f64,
    /// How many side by side, of one width.
    pub count: u32,
    /// Between two of them.
    pub spacing: f64,
    /// A mortise alone: its length across the face.
    pub run: f64,
    /// The mortise's clearance on each cheek (« Jeu des joues »).
    pub clearance: f64,
    /// How much deeper than the tenon the mortise goes (« Vide au fond »).
    pub gap: f64,
}

impl Default for TenonSpec {
    fn default() -> Self {
        TenonSpec {
            shape: TenonShape::Straight,
            direction: TenonDirection::Square,
            third: false,
            offset: 8.0,
            thickness: 8.0,
            length: 30.0,
            shoulder1: 10.0,
            shoulder2: 10.0,
            haunch1: 0.0,
            haunch2: 0.0,
            count: 1,
            spacing: 20.0,
            run: 40.0,
            clearance: 0.0,
            gap: 2.0,
        }
    }
}

/// What is made, and where: paths of occurrences from the model, points in the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "make", rename_all = "snake_case")]
pub enum TenonTarget {
    /// Tenons on the end of `tenon` that touches `mortise`, and their mortises there.
    Both { tenon: Vec<Id>, mortise: Vec<Id> },
    /// Tenons alone, on the end of `part` at `at`.
    Tenon { part: Vec<Id>, at: DVec3 },
    /// Mortises alone, in the face of `part` at `at`, measured from its nearest corner.
    Mortise { part: Vec<Id>, at: DVec3 },
}

/// Why a joint cannot be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TenonFault {
    /// The two are one occurrence.
    SamePart,
    /// No end of the first part lies on a face of the second: how far apart they are, when they
    /// are.
    NoContact(Option<Apart>),
    /// No face of the part at the point.
    NoFace,
    /// The end touching is no rectangle.
    EndNotRectangular,
    /// A length that is no number, or not above zero where it must be.
    Size,
    /// The offset and the thickness go past the wood.
    Thickness,
    /// The shoulders and the spacing leave no width.
    Width,
    /// A round tenon narrower than it is thick.
    Round,
    /// A round tenon haunched.
    RoundOnly,
    /// A haunch longer than the tenon.
    Haunch,
    /// « Along » on a part whose side edges are not parallel.
    Sides,
    /// No tenon, or more than [`MAX_TENONS`].
    Count,
    /// Nothing there to take away.
    Nothing,
}

/// Which body of a joint a recipe is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TenonRole {
    #[default]
    Tenon,
    Mortise,
}

/// The definition of a body of a joint: what it was made from.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TenonRecipe {
    pub spec: TenonSpec,
    #[serde(default)]
    pub role: TenonRole,
    /// The end's rectangle, when it is one, in its body's axes: X across the width, Y across the
    /// thickness, Z out of the wood, the origin at the corner the offset and the first shoulder
    /// start from. A tenon square to the end stands on it.
    #[serde(default)]
    pub square: Option<DAffine3>,
    /// The part's section at that end, when its sides are parallel: X and Y across the section
    /// (square to the sides), Z the end's normal, the origin on the end; and the way the sides
    /// go out. A tenon along the sides stands on it.
    #[serde(default)]
    pub along: Option<(DAffine3, DVec3)>,
}

/// Where a joint is measured: across the width and the thickness from a corner, on the end's
/// plane, going out along `axis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TenonFace {
    /// The corner the offset and the first shoulder are measured from, on the end.
    pub origin: DVec3,
    /// Across the width.
    pub u: DVec3,
    /// Across the thickness.
    pub v: DVec3,
    /// Out of the end, square to it.
    pub n: DVec3,
    /// The way a tenon goes: `n`, or along the part's sides on an end cut aslant (`u` and `v`
    /// are then square to it, not in the end's plane).
    pub axis: DVec3,
    pub width: f64,
    pub thickness: f64,
}

impl TenonFace {
    fn affine(&self) -> DAffine3 {
        DAffine3::from_cols(self.u, self.v, self.n, self.origin)
    }

    /// The face read back from its frame `at` and `axis`, sized anew.
    fn of(at: DAffine3, axis: Option<DVec3>, width: f64, thickness: f64) -> TenonFace {
        let n = at.matrix3.z_axis;
        TenonFace { origin: at.translation, u: at.matrix3.x_axis, v: at.matrix3.y_axis, n, axis: axis.unwrap_or(n), width, thickness }
    }

    fn rect(&self) -> Box2 {
        Box2 { origin: self.origin, u: self.u, v: self.v, n: self.n, width: self.width, height: self.thickness, exact: true }
    }

    /// Does a tenon go out aslant from the end?
    pub fn is_aslant(&self) -> bool {
        self.axis.dot(self.n) < 1.0 - 1e-9
    }

    /// How far along `axis` from `u`, `v` at (`x`, `y`) the end's plane lies.
    fn lift(&self, x: f64, y: f64) -> f64 {
        -(x * self.u.dot(self.n) + y * self.v.dot(self.n)) / self.axis.dot(self.n)
    }

    /// The offset and the thickness `spec` gives on this face.
    pub fn section(&self, spec: &TenonSpec) -> (f64, f64) {
        if spec.third { (self.thickness / 3.0, self.thickness / 3.0) } else { (spec.offset, spec.thickness) }
    }

    /// The width of each tenon `spec` gives on this end.
    pub fn tenon_width(&self, spec: &TenonSpec) -> f64 {
        let gaps = f64::from(spec.count.saturating_sub(1)) * spec.spacing;
        (self.width - spec.shoulder1 - spec.shoulder2 - gaps) / f64::from(spec.count.max(1))
    }

    /// The rectangles `spec` makes on this face: each tenon's (or, `role` a mortise's, each
    /// mortise's), `(low, high)` across the width and the thickness.
    pub fn rectangles(&self, spec: &TenonSpec, role: TenonRole) -> std::result::Result<Vec<(DVec2, DVec2)>, TenonFault> {
        let lengths = [
            spec.offset,
            spec.thickness,
            spec.length,
            spec.shoulder1,
            spec.shoulder2,
            spec.haunch1,
            spec.haunch2,
            spec.spacing,
            spec.run,
            spec.clearance,
            spec.gap,
        ];
        if !lengths.iter().all(|x| x.is_finite()) {
            return Err(TenonFault::Size);
        }
        if spec.count < 1 || spec.count > MAX_TENONS {
            return Err(TenonFault::Count);
        }
        let (offset, thickness) = self.section(spec);
        if thickness <= SAME || spec.length <= SAME || offset < 0.0 || spec.shoulder1 < 0.0 || spec.spacing < 0.0 {
            return Err(TenonFault::Size);
        }
        if offset + thickness > self.thickness + SAME {
            return Err(TenonFault::Thickness);
        }
        let width = match role {
            TenonRole::Tenon => {
                if spec.shoulder2 < 0.0 || spec.haunch1 < 0.0 || spec.haunch2 < 0.0 {
                    return Err(TenonFault::Size);
                }
                if spec.shape == TenonShape::Round && (spec.haunch1 > 0.0 || spec.haunch2 > 0.0) {
                    return Err(TenonFault::RoundOnly);
                }
                if spec.haunch1.max(spec.haunch2) > spec.length + SAME {
                    return Err(TenonFault::Haunch);
                }
                let width = self.tenon_width(spec);
                if width <= SAME {
                    return Err(TenonFault::Width);
                }
                width
            }
            TenonRole::Mortise => {
                let all = f64::from(spec.count) * spec.run + f64::from(spec.count - 1) * spec.spacing;
                if spec.run <= SAME {
                    return Err(TenonFault::Size);
                }
                if spec.shoulder1 + all > self.width + SAME {
                    return Err(TenonFault::Width);
                }
                spec.run
            }
        };
        if spec.shape == TenonShape::Round && width < thickness - SAME {
            return Err(TenonFault::Round);
        }
        Ok((0..spec.count)
            .map(|k| {
                let low = DVec2::new(spec.shoulder1 + f64::from(k) * (width + spec.spacing), offset);
                (low, low + DVec2::new(width, thickness))
            })
            .collect())
    }

    /// The outline of the `k`-th of the tenons across the width and out of the end: its
    /// haunches (the first tenon's over the first shoulder, the last one's over the second).
    pub fn tenon_outline(&self, spec: &TenonSpec, k: usize, (low, high): (DVec2, DVec2)) -> Vec<DVec2> {
        let (a0, a1, l) = (low.x, high.x, spec.length);
        let (h1, h2) = self.haunches(spec, k);
        let mut out = Vec::new();
        if h1 > SAME {
            out.extend([DVec2::new(0.0, 0.0), DVec2::new(0.0, h1), DVec2::new(a0, h1)]);
        } else {
            out.push(DVec2::new(a0, 0.0));
        }
        out.extend([DVec2::new(a0, l), DVec2::new(a1, l)]);
        if h2 > SAME {
            out.extend([DVec2::new(a1, h2), DVec2::new(self.width, h2), DVec2::new(self.width, 0.0)]);
        } else {
            out.push(DVec2::new(a1, 0.0));
        }
        // A haunch as long as the tenon leaves corners on one another.
        out.dedup_by(|a, b| a.distance_squared(*b) < SAME);
        out
    }

    /// The haunches on the `k`-th tenon: the first one's over the first shoulder, the last
    /// one's over the second.
    fn haunches(&self, spec: &TenonSpec, k: usize) -> (f64, f64) {
        let h1 = if k == 0 && spec.shoulder1 > SAME { spec.haunch1 } else { 0.0 };
        let h2 = if k + 1 == spec.count as usize && spec.shoulder2 > SAME { spec.haunch2 } else { 0.0 };
        (h1, h2)
    }
}

/// The outline of the section in `(low, high)` of the face, in the axes of its prism, whose Y
/// runs along the face's `v` or against it (`side`: 1 or -1).
fn section((low, high): (DVec2, DVec2), shape: TenonShape, side: f64) -> Vec<Corner> {
    let corner = |a: f64, b: f64, bulge: f64| Corner::arc(DVec2::new(a, side * b), side * bulge);
    let (a0, b0, a1, b1) = (low.x, low.y, high.x, high.y);
    match shape {
        TenonShape::Straight => vec![corner(a0, b0, 0.0), corner(a1, b0, 0.0), corner(a1, b1, 0.0), corner(a0, b1, 0.0)],
        TenonShape::Round => {
            let r = (b1 - b0) / 2.0;
            if a1 - a0 - 2.0 * r <= SAME {
                // As wide as thick: a dowel.
                vec![corner(a0 + r, b0, 1.0), corner(a0 + r, b1, 1.0)]
            } else {
                vec![corner(a0 + r, b0, 0.0), corner(a1 - r, b0, 1.0), corner(a1 - r, b1, 0.0), corner(a0 + r, b1, 1.0)]
            }
        }
    }
}

/// A prism, placed in its part's axes.
struct Prism {
    profile: Vec<Corner>,
    height: f64,
    axes: DAffine3,
}

/// A body to make: a prism; or, on an end cut aslant, pieces, each a prism along the sides kept
/// between two planes parallel to the end.
enum Made {
    Prism(Prism),
    Aslant(Vec<(Prism, Prism)>),
}

/// The piece of a tenon across `(x0, x1)` of the width and `(y0, y1)` of the thickness, `high`
/// out of an end cut aslant: a prism along the sides, and the slab keeping it.
fn piece(face: &TenonFace, shape: TenonShape, (x0, x1): (f64, f64), (y0, y1): (f64, f64), high: f64) -> (Prism, Prism) {
    let d = face.axis;
    let at = |x: f64, y: f64, h: f64| face.origin + face.u * x + face.v * y + d * (face.lift(x, y) + h / d.dot(face.n));
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    let lifts = corners.map(|(x, y)| face.lift(x, y));
    let from = lifts.iter().copied().fold(f64::INFINITY, f64::min) - 1.0;
    let to = lifts.iter().copied().fold(f64::NEG_INFINITY, f64::max) + high / d.dot(face.n) + 1.0;
    let y_axis = d.cross(face.u);
    let side = if y_axis.dot(face.v) < 0.0 { -1.0 } else { 1.0 };
    let bar = Prism {
        profile: section((DVec2::new(x0, y0), DVec2::new(x1, y1)), shape, side),
        height: to - from,
        axes: DAffine3::from_cols(face.u, y_axis, d, face.origin + d * from),
    };
    // The slab: from the end to `high` out of it, wide enough for the bar.
    let e1 = (face.u - face.n * face.u.dot(face.n)).normalize();
    let e2 = face.n.cross(e1);
    let reach: Vec<DVec2> = corners
        .iter()
        .flat_map(|&(x, y)| [at(x, y, 0.0), at(x, y, high)])
        .map(|p| DVec2::new((p - face.origin).dot(e1), (p - face.origin).dot(e2)))
        .collect();
    let low = reach.iter().fold(DVec2::INFINITY, |a, b| a.min(*b)) - DVec2::ONE;
    let top = reach.iter().fold(DVec2::NEG_INFINITY, |a, b| a.max(*b)) + DVec2::ONE;
    let slab = Prism {
        profile: section((low, top), TenonShape::Straight, 1.0),
        height: high,
        axes: DAffine3::from_cols(e1, e2, face.n, face.origin),
    };
    (bar, slab)
}

/// What `spec` makes on `face`.
fn prisms(face: &TenonFace, spec: &TenonSpec, role: TenonRole) -> std::result::Result<Vec<Made>, TenonFault> {
    let rects = face.rectangles(spec, role)?;
    // A prism whose profile lies on the face, pushed out of the wood, or into it (a mortise).
    let flat = |rect: (DVec2, DVec2), out: DVec3| {
        let y = out.cross(face.u);
        let side = if y.dot(face.v) < 0.0 { -1.0 } else { 1.0 };
        Made::Prism(Prism {
            profile: section(rect, spec.shape, side),
            height: spec.length,
            axes: DAffine3::from_cols(face.u, y, out, face.origin),
        })
    };
    if role == TenonRole::Mortise {
        return Ok(rects.into_iter().map(|r| flat(r, -face.n)).collect());
    }
    let haunched = spec.haunch1 > 0.0 || spec.haunch2 > 0.0;
    Ok(rects
        .into_iter()
        .enumerate()
        .map(|(k, rect)| {
            let (low, high) = rect;
            if face.is_aslant() {
                let across = (low.y, high.y);
                let (h1, h2) = face.haunches(spec, k);
                let mut pieces = vec![piece(face, spec.shape, (low.x, high.x), across, spec.length)];
                if h1 > SAME {
                    pieces.push(piece(face, TenonShape::Straight, (0.0, low.x), across, h1));
                }
                if h2 > SAME {
                    pieces.push(piece(face, TenonShape::Straight, (high.x, face.width), across, h2));
                }
                Made::Aslant(pieces)
            } else if haunched {
                // The outline across the width and out of the wood, pushed across the thickness.
                let z = face.u.cross(face.n);
                let start = if z.dot(face.v) < 0.0 { high.y } else { low.y };
                Made::Prism(Prism {
                    profile: face.tenon_outline(spec, k, rect).into_iter().map(Corner::new).collect(),
                    height: high.y - low.y,
                    axes: DAffine3::from_cols(face.u, face.n, z, face.origin + face.v * start),
                })
            } else {
                flat(rect, face.n)
            }
        })
        .collect())
}

/// A joint: where it goes, what is there already.
#[derive(Clone, Debug)]
pub struct TenonJoint {
    pub target: TenonTarget,
    /// The part with the face: the tenon's, or the one of a tenon or a mortise alone.
    pub part: Id,
    /// The part with the mortise, when both are made.
    pub other: Option<Id>,
    pub role: TenonRole,
    /// The end's rectangle, in the part's axes; where the end is none (cut aslant both ways),
    /// the section along its sides.
    pub face: TenonFace,
    /// Is the end a rectangle, a tenon square to it possible?
    pub square: bool,
    /// The section along the part's sides, when they are parallel.
    pub along: Option<TenonFace>,
    /// The settings of the joint already there, to change.
    pub current: Option<TenonSpec>,
    /// Copies of one of the two parts with no copy of the other placed alike: they show a tenon
    /// without a mortise, or a mortise without a tenon.
    pub lonely: bool,
    /// The bodies of the joint there, in the part.
    bodies: Vec<Id>,
    /// The machining of the other part, linked to this one.
    machining: Option<Id>,
    /// The copies placed as the two parts are, not linked yet.
    pairs: Vec<ImprintPair>,
}

impl TenonJoint {
    /// Is there a joint to take away?
    pub fn exists(&self) -> bool {
        !self.bodies.is_empty()
    }

    /// Is the end cut aslant, so that a tenon can go out of it two ways?
    pub fn is_aslant(&self) -> bool {
        self.along.is_some_and(|f| f.is_aslant())
    }

    /// Where `direction` measures the joint.
    pub fn frame(&self, direction: TenonDirection) -> std::result::Result<TenonFace, TenonFault> {
        match direction {
            TenonDirection::Square if self.square => Ok(self.face),
            TenonDirection::Square => Err(TenonFault::EndNotRectangular),
            TenonDirection::Along => self.along.ok_or(TenonFault::Sides),
        }
    }

    /// A joint on one face of one part.
    fn lone(target: &TenonTarget, part: Id, role: TenonRole, ends: Ends, current: Option<TenonSpec>, bodies: Vec<Id>) -> Self {
        let target = target.clone();
        let (face, square, along) = ends.parts();
        TenonJoint {
            target,
            part,
            other: None,
            role,
            face,
            square,
            along,
            current,
            lonely: false,
            bodies,
            machining: None,
            pairs: Vec::new(),
        }
    }
}

/// `prism` made: its solid in its own axes, where those lie, and the primitive.
fn build(prism: Prism, solver: &mut dyn Solver) -> Result<(std::sync::Arc<skraft_kernel::Solid>, DAffine3, Primitive)> {
    let primitive = Primitive::Prism { origin: DVec3::ZERO, profile: prism.profile, height: prism.height };
    let (local, at) = primitive.at_origin();
    let solid = solver.primitive(&local)?;
    Ok((solid, prism.axes * DAffine3::from_translation(at), local))
}

pub(crate) fn fault(f: TenonFault) -> Error {
    Error::Invalid(Refusal::Tenon(f))
}

/// The two ways a joint may be measured on an end.
#[derive(Clone, Copy, Debug)]
struct Ends {
    square: Option<TenonFace>,
    along: Option<TenonFace>,
}

impl Ends {
    /// The face told, whether it is the end's rectangle, the section along the sides.
    fn parts(self) -> (TenonFace, bool, Option<TenonFace>) {
        match (self.square, self.along) {
            (Some(face), along) => (face, true, along),
            (None, along) => (along.expect("one of the two"), false, along),
        }
    }

    fn of(square: Option<TenonFace>, along: Option<TenonFace>) -> Option<Ends> {
        (square.is_some() || along.is_some()).then_some(Ends { square, along })
    }
}

/// The part's section at the end `face` (out along `n`), when the side edges reaching its
/// corners are parallel and the section across them is a rectangle.
fn section_along(face: &PlanarFace, faces: &[PlanarFace], n: DVec3) -> Option<TenonFace> {
    if face.curved {
        return None;
    }
    let at = *face.points.first()?;
    let level = |p: DVec3| (p - at).dot(n);
    let mut axis: Option<DVec3> = None;
    for (a, b) in faces.iter().flat_map(|f| f.edges.iter().copied()) {
        let (on, off) = if level(a).abs() <= TOUCH { (a, b) } else { (b, a) };
        if level(on).abs() > TOUCH || level(off) >= -TOUCH || !face.points.iter().any(|p| p.distance(on) <= TOUCH) {
            continue;
        }
        let d = (on - off).normalize_or_zero();
        if axis.is_some_and(|f| f.dot(d) < 1.0 - 1e-9) {
            return None;
        }
        axis = Some(d);
    }
    let d = axis?;
    if d.dot(n) <= 0.1 {
        return None;
    }
    // The end seen along the sides: each point brought square to them.
    let flat = |p: DVec3| p - d * (p - at).dot(d);
    let seen = PlanarFace {
        normal: d,
        out: Some(d),
        points: face.points.iter().map(|p| flat(*p)).collect(),
        edges: face.edges.iter().map(|(a, b)| (flat(*a), flat(*b))).collect(),
        curved: false,
    };
    let rect = rectangle_axes(&seen, d).filter(|r| r.exact)?;
    let Box2 { origin, u, v, width, height, .. } = rect;
    // Its corner back on the end's plane.
    let origin = origin - d * ((origin - at).dot(n) / d.dot(n));
    let d = if d.dot(n) > 1.0 - 1e-9 { n } else { d };
    Some(TenonFace { origin, u, v, n, axis: d, width, thickness: height })
}

/// The ways a joint may be measured on the end `face` of the part (out along `n`).
fn ends_of(face: &PlanarFace, faces: &[PlanarFace], n: DVec3) -> Option<Ends> {
    let square = rectangle_axes(face, n).filter(|r| r.exact).map(|r| TenonFace {
        origin: r.origin,
        u: r.u,
        v: r.v,
        n: r.n,
        axis: r.n,
        width: r.width,
        thickness: r.height,
    });
    Ends::of(square, section_along(face, faces, n))
}

/// What the face `face` covers of a face of the other part lying against it: in its plane,
/// looking the other way (`faces`, `points`: the other's, in the same axes).
fn contact(face: &Box2, faces: &[PlanarFace], points: &[DVec3]) -> f64 {
    faces
        .iter()
        .filter(|f| f.points.first().is_some_and(|p| (*p - face.origin).dot(face.n).abs() <= TOUCH))
        .filter(|f| outward(f, points).is_some_and(|n| n.dot(face.n) < -1.0 + 1e-9))
        .map(|f| covered(face, &f.points))
        .fold(0.0, f64::max)
}

/// The joints of `part` standing on one face each: that face as it now is, the recipe, the
/// bodies.
fn standing(part: &Part, role: TenonRole) -> Vec<(Ends, TenonRecipe, Vec<Id>)> {
    // Each joint by the frame its settings stand on, in the part's axes.
    let placed = |b: &Body, r: &TenonRecipe| {
        let square = r.square.map(|f| (b.placement * f, None));
        let along = r.along.map(|(f, d)| (b.placement * f, Some(b.placement.transform_vector3(d))));
        let used = match r.spec.direction {
            TenonDirection::Along => along.or(square),
            TenonDirection::Square => square.or(along),
        };
        used.map(|u| (square, along, u.0))
    };
    type Frames = (Option<(DAffine3, Option<DVec3>)>, Option<(DAffine3, Option<DVec3>)>, DAffine3);
    let mut joints: Vec<(Frames, TenonRecipe, Vec<Id>)> = Vec::new();
    for b in &part.bodies {
        let Some(r) = part.def_of(b).tenon.filter(|r| r.role == role) else { continue };
        let Some(frames) = placed(b, &r) else { continue };
        match joints.iter_mut().find(|(f, _, _)| f.2.abs_diff_eq(frames.2, 1e-6)) {
            Some((_, _, bodies)) => bodies.push(b.id),
            None => joints.push((frames, r, vec![b.id])),
        }
    }
    let faces = part.shape().planar_faces();
    joints
        .into_iter()
        .filter_map(|((square, along, used), recipe, bodies)| {
            let (n, origin) = (used.matrix3.z_axis, used.translation);
            // The face as it now is (the part may have been stretched since): what of the part
            // lies in that plane, and the bodies' feet.
            let level = |p: &DVec3| (*p - origin).dot(n).abs() <= TOUCH;
            let feet: Vec<DVec3> = part
                .bodies
                .iter()
                .filter(|b| bodies.contains(&b.id))
                .flat_map(|b| part.solid_of(b).vertex_points().into_iter().map(|p| b.placement.transform_point3(p)))
                .filter(level)
                .collect();
            let flat = faces.iter().filter(|f| f.normal.dot(n).abs() > 1.0 - 1e-9);
            let mut points = met(flat, origin, n, (used.matrix3.x_axis, used.matrix3.y_axis), &feet);
            points.extend(feet);
            if points.is_empty() {
                return None;
            }
            let sized = |(at, axis): (DAffine3, Option<DVec3>)| {
                let (u, v, o) = (at.matrix3.x_axis, at.matrix3.y_axis, at.translation);
                let (au, av) = (extent(&points, o, u), extent(&points, o, v));
                let mut face = TenonFace::of(at, axis, au.1 - au.0, av.1 - av.0);
                face.origin = o + u * au.0 + v * av.0 + face.axis * face.lift(au.0, av.0);
                face
            };
            Some((Ends::of(square.map(sized), along.map(sized))?, recipe, bodies))
        })
        .collect()
}

/// Is `p` (part axes) in or on one of the bodies `ids` of `part`, by their boxes?
fn within(part: &Part, ids: &[Id], p: DVec3) -> bool {
    part.bodies.iter().filter(|b| ids.contains(&b.id)).any(|b| {
        let local = b.placement.inverse().transform_point3(p);
        part.solid_of(b)
            .vertex_bounds()
            .is_some_and(|(lo, hi)| local.cmpge(lo - DVec3::splat(TOUCH)).all() && local.cmple(hi + DVec3::splat(TOUCH)).all())
    })
}

/// Is `p` in the plane of `face` and inside its rectangle?
fn on_face(face: &TenonFace, p: DVec3) -> bool {
    let d = p - face.origin;
    let (a, b) = (d.dot(face.u), d.dot(face.v));
    d.dot(face.n).abs() <= 0.5 && a >= -TOUCH && a <= face.width + TOUCH && b >= -TOUCH && b <= face.thickness + TOUCH
}

/// The face `rect` measured from its corner nearest `p`: both axes into the face from it.
fn corner_face(rect: Box2, p: DVec3) -> TenonFace {
    let d = p - rect.origin;
    let (mut origin, mut u, mut v) = (rect.origin, rect.u, rect.v);
    if d.dot(rect.u) > rect.width / 2.0 {
        origin += rect.u * rect.width;
        u = -u;
    }
    if d.dot(rect.v) > rect.height / 2.0 {
        origin += rect.v * rect.height;
        v = -v;
    }
    TenonFace { origin, u, v, n: rect.n, axis: rect.n, width: rect.width, thickness: rect.height }
}

impl Document {
    /// The joint `target` asks for: the one already there, or where a new one goes. No kernel:
    /// the records alone.
    pub fn tenon_joint(&self, target: &TenonTarget) -> Result<TenonJoint> {
        match target {
            TenonTarget::Both { tenon, mortise } => self.joint_between(target, tenon, mortise),
            TenonTarget::Tenon { part, at } => self.lone_tenon(target, part, *at),
            TenonTarget::Mortise { part, at } => self.lone_mortise(target, part, *at),
        }
    }

    /// The part `path` leads to from the model, and `at` (world) in its axes.
    fn local(&self, path: &[Id], at: DVec3) -> Result<(Id, &Part, DVec3)> {
        let (id, t) = self.through(self.root(), path)?;
        Ok((id, self.part(id)?, t.inverse().transform_point3(at)))
    }

    fn lone_tenon(&self, target: &TenonTarget, path: &[Id], at: DVec3) -> Result<TenonJoint> {
        let (id, part, p) = self.local(path, at)?;
        let there =
            standing(part, TenonRole::Tenon).into_iter().find(|(ends, _, bodies)| on_face(&ends.parts().0, p) || within(part, bodies, p));
        if let Some((ends, recipe, bodies)) = there {
            return Ok(TenonJoint::lone(target, id, TenonRole::Tenon, ends, Some(recipe.spec), bodies));
        }
        let faces = part.shape().planar_faces();
        let points = part.shape().vertex_points();
        let (face, n) =
            faces.iter().filter_map(|f| Some((f, outward(f, &points)?))).find(|(f, n)| holds(f, *n, p)).ok_or(fault(TenonFault::NoFace))?;
        let ends = ends_of(face, &faces, n).ok_or(fault(TenonFault::EndNotRectangular))?;
        Ok(TenonJoint::lone(target, id, TenonRole::Tenon, ends, None, Vec::new()))
    }

    fn lone_mortise(&self, target: &TenonTarget, path: &[Id], at: DVec3) -> Result<TenonJoint> {
        let (id, part, p) = self.local(path, at)?;
        // Inside a mortise there: the face it was measured on, whatever has been cut since.
        let there = standing(part, TenonRole::Mortise).into_iter().find(|(_, _, bodies)| within(part, bodies, p));
        if let Some((ends, recipe, bodies)) = there {
            return Ok(TenonJoint::lone(target, id, TenonRole::Mortise, ends, Some(recipe.spec), bodies));
        }
        let faces = part.shape().planar_faces();
        let rect = face_at(&faces, &part.shape().vertex_points(), p).ok_or(fault(TenonFault::NoFace))?;
        let ends = Ends { square: Some(corner_face(rect, p)), along: None };
        Ok(TenonJoint::lone(target, id, TenonRole::Mortise, ends, None, Vec::new()))
    }

    fn joint_between(&self, target: &TenonTarget, tenon: &[Id], mortise: &[Id]) -> Result<TenonJoint> {
        if tenon == mortise {
            return Err(fault(TenonFault::SamePart));
        }
        let root = self.root();
        let (from, from_t) = self.through(root, tenon)?;
        let (to, to_t) = self.through(root, mortise)?;
        let (a, b) = (self.part(from)?, self.part(to)?);
        let pose = to_t.inverse() * from_t;
        // The other part in the tenon part's axes.
        let into = pose.inverse();
        let other = placed_faces(b.shape().planar_faces(), &into);
        let other_points: Vec<DVec3> = b.shape().vertex_points().iter().map(|p| into.transform_point3(*p)).collect();

        let there =
            standing(a, TenonRole::Tenon).into_iter().find(|(ends, _, _)| contact(&ends.parts().0.rect(), &other, &other_points) > TOUCH);
        let (ends, mut current, bodies) = match there {
            Some((ends, recipe, bodies)) => (ends, Some(recipe.spec), bodies),
            None => {
                let faces = a.shape().planar_faces();
                let points = a.shape().vertex_points();
                let mut best: Option<(f64, bool, &PlanarFace, DVec3)> = None;
                for f in &faces {
                    let Some(n) = outward(f, &points) else { continue };
                    let Some(rect) = rectangle_axes(f, n) else { continue };
                    let area = contact(&rect, &other, &other_points);
                    // The largest contact; at equal ones, a rectangle.
                    if area > TOUCH && best.is_none_or(|(x, exact, _, _)| area > x + SAME || (!exact && rect.exact && area >= x - SAME)) {
                        best = Some((area, rect.exact, f, n));
                    }
                }
                let (_, _, face, n) =
                    best.ok_or_else(|| fault(TenonFault::NoContact(Apart::between(&faces, &other, &self.settings.units))))?;
                let ends = ends_of(face, &faces, n).ok_or(fault(TenonFault::EndNotRectangular))?;
                (ends, None, Vec::new())
            }
        };
        let (face, square, along) = ends.parts();

        // The copies placed as the two parts pointed are (the rails of a table in their legs).
        let placed = self.placed_under(root);
        let linked: BTreeSet<(Id, Id)> = self
            .link_holders()
            .into_iter()
            .filter_map(|h| self.module(h).ok())
            .flat_map(|m| m.links().iter().filter_map(|l| Some((*l.source.last()?, *l.receiver.last()?))))
            .collect();
        let mut pairs = Vec::new();
        let (mut tenoned, mut mortised) = (BTreeSet::new(), BTreeSet::new());
        for s in placed.iter().filter(|p| p.part == from) {
            for r in placed.iter().filter(|p| p.part == to && p.path != s.path) {
                if !(r.t.inverse() * s.t).abs_diff_eq(pose, SAME) {
                    continue;
                }
                tenoned.insert(&s.path);
                mortised.insert(&r.path);
                let (Some(si), Some(ri)) = (s.path.last(), r.path.last()) else { continue };
                if !linked.contains(&(*si, *ri)) {
                    pairs.push(ImprintPair { source: s.path.clone(), receiver: r.path.clone() });
                }
            }
        }
        let lonely = placed.iter().filter(|p| p.part == from).count() > tenoned.len()
            || placed.iter().filter(|p| p.part == to).count() > mortised.len();

        let machining = self.machining(from, to, &pose);
        if let (Some(spec), Some(body)) = (current.as_mut(), machining)
            && let Some(clearance) = b.body(body).and_then(|body| b.def_of(body).imprint.as_ref()).map(|r| r.clearance)
        {
            spec.clearance = clearance.around;
            spec.gap = clearance.deep;
        }
        Ok(TenonJoint {
            target: target.clone(),
            part: from,
            other: Some(to),
            role: TenonRole::Tenon,
            face,
            square,
            along,
            current,
            lonely,
            bodies,
            machining,
            pairs,
        })
    }

    /// The part a tenon on an end of `tenon` would go into, the end nearest `near` (world): for
    /// joints made one click each.
    pub fn tenon_partner(&self, tenon: &[Id], near: DVec3) -> Option<Vec<Id>> {
        let (_, t) = self.through(self.root(), tenon).ok()?;
        self.placed_under(self.root())
            .into_iter()
            .filter(|p| p.path != tenon && self.boxes_touch(tenon, &p.path, TOUCH))
            .filter_map(|p| {
                let target = TenonTarget::Both { tenon: tenon.to_vec(), mortise: p.path.clone() };
                let face = self.tenon_joint(&target).ok()?.face;
                let (x, y) = (face.width / 2.0, face.thickness / 2.0);
                let centre = face.origin + face.u * x + face.v * y + face.axis * face.lift(x, y);
                Some((t.transform_point3(centre).distance(near), p.path))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, path)| path)
    }

    /// [`Operation::TenonMortise`](crate::Operation::TenonMortise): the joint's bodies on the
    /// face, in place of the joint's if there is one, then the mortises they cut.
    pub(crate) fn tenon_mortise(&mut self, target: &TenonTarget, spec: &TenonSpec, solver: &mut dyn Solver) -> Result<Outcome> {
        let joint = self.tenon_joint(target)?;
        let (part, role) = (joint.part, joint.role);
        // A mortise alone is measured on its face, whatever the direction.
        let face = match role {
            TenonRole::Mortise => joint.face,
            TenonRole::Tenon => joint.frame(spec.direction).map_err(fault)?,
        };
        let prisms = prisms(&face, spec, role).map_err(fault)?;
        if role == TenonRole::Tenon {
            self.keep_cuts_off(part, face.origin, face.n, solver)?;
        }
        let sign = match role {
            TenonRole::Tenon => Sign::Positive,
            TenonRole::Mortise => Sign::Negative,
        };
        // What each body keeps: both frames, in its own axes.
        let recipe = |placement: DAffine3| {
            let back = placement.inverse();
            TenonRecipe {
                spec: *spec,
                role,
                square: joint.square.then(|| back * joint.face.affine()),
                along: joint.along.map(|f| (back * f.affine(), back.transform_vector3(f.axis))),
            }
        };
        let mut made = Vec::with_capacity(prisms.len());
        for body in prisms {
            let (solid, profile, placement) = match body {
                Made::Prism(prism) => {
                    let (solid, at, local) = build(prism, solver)?;
                    (solid, crate::BodyProfile::of(&local), at)
                }
                Made::Aslant(pieces) => {
                    let mut parts = Vec::with_capacity(pieces.len());
                    for (bar, slab) in pieces {
                        let (bar, bar_at, _) = build(bar, solver)?;
                        let (slab, slab_at, _) = build(slab, solver)?;
                        let (kept, failed) = solver.recipe(None, &[(bar, bar_at)], &[], &[(slab, slab_at)])?;
                        if !failed.is_empty() {
                            return Err(fault(TenonFault::Sides));
                        }
                        parts.push((kept, DAffine3::IDENTITY));
                    }
                    let solid = match parts.len() {
                        1 => parts.remove(0).0,
                        _ => solver.recipe(None, &parts, &[], &[])?.0,
                    };
                    (solid, None, DAffine3::IDENTITY)
                }
            };
            let def = BodyDef { profile, tenon: Some(recipe(placement)), ..BodyDef::new(self.fresh_id(), solid) };
            made.push((Body::new(self.fresh_id(), def.id, sign, placement), def));
        }
        let ids: Vec<Id> = made.iter().map(|(b, _)| b.id).collect();
        let p = self.part_mut(part)?;
        let replaced = !joint.bodies.is_empty();
        p.bodies.retain(|b| !joint.bodies.contains(&b.id));
        for (body, def) in made {
            p.bodies.push(body);
            p.defs.push(def);
        }
        if replaced {
            p.drop_unused_defs();
            self.recompute(part, None, solver)?;
        } else {
            self.recompute(part, Some(&ids), solver)?;
        }

        let mut outcome = Outcome { bodies: ids, ..Outcome::default() };
        if let (Some(body), Some(other)) = (joint.machining, joint.other) {
            self.set_clearance(other, body, (spec.clearance, spec.gap), solver)?;
        }
        if !joint.pairs.is_empty() {
            let root = self.root();
            outcome.imprinted = self.imprint(root, &joint.pairs, spec.clearance, spec.gap, solver)?.imprinted;
        }
        Ok(outcome)
    }

    /// A machining cuts every body of its part, those added later included: one that made the
    /// end a tenon goes out of would take the tenon away. The part's bodies are then put in a
    /// composition of their own, as a union does (docs/model/bodies.md#booleans-between-parts),
    /// for the tenons to be added beside it.
    pub(crate) fn keep_cuts_off(&mut self, part: Id, origin: DVec3, n: DVec3, solver: &mut dyn Solver) -> Result<()> {
        let p = self.part(part)?;
        let plain = |b: &&Body| {
            let d = p.def_of(b);
            d.source == BodySource::Local && d.tenon.is_none() && d.follow.is_none() && d.groove.is_none()
        };
        let made_the_end = p.bodies.iter().filter(plain).filter(|b| b.sign != Sign::Positive).any(|b| {
            p.solid_of(b).planar_faces().iter().any(|f| {
                let normal = b.placement.transform_vector3(f.normal);
                let on = |q: &DVec3| (b.placement.transform_point3(*q) - origin).dot(n).abs() <= TOUCH;
                normal.dot(n).abs() > 1.0 - 1e-9 && f.points.first().is_some_and(on)
            })
        });
        if !made_the_end {
            return Ok(());
        }
        let ids: Vec<Id> = p.bodies.iter().filter(plain).map(|b| b.id).collect();
        self.group_bodies(part, &ids, solver)?;
        Ok(())
    }

    /// The machinings cut by the tenons of `joint`: the pair's, or any part's linked to its part
    /// on its face.
    fn mortises_of(&self, joint: &TenonJoint) -> Vec<(Id, Id)> {
        if let (Some(other), Some(body)) = (joint.other, joint.machining) {
            return vec![(other, body)];
        }
        let mut found: Vec<(Id, Id)> = Vec::new();
        if joint.role != TenonRole::Tenon {
            return found;
        }
        for holder in self.link_holders() {
            let Ok(m) = self.module(holder) else { continue };
            for link in m.links() {
                let Ok((from, to, pose)) = self.link_pose(holder, link) else { continue };
                if from != joint.part || found.contains(&(to, link.body)) {
                    continue;
                }
                let into = pose.inverse();
                let Ok(b) = self.part(to) else { continue };
                let faces = placed_faces(b.shape().planar_faces(), &into);
                let points: Vec<DVec3> = b.shape().vertex_points().iter().map(|p| into.transform_point3(*p)).collect();
                if contact(&joint.face.rect(), &faces, &points) > TOUCH {
                    found.push((to, link.body));
                }
            }
        }
        found
    }

    /// [`Operation::RemoveTenon`](crate::Operation::RemoveTenon): the joint's bodies taken away,
    /// and the mortises linked to its tenons.
    pub(crate) fn remove_tenon(&mut self, target: &TenonTarget, solver: &mut dyn Solver) -> Result<Outcome> {
        let joint = self.tenon_joint(target)?;
        if !joint.exists() {
            return Err(fault(TenonFault::Nothing));
        }
        let machinings = self.mortises_of(&joint);
        if !machinings.is_empty() {
            self.remove_linked(&machinings, solver)?;
        }
        let part = joint.part;
        let p = self.part_mut(part)?;
        p.bodies.retain(|b| !joint.bodies.contains(&b.id));
        p.drop_unused_defs();
        self.recompute(part, None, solver)?;
        Ok(Outcome::default())
    }
}
