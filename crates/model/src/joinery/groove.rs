//! « Rainure et languette » (docs/tools/tongue-groove.md): two parts joined along where they
//! touch. A tongue is added to the second part as positive bodies, and its groove cut in the
//! first by « Empreindre », so it follows (docs/model/bodies.md#links); a sliding dovetail and a
//! toothed profile are tongues of other sections. With a loose spline, both parts are grooved
//! and the spline is a part of its own, following as loose tenons do. Each body keeps what it
//! was made from ([`GrooveRecipe`]), so the joint is changed or taken away through the same box.

use std::collections::BTreeSet;

use glam::{DAffine3, DMat3, DVec2, DVec3};
use serde::{Deserialize, Serialize};
use skraft_i18n::t;
use skraft_kernel::Primitive;
use skraft_kernel::profile::Corner;
use skraft_kernel::topo::PlanarFace;

use super::Apart;
use super::faces::{extent, met, placed_faces};
use super::follow::{Carried, Follow};
use super::loose::{LooseContact, contact};
use crate::document::{Body, BodyDef, ComponentKind, Document, Id, Occurrence, Part, Sign};
use crate::links::imprints::ImprintPair;
use crate::ops::{Outcome, Solver};
use crate::{Error, Props, Refusal, Result};

const TOUCH: f64 = 0.01;
const SAME: f64 = 1e-6;
/// The most teeth of a toothed profile.
const MAX_TEETH: u32 = 100;

/// The section of the joint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrooveKind {
    /// A rectangular tongue on the second part.
    #[default]
    Tongue,
    /// Both parts grooved, a loose spline between them.
    Spline,
    /// A sliding dovetail: the tongue wider at its end than at its root.
    Dovetail,
    /// Teeth across the whole thickness: finger-joint and matched cutters.
    Teeth,
}

/// What the joint is made of: the box's settings. Lengths in mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GrooveSpec {
    pub kind: GrooveKind,
    /// A tongue a third of the thickness: `thickness` then left aside.
    pub third: bool,
    /// The tongue's thickness; a dovetail's widest.
    pub thickness: f64,
    /// In the middle of the thickness; else `offset` from the reference face.
    pub centred: bool,
    pub offset: f64,
    /// How far the tongue goes into the first part (each groove of a spline).
    pub depth: f64,
    /// Wood kept at the start of a stopped groove.
    pub shoulder1: f64,
    /// At its end.
    pub shoulder2: f64,
    /// A dovetail's flank (degrees).
    pub angle: f64,
    /// From one tooth to the next.
    pub pitch: f64,
    /// The flat at a tooth's tip; 0: sharp.
    pub tip: f64,
    /// The groove's clearance on each cheek.
    pub clearance: f64,
    /// How much deeper than the tongue the groove goes.
    pub gap: f64,
}

impl Default for GrooveSpec {
    fn default() -> Self {
        GrooveSpec {
            kind: GrooveKind::Tongue,
            third: true,
            thickness: 6.0,
            centred: true,
            offset: 6.0,
            depth: 8.0,
            shoulder1: 0.0,
            shoulder2: 0.0,
            angle: 10.0,
            pitch: 6.0,
            tip: 0.0,
            clearance: 0.0,
            gap: 1.0,
        }
    }
}

/// On a tongue or a spline's groove: what was made, between which occurrences, on which contact.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GrooveRecipe {
    pub spec: GrooveSpec,
    /// The pairs of occurrences joined (first, second): the copies placed alike share the
    /// bodies.
    pub pairs: Vec<[Id; 2]>,
    /// The contact in the body's axes: X along the joint, Y across the thickness, Z out of the
    /// first part into the second, the origin at a corner.
    pub contact: DAffine3,
}

/// Why no joint can be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrooveFault {
    SamePart,
    NoContact(Option<Apart>),
    /// A length that is no number or out of range.
    Size,
    /// The section does not fit in the thickness.
    Thickness,
    /// The shoulders leave no length.
    Length,
    /// The dovetail's flanks leave no neck.
    Neck,
    /// Nothing there to take away.
    Nothing,
}

