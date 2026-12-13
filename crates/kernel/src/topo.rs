//! A solid's topology read from its record, for what points at its vertices and edges (a
//! drawing's dimensions, docs/ui/drawing.md#dimensions): their places, the faces around them,
//! an edge's curve. No kernel: the record alone.

use glam::DVec3;
use solidcore_record::brep::{Curve, Loop, Shell, Surface};

use crate::Solid;

/// An edge's shape, in the solid's axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgeShape {
    /// A straight edge from `a` to `b`.
    Line { a: DVec3, b: DVec3 },
    /// A circle's arc (or the whole circle: `a == b`), from `a` to `b`.
    Circle { centre: DVec3, normal: DVec3, radius: f64, a: DVec3, b: DVec3 },
    /// Any other curve: its ends.
    Other { a: DVec3, b: DVec3 },
}

impl EdgeShape {
    /// Its ends.
    pub fn ends(&self) -> (DVec3, DVec3) {
        match *self {
            EdgeShape::Line { a, b } | EdgeShape::Circle { a, b, .. } | EdgeShape::Other { a, b } => (a, b),
        }
    }
}

fn v3(p: [f64; 3]) -> DVec3 {
    DVec3::from_array(p)
}

/// A chamfer's size, read from its face (docs/ui/drawing.md#dimensions): how far it runs along
/// each face it cuts from their corner (the narrower first), and the angle between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChamferSize {
    pub legs: [f64; 2],
    /// The angle between the faces it cuts (radians): a square corner's π/2.
    pub corner: f64,
}

impl ChamferSize {
    /// The angle it makes with the face along which it runs the longer leg (radians): 45° for
    /// equal legs on a square corner.
    pub fn angle(&self) -> f64 {
        let [a, b] = self.legs;
        // The triangle (corner, the leg ends): the angle at the longer leg's end.
        let c = (a * a + b * b - 2.0 * a * b * self.corner.cos()).sqrt();
        if c < 1e-12 { 0.0 } else { (a * self.corner.sin() / c).clamp(-1.0, 1.0).asin() }
    }
}

/// A planar face, read from the record: what a joint needs to know it by.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanarFace {
    /// Its plane's unit normal, its side whichever.
    pub normal: DVec3,
    /// Its normal out of the material, as the solid's shells use the face; none for a face no
    /// solid region holds.
    pub out: Option<DVec3>,
    /// Its vertices, every loop's together.
    pub points: Vec<DVec3>,
    /// Its edges, each by its two ends.
    pub edges: Vec<(DVec3, DVec3)>,
    /// One of its edges is an arc of a circle.
    pub curved: bool,
}

/// A unit normal of a planar surface, its side whichever.
fn plane_normal(s: &Surface) -> Option<DVec3> {
    let n = match s {
        Surface::Plane { u_axis, v_axis, .. } => v3(*u_axis).cross(v3(*v_axis)),
        Surface::PlaneThrough { origin, u_point, v_point } => (v3(*u_point) - v3(*origin)).cross(v3(*v_point) - v3(*origin)),
        _ => return None,
    };
    let n = n.normalize_or_zero();
    (n != DVec3::ZERO).then_some(n)
}

/// How far two unit directions may be off parallel (the sine of the angle between them).
const PARALLEL: f64 = 1e-6;

/// A cone's half angle under which it is a cylinder (radians).
const CONE_FLAT: f64 = 1e-9;

impl Solid {
    /// Its vertices' places.
    pub fn vertex_points(&self) -> Vec<DVec3> {
        self.record.vertices.iter().map(|v| v3(v.point)).collect()
    }

