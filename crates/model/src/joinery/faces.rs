//! The planar faces of parts, as the joints read them from their records: which way a face
//! looks, the rectangle it is, what another face covers of it, where a line goes through a part.

use glam::{DAffine3, DVec3};
use skraft_kernel::topo::PlanarFace;

/// How far a point may lie from a plane or a side and be on it (mm).
const TOUCH: f64 = 0.01;
/// How far two lengths may differ and be one (mm).
const SAME: f64 = 1e-6;

/// A face's box in its plane: `origin` a corner, `u` along the greater side (`width`), `v` along
/// the lesser (`height`), `n` out of the wood.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Box2 {
    pub origin: DVec3,
    pub u: DVec3,
    pub v: DVec3,
    pub n: DVec3,
    pub width: f64,
    pub height: f64,
    /// The face is that rectangle, not another shape in that box.
    pub exact: bool,
}

/// `v`'s axis, its greatest component positive.
fn upright(v: DVec3) -> DVec3 {
    let a = v.abs();
    let k = if a.x >= a.y && a.x >= a.z {
        v.x
    } else if a.y >= a.z {
        v.y
    } else {
        v.z
    };
    if k < 0.0 { -v } else { v }
}

/// The extents of `points` along `axis` from `from`.
pub(crate) fn extent<'a>(points: impl IntoIterator<Item = &'a DVec3>, from: DVec3, axis: DVec3) -> (f64, f64) {
    points.into_iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
        let x = (*p - from).dot(axis);
        (lo.min(x), hi.max(x))
    })
}

/// The normal of `face` turned out of its part's wood (`points`, its vertices): none when the
/// wood lies on both sides.
pub(crate) fn outward(face: &PlanarFace, points: &[DVec3]) -> Option<DVec3> {
    let at = *face.points.first()?;
    let (lo, hi) = extent(points, at, face.normal);
    if hi <= TOUCH {
        Some(face.normal)
    } else if lo >= -TOUCH {
        Some(-face.normal)
    } else {
        None
    }
}

/// The box of `face`, seen out along `n`, its sides along its longest edge (a square's: the
/// lesser side the one along the part's Z), both towards the positive axis they are nearest.
pub(crate) fn rectangle_axes(face: &PlanarFace, n: DVec3) -> Option<Box2> {
    let longest = face.edges.iter().map(|(a, b)| *b - *a).max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))?;
    let mut u = upright(longest.normalize_or_zero());
    let mut v = upright(n.cross(u).normalize_or_zero());
    let at = *face.points.first()?;
    let (mut width, mut height) = {
        let (a, b) = (extent(&face.points, at, u), extent(&face.points, at, v));
        (a.1 - a.0, b.1 - b.0)
    };
    if height > width + SAME || ((height - width).abs() <= SAME && u.z.abs() > v.z.abs()) {
        std::mem::swap(&mut u, &mut v);
        std::mem::swap(&mut width, &mut height);
    }
    if width <= TOUCH || height <= TOUCH {
        return None;
    }
    let (au, av) = (extent(&face.points, at, u), extent(&face.points, at, v));
    let origin = at + u * au.0 + v * av.0;
    // A rectangle: no arc, every edge on a side of the box.
    let on = |x: f64, to: f64| (x - to).abs() <= TOUCH;
    let exact = !face.curved
        && face.edges.iter().all(|(a, b)| {
            let (a, b) = (*a - origin, *b - origin);
            [(u, 0.0), (u, width), (v, 0.0), (v, height)].iter().any(|(axis, to)| on(a.dot(*axis), *to) && on(b.dot(*axis), *to))
        });
    Some(Box2 { origin, u, v, n, width, height, exact })
}

/// How much of the box `face` the face of `points` covers, by their boxes (mm²).
pub(crate) fn covered(face: &Box2, points: &[DVec3]) -> f64 {
    let (au, av) = (extent(points, face.origin, face.u), extent(points, face.origin, face.v));
    (au.1.min(face.width) - au.0.max(0.0)).max(0.0) * (av.1.min(face.height) - av.0.max(0.0)).max(0.0)
}

/// `faces` moved by `t`.
pub(crate) fn placed_faces(faces: Vec<PlanarFace>, t: &DAffine3) -> Vec<PlanarFace> {
    faces
        .into_iter()
        .map(|f| PlanarFace {
            normal: t.transform_vector3(f.normal).normalize_or_zero(),
            points: f.points.iter().map(|p| t.transform_point3(*p)).collect(),
            edges: f.edges.iter().map(|(p, q)| (t.transform_point3(*p), t.transform_point3(*q))).collect(),
            curved: f.curved,
        })
        .collect()
}

/// Does the face `f` (out along `n`) hold `p`: in its plane, within its box?
pub(crate) fn holds(f: &PlanarFace, n: DVec3, p: DVec3) -> bool {
    let Some(r) = rectangle_axes(f, n) else { return false };
    let d = p - r.origin;
    let (a, b) = (d.dot(r.u), d.dot(r.v));
    d.dot(r.n).abs() <= 0.5 && a >= -TOUCH && a <= r.width + TOUCH && b >= -TOUCH && b <= r.height + TOUCH
}

/// The face of a part's outside (`faces`, `points`: its own) at `p`, by its box: the face of
/// `p`'s plane holding it.
pub(crate) fn face_at(faces: &[PlanarFace], points: &[DVec3], p: DVec3) -> Option<Box2> {
    faces.iter().find_map(|f| {
        let n = outward(f, points)?;
        holds(f, n, p).then(|| rectangle_axes(f, n)).flatten()
    })
}