/// A joint between two parts: where it goes, what is there already.
#[derive(Clone, Debug)]
pub struct GrooveJoint {
    /// The part grooved.
    pub groove: Vec<Id>,
    /// The part with the tongue.
    pub tongue: Vec<Id>,
    /// Where they touch, in the grooved part's axes (`n` out of it, into the other).
    pub contact: LooseContact,
    pub current: Option<GrooveSpec>,
    /// Copies of one of the two parts with no copy of the other placed alike.
    pub lonely: bool,
    parts: [Id; 2],
    /// The second part's axes in the first's.
    pose: DAffine3,
    pairs: Vec<(Vec<Id>, Vec<Id>)>,
}

fn fault(f: GrooveFault) -> Error {
    Error::Invalid(Refusal::Groove(f))
}

impl GrooveSpec {
    /// The tongue's thickness on wood `thick`.
    pub fn section(&self, thick: f64) -> f64 {
        if self.third && self.kind != GrooveKind::Dovetail { thick / 3.0 } else { self.thickness }
    }

    /// Where the tongue starts across wood `thick`.
    pub fn start(&self, thick: f64) -> f64 {
        if self.centred { (thick - self.section(thick)) / 2.0 } else { self.offset }
    }

    /// How many teeth fit across wood `thick`.
    pub fn teeth(&self, thick: f64) -> u32 {
        if self.pitch <= SAME { 0 } else { ((thick + SAME) / self.pitch).floor().min(f64::from(MAX_TEETH) + 1.0) as u32 }
    }

    /// Can it be cut where the parts touch over `length` × `thick`?
    pub fn check(&self, length: f64, thick: f64) -> std::result::Result<(), GrooveFault> {
        let values = [
            self.thickness,
            self.offset,
            self.depth,
            self.shoulder1,
            self.shoulder2,
            self.angle,
            self.pitch,
            self.tip,
            self.clearance,
            self.gap,
        ];
        if !values.iter().all(|x| x.is_finite()) || self.depth <= SAME || self.shoulder1 < 0.0 || self.shoulder2 < 0.0 {
            return Err(GrooveFault::Size);
        }
        if length - self.shoulder1 - self.shoulder2 <= SAME {
            return Err(GrooveFault::Length);
        }
        if self.kind == GrooveKind::Teeth {
            let n = self.teeth(thick);
            if self.pitch <= SAME || self.tip < 0.0 || self.tip >= self.pitch {
                return Err(GrooveFault::Size);
            }
            return if n == 0 || n > MAX_TEETH { Err(GrooveFault::Thickness) } else { Ok(()) };
        }
        let (section, start) = (self.section(thick), self.start(thick));
        if section <= SAME {
            return Err(GrooveFault::Size);
        }
        if start < -SAME || start + section > thick + SAME {
            return Err(GrooveFault::Thickness);
        }
        if self.kind == GrooveKind::Dovetail {
            if !(0.0..45.0).contains(&self.angle) {
                return Err(GrooveFault::Size);
            }
            if section - 2.0 * self.depth * self.angle.to_radians().tan() <= SAME {
                return Err(GrooveFault::Neck);
            }
        }
        Ok(())
    }

    /// The tongue's outlines across the joint: `(across the thickness, into the first part)`,
    /// one per tooth.
    pub fn outlines(&self, thick: f64) -> Vec<Vec<DVec2>> {
        let p = |v: f64, deep: f64| DVec2::new(v, deep);
        let d = self.depth;
        match self.kind {
            GrooveKind::Tongue | GrooveKind::Spline => {
                let (a, b) = (self.start(thick), self.start(thick) + self.section(thick));
                vec![vec![p(a, 0.0), p(b, 0.0), p(b, d), p(a, d)]]
            }
            GrooveKind::Dovetail => {
                let (a, b) = (self.start(thick), self.start(thick) + self.section(thick));
                let flare = d * self.angle.to_radians().tan();
                vec![vec![p(a + flare, 0.0), p(b - flare, 0.0), p(b, d), p(a, d)]]
            }
            GrooveKind::Teeth => {
                let n = self.teeth(thick);
                let first = (thick - f64::from(n) * self.pitch) / 2.0;
                (0..n)
                    .map(|k| {
                        let a = first + f64::from(k) * self.pitch;
                        let (middle, half) = (a + self.pitch / 2.0, self.tip / 2.0);
                        let mut tooth = vec![p(a, 0.0), p(a + self.pitch, 0.0), p(middle + half, d), p(middle - half, d)];
                        tooth.dedup_by(|x, y| x.distance_squared(*y) < SAME);
                        tooth
                    })
                    .collect()
            }
        }
    }

