//! Equal parts (« Réutiliser les pièces », docs/model/generators.md#recomputing). What every
//! kind shares: points laid one to one on others ([`superposes`]), and the motion kept among
//! those that lay a part on another ([`Best`]). What each compares is its own: here, solids —
//! a slicing's slabs, by their records, the proper motion (no mirror) taking one onto another,
//! as OpenCutList's `_reuse_piece_definitions` reads two pieces; panels before they are built,
//! by their polyhedra ([`crate::paneling`]). Conservative: what it cannot tell apart surely is
//! not equal (a solid without vertex nor circle, symmetric about every axis through its centre:
//! a sphere).
//!
//! Without the engine (the web UI) only what panels share is used: a solid's volume needs the
//! kernel.
#![cfg_attr(not(feature = "engine"), allow(dead_code))]

use glam::{DAffine3, DMat3, DVec3};
use solidcore_record::brep::{Curve, Surface};

use crate::Solid;

/// How far two points may lie apart and still be one (mm).
const TOLERANCE: f64 = 1e-5;

/// How far two volumes may differ, relative to the larger.
const VOLUME: f64 = 1e-6;

/// An edge as compared: its ends, and a circle's centre and radius.
#[derive(Clone, Copy)]
enum Edge {
    Line(DVec3, DVec3),
    Circle(DVec3, DVec3, DVec3, f64),
    Other(DVec3, DVec3),
}

impl Edge {
    fn moved(&self, t: &DAffine3) -> Edge {
        let p = |v: DVec3| t.transform_point3(v);
        match *self {
            Edge::Line(a, b) => Edge::Line(p(a), p(b)),
            Edge::Circle(a, b, c, r) => Edge::Circle(p(a), p(b), p(c), r),
            Edge::Other(a, b) => Edge::Other(p(a), p(b)),
        }
    }

    fn same(&self, o: &Edge) -> bool {
        let near = |a: DVec3, b: DVec3| a.distance(b) < TOLERANCE;
        let ends = |a: DVec3, b: DVec3, c: DVec3, d: DVec3| (near(a, c) && near(b, d)) || (near(a, d) && near(b, c));
        match (*self, *o) {
            (Edge::Line(a, b), Edge::Line(c, d)) | (Edge::Other(a, b), Edge::Other(c, d)) => ends(a, b, c, d),
            (Edge::Circle(a, b, m, r), Edge::Circle(c, d, n, s)) => ends(a, b, c, d) && near(m, n) && (r - s).abs() < TOLERANCE,
            _ => false,
        }
    }
}

/// A solid as compared: its vertices and circles' centres (the points its alignments are
/// read on), its edges, its faces' kinds.
struct Shape {
    points: Vec<DVec3>,
    centre: DVec3,
    edges: Vec<Edge>,
    kinds: Vec<u8>,
}

impl Shape {
    fn of(solid: &Solid) -> Shape {
        let r = solid.record();
        let v = |p: [f64; 3]| DVec3::from_array(p);
        let mut points: Vec<DVec3> = r.vertices.iter().map(|x| v(x.point)).collect();
        let mut edges = Vec::with_capacity(r.edges.len());
        for e in &r.edges {
            let end = |i: u32| r.vertices.get(i as usize).map_or(DVec3::ZERO, |x| v(x.point));
            let (a, b) = (end(e.vertices[0]), end(e.vertices[1]));
            edges.push(match &e.curve {
                Curve::Line { .. } => Edge::Line(a, b),
                Curve::Circle { frame, radius } => {
                    points.push(v(frame.origin));
                    Edge::Circle(a, b, v(frame.origin), *radius)
                }
                _ => Edge::Other(a, b),
            });
        }
        let mut kinds: Vec<u8> = r
            .faces
            .iter()
            .map(|f| match f.surface {
                Surface::Plane { .. } | Surface::PlaneThrough { .. } => 0,
                Surface::Cylinder { .. } => 1,
                Surface::Cone { .. } => 2,
                Surface::Sphere { .. } | Surface::BallPatch { .. } => 3,
                Surface::Torus { .. } => 4,
                _ => 5,
            })
            .collect();
        kinds.sort_unstable();
        let centre = points.iter().copied().sum::<DVec3>() / points.len().max(1) as f64;
        Shape { points, centre, edges, kinds }
    }

    /// Its point farthest from its centre, and the one farthest off the line through both: the
    /// frame it is aligned by, none when its points lie on one line through its centre.
    fn reference(&self) -> Option<(DVec3, DVec3)> {
        let c = self.centre;
        let p = *self.points.iter().max_by(|a, b| a.distance(c).total_cmp(&b.distance(c)))?;
        let x = (p - c).try_normalize()?;
        let off = |q: &DVec3| (*q - c).cross(x).length();
        let q = *self.points.iter().max_by(|a, b| off(a).total_cmp(&off(b)))?;
        (off(&q) > TOLERANCE * 100.0).then_some((p, q))
    }
}