    /// The faces around vertex `v` (of its edges), each once.
    pub fn vertex_faces(&self, v: u32) -> Vec<u32> {
        let mut out: Vec<u32> =
            self.record.edges.iter().filter(|e| e.vertices.contains(&v)).flat_map(|e| e.uses.iter().map(|u| u.face)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// How many edges it has.
    pub fn edge_count(&self) -> usize {
        self.record.edges.len()
    }

    /// The faces edge `e` lies between (two for a manifold edge).
    pub fn edge_faces(&self, e: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self.record.edges.get(e as usize).map_or_else(Vec::new, |e| e.uses.iter().map(|u| u.face).collect());
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The radius of a cylinder beside straight edge `e` whose axis runs along it: a round's
    /// tangent line, a bore's side where it meets another face (not its seam).
    pub fn edge_cylinder(&self, e: u32) -> Option<f64> {
        let EdgeShape::Line { a, b } = self.edge_shape(e)? else { return None };
        let d = (b - a).normalize_or_zero();
        // Between two faces: not a cylinder's seam.
        let faces = self.edge_faces(e);
        if faces.len() < 2 {
            return None;
        }
        faces.into_iter().find_map(|f| match &self.record.faces.get(f as usize)?.surface {
            Surface::Cylinder { frame, radius } => {
                let axis = v3(frame.x_axis).cross(v3(frame.y_axis)).normalize_or_zero();
                (axis.cross(d).length() < PARALLEL).then_some(*radius)
            }
            // A cylinder the kernel gave as a cone of no angle (a round blended again).
            Surface::Cone { frame, radius_at_origin, half_angle } if half_angle.abs() < CONE_FLAT => {
                let axis = v3(frame.x_axis).cross(v3(frame.y_axis)).normalize_or_zero();
                (axis.cross(d).length() < PARALLEL).then_some(radius_at_origin.abs())
            }
            _ => None,
        })
    }

    /// The size of a chamfer edge `e` bounds (its face's edge with either face it cuts, or with
    /// an end): of its faces, a plane strip between two planes, along two parallel straight
    /// edges, slanting to both — the narrowest such strip when both faces are one.
    pub fn edge_chamfer(&self, e: u32) -> Option<ChamferSize> {
        self.edge_faces(e).into_iter().filter_map(|f| self.face_chamfer(f)).min_by(|x, y| x.0.total_cmp(&y.0)).map(|(_, c)| c)
    }

    /// Face `f` as a chamfer: its width and size.
    fn face_chamfer(&self, f: u32) -> Option<(f64, ChamferSize)> {
        let nf = plane_normal(&self.record.faces.get(f as usize)?.surface)?;
        // Its straight edges, each with the plane on its other side.
        let sides: Vec<(DVec3, DVec3, DVec3)> = (0..self.edge_count() as u32)
            .filter(|&e| self.edge_faces(e).contains(&f))
            .filter_map(|e| {
                let EdgeShape::Line { a, b } = self.edge_shape(e)? else { return None };
                let other = self.edge_faces(e).into_iter().find(|&g| g != f)?;
                let n = plane_normal(&self.record.faces.get(other as usize)?.surface)?;
                Some((a, (b - a).normalize_or_zero(), n))
            })
            // Slanting to the face: neither square to it nor in its plane.
            .filter(|&(_, _, n)| (0.02..0.9998).contains(&n.dot(nf).abs()))
            .collect();
        let mut best: Option<(f64, ChamferSize)> = None;
        for (i, &(p1, d, na)) in sides.iter().enumerate() {
            for &(q, d2, nb) in &sides[i + 1..] {
                if d.cross(d2).length() > PARALLEL || na.cross(nb).length() < 1e-3 {
                    continue;
                }
                // Across the strip: the second edge's point level with the first's, each
                // face's trace there, square to the edges, and where they meet (the corner).
                let p2 = q + d * (p1 - q).dot(d);
                let width = p1.distance(p2);
                if width < 1e-9 {
                    continue;
                }
                let (ta, tb) = (d.cross(na), d.cross(nb));
                let den = ta.cross(tb).length_squared();
                let s = (p2 - p1).cross(tb).dot(ta.cross(tb)) / den;
                let c = p1 + ta * s;
                let (la, lb) = (p1.distance(c), p2.distance(c));
                if la < 1e-9 || lb < 1e-9 {
                    continue;
                }
                let corner = ((p1 - c) / la).dot((p2 - c) / lb).clamp(-1.0, 1.0).acos();
                let legs = if la <= lb { [la, lb] } else { [lb, la] };
                if best.is_none_or(|(w, _)| width < w) {
                    best = Some((width, ChamferSize { legs, corner }));
                }
            }
        }
        best
    }

    /// Its planar faces, in the record's order.
    pub fn planar_faces(&self) -> Vec<PlanarFace> {
        let senses = self.face_senses();
        let mut faces: Vec<Option<PlanarFace>> = self
            .record
            .faces
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let normal = plane_normal(&f.surface)?;
                // The side the record's orientation is told of: the surface's own, or that of
                // the NURBS it is parameterised on, about which the outer loop turns.
                let natural = if f.nurbs.is_none() { Some(normal) } else { self.loop_normal(k) };
                let out = senses[k].zip(natural).map(|(forward, n)| if forward { n } else { -n });
                Some(PlanarFace { normal, out, points: Vec::new(), edges: Vec::new(), curved: false })
            })
            .collect();
        for e in 0..self.record.edges.len() {
            let Some(shape) = self.edge_shape(e as u32) else { continue };
            let (a, b) = shape.ends();
            let mut around = self.edge_faces(e as u32);
            around.sort_unstable();
            around.dedup();
            for f in around {
                if let Some(Some(face)) = faces.get_mut(f as usize) {
                    face.edges.push((a, b));
                    face.curved |= matches!(shape, EdgeShape::Circle { .. });
                    for p in [a, b] {
                        if !face.points.iter().any(|q| q.distance_squared(p) < 1e-12) {
                            face.points.push(p);
                        }
                    }
                }
            }
        }
        faces.into_iter().flatten().collect()
    }

    /// Per face, whether its normal out of the material is its surface's natural one, by the
    /// shells of the solid regions.
    fn face_senses(&self) -> Vec<Option<bool>> {
        let mut senses = vec![None; self.record.faces.len()];
        for region in self.record.regions.iter().skip(1).filter(|r| !r.void) {
            for &shell in &region.shells {
                let Some(Shell::Faces { faces, .. }) = self.record.shells.get(shell as usize) else { continue };
                for used in faces {
                    if let Some(sense) = senses.get_mut(used.face as usize) {
                        sense.get_or_insert(used.forward);
                    }
                }
            }
        }
        senses
    }

    /// The side face `k`'s first loop turns counter-clockwise about, by its vertices.
    fn loop_normal(&self, k: usize) -> Option<DVec3> {
        let Loop::Edges { edges } = self.record.faces.get(k)?.loops.first()? else { return None };
        let points: Vec<DVec3> = edges
            .iter()
            .filter_map(|o| {
                let edge = self.record.edges.get(o.edge as usize)?;
                let start = edge.vertices[usize::from(!o.forward)];
                self.record.vertices.get(start as usize).map(|v| v3(v.point))
            })
            .collect();
        let first = *points.first()?;
        let n: DVec3 = points.windows(2).map(|w| (w[0] - first).cross(w[1] - first)).sum();
        let n = n.normalize_or_zero();
        (n != DVec3::ZERO).then_some(n)
    }

    /// Edge `e`'s shape.
    pub fn edge_shape(&self, e: u32) -> Option<EdgeShape> {
        let edge = self.record.edges.get(e as usize)?;
        let point = |i: u32| self.record.vertices.get(i as usize).map(|v| v3(v.point));
        let (a, b) = (point(edge.vertices[0])?, point(edge.vertices[1])?);
        Some(match &edge.curve {
            Curve::Line { .. } => EdgeShape::Line { a, b },
            Curve::Circle { frame, radius } => {
                let (x, y) = (v3(frame.x_axis), v3(frame.y_axis));
                EdgeShape::Circle { centre: v3(frame.origin), normal: x.cross(y).normalize_or_zero(), radius: *radius, a, b }
            }
            _ => EdgeShape::Other { a, b },
        })
    }
}