    /// A spline's outline along the joint and across the contact, its stopped ends cut at 45°:
    /// `(along, beyond the contact)`.
    pub fn spline(&self, length: f64) -> Vec<DVec2> {
        let (a, b, d) = (self.shoulder1, length - self.shoulder2, self.depth);
        let cut = |shoulder: f64| if shoulder > SAME { d.min((b - a) / 2.0) } else { 0.0 };
        let (c1, c2) = (cut(self.shoulder1), cut(self.shoulder2));
        let mut out = vec![
            DVec2::new(a, 0.0),
            DVec2::new(a + c1, -d),
            DVec2::new(b - c2, -d),
            DVec2::new(b, 0.0),
            DVec2::new(b - c2, d),
            DVec2::new(a + c1, d),
        ];
        // A square end: its middle corner is on a straight side.
        if c2 <= SAME {
            out.remove(3);
        }
        if c1 <= SAME {
            out.remove(0);
        }
        out
    }
}

/// A prism in the grooved part's axes.
struct Prism {
    profile: Vec<Corner>,
    height: f64,
    axes: DAffine3,
}

fn corners(points: &[DVec2]) -> Vec<Corner> {
    points.iter().map(|p| Corner::new(*p)).collect()
}

/// The tongue's prisms on `c`: its outline in the plane across the joint (X across the
/// thickness, Y into the first part), pushed along it between the shoulders.
fn tongue_prisms(spec: &GrooveSpec, c: &LooseContact) -> Vec<Prism> {
    let (x, y) = (c.v, -c.n);
    let z = x.cross(y);
    let length = c.length - spec.shoulder1 - spec.shoulder2;
    let start = if z.dot(c.u) < 0.0 { spec.shoulder1 + length } else { spec.shoulder1 };
    let axes = DAffine3::from_mat3_translation(DMat3::from_cols(x, y, z), c.origin + c.u * start);
    spec.outlines(c.width).iter().map(|o| Prism { profile: corners(o), height: length, axes }).collect()
}

/// A rectangle's corners.
fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<DVec2> {
    vec![DVec2::new(x0, y0), DVec2::new(x1, y0), DVec2::new(x1, y1), DVec2::new(x0, y1)]
}

/// `prism` made: its solid in its own axes, where those lie in the grooved part's.
fn build(prism: &Prism, solver: &mut dyn Solver) -> Result<(std::sync::Arc<skraft_kernel::Solid>, DAffine3, Primitive)> {
    let primitive = Primitive::Prism { origin: DVec3::ZERO, profile: prism.profile.clone(), height: prism.height };
    let (local, at) = primitive.at_origin();
    let solid = solver.primitive(&local)?;
    Ok((solid, prism.axes * DAffine3::from_translation(at), local))
}

/// The points of the part grooved for teeth, down to `reach` under the plane of `c`: adjoining
/// teeth may leave it nothing in the plane itself. Across the joint the teeth (`feet`) tell how
/// far they go, its own points how far along.
fn teeth_cut(own: &[PlanarFace], c: &LooseContact, reach: f64, feet: &[DVec3]) -> Vec<DVec3> {
    let under = |p: &DVec3| (-reach - TOUCH..=TOUCH).contains(&(*p - c.origin).dot(c.n));
    let mut points: Vec<DVec3> = own.iter().flat_map(|f| f.points.iter().copied()).filter(under).collect();
    if let Some(&on) = points.first() {
        points.extend(feet.iter().map(|p| on + c.v * (*p - on).dot(c.v)));
    }
    points
}

/// The contact `stored` as the two parts now are (all in the grooved part's axes): what their
/// faces in its plane share.
fn resized(stored: DAffine3, spec: &GrooveSpec, own: &[PlanarFace], other: &[PlanarFace], feet: &[DVec3]) -> Option<LooseContact> {
    let c = LooseContact {
        origin: stored.translation,
        u: stored.matrix3.x_axis,
        v: stored.matrix3.y_axis,
        n: stored.matrix3.z_axis,
        length: 0.0,
        width: 0.0,
    };
    let feet: Vec<DVec3> = feet.iter().copied().filter(|p| (*p - c.origin).dot(c.n).abs() <= TOUCH).collect();
    // By their edges there, whichever way their faces look.
    let first = if spec.kind == GrooveKind::Teeth {
        teeth_cut(own, &c, spec.depth + spec.gap, &feet)
    } else {
        met(own, c.origin, c.n, (c.u, c.v), &feet)
    };
    let mut second = met(other, c.origin, c.n, (c.u, c.v), &feet);
    second.extend(feet.iter().copied());
    if first.is_empty() || second.is_empty() {
        return None;
    }
    let shared = |axis: DVec3| {
        let (a, b) = (extent(&first, c.origin, axis), extent(&second, c.origin, axis));
        (a.0.max(b.0), a.1.min(b.1))
    };
    let (along, across) = (shared(c.u), shared(c.v));
    (along.1 - along.0 > TOUCH && across.1 - across.0 > TOUCH).then(|| LooseContact {
        origin: c.origin + c.u * along.0 + c.v * across.0,
        length: along.1 - along.0,
        width: across.1 - across.0,
        ..c
    })
}