/// The frame on `centre`, its X towards `p`, `q` in its XY plane on the side of its Y.
fn frame(centre: DVec3, p: DVec3, q: DVec3) -> Option<DAffine3> {
    let x = (p - centre).try_normalize()?;
    let z = x.cross(q - centre).try_normalize()?;
    Some(DAffine3::from_mat3_translation(DMat3::from_cols(x, z.cross(x), z), centre))
}

/// Does `t` take every one of `from` onto one of `onto`, one to one, closer than `tolerance`?
pub(crate) fn superposes(onto: &[DVec3], from: &[DVec3], t: &DAffine3, tolerance: f64) -> bool {
    if onto.len() != from.len() {
        return false;
    }
    let mut left: Vec<DVec3> = onto.to_vec();
    from.iter().all(|p| {
        let p = t.transform_point3(*p);
        match left.iter().position(|q| q.distance(p) < tolerance) {
            Some(i) => {
                left.swap_remove(i);
                true
            }
            None => false,
        }
    })
}

/// The motion kept among those laying a part on another, OpenCutList's: the highest `R`, a
/// kind's own preference (a panel's front face kept outside; none for a slab), then the nearest
/// a translation — of a symmetric part, several lay it.
pub(crate) struct Best<R> {
    best: Option<(DAffine3, R)>,
}

/// How near a translation `t` is: the trace of its rotation, 3 for none.
fn straightness(t: &DAffine3) -> f64 {
    t.matrix3.x_axis.x + t.matrix3.y_axis.y + t.matrix3.z_axis.z
}

impl<R: PartialOrd> Best<R> {
    pub fn new() -> Self {
        Best { best: None }
    }

    /// Would `t`, ranked `rank`, be kept over the motion kept so far? Asked before checking it
    /// lays the part: the check costs more.
    pub fn better(&self, t: &DAffine3, rank: &R) -> bool {
        self.best.as_ref().is_none_or(|(b, r)| rank > r || (rank == r && straightness(t) > straightness(b) + 1e-9))
    }

    /// `t`, ranked `rank`, kept if better.
    pub fn offer(&mut self, t: DAffine3, rank: R) {
        if self.better(&t, &rank) {
            self.best = Some((t, rank));
        }
    }

    pub fn motion(self) -> Option<DAffine3> {
        self.best.map(|(t, _)| t)
    }
}

fn edges_superpose(onto: &[Edge], from: &[Edge], t: &DAffine3) -> bool {
    let mut left: Vec<Edge> = onto.to_vec();
    from.iter().all(|e| {
        let e = e.moved(t);
        match left.iter().position(|o| o.same(&e)) {
            Some(i) => {
                left.swap_remove(i);
                true
            }
            None => false,
        }
    })
}

#[cfg(feature = "engine")]
impl Solid {
    /// The proper motion (a rotation and a translation, no mirror) taking `self` onto `other`
    /// — of those that do, the nearest to a translation —, none when they are not equal: their
    /// vertices, their edges (lines, circles by centre and radius, other curves by their ends),
    /// their faces' kinds and their volumes.
    pub fn congruent_to(&self, other: &Solid) -> Option<DAffine3> {
        if self.is_empty() || other.is_empty() {
            return None;
        }
        let (from, onto) = (Shape::of(self), Shape::of(other));
        if from.points.len() != onto.points.len() || from.edges.len() != onto.edges.len() || from.kinds != onto.kinds {
            return None;
        }
        let (p, q) = onto.reference()?;
        let target = frame(onto.centre, p, q)?;
        let (dp, dq, pq) = (p.distance(onto.centre), q.distance(onto.centre), p.distance(q));
        let at = |d: f64| from.points.iter().copied().filter(move |x| (x.distance(from.centre) - d).abs() < TOLERANCE);
        let mut best = Best::new();
        for p1 in at(dp) {
            for q1 in at(dq).filter(|q1| (q1.distance(p1) - pq).abs() < TOLERANCE) {
                let Some(f) = frame(from.centre, p1, q1) else { continue };
                let t = target * f.inverse();
                if best.better(&t, &())
                    && superposes(&onto.points, &from.points, &t, TOLERANCE)
                    && edges_superpose(&onto.edges, &from.edges, &t)
                {
                    best.offer(t, ());
                }
            }
        }
        let t = best.motion()?;
        let (a, b) = (self.volume().ok()?, other.volume().ok()?);
        ((a - b).abs() <= VOLUME * a.abs().max(b.abs())).then_some(t)
    }
}

#[cfg(test)]
mod tests {
    use glam::{DAffine3, DQuat, DVec2, DVec3};

    use crate::profile::Corner;
    use crate::{Bound, PolyFace, Polyhedron, Solid};

    fn board() -> Solid {
        Solid::new_box(DVec3::ZERO, DVec3::new(1000.0, 200.0, 20.0)).unwrap()
    }

