//! « Faux tenons » (docs/tools/loose-tenons.md): dowels, dominos and biscuits between two parts
//! that touch. Each element is placed, a part of its own bought in, and its two housings cut as
//! machinings of the two parts, all keeping what they were made from ([`LooseRecipe`]), so the
//! joint is changed or taken away as one.

use std::collections::BTreeSet;

use glam::{DAffine3, DMat3, DVec2, DVec3};
use serde::{Deserialize, Serialize};
use skraft_i18n::t;
use skraft_kernel::Primitive;
use skraft_kernel::profile::Corner;

use super::Apart;
use super::faces::{Box2, extent, outward, placed_faces, rectangle_axes};
use super::follow::{Carried, Follow};
use crate::document::{Body, BodyDef, ComponentKind, Document, Id, Occurrence, Part, Sign, Source};
use crate::ops::{Outcome, Solver};
use crate::{Error, Props, Refusal, Result};

/// How far two faces may lie apart and touch (mm).
const TOUCH: f64 = 0.01;
/// How far two lengths or two places may differ and be one (mm).
const SAME: f64 = 1e-6;
/// The most elements in one joint.
pub const MAX_LOOSE: u32 = 50;
/// The radius of the cutter that slots for biscuits (mm): 100 mm across, a biscuit jointer's.
const CUTTER: f64 = 50.0;
/// A biscuit's thickness (mm).
const BISCUIT_THICKNESS: f64 = 4.0;

/// What goes between the two parts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LooseKind {
    /// A round dowel.
    #[default]
    Dowel,
    /// A loose tenon with round sides, a Domino's.
    Domino,
    /// A flat oval wafer in a slot cut by a disc.
    Biscuit,
}

/// A biscuit's size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Biscuit {
    No0,
    No10,
    #[default]
    No20,
}

impl Biscuit {
    /// Its length and width (mm).
    pub fn size(self) -> (f64, f64) {
        match self {
            Biscuit::No0 => (47.0, 15.0),
            Biscuit::No10 => (53.0, 19.0),
            Biscuit::No20 => (56.0, 23.0),
        }
    }
}

/// What the joint is made of: the box's settings. Lengths in mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LooseSpec {
    pub kind: LooseKind,
    /// A dowel's diameter, a domino's thickness.
    pub thickness: f64,
    /// A domino's width.
    pub width: f64,
    /// A dowel's or a domino's length.
    pub length: f64,
    pub biscuit: Biscuit,
    /// How many, along the contact.
    pub count: u32,
    /// From each end of the contact to the outer elements' centres.
    pub margin: f64,
    /// From one centre to the next; 0: spread evenly between the margins.
    pub spacing: f64,
    /// In the middle of the contact's width; else `offset` from its reference side.
    pub centred: bool,
    pub offset: f64,
    /// The share of a dowel's or a domino's length in the first part (0.5: half in each).
    pub share: f64,
    /// Added to the housing's section, all round.
    pub clearance: f64,
    /// Added to a domino's housing width.
    pub play: f64,
    /// Added to each housing's depth.
    pub gap: f64,
}

impl Default for LooseSpec {
    fn default() -> Self {
        LooseSpec {
            kind: LooseKind::Dowel,
            thickness: 8.0,
            width: 22.0,
            length: 40.0,
            biscuit: Biscuit::No20,
            count: 2,
            margin: 30.0,
            spacing: 0.0,
            centred: true,
            offset: 9.0,
            share: 0.5,
            clearance: 0.0,
            play: 0.0,
            gap: 1.0,
        }
    }
}

/// On an element and its housings: what was placed, and between which occurrences.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LooseRecipe {
    pub spec: LooseSpec,
    /// On a housing: the two occurrences joined. None on the element's part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub between: Option<[Id; 2]>,
}

/// Why no element can be placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LooseFault {
    /// The two are one occurrence.
    SamePart,
    /// No face of one lies on a face of the other: how far apart they are, when they are.
    NoContact(Option<Apart>),
    /// A length that is no number or out of range.
    Size,
    /// The elements do not fit in the contact.
    Room,
    /// None, or more than [`MAX_LOOSE`].
    Count,
    /// Nothing there to take away.
    Nothing,
}