/// The bodies of `part` made by this tool for the pair `ends`.
fn ours(part: &Part, ends: [Id; 2]) -> impl Iterator<Item = (&Body, &GrooveRecipe)> {
    part.bodies.iter().filter_map(move |b| Some((b, part.def_of(b).groove.as_ref()?))).filter(move |(_, r)| r.pairs.contains(&ends))
}

impl Document {
    /// The joint between the part `groove` leads to and the part `tongue` leads to: the one
    /// there, or where their faces touch. No kernel.
    pub fn groove_joint(&self, groove: &[Id], tongue: &[Id]) -> Result<GrooveJoint> {
        if groove == tongue {
            return Err(fault(GrooveFault::SamePart));
        }
        let root = self.root();
        let (from, from_t) = self.through(root, groove)?;
        let (to, to_t) = self.through(root, tongue)?;
        let (a, b) = (self.part(from)?, self.part(to)?);
        let pose = from_t.inverse() * to_t;
        let (Some(first), Some(second)) = (groove.last(), tongue.last()) else { return Err(fault(GrooveFault::SamePart)) };
        let ends = [*first, *second];
        let own = a.shape().planar_faces();
        let other = placed_faces(b.shape().planar_faces(), &pose);

        // A joint there: a tongue of the second part, or a spline's groove in either.
        let there = ours(b, ends).next().map(|(body, r)| (pose * body.placement * r.contact, r.spec));
        let (found, current) = match there {
            Some((stored, spec)) => {
                let feet: Vec<DVec3> = ours(b, ends)
                    .flat_map(|(body, _)| {
                        b.solid_of(body).vertex_points().into_iter().map(|p| pose.transform_point3(body.placement.transform_point3(p)))
                    })
                    .collect();
                // The spline's grooves open on the contact of both: the parts' own faces.
                (resized(stored, &spec, &own, &other, &feet), Some(spec))
            }
            None => {
                let points: Vec<DVec3> = b.shape().vertex_points().iter().map(|p| pose.transform_point3(*p)).collect();
                (contact(a, &other, &points), None)
            }
        };
        let found = found.ok_or_else(|| fault(GrooveFault::NoContact(Apart::between(&own, &other, &self.settings.units))))?;

        let placed = self.placed_under(root);
        let mut pairs = Vec::new();
        let (mut firsts, mut seconds) = (BTreeSet::new(), BTreeSet::new());
        for x in placed.iter().filter(|p| p.part == from) {
            for y in placed.iter().filter(|p| p.part == to && p.path != x.path) {
                if (x.t.inverse() * y.t).abs_diff_eq(pose, SAME) {
                    firsts.insert(&x.path);
                    seconds.insert(&y.path);
                    pairs.push((x.path.clone(), y.path.clone()));
                }
            }
        }
        let lonely = placed.iter().filter(|p| p.part == from).count() > firsts.len()
            || placed.iter().filter(|p| p.part == to).count() > seconds.len();
        Ok(GrooveJoint {
            groove: groove.to_vec(),
            tongue: tongue.to_vec(),
            contact: found,
            current,
            lonely,
            parts: [from, to],
            pose,
            pairs,
        })
    }