    /// The frame whose Z runs along the solid's X.
    fn along_x() -> DAffine3 {
        DAffine3::from_cols(DVec3::Y, DVec3::Z, DVec3::X, DVec3::ZERO)
    }

    fn slab(s: &Solid, a: Bound, b: Bound) -> Solid {
        s.slab(&along_x(), a, b).unwrap()
    }

    fn corner(x: f64, y: f64) -> Corner {
        Corner { p: DVec2::new(x, y), bulge: 0.0, fillet: 0.0, id: 0 }
    }

    #[test]
    fn equal_slats_are_one_moved() {
        let b = board();
        let (s0, s2) = (slab(&b, Bound::Open, Bound::At(200.0)), slab(&b, Bound::At(400.0), Bound::At(600.0)));
        let t = s0.congruent_to(&s2).expect("equal");
        assert!(t.abs_diff_eq(DAffine3::from_translation(DVec3::new(400.0, 0.0, 0.0)), 1e-9), "{t:?}");
        assert!(slab(&b, Bound::At(400.0), Bound::At(650.0)).congruent_to(&s0).is_none());
    }

    #[test]
    fn a_slab_turned_round_is_equal() {
        // 300 long, 200 wide: no quarter turn takes it onto itself.
        let s = slab(&board(), Bound::At(100.0), Bound::At(400.0));
        let turn = DAffine3::from_rotation_translation(DQuat::from_rotation_z(1.0), DVec3::new(50.0, -20.0, 7.0));
        let moved = s.transformed(&turn).unwrap();
        let t = s.congruent_to(&moved).expect("equal");
        assert!(t.abs_diff_eq(turn, 1e-9), "{t:?}");
    }

    #[test]
    fn slices_of_a_cylinder_are_equal() {
        let c = Solid::new_cylinder(DVec3::ZERO, 40.0, 300.0).unwrap();
        let along_z = DAffine3::IDENTITY;
        let a = c.slab(&along_z, Bound::Open, Bound::At(100.0)).unwrap();
        let b = c.slab(&along_z, Bound::At(200.0), Bound::Open).unwrap();
        let t = a.congruent_to(&b).expect("equal");
        assert!(t.transform_point3(DVec3::ZERO).abs_diff_eq(DVec3::new(0.0, 0.0, 200.0), 1e-6), "{t:?}");
        assert!(a.congruent_to(&c.slab(&along_z, Bound::At(100.0), Bound::At(250.0)).unwrap()).is_none());
    }

    /// A round and a chamfer between the same points: the same vertices, not the same part.
    #[test]
    fn a_round_is_not_a_chamfer() {
        let mut rounded = vec![corner(0.0, 0.0), corner(100.0, 0.0), corner(100.0, 60.0), corner(0.0, 60.0)];
        rounded[1].fillet = 10.0;
        let chamfered = vec![corner(0.0, 0.0), corner(90.0, 0.0), corner(100.0, 10.0), corner(100.0, 60.0), corner(0.0, 60.0)];
        let a = Solid::new_prism(DVec3::ZERO, &rounded, 20.0).unwrap();
        let b = Solid::new_prism(DVec3::ZERO, &chamfered, 20.0).unwrap();
        assert_eq!(a.vertex_points().len(), b.vertex_points().len());
        assert!(a.congruent_to(&b).is_none());
        assert!(a.congruent_to(&a.transformed(&DAffine3::from_translation(DVec3::X * 500.0)).unwrap()).is_some());
    }

    /// Not mirrored: a solid and its mirror image are two parts.
    #[test]
    fn a_mirror_image_is_not_equal() {
        // A tetrahedron of six different edges: no mirror of it is a motion of it.
        let tetra = |m: f64| {
            let vertices = vec![DVec3::ZERO, DVec3::new(100.0 * m, 0.0, 0.0), DVec3::new(0.0, 50.0, 0.0), DVec3::new(0.0, 0.0, 30.0)];
            let face = |l: [u32; 3]| PolyFace { normal: DVec3::ZERO, loops: vec![l.to_vec()] };
            let mut faces = vec![face([0, 2, 1]), face([0, 1, 3]), face([0, 3, 2]), face([1, 2, 3])];
            for f in &mut faces {
                let p = |i: u32| vertices[i as usize];
                let (a, b, c) = (p(f.loops[0][0]), p(f.loops[0][1]), p(f.loops[0][2]));
                f.normal = (b - a).cross(c - a);
            }
            Solid::from_polyhedron(&Polyhedron { vertices, faces }).unwrap()
        };
        let a = tetra(1.0);
        let moved = a.transformed(&DAffine3::from_rotation_translation(DQuat::from_rotation_x(0.7), DVec3::Y * 300.0)).unwrap();
        assert!(a.congruent_to(&moved).is_some());
        assert!(a.congruent_to(&tetra(-1.0)).is_none());
    }

    #[test]
    fn empty_is_never_equal() {
        assert!(Solid::empty().congruent_to(&Solid::empty()).is_none());
    }
}