/// Where the elements go: the contact of the two parts, in the first one's axes.
#[derive(Clone, Copy, Debug)]
pub struct LooseContact {
    /// A corner of the contact.
    pub origin: DVec3,
    /// Along its longer side.
    pub u: DVec3,
    /// Across it.
    pub v: DVec3,
    /// Out of the first part, into the second.
    pub n: DVec3,
    pub length: f64,
    pub width: f64,
}

impl LooseContact {
    /// `spec`, made to fit this contact when it does not: the elements centred across it,
    /// spread from a quarter of the length for two, fewer if need be. What a new joint opens
    /// on.
    pub fn fitted(&self, spec: LooseSpec) -> LooseSpec {
        if self.places(&spec).is_ok() {
            return spec;
        }
        let mut s = LooseSpec { centred: true, spacing: 0.0, count: spec.count.clamp(1, MAX_LOOSE), ..spec };
        loop {
            s.margin = self.length / (2.0 * f64::from(s.count));
            if s.count == 1 || self.places(&s).is_ok() {
                return s;
            }
            s.count -= 1;
        }
    }

    /// The elements' centres `spec` gives, `(along, across)`.
    pub fn places(&self, spec: &LooseSpec) -> std::result::Result<Vec<DVec2>, LooseFault> {
        let lengths = [
            spec.thickness,
            spec.width,
            spec.length,
            spec.margin,
            spec.spacing,
            spec.offset,
            spec.share,
            spec.clearance,
            spec.play,
            spec.gap,
        ];
        if !lengths.iter().all(|x| x.is_finite()) || spec.margin < 0.0 || spec.spacing < 0.0 {
            return Err(LooseFault::Size);
        }
        if spec.kind != LooseKind::Biscuit && (spec.thickness <= SAME || spec.length <= SAME || spec.share <= 0.0 || spec.share >= 1.0) {
            return Err(LooseFault::Size);
        }
        if spec.kind == LooseKind::Domino && spec.width < spec.thickness - SAME {
            return Err(LooseFault::Size);
        }
        if spec.count < 1 || spec.count > MAX_LOOSE {
            return Err(LooseFault::Count);
        }
        // An element's size along the contact and across it.
        let (along, across) = match spec.kind {
            LooseKind::Dowel => (spec.thickness, spec.thickness),
            LooseKind::Domino => (spec.width, spec.thickness),
            LooseKind::Biscuit => (spec.biscuit.size().0, BISCUIT_THICKNESS),
        };
        let at = if spec.centred { self.width / 2.0 } else { spec.offset };
        if at - across / 2.0 < -SAME || at + across / 2.0 > self.width + SAME {
            return Err(LooseFault::Room);
        }
        let n = spec.count;
        let step = if n > 1 && spec.spacing > 0.0 {
            spec.spacing
        } else if n > 1 {
            (self.length - 2.0 * spec.margin) / f64::from(n - 1)
        } else {
            0.0
        };
        if n > 1 && step < along - SAME {
            return Err(LooseFault::Room);
        }
        let first = if n == 1 { self.length / 2.0 } else { spec.margin };
        let places: Vec<DVec2> = (0..n).map(|k| DVec2::new(first + f64::from(k) * step, at)).collect();
        if places.iter().any(|p| p.x - along / 2.0 < -SAME || p.x + along / 2.0 > self.length + SAME) {
            return Err(LooseFault::Room);
        }
        Ok(places)
    }
}

/// A joint between two parts: where it goes, what is there already.
#[derive(Clone, Debug)]
pub struct LooseJoint {
    pub first: Vec<Id>,
    pub second: Vec<Id>,
    pub contact: LooseContact,
    /// The settings of the joint there.
    pub current: Option<LooseSpec>,
    /// Copies of one of the two parts with no copy of the other placed alike.
    pub lonely: bool,
    parts: [Id; 2],
    /// The second part's axes in the first's.
    pose: DAffine3,
    /// The pairs of copies placed as the two are.
    pairs: Vec<(Vec<Id>, Vec<Id>)>,
}

fn fault(f: LooseFault) -> Error {
    Error::Invalid(Refusal::Loose(f))
}