    /// Takes away the joint of the pair `ends`: tongues and their grooves, or a spline, its
    /// grooves and itself. Whether there was one.
    fn clear_groove(&mut self, ends: [Id; 2], solver: &mut dyn Solver) -> Result<bool> {
        let mut gone: Vec<(Id, Vec<Id>)> = Vec::new();
        let mut elements: BTreeSet<Id> = BTreeSet::new();
        let mut tongued: BTreeSet<Id> = BTreeSet::new();
        for (id, c) in &self.components {
            let ComponentKind::Part(p) = &c.kind else { continue };
            let found: Vec<Id> = ours(p, ends)
                .map(|(b, r)| {
                    if let Some(Follow::Lead { carried, .. }) = &p.def_of(b).follow {
                        elements.extend(carried.iter().map(|x| x.element));
                    }
                    if r.spec.kind != GrooveKind::Spline {
                        tongued.insert(*id);
                    }
                    b.id
                })
                .collect();
            if !found.is_empty() {
                gone.push((*id, found));
            }
        }
        if gone.is_empty() {
            return Ok(false);
        }
        // The grooves cut by the tongues going: the machinings linked to their parts from these.
        let mut machinings: Vec<(Id, Id)> = Vec::new();
        for holder in self.link_holders() {
            let Ok(m) = self.module(holder) else { continue };
            for link in m.links() {
                let Ok((from, to, _)) = self.link_pose(holder, link) else { continue };
                let pair = link.receiver.last().zip(link.source.last()).map(|(r, s)| [*r, *s]);
                if tongued.contains(&from) && pair == Some(ends) && !machinings.contains(&(to, link.body)) {
                    machinings.push((to, link.body));
                }
            }
        }
        if !machinings.is_empty() {
            self.remove_linked(&machinings, solver)?;
        }
        for (part, bodies) in gone {
            let p = self.part_mut(part)?;
            p.bodies.retain(|b| !bodies.contains(&b.id));
            p.drop_unused_defs();
            self.recompute(part, None, solver)?;
        }
        self.remove_elements(&elements)?;
        Ok(true)
    }

    /// [`Operation::Groove`](crate::Operation::Groove).
    pub(crate) fn groove(&mut self, groove: &[Id], tongue: &[Id], spec: &GrooveSpec, solver: &mut dyn Solver) -> Result<Outcome> {
        let joint = self.groove_joint(groove, tongue)?;
        let c = joint.contact;
        spec.check(c.length, c.width).map_err(fault)?;
        let [_, to] = joint.parts;
        let (Some(first), Some(second)) = (groove.last(), tongue.last()) else { return Err(fault(GrooveFault::SamePart)) };
        self.clear_groove([*first, *second], solver)?;
        let pairs: Vec<[Id; 2]> = joint.pairs.iter().filter_map(|(x, y)| Some([*x.last()?, *y.last()?])).collect();
        let into_second = joint.pose.inverse();
        // The contact in a body's own axes, the body placed by `at` in the grooved part's.
        let frame = DAffine3::from_cols(c.u, c.v, c.n, c.origin);
        let recipe = |at: DAffine3| GrooveRecipe { spec: *spec, pairs: pairs.clone(), contact: at.inverse() * frame };

        if spec.kind == GrooveKind::Spline {
            return self.spline(&joint, spec, recipe, solver);
        }

        self.keep_cuts_off(to, into_second.transform_point3(c.origin), into_second.transform_vector3(c.n), solver)?;
        let mut ids = Vec::new();
        for prism in tongue_prisms(spec, &c) {
            let (solid, at, local) = build(&prism, solver)?;
            let def = BodyDef { profile: crate::BodyProfile::of(&local), groove: Some(recipe(at)), ..BodyDef::new(self.fresh_id(), solid) };
            let body = Body::new(self.fresh_id(), def.id, Sign::Positive, into_second * at);
            ids.push(body.id);
            let p = self.part_mut(to)?;
            p.defs.push(def);
            p.bodies.push(body);
        }
        self.recompute(to, Some(&ids), solver)?;
        // Its grooves: the second part imprinted in the first, at every pair placed alike.
        let links: Vec<ImprintPair> = joint.pairs.iter().map(|(x, y)| ImprintPair { source: y.clone(), receiver: x.clone() }).collect();
        let root = self.root();
        let imprinted = self.imprint(root, &links, spec.clearance, spec.gap, solver)?.imprinted;
        Ok(Outcome { bodies: ids, imprinted, ..Outcome::default() })
    }

