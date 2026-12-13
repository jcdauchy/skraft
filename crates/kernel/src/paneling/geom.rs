//! The geometry OpenCutList's paneling reads as SketchUp gives it (`Geom`: its intersections,
//! `on_plane?`, `on_line?`, `parallel?`), with Skraft's thresholds, in millimetres: each one a
//! round value for what it means, not OCL's inch ones converted.

use glam::DVec3;

/// Two points closer are one, a point closer to a plane or a line lies on it: a hundredth of a
/// millimetre.
pub(super) const TOLERANCE: f64 = 0.01;

/// A length that counts as none: a height on a level, a corner on a fan plane, a half space
/// flush with a level.
pub(super) const NIL: f64 = 1e-5;

/// An area that counts as none: a trim, a section's polygon, a side.
pub(super) const AREA_NIL: f64 = 1e-3;

/// The least area of a zone given up on a level.
pub(super) const ZONE_AREA: f64 = 0.1;

/// What a clip is grown by, so that it cuts a notch rather than touch the outline: a micron.
pub(super) const GROW: f64 = 1e-3;

/// How far around a corner a zone is looked for: ten times the thickness, at least 250 mm, a
/// size only.
pub(super) fn zone_radius(thickness: f64) -> f64 {
    10.0 * thickness.abs().max(25.0)
}

/// How far a cut turning about a cylinder goes past the angle `angle` it must reach (radians):
/// a thousandth plus a twentieth of it, over the facets' chords.
pub(super) fn past_angle(angle: f64) -> f64 {
    1e-3 + 0.05 * angle
}

/// A plane by a point and a normal of any length (SketchUp's `[point, vector]`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Plane {
    pub point: DVec3,
    pub normal: DVec3,
}

/// A line by a point and a direction of any length.
#[derive(Clone, Copy, Debug)]
pub(super) struct Line {
    pub point: DVec3,
    pub direction: DVec3,
}

impl Plane {
    pub fn new(point: DVec3, normal: DVec3) -> Plane {
        Plane { point, normal }
    }

    fn unit(&self) -> DVec3 {
        self.normal.normalize()
    }
}

/// `Point3d#==`.
pub(super) fn same(a: DVec3, b: DVec3) -> bool {
    a.distance(b) < TOLERANCE
}

/// `Vector3d#valid?`.
pub(super) fn valid(v: DVec3) -> bool {
    v.length() > 1e-10
}

/// `Vector3d#parallel?`: the sine of their angle under 0.001.
pub(super) fn parallel(a: DVec3, b: DVec3) -> bool {
    let (la, lb) = (a.length(), b.length());
    if la <= 1e-10 || lb <= 1e-10 {
        return false;
    }
    a.cross(b).length() / (la * lb) < 0.001
}

/// `Point3d#on_plane?`.
pub(super) fn on_plane(p: DVec3, plane: &Plane) -> bool {
    (p - plane.point).dot(plane.unit()).abs() < TOLERANCE
}

/// `Point3d#on_line?`, the line through `point` along `direction` (never on a line of no
/// direction, as SketchUp's NaN compares).
pub(super) fn on_line(p: DVec3, point: DVec3, direction: DVec3) -> bool {
    if !valid(direction) {
        return false;
    }
    let d = direction.normalize();
    let v = p - point;
    (v - d * v.dot(d)).length() < TOLERANCE
}

/// `Point3d#offset(vector, length)`.
pub(super) fn offset(p: DVec3, v: DVec3, length: f64) -> DVec3 {
    p + v.normalize() * length
}

/// `Point3d#project_to_plane`.
pub(super) fn project(p: DVec3, plane: &Plane) -> DVec3 {
    let n = plane.unit();
    p - n * (p - plane.point).dot(n)
}

/// `Geom.intersect_plane_plane`: the line through the point nearest the origin.
pub(super) fn plane_plane(a: &Plane, b: &Plane) -> Option<Line> {
    let (n1, n2) = (a.unit(), b.unit());
    let direction = n1.cross(n2);
    if direction.length() < 1e-10 {
        return None;
    }
    let (d1, d2) = (n1.dot(a.point), n2.dot(b.point));
    let c = direction.length_squared();
    let point = (n2.cross(direction) * d1 + direction.cross(n1) * d2) / c;
    Some(Line { point, direction: direction.normalize() })
}

/// `Geom.intersect_line_line`: the middle of their closest points, none when nearly parallel or
/// passing apart.
pub(super) fn line_line(a: &Line, b: &Line) -> Option<DVec3> {
    let (p1, d1) = (a.point, a.direction.normalize());
    let (p2, d2) = (b.point, b.direction.normalize());
    if d1.cross(d2).length() < 1e-5 {
        return None;
    }
    let w = p1 - p2;
    let bb = d1.dot(d2);
    let d = d1.dot(w);
    let e = d2.dot(w);
    let denominator = 1.0 - bb * bb;
    let s = (bb * e - d) / denominator;
    let t = (e - bb * d) / denominator;
    let q1 = p1 + d1 * s;
    let q2 = p2 + d2 * t;
    if (q1 - q2).length() >= TOLERANCE {
        return None;
    }
    Some((q1 + q2) * 0.5)
}

