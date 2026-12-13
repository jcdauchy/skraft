//! The planar faces of parts, as the joints read them from their records: which way a face
//! looks, the rectangle it is, what another face covers of it, where a line goes through a part.

use glam::{DAffine3, DVec2, DVec3};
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

/// The normal of `face` out of its part's wood: as the solid's shells tell it; else, for a
/// face at the edge of the part (`points`, its vertices), away from the wood.
pub(crate) fn outward(face: &PlanarFace, points: &[DVec3]) -> Option<DVec3> {
    if face.out.is_some() {
        return face.out;
    }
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

/// The points of the edges of `faces` lying in the plane through `origin` (normal `n`) that a
/// joint standing there is on: the runs of connected edges whose box, along `u` and `v`, meets
/// that of `feet`, the joint's own points in the plane. A face elsewhere in the same plane (a
/// lug, the other leg of a U) is none of its. All of them when the joint has no point there.
pub(crate) fn met<'a>(
    faces: impl IntoIterator<Item = &'a PlanarFace>,
    origin: DVec3,
    n: DVec3,
    (u, v): (DVec3, DVec3),
    feet: &[DVec3],
) -> Vec<DVec3> {
    let level = |p: DVec3| (p - origin).dot(n).abs() <= TOUCH;
    let mut runs: Vec<Vec<DVec3>> = Vec::new();
    for (a, b) in faces.into_iter().flat_map(|f| f.edges.iter().copied()).filter(|(a, b)| level(*a) && level(*b)) {
        let joins = |run: &Vec<DVec3>| run.iter().any(|p| p.distance(a) <= TOUCH || p.distance(b) <= TOUCH);
        let (hit, mut rest): (Vec<_>, Vec<_>) = runs.into_iter().partition(joins);
        let mut run = vec![a, b];
        run.extend(hit.into_iter().flatten());
        rest.push(run);
        runs = rest;
    }
    let boxed = |points: &[DVec3]| {
        let (au, av) = (extent(points, origin, u), extent(points, origin, v));
        (DVec2::new(au.0, av.0), DVec2::new(au.1, av.1))
    };
    let (lo, hi) = boxed(feet);
    let touches = |run: &Vec<DVec3>| {
        let (a, b) = boxed(run);
        feet.is_empty() || (a.cmple(hi + DVec2::splat(TOUCH)).all() && b.cmpge(lo - DVec2::splat(TOUCH)).all())
    };
    runs.into_iter().filter(touches).flatten().collect()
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
            out: f.out.map(|n| t.transform_vector3(n).normalize_or_zero()),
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

/// Is `q`, in the plane of the face whose normal is `n`, inside it: a ray from it crosses its
/// edges an odd number of times.
pub(crate) fn inside(f: &PlanarFace, n: DVec3, q: DVec3) -> bool {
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
pub(crate) fn stretches(faces: &[PlanarFace], o: DVec3, d: DVec3) -> Vec<(f64, f64)> {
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

/// The shortest distance between two segments.
fn segments(p0: DVec3, p1: DVec3, q0: DVec3, q1: DVec3) -> f64 {
    let (d, e, r) = (p1 - p0, q1 - q0, p0 - q0);
    let (a, b, c, ee, ff) = (d.length_squared(), d.dot(e), d.dot(r), e.length_squared(), e.dot(r));
    let cross = a * ee - b * b;
    let mut s = if cross > 1e-12 * a * ee { ((b * ff - c * ee) / cross).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = if ee > 0.0 { (b * s + ff) / ee } else { 0.0 };
    if !(0.0..=1.0).contains(&t) {
        t = t.clamp(0.0, 1.0);
        s = if a > 0.0 { ((b * t - c) / a).clamp(0.0, 1.0) } else { 0.0 };
    }
    (p0 + d * s).distance(q0 + e * t)
}

/// Does an edge of `a` go through a face of `b`?
fn pierces(a: &[PlanarFace], b: &[PlanarFace]) -> bool {
    a.iter().flat_map(|f| f.edges.iter()).any(|(p, q)| {
        b.iter().any(|g| {
            let Some(&on) = g.points.first() else { return false };
            let (dp, dq) = ((*p - on).dot(g.normal), (*q - on).dot(g.normal));
            dp * dq < 0.0 && dp.abs() > TOUCH && dq.abs() > TOUCH && inside(g, g.normal, *p + (*q - *p) * (dp / (dp - dq)))
        })
    })
}

/// Does `b` hold a corner of `a`?
fn holds_a_corner(b: &[PlanarFace], a: &[PlanarFace]) -> bool {
    let askew = DVec3::new(0.577, 0.5781, 0.5769).normalize();
    a.iter().find_map(|f| f.points.first()).is_some_and(|p| stretches(b, *p, askew).iter().any(|(from, to)| *from < -TOUCH && *to > TOUCH))
}

/// The shortest distance between the flat faces of two parts, in the same axes: none when they
/// meet or run into one another.
pub(crate) fn apart(a: &[PlanarFace], b: &[PlanarFace]) -> Option<f64> {
    if pierces(a, b) || pierces(b, a) || holds_a_corner(a, b) || holds_a_corner(b, a) {
        return None;
    }
    let mut best = f64::INFINITY;
    // Each corner of one over a face of the other.
    for (from, to) in [(a, b), (b, a)] {
        for p in from.iter().flat_map(|f| f.points.iter()) {
            for g in to {
                let Some(&on) = g.points.first() else { continue };
                let height = (*p - on).dot(g.normal);
                if height.abs() < best && inside(g, g.normal, *p - g.normal * height) {
                    best = height.abs();
                }
            }
        }
    }
    for (p0, p1) in a.iter().flat_map(|f| f.edges.iter()) {
        for (q0, q1) in b.iter().flat_map(|f| f.edges.iter()) {
            best = best.min(segments(*p0, *p1, *q0, *q1));
        }
    }
    (best.is_finite() && best > TOUCH).then_some(best)
}