/// The outline of a rectangle `width` × `thickness` with half circles on its narrow sides,
/// about the origin; a circle when as wide as thick.
fn stadium(width: f64, thickness: f64) -> Vec<Corner> {
    let (w, r) = (width / 2.0, thickness / 2.0);
    let corner = |x: f64, y: f64, bulge: f64| Corner::arc(DVec2::new(x, y), bulge);
    if w - r <= SAME {
        vec![corner(0.0, -r, 1.0), corner(0.0, r, 1.0)]
    } else {
        vec![corner(-w + r, -r, 0.0), corner(w - r, -r, 1.0), corner(w - r, r, 0.0), corner(-w + r, r, 1.0)]
    }
}

/// The arc under a chord `chord` long on the X axis, `deep` below it, as corners from its left
/// end to before its right one.
fn under(chord: f64, deep: f64) -> (Corner, Corner) {
    let half = chord / 2.0;
    // Each half of the arc sweeps half its angle.
    let bulge = (2.0 * (deep / half).atan() / 4.0).tan();
    (Corner::arc(DVec2::new(-half, 0.0), bulge), Corner::arc(DVec2::new(0.0, -deep), bulge))
}

/// A prism to place: its outline, how far it goes, its axes in the contact's part.
struct Prism {
    profile: Vec<Corner>,
    height: f64,
    axes: DAffine3,
}

/// The element of `spec` and its two housings at `centre` (in the contact's part axes).
fn prisms(spec: &LooseSpec, c: &LooseContact, centre: DVec3) -> (Prism, [Prism; 2]) {
    // Its outline on the contact, pushed along the normal from `from`.
    let pushed = |profile: Vec<Corner>, from: f64, height: f64| {
        let axes = DMat3::from_cols(c.u, c.n.cross(c.u), c.n);
        Prism { profile, height, axes: DAffine3::from_mat3_translation(axes, centre + c.n * from) }
    };
    // Its outline along the contact and into the parts (Y the normal), `thick` across it.
    let flat = |profile: Vec<Corner>, thick: f64| {
        let z = c.u.cross(c.n);
        let axes = DMat3::from_cols(c.u, c.n, z);
        Prism { profile, height: thick, axes: DAffine3::from_mat3_translation(axes, centre - z * (thick / 2.0)) }
    };
    match spec.kind {
        LooseKind::Dowel | LooseKind::Domino => {
            let width = if spec.kind == LooseKind::Dowel { spec.thickness } else { spec.width };
            let (into_first, into_second) = (spec.length * spec.share, spec.length * (1.0 - spec.share));
            let element = pushed(stadium(width, spec.thickness), -into_first, spec.length);
            let around = 2.0 * spec.clearance;
            let play = if spec.kind == LooseKind::Domino { spec.play } else { 0.0 };
            let hole = || stadium(width + around + play, spec.thickness + around);
            let first = pushed(hole(), -into_first - spec.gap, into_first + spec.gap);
            let second = pushed(hole(), 0.0, into_second + spec.gap);
            (element, [first, second])
        }
        LooseKind::Biscuit => {
            let (length, width) = spec.biscuit.size();
            let (a, b) = under(length, width / 2.0);
            let right = Corner::arc(DVec2::new(length / 2.0, 0.0), a.bulge);
            let top = Corner::arc(DVec2::new(0.0, width / 2.0), a.bulge);
            let element = flat(vec![a, b, right, top], BISCUIT_THICKNESS);
            // The slot the cutter leaves, as deep as half the biscuit and the gap.
            let deep = width / 2.0 + spec.gap;
            let chord = 2.0 * (deep * (2.0 * CUTTER - deep)).max(0.0).sqrt();
            let thick = BISCUIT_THICKNESS + 2.0 * spec.clearance;
            let (a, b) = under(chord, deep);
            let first = flat(vec![a, b, Corner::new(DVec2::new(chord / 2.0, 0.0))], thick);
            // The other half, the same turned over.
            let turned = |p: Corner| Corner::arc(DVec2::new(-p.p.x, -p.p.y), p.bulge);
            let second = flat(vec![turned(a), turned(b), Corner::new(DVec2::new(-chord / 2.0, 0.0))], thick);
            (element, [first, second])
        }
    }
}