/// `Geom.intersect_line_plane`.
pub(super) fn line_plane(line: &Line, plane: &Plane) -> Option<DVec3> {
    let (p, d) = (line.point, line.direction.normalize());
    let n = plane.unit();
    let denominator = d.dot(n);
    if denominator.abs() < 1e-6 {
        return None;
    }
    let t = (plane.point - p).dot(n) / denominator;
    Some(p + d * t)
}

/// `Vector3d#axes`: x = Y × z when z is along Z, else Z × z.
pub(super) fn axes(normal: DVec3) -> (DVec3, DVec3, DVec3) {
    let z = normal.normalize();
    let x = if parallel(z, DVec3::Z) { DVec3::Y.cross(z) } else { DVec3::Z.cross(z) }.normalize();
    let y = z.cross(x).normalize();
    (x, y, z)
}

/// `Geom::Transformation.axes(origin, x, y, z)`, orthonormal: to it and back.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub origin: DVec3,
    pub x: DVec3,
    pub y: DVec3,
    pub z: DVec3,
}

impl Frame {
    /// The frame of a level plane, its axes SketchUp's.
    pub fn of(plane: &Plane) -> Frame {
        let (x, y, z) = axes(plane.normal);
        Frame { origin: plane.point, x, y, z }
    }

    pub fn local(&self, p: DVec3) -> DVec3 {
        let v = p - self.origin;
        DVec3::new(v.dot(self.x), v.dot(self.y), v.dot(self.z))
    }

    pub fn world(&self, p: DVec3) -> DVec3 {
        self.origin + self.x * p.x + self.y * p.y + self.z * p.z
    }
}

/// `Geom.point_in_polygon_2D`: z ignored, within the tolerance of the border it is on it.
pub(super) fn point_in_polygon_2d(p: DVec3, polygon: &[DVec3], check_border: bool) -> bool {
    let n = polygon.len();
    let on_border = (0..n).any(|i| segment_distance_2d(p, polygon[i], polygon[(i + 1) % n]) < TOLERANCE);
    if on_border {
        return check_border;
    }
    let mut inside = false;
    for i in 0..n {
        let a = polygon[i];
        let b = polygon[(i + n - 1) % n];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

fn segment_distance_2d(p: DVec3, a: DVec3, b: DVec3) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 { 0.0 } else { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) };
    ((p.x - a.x - t * dx).powi(2) + (p.y - a.y - t * dy).powi(2)).sqrt()
}

/// The 2D polygon operations the paneling makes (OpenCutList's Clippy's), by `i_overlay` on a
/// grid of a nanometre (i64): a path is a closed loop, counter-clockwise when positive.
pub(super) mod clip {
    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::core::overlay_rule::OverlayRule;
    use i_overlay::float::scale::FixedScaleFloatOverlay;
    use i_overlay::mesh::float::outline::offset::OutlineOffset;
    use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};

    pub type Path = Vec<[f64; 2]>;
    pub type Paths = Vec<Path>;
    pub use i_overlay::core::fill_rule::FillRule as Fill;

    /// The grid: a nanometre.
    const SCALE: f64 = 1e6;

    pub fn path(points: impl IntoIterator<Item = (f64, f64)>) -> Path {
        points.into_iter().map(|(x, y)| [x, y]).collect()
    }

    /// The shapes' loops, outlines counter-clockwise, holes clockwise; none if the input does not
    /// fit the grid.
    fn execute(rule: OverlayRule, fill: FillRule, subjects: &Paths, clips: &Paths) -> Paths {
        match subjects.overlay_with_fixed_scale_as::<i64>(clips, rule, fill, SCALE) {
            Ok(shapes) => shapes.into_iter().flatten().collect(),
            Err(_) => Paths::new(),
        }
    }

    pub fn union(fill: FillRule, subjects: &Paths) -> Paths {
        execute(OverlayRule::Subject, fill, subjects, &Paths::new())
    }

    pub fn intersection(fill: FillRule, subjects: &Paths, clips: &Paths) -> Paths {
        execute(OverlayRule::Intersect, fill, subjects, clips)
    }

    pub fn difference(fill: FillRule, subjects: &Paths, clips: &Paths) -> Paths {
        execute(OverlayRule::Difference, fill, subjects, clips)
    }

    /// `path`, either way round, grown by `delta`, its corners mitred.
    pub fn grow(path: &Path, delta: f64) -> Paths {
        // A clockwise path reads as a hole, which would shrink: the trims come either way round.
        let path: Path = if area(path) < 0.0 { path.iter().rev().copied().collect() } else { path.clone() };
        let style = OutlineStyle::new(delta).line_join(LineJoin::Miter(0.01 * std::f64::consts::PI));
        path.outline(&style).into_iter().flatten().collect()
    }

    /// The signed area, positive counter-clockwise.
    pub fn area(path: &Path) -> f64 {
        let n = path.len();
        (0..n)
            .map(|i| {
                let (a, b) = (path[i], path[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            / 2.0
    }

    pub fn is_positive(path: &Path) -> bool {
        area(path) >= 0.0
    }
}