    /// A loose spline: a groove in each part, the spline placed between them.
    fn spline(
        &mut self,
        joint: &GrooveJoint,
        spec: &GrooveSpec,
        recipe: impl Fn(DAffine3) -> GrooveRecipe,
        solver: &mut dyn Solver,
    ) -> Result<Outcome> {
        let c = joint.contact;
        let [from, to] = joint.parts;
        let into_second = joint.pose.inverse();
        let (start, section) = (spec.start(c.width), spec.section(c.width));
        // The spline: its outline along the joint and across the contact, pushed through its
        // thickness.
        let z = c.u.cross(c.n);
        let across = if z.dot(c.v) < 0.0 { start + section } else { start };
        let spline = Prism {
            profile: corners(&spec.spline(c.length)),
            height: section,
            axes: DAffine3::from_mat3_translation(DMat3::from_cols(c.u, c.n, z), c.origin + c.v * across),
        };
        // Its grooves: across the joint, from each face of the contact into its part.
        let groove = |into: DVec3| {
            let z = c.v.cross(into);
            let length = c.length - spec.shoulder1 - spec.shoulder2;
            let along = if z.dot(c.u) < 0.0 { spec.shoulder1 + length } else { spec.shoulder1 };
            let (a, b) = (start - spec.clearance, start + section + spec.clearance);
            Prism {
                profile: corners(&rect(a.max(0.0), 0.0, b.min(c.width), spec.depth + spec.gap)),
                height: length,
                axes: DAffine3::from_mat3_translation(DMat3::from_cols(c.v, into, z), c.origin + c.u * along),
            }
        };

        let (solid, at, local) = build(&spline, solver)?;
        // The element's own axes: the contact's, its place the spline's.
        let own = DAffine3::from_mat3_translation(DMat3::from_cols(c.u, c.n.cross(c.u), c.n), at.translation);
        let def = BodyDef { profile: crate::BodyProfile::of(&local), ..BodyDef::new(self.fresh_id(), solid) };
        let body = Body::new(self.fresh_id(), def.id, Sign::Positive, own.inverse() * at);
        let component = self.insert_component(&t!("default_name.spline"), false, ComponentKind::Part(Part::of_body(def, body)));
        self.recompute(component, None, solver)?;

        let root = self.root();
        let mut elements = Vec::new();
        for (x, _) in &joint.pairs {
            let Some(lead) = x.last() else { continue };
            let (_, x_t) = self.through(root, x)?;
            elements.push((*lead, self.fresh_id(), x_t * own));
        }

        let key = self.fresh_id();
        let (first_solid, first_at, first_local) = build(&groove(-c.n), solver)?;
        let (second_solid, second_at, second_local) = build(&groove(c.n), solver)?;
        let carried = elements
            .iter()
            .map(|(lead, element, _)| Carried { lead: *lead, element: *element, offset: first_at.inverse() * own })
            .collect();
        let pairs: Vec<[Id; 2]> = recipe(DAffine3::IDENTITY).pairs;
        let holes = [
            (from, first_solid, first_local, first_at, first_at, Follow::Lead { key, index: 0, carried }),
            (
                to,
                second_solid,
                second_local,
                second_at,
                into_second * second_at,
                Follow::Led { key, index: 0, offset: first_at.inverse() * second_at, pairs },
            ),
        ];
        let mut made = Vec::new();
        for (part, solid, local, at, placed, follow) in holes {
            let def = BodyDef {
                profile: crate::BodyProfile::of(&local),
                groove: Some(recipe(at)),
                follow: Some(follow),
                ..BodyDef::new(self.fresh_id(), solid)
            };
            let body = Body::new(self.fresh_id(), def.id, Sign::Negative, placed);
            let id = body.id;
            let p = self.part_mut(part)?;
            p.defs.push(def);
            p.bodies.push(body);
            self.recompute(part, Some(&[id]), solver)?;
            made.push(id);
        }
        let mut created = Vec::new();
        for (_, id, transform) in elements {
            self.module_mut(root)?.occurrences_mut().push(Occurrence {
                key: None,
                id,
                name: String::new(),
                component,
                transform,
                hidden: false,
                props: Props::default(),
            });
            created.push(id);
        }
        Ok(Outcome { created, bodies: made, ..Outcome::default() })
    }

    /// [`Operation::RemoveGroove`](crate::Operation::RemoveGroove): whether the two still touch
    /// or not.
    pub(crate) fn remove_groove(&mut self, groove: &[Id], tongue: &[Id], solver: &mut dyn Solver) -> Result<Outcome> {
        let (Some(a), Some(b)) = (groove.last(), tongue.last()) else { return Err(fault(GrooveFault::Nothing)) };
        if !self.clear_groove([*a, *b], solver)? {
            return Err(fault(GrooveFault::Nothing));
        }
        Ok(Outcome::default())
    }
}