/// The contact of the faces of two parts, the second's in the first's axes: their largest
/// overlap.
pub(crate) fn contact(a: &Part, other: &[skraft_kernel::topo::PlanarFace], other_points: &[DVec3]) -> Option<LooseContact> {
    let points = a.shape().vertex_points();
    let mut best: Option<(f64, LooseContact)> = None;
    for f in a.shape().planar_faces() {
        let Some(n) = outward(&f, &points) else { continue };
        let Some(face) = rectangle_axes(&f, n) else { continue };
        let Box2 { origin, u, v, .. } = face;
        for g in other {
            // Against it: in its plane, looking the other way.
            let level = g.points.first().is_some_and(|p| (*p - origin).dot(n).abs() <= TOUCH);
            if !level || !outward(g, other_points).is_some_and(|m| m.dot(n) < -1.0 + 1e-9) {
                continue;
            }
            let (au, av) = (extent(&g.points, origin, u), extent(&g.points, origin, v));
            let (u0, u1) = (au.0.max(0.0), au.1.min(face.width));
            let (v0, v1) = (av.0.max(0.0), av.1.min(face.height));
            let (along, across) = (u1 - u0, v1 - v0);
            if along <= TOUCH || across <= TOUCH {
                continue;
            }
            let area = along * across;
            if best.is_some_and(|(x, _)| area <= x + SAME) {
                continue;
            }
            let start = origin + u * u0 + v * v0;
            let found = if along + SAME >= across {
                LooseContact { origin: start, u, v, n, length: along, width: across }
            } else {
                LooseContact { origin: start, u: v, v: u, n, length: across, width: along }
            };
            best = Some((area, found));
        }
    }
    best.map(|(_, c)| c)
}

impl Document {
    /// The joint between the parts `first` and `second` lead to (occurrences from the model):
    /// where their faces touch, and what is there already. No kernel.
    pub fn loose_joint(&self, first: &[Id], second: &[Id]) -> Result<LooseJoint> {
        if first == second {
            return Err(fault(LooseFault::SamePart));
        }
        let root = self.root();
        let (from, from_t) = self.through(root, first)?;
        let (to, to_t) = self.through(root, second)?;
        let (a, b) = (self.part(from)?, self.part(to)?);
        let pose = from_t.inverse() * to_t;
        let other = placed_faces(b.shape().planar_faces(), &pose);
        let other_points: Vec<DVec3> = b.shape().vertex_points().iter().map(|p| pose.transform_point3(*p)).collect();
        let found = contact(a, &other, &other_points)
            .ok_or_else(|| fault(LooseFault::NoContact(Apart::between(&a.shape().planar_faces(), &other, &self.settings.units))))?;

        let (Some(f), Some(s)) = (first.last(), second.last()) else { return Err(fault(LooseFault::SamePart)) };
        let between = [*f, *s];
        // The joint the pair is of, at whichever of its copies placed alike it was made.
        let current = b.bodies.iter().find_map(|body| {
            let d = b.def_of(body);
            let ours = matches!(&d.follow, Some(Follow::Led { pairs, .. }) if pairs.contains(&between));
            d.loose.as_ref().filter(|_| ours).map(|r| r.spec)
        });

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
        Ok(LooseJoint { first: first.to_vec(), second: second.to_vec(), contact: found, current, lonely, parts: [from, to], pose, pairs })
    }

    /// Takes away the joint between these two occurrences (and between the copies placed as
    /// they are), wherever the parts now lie: its housings, its elements. Whether there was one.
    fn clear_loose(&mut self, ends: [Id; 2], solver: &mut dyn Solver) -> Result<bool> {
        // The joints the pair is of: each by its key, over all its housings.
        let mut ours: BTreeSet<Id> = BTreeSet::new();
        let mut elements: BTreeSet<Id> = BTreeSet::new();
        for c in self.components.values() {
            let ComponentKind::Part(p) = &c.kind else { continue };
            for b in &p.bodies {
                let d = p.def_of(b);
                let Some(recipe) = &d.loose else { continue };
                match &d.follow {
                    Some(Follow::Lead { key, .. }) if recipe.between == Some(ends) => {
                        ours.insert(*key);
                    }
                    Some(Follow::Led { key, pairs, .. }) if pairs.contains(&ends) => {
                        ours.insert(*key);
                    }
                    _ => {}
                }
            }
        }
        if ours.is_empty() {
            return Ok(false);
        }
        let of_ours = |f: &Option<Follow>| match f {
            Some(Follow::Lead { key, .. } | Follow::Led { key, .. }) => ours.contains(key),
            None => false,
        };
        let mut gone: Vec<(Id, Vec<Id>)> = Vec::new();
        for (id, c) in &self.components {
            let ComponentKind::Part(p) = &c.kind else { continue };
            let bodies: Vec<Id> = p
                .bodies
                .iter()
                .filter(|b| {
                    let d = p.def_of(b);
                    if d.loose.is_none() || !of_ours(&d.follow) {
                        return false;
                    }
                    if let Some(Follow::Lead { carried, .. }) = &d.follow {
                        elements.extend(carried.iter().map(|x| x.element));
                    }
                    true
                })
                .map(|b| b.id)
                .collect();
            if !bodies.is_empty() {
                gone.push((*id, bodies));
            }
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

    /// The occurrences `elements` taken away, wherever they lie, and their parts left unplaced.
    pub(crate) fn remove_elements(&mut self, elements: &BTreeSet<Id>) -> Result<()> {
        let holders: Vec<(Id, Vec<Id>)> = self
            .components
            .iter()
            .filter_map(|(id, c)| match &c.kind {
                ComponentKind::Module(m) => {
                    let there: Vec<Id> = m.occurrences().iter().filter(|o| elements.contains(&o.id)).map(|o| o.component).collect();
                    (!there.is_empty()).then_some((*id, there))
                }
                ComponentKind::Part(_) => None,
            })
            .collect();
        for (module, _) in &holders {
            self.module_mut(*module)?.occurrences_mut().retain(|o| !elements.contains(&o.id));
        }
        let counts = self.counts_in_model();
        for component in holders.into_iter().flat_map(|h| h.1) {
            if !counts.contains_key(&component) {
                self.components.remove(&component);
            }
        }
        Ok(())
    }

    /// [`Operation::Loose`](crate::Operation::Loose).
    pub(crate) fn loose(&mut self, first: &[Id], second: &[Id], spec: &LooseSpec, solver: &mut dyn Solver) -> Result<Outcome> {
        let joint = self.loose_joint(first, second)?;
        let places = joint.contact.places(spec).map_err(fault)?;
        let (Some(a0), Some(b0)) = (first.last(), second.last()) else { return Err(fault(LooseFault::SamePart)) };
        self.clear_loose([*a0, *b0], solver)?;
        let c = joint.contact;
        let [from, to] = joint.parts;
        let (Some(a), Some(b)) = (first.last(), second.last()) else { return Err(fault(LooseFault::SamePart)) };

        // The element: one part for those alike.
        let recipe = LooseRecipe { spec: *spec, between: None };
        let same = |r: &LooseRecipe| r.between.is_none() && same_element(&r.spec, spec);
        let existing = self.components.iter().find_map(|(id, comp)| match &comp.kind {
            ComponentKind::Part(p) if p.bodies.iter().any(|body| p.def_of(body).loose.as_ref().is_some_and(same)) => Some(*id),
            _ => None,
        });
        let (element, _) = prisms(spec, &c, DVec3::ZERO);
        // The element in its own axes: the contact's, its centre at the origin.
        let own = DAffine3::from_mat3_translation(DMat3::from_cols(c.u, c.n.cross(c.u), c.n), DVec3::ZERO);
        let local = own.inverse() * element.axes;
        let component = match existing {
            Some(c) => c,
            None => {
                let primitive = Primitive::Prism { origin: DVec3::ZERO, profile: element.profile, height: element.height };
                let (at_origin, at) = primitive.at_origin();
                let solid = solver.primitive(&at_origin)?;
                let def = BodyDef {
                    profile: crate::BodyProfile::of(&at_origin),
                    loose: Some(recipe.clone()),
                    ..BodyDef::new(self.fresh_id(), solid)
                };
                let body = Body::new(self.fresh_id(), def.id, Sign::Positive, local * DAffine3::from_translation(at));
                let name = match spec.kind {
                    LooseKind::Dowel => t!("default_name.dowel"),
                    LooseKind::Domino => t!("default_name.domino"),
                    LooseKind::Biscuit => t!("default_name.biscuit"),
                };
                let id = self.insert_component(&name, false, ComponentKind::Part(Part::of_body(def, body)));
                self.component_mut(id)?.source = Source::Bought;
                // Its one body placed in the part's axes: the part computed.
                self.recompute(id, None, solver)?;
                id
            }
        };

        // The elements' occurrences, at every pair of copies placed as the two are.
        let root = self.root();
        let mut elements = Vec::new();
        let mut pairs: Vec<[Id; 2]> = Vec::new();
        for (x, y) in &joint.pairs {
            let (Some(xi), Some(yi)) = (x.last(), y.last()) else { continue };
            pairs.push([*xi, *yi]);
            let (_, x_t) = self.through(root, x)?;
            for (index, place) in places.iter().enumerate() {
                let centre = c.origin + c.u * place.x + c.v * place.y;
                let pose = DAffine3::from_translation(centre) * own;
                elements.push((index, *xi, self.fresh_id(), pose, x_t * pose));
            }
        }

        // The housings: at each place one in each part, the second's led by the first's.
        let between = LooseRecipe { between: Some([*a, *b]), ..recipe };
        let key = self.fresh_id();
        let into_second = joint.pose.inverse();
        let mut cut: Vec<(Id, Prism, Follow)> = Vec::new();
        for (index, place) in places.iter().enumerate() {
            let centre = c.origin + c.u * place.x + c.v * place.y;
            let (_, [first_hole, second_hole]) = prisms(spec, &c, centre);
            // The housings' placements, in their parts' axes, and the second's in the first's.
            let placed = |prism: &Prism| {
                let primitive = Primitive::Prism { origin: DVec3::ZERO, profile: prism.profile.clone(), height: prism.height };
                prism.axes * DAffine3::from_translation(primitive.at_origin().1)
            };
            let (lead_at, led_at) = (placed(&first_hole), placed(&second_hole));
            let carried = elements
                .iter()
                .filter(|e| e.0 == index)
                .map(|e| Carried { lead: e.1, element: e.2, offset: lead_at.inverse() * e.3 })
                .collect();
            let index = index as u32;
            cut.push((from, first_hole, Follow::Lead { key, index, carried }));
            let offset = lead_at.inverse() * led_at;
            let second_hole = Prism { axes: into_second * second_hole.axes, ..second_hole };
            cut.push((to, second_hole, Follow::Led { key, index, offset, pairs: pairs.clone() }));
        }
        let mut made: Vec<Id> = Vec::new();
        let mut targets = vec![from, to];
        targets.dedup();
        for part in targets {
            let mut ids = Vec::new();
            for (target, prism, follow) in &cut {
                if *target != part {
                    continue;
                }
                let primitive = Primitive::Prism { origin: DVec3::ZERO, profile: prism.profile.clone(), height: prism.height };
                let (at_origin, at) = primitive.at_origin();
                let solid = solver.primitive(&at_origin)?;
                let def = BodyDef {
                    profile: crate::BodyProfile::of(&at_origin),
                    loose: Some(between.clone()),
                    follow: Some(follow.clone()),
                    ..BodyDef::new(self.fresh_id(), solid)
                };
                let body = Body::new(self.fresh_id(), def.id, Sign::Negative, prism.axes * DAffine3::from_translation(at));
                ids.push(body.id);
                let p = self.part_mut(part)?;
                p.defs.push(def);
                p.bodies.push(body);
            }
            self.recompute(part, Some(&ids), solver)?;
            made.extend(ids);
        }

        let mut created = Vec::new();
        for (_, _, id, _, transform) in elements {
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

    /// [`Operation::RemoveLoose`](crate::Operation::RemoveLoose): whether the two still touch
    /// or not.
    pub(crate) fn remove_loose(&mut self, first: &[Id], second: &[Id], solver: &mut dyn Solver) -> Result<Outcome> {
        let (Some(a), Some(b)) = (first.last(), second.last()) else { return Err(fault(LooseFault::Nothing)) };
        if !self.clear_loose([*a, *b], solver)? {
            return Err(fault(LooseFault::Nothing));
        }
        Ok(Outcome::default())
    }
}

/// Are the elements of `a` and `b` the same piece?
fn same_element(a: &LooseSpec, b: &LooseSpec) -> bool {
    let close = |x: f64, y: f64| (x - y).abs() < SAME;
    a.kind == b.kind
        && match a.kind {
            LooseKind::Biscuit => a.biscuit == b.biscuit,
            LooseKind::Dowel => close(a.thickness, b.thickness) && close(a.length, b.length) && close(a.share, b.share),
            LooseKind::Domino => {
                close(a.thickness, b.thickness) && close(a.width, b.width) && close(a.length, b.length) && close(a.share, b.share)
            }
        }
}
