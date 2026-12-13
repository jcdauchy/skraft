//! Prism: click the corners of an outline, close it, then pull its height
//! (docs/tools/prism.md), after OpenCutList's `SmartDrawPolygonActionHandler`. The part
//! made is a prism, its profile kept in its blank's recipe.
//!
//! - The first point is the box's (the plane aimed at, the arrows locking it, the copy modifier
//!   held for a face's centroid and Shift tapped then for its whole outline, the other modifier
//!   to measure from a corner). A plane locked there stays for the whole outline.
//! - Then each click adds a corner, inferred with the lines through the last one; the arrows
//!   lock an axis through it; an endless guide towards the cursor takes the axis colour, the
//!   side the plane's (bold in the held line's when locked). The plane follows OCL's: through the first corner as the box's
//!   second corner sets it (a second corner straight off it, along its normal, kept: the
//!   plane through that side the eye faces, as an upright edge's), then through the first two and the cursor's point, set from three
//!   corners on. From three corners, the cursor snaps to a placed corner
//!   near it, and a click there closes the outline (as a double-click, or Enter); from two, it
//!   snaps to the foot of a placed corner on the line it draws (OCL's alignment).
//!   The placed corners are the inference's own points: their axes inferred, a locked line too.
//! - Sides: lines only, as OCL's (docs/decisions/0076-profiles-as-corners-with-radii.md): a
//!   click places a corner, always. Once the plane is set, the part placed has the Profile
//!   tool's grips: a round inside each corner between two placed sides (its fillet's radius,
//!   [`DrawGrip::Round`], snapping to where it meets a neighbour's fillet) and a diamond in each placed side's middle (its sagitta,
//!   [`DrawGrip::Bend`]), shown when set or near the cursor; taken by a click (dropped by
//!   another) or a drag, typed while held (a radius; a sagitta, or a radius with `r`), Esc
//!   giving the gesture back. A diamond held draws its measure dashed (the chord and the
//!   sagitta, or the radius from the centre); the copy modifier tapped then turns it, sagitta
//!   or radius (typed without `r`), kept for the next diamonds. A corner's own radius wins over the « Fillet » option.
//! - The copy modifier tapped reverses the way corners are added (before the first instead of
//!   after the last); Shift tapped adds a guide from the last corner towards the cursor.
//! - Esc takes away the last corner placed; from the height, back to the corners.
//! - The height is the box's.
//! - The "Offset" option (the box's and the cylinder's, `3x` at any step) moves the outline
//!   made ([`profile::offset`], as SolidCraft's sketch offset, a side it turns over taken out as
//!   Clipper does), then the "Fillet" option (`5r`) rounds its corners (not where sides run on tangent),
//!   recorded as radii on them ([`profile::with_fillets`], made arcs by [`profile::rounded`]):
//!   the outline drawn is dashed then, the one made solid.
//!
//! **Turning** (the « Tournage » tool, docs/tools/turned-bodies.md, [`PrismTool::turning`]): the axis first —
//! two points, inferred as a line's (a typed length for the second; only its origin is
//! marked, no length shown) —, then the half profile, its points inferred on the axis and
//! its origin too ([`Tool::infer_line`]),
//! drawn as the outline above in the plane through the axis and its first point (inferred
//! anywhere: on a face, an edge; over nothing, on the horizontal plane through the axis's
//! start — the plane through the axis facing the eye when that one is seen edge on); a
//! first point on the axis leaves it free, each point then inferred as the first one and the
//! plane through the axis and the cursor's, until a corner off the axis sets it —
//! locked from then on, on one side of the axis; closed by hand, it is turned a whole turn about the axis at once (no
//! height). Before the first point, its radius from the axis is drawn dashed and measured,
//! with the circle it turns along, faint. Its mirror across the axis is drawn dashed meanwhile. A profile across the axis is
//! refused. The body's Z is the axis, its X towards the profile. Options: the fillet,
//! reversed (no offset).

use super::*;
use crate::tools::profile::{asked, endpoint_ink, fillet_met, fillet_snapped, reduced};
use crate::tools::{Lock, PointMarker, PointShape};
use crate::vcb::PointRef;
use skraft_model::{GuideShape, Operation};

/// The option: new corners go before the first one (OCL's `measure_reversed`, saved).
const REVERSED: &str = "reversed";
/// Turning: how opaque (a share of the ink's) the circle the profile's first point turns along
/// is drawn.
const RADIUS_CIRCLE_ALPHA: f32 = 0.35;
/// How opaque (a share of the ink's) the guide towards the cursor is along no axis: fainter
/// than the sides it leads.
const GUIDE_ALPHA: f32 = 0.35;
/// How near a placed corner (pixels) the cursor snaps to it.
const CORNER_PX: f64 = 10.0;
/// How near the foot of a placed corner (pixels) the cursor snaps to it (OCL's 30 px aperture,
/// across).
const ALIGN_PX: f64 = 15.0;
/// How near a grip of the outline drawn (pixels) the cursor takes it; one not set yet (a sharp
/// corner's round, a straight side's diamond), nearer still: a click there places a corner
/// otherwise.
const GRIP_PX: f64 = 10.0;
const UNSET_GRIP_PX: f64 = 6.0;
/// How long on screen (pixels) a placed side must be for its grips (its diamond, the rounds at
/// its ends) to be offered: shorter, they would crowd the corners (zoom in for them).
const GRIP_SIDE_PX: f64 = 60.0;
/// How near a grip's place (pixels) the cursor shows a grip not set yet (a sharp corner's
/// round, a straight side's diamond).
const NEAR_PX: f64 = 40.0;
/// How far inside a sharp corner (pixels) its round grip shows.
const FILLET_INSET_PX: f64 = 18.0;
/// How near the chord or the half circle (pixels) a side's diamond snaps to it.
const SNAP_PX: f64 = 10.0;
/// A placed corner's radius not set by its grip: the « Fillet » option's, applied when the
/// outline is made ([`resolved`]). Never leaves the tool.
const UNSET: f64 = -1.0;

/// A grip of the outline drawn (§ module doc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DrawGrip {
    /// The fillet of the corner `i` (along the outline), between two placed sides.
    Round(usize),
    /// The middle of the placed side leaving the corner `i`: its sagitta.
    Bend(usize),
}

/// A grip taken while drawing: the corners as they were, whether it is dragged (dropped on
/// release) or was clicked (dropped by the next click), and the « Fillet » option's radius
/// then (a corner's without its own).
#[derive(Clone, Debug)]
struct Held {
    grip: DrawGrip,
    base: Corners,
    drag: bool,
    option: f64,
}
#[derive(Default)]
pub struct PrismTool {
    state: State,
    first: First,
    /// The cursor's point while placing corners.
    cursor: Option<Cursor>,
    snap: Option<Inference>,
    /// The saved options, as the editor last gave them.
    pull_centered: bool,
    reversed: bool,
    /// Where a click just closed the outline: the double-click that may follow there is that
    /// click's, not a call for the last height.
    closed_at: Option<DVec2>,
    /// The grip of the outline drawn under the cursor, and the one taken.
    over: Option<DrawGrip>,
    held: Option<Held>,
    /// A side's bend is measured and typed by its radius (the copy modifier tapped while a
    /// diamond is held), else by its sagitta.
    by_radius: bool,
    /// The cursor's last place (pixels): the grips near it show.
    hover_px: Option<DVec2>,
    /// Turning the outline about an axis rather than pulling it (§ module doc).
    turning: bool,
    /// Turning: the axis's first point (axes), then the axis.
    axis_start: Option<DVec3>,
    axis: Option<Axis>,
    /// Turning, before the outline: the cursor's point (axes), and once the axis is set the
    /// normal of the plane through it and that point.
    aim: Option<DVec3>,
    aim_n: Option<DVec3>,
}

/// The axis a half profile is turned about (axes): from `a` to `b` (`d` the unit way); `n`, the
/// normal of the plane through it facing the eye when it was set (the profile's plane when its
/// first point lies on the axis or over nothing).
#[derive(Clone, Copy, Debug)]
struct Axis {
    a: DVec3,
    b: DVec3,
    d: DVec3,
    n: DVec3,
}

impl Axis {
    /// The normal of the plane through the axis and `q`, towards the eye along `ray`; the
    /// facing plane's when `q` lies on the axis.
    fn plane_through(&self, q: DVec3, ray: DVec3) -> DVec3 {
        let off = q - self.a;
        let off = off - self.d * off.dot(self.d);
        if off.length() < MIN {
            return self.n;
        }
        to_axis(facing(self.d.cross(off).normalize(), ray))
    }

    /// Does `p` lie on the axis (the line through it)?
    fn on(&self, p: DVec3) -> bool {
        let off = p - self.a;
        (off - self.d * off.dot(self.d)).length() < ON
    }

    /// The normal of the plane through the axis and `q`, on the side of `like`; none when `q`
    /// lies on the axis.
    fn plane_at(&self, q: DVec3, like: DVec3) -> Option<DVec3> {
        let off = q - self.a;
        let m = self.d.cross(off - self.d * off.dot(self.d)).try_normalize().filter(|_| !self.on(q))?;
        Some(to_axis(if m.dot(like) < 0.0 { -m } else { m }))
    }

    /// `p` mirrored across the axis, in its plane.
    fn mirror(&self, p: DVec3) -> DVec3 {
        let on = self.a + self.d * (p - self.a).dot(self.d);
        on * 2.0 - p
    }
}

#[derive(Default, Clone)]
enum State {
    #[default]
    First,
    Corners(Corners),
    /// The outline closed: the profile (in `f`'s plane, from its origin), the corner it was
    /// closed on (axes), and the height so far.
    Height {
        corners: Corners,
        f: Frame,
        profile: Vec<Corner>,
        end: DVec3,
        h: f64,
    },
}

/// The corners placed (axes coordinates) and the plane they set.
#[derive(Clone, Debug)]
struct Corners {
    /// Along the outline.
    along: Vec<DVec3>,
    /// Per corner, the middle of the side leaving it when an arc (the last: the closing side).
    mids: Vec<Option<DVec3>>,
    /// Per corner, its fillet's radius set by its grip (none: the « Fillet » option's).
    fillets: Vec<Option<f64>>,
    /// In the order they were placed (Esc takes the last away).
    placed: Vec<DVec3>,
    /// The plane's normal so far (towards the eye); set from three corners on, from the first
    /// arc, or when locked.
    n: DVec3,
    /// The normal locked at the first point (the arrows, ↓), for the whole outline.
    locked: Option<DVec3>,
    /// The direction the first click gave (an edge aimed at): the sides of the second corner's
    /// plane.
    dir: Option<DVec3>,
    /// Turning, every corner on the axis so far: no plane yet, the cursor's point gives it
    /// (the plane through the axis and it), until a corner off the axis locks it.
    free: bool,
}

/// The cursor's point while placing corners: where it is (axes), the plane's normal with it,
/// the placed corner it snaps to (an index along the outline), or the corner whose foot on the
/// line drawn it snaps to.
#[derive(Clone, Copy, Debug)]
struct Cursor {
    p: DVec3,
    /// The anchor and the point, in the world (the measurements box's typed points).
    world: (DVec3, DVec3),
    n: DVec3,
    on_corner: Option<usize>,
    aligned: Option<DVec3>,
}

impl Corners {
    fn new(p: DVec3, n: DVec3, locked: Option<DVec3>, dir: Option<DVec3>) -> Corners {
        Corners { along: vec![p], mids: vec![None], fillets: vec![None], placed: vec![p], n: locked.unwrap_or(n), locked, dir, free: false }
    }

    fn arcs(&self) -> bool {
        self.mids.iter().any(Option::is_some)
    }

    /// Is the plane set (from three corners, an arc, or locked; turning, by a corner off the
    /// axis)?
    fn plane_set(&self) -> bool {
        self.locked.is_some() || !self.free && (self.along.len() >= 3 || self.arcs())
    }

    /// The plane's frame, on the first corner.
    fn frame(&self) -> Frame {
        Frame::new(self.along[0], self.n, None)
    }

    /// The corner new sides start from: the last one, or the first, reversed.
    fn anchor(&self, reversed: bool) -> DVec3 {
        if reversed { self.along[0] } else { self.along[self.along.len() - 1] }
    }

    /// The other end of the outline: where it closes back to.
    fn other_end(&self, reversed: bool) -> DVec3 {
        if reversed { self.along[self.along.len() - 1] } else { self.along[0] }
    }

    /// Adds the corner `p` (with the plane `n`), the side reaching it an arc through `mid` or
    /// straight.
    fn add(&mut self, p: DVec3, n: DVec3, mid: Option<DVec3>, reversed: bool) {
        // The plane follows the cursor's until set.
        let set = self.plane_set();
        if reversed {
            self.along.insert(0, p);
            self.mids.insert(0, mid);
            self.fillets.insert(0, None);
        } else {
            let k = self.mids.len();
            self.mids[k - 1] = mid;
            self.along.push(p);
            self.mids.push(None);
            self.fillets.push(None);
        }
        self.placed.push(p);
        if !set {
            self.n = n;
        }
    }

    /// Takes the last corner placed away; `false` when none is left.
    fn remove_last(&mut self) -> bool {
        if let Some(p) = self.placed.pop()
            && let Some(i) = self.along.iter().position(|q| *q == p)
        {
            let n = self.along.len();
            // The side into it now runs on to the next corner: straight again.
            let before = (i + n - 1) % n;
            self.along.remove(i);
            self.mids.remove(i);
            self.fillets.remove(i);
            if !self.along.is_empty() {
                let before = if before > i { before - 1 } else { before.min(self.along.len() - 1) };
                self.mids[before] = None;
            }
        }
        !self.along.is_empty()
    }

    /// The outline in the plane of `f`, closed by its last side; a corner's radius [`UNSET`]
    /// when its grip set none.
    fn outline(&self, f: &Frame) -> Vec<Corner> {
        let n = self.along.len();
        (0..n)
            .map(|i| Corner {
                fillet: self.fillets[i].unwrap_or(UNSET),
                ..Corner::arc(local2(f, self.along[i]), bulge_in(f, self.along[i], self.mids[i], self.along[(i + 1) % n]))
            })
            .collect()
    }

    /// The part placed as its grips see it (the plane set): the outline closed, its first and
    /// last corners sharp (a side of theirs not placed yet), the others with their radius, the
    /// « Fillet » option's `fillet` when unset.
    fn drawn(&self, f: &Frame, fillet: f64) -> Vec<Corner> {
        let k = self.along.len();
        let mut p = resolved(&self.outline(f), fillet);
        for i in [0, k - 1] {
            p[i].fillet = 0.0;
        }
        p
    }
}

/// `p` in the plane of `f`.
fn local2(f: &Frame, p: DVec3) -> DVec2 {
    f.local(p).truncate()
}

/// The point `p` of the plane of `f`.
fn at3(f: &Frame, p: DVec2) -> DVec3 {
    f.at(p.extend(0.0))
}

/// The bulge of the side from `a` to `b` through `mid` (straight without), in the plane of `f`.
fn bulge_in(f: &Frame, a: DVec3, mid: Option<DVec3>, b: DVec3) -> f64 {
    mid.map_or(0.0, |m| profile::bulge_through(local2(f, a), local2(f, m), local2(f, b)))
}

/// The side from `a` to `b` through `mid`, in the plane of `f`.
fn side_in(f: &Frame, a: DVec3, mid: Option<DVec3>, b: DVec3) -> profile::Side {
    profile::Side::new(local2(f, a), local2(f, b), bulge_in(f, a, mid, b))
}

/// Points along the side from `a` to `b` through `mid` (axes).
fn side_points(f: &Frame, a: DVec3, mid: Option<DVec3>, b: DVec3) -> Vec<DVec3> {
    side_in(f, a, mid, b).points(STEP).into_iter().map(|p| at3(f, p)).collect()
}

/// A face's outline: each corner, with the middle of the side leaving it when an arc.
type Outline3 = Vec<(DVec3, Option<DVec3>)>;

/// The ordered outer outline of the planar face `face` (world), its sides straight or arcs: the
/// corners, each with the middle of the side leaving it when an arc; its sides chained into
/// loops, the one of largest area. A disc is two half circles. None when a side is another curve.
fn outer_loop(face: &Face) -> Option<Outline3> {
    const SAME: f64 = 1e-3;
    if face.sides.is_empty() && face.arcs.is_empty() {
        let (c, r) = face.disc?;
        let u = face.normal.any_orthonormal_vector();
        let v = face.normal.cross(u);
        return Some(vec![(c + u * r, Some(c + v * r)), (c - u * r, Some(c - v * r))]);
    }
    let mut sides: Vec<(DVec3, DVec3, Option<DVec3>)> =
        face.sides.iter().map(|(a, b)| (*a, *b, None)).chain(face.arcs.iter().map(|(a, b, m)| (*a, *b, Some(*m)))).collect();
    let mut best: Option<(f64, Outline3)> = None;
    while let Some((a, b, m)) = sides.pop() {
        let mut lp = vec![(a, m)];
        let mut end = b;
        while end.distance(a) > SAME {
            let i = sides.iter().position(|(p, q, _)| p.distance(end) < SAME || q.distance(end) < SAME)?;
            let (p, q, m) = sides.swap_remove(i);
            lp.push((end, m));
            end = if p.distance(end) < SAME { q } else { p };
        }
        // The area of the polygon through the corners and the arcs' middles, to tell the outer
        // loop.
        let pts: Vec<DVec3> = lp.iter().flat_map(|(p, m)| std::iter::once(*p).chain(*m)).collect();
        let area = (0..pts.len()).map(|i| pts[i].cross(pts[(i + 1) % pts.len()])).sum::<DVec3>().dot(face.normal).abs();
        if pts.len() >= 3 && best.as_ref().is_none_or(|(a, _)| area > *a) {
            best = Some((area, lp));
        }
    }
    // Every corner of the face on a side (none on another curve).
    let (_, lp) = best?;
    let on = |c: &DVec3| {
        face.sides.iter().any(|(a, b)| a.distance(*c) < SAME || b.distance(*c) < SAME)
            || face.arcs.iter().any(|(a, b, _)| a.distance(*c) < SAME || b.distance(*c) < SAME)
    };
    face.corners.iter().all(on).then_some(lp)
}

/// Why the offset refuses the outline, for the status bar.
fn offset_refused(e: profile::OffsetError) -> String {
    match e {
        profile::OffsetError::Empty => t!("tool.shape.say.offset_empty"),
        profile::OffsetError::Crossed => t!("tool.prism.say.offset_crossed"),
    }
}

/// `p` with its corners' radii [`UNSET`] given `fillet` (the « Fillet » option's) where a
/// fillet can round them, none elsewhere (where the sides run on tangent).
fn resolved(p: &[Corner], fillet: f64) -> Vec<Corner> {
    (0..p.len())
        .map(|i| {
            let c = p[i];
            if c.fillet >= 0.0 {
                return c;
            }
            let r = if fillet > 0.0 && profile::fillet_bisector(p, i).is_some() { fillet } else { 0.0 };
            Corner { fillet: r, ..c }
        })
        .collect()
}

/// The outline made from the one drawn: offset (each corner's radius carried), then the
/// « Fillet » option's radius on the corners whose grip set none (§ module doc). Its shape:
/// [`profile::rounded`].
fn made(cx: &Cx<'_>, drawn: &[Corner]) -> Result<Vec<Corner>, profile::OffsetError> {
    let o = profile::offset(drawn, cx.length(OFFSET))?;
    Ok(resolved(&o, cx.length(FILLET)))
}

/// Does the outline made differ from the one drawn `p` (an offset, a fillet option, a corner's
/// own radius)?
fn changed(cx: &Cx<'_>, p: &[Corner]) -> bool {
    cx.length(OFFSET) != 0.0 || cx.length(FILLET) > 0.0 || p.iter().any(|c| c.fillet > 0.0)
}

/// The middle of a profile's box (in its plane).
fn middle(p: &[Corner]) -> DVec2 {
    profile::bounds(p).map_or(DVec2::ZERO, |(lo, hi)| (lo + hi) / 2.0)
}

/// Turning: the point under `px` for the profile, inferred anywhere with the lines through
/// `from` (axes); over nothing, on the horizontal plane through `from` (the context's XY) —
/// seen edge on, on the plane through the axis facing the eye.
fn off_axis_at(cx: &Cx<'_>, px: DVec2, ax: &Axis, from: DVec3) -> Option<Inference> {
    let (a, lock) = (cx.to_world(from), cx.lock());
    let level = cx.axis(2);
    let edge_on = cx.ray(px).dir.dot(level).abs() < EDGE_ON;
    let plane = if edge_on { (a, dir_to_world(cx, ax.n)) } else { (a, level) };
    cx.infer_from(px, |_| true, Some(plane), a, lock)
}

impl PrismTool {
    /// The « Tournage » tool: the outline turned about an axis (docs/tools/turned-bodies.md).
    pub fn turning() -> PrismTool {
        PrismTool { turning: true, ..PrismTool::default() }
    }

    /// Turning, before the outline: the point under `px` — the axis's first point, its second
    /// (lines inferred through the first, the arrows locking one), or the profile's first
    /// corner (anywhere; over nothing, on the plane through the axis facing the eye) with the
    /// plane through the axis and it.
    fn aim_at(&mut self, cx: &Cx<'_>, px: DVec2) {
        let inf = match (self.axis_start, self.axis) {
            (_, Some(ax)) => off_axis_at(cx, px, &ax, ax.a),
            (Some(a), None) => cx.infer_from(px, |_| true, None, cx.to_world(a), cx.lock()),
            (None, None) => cx.infer(px, |_| true, None),
        };
        let Some(inf) = inf else { return };
        let q = cx.to_axes(inf.point);
        self.aim = Some(q);
        self.aim_n = self.axis.map(|ax| ax.plane_through(q, cx.axes_ray(px).dir));
        self.snap = Some(inf).filter(|i| i.kind != InferKind::OnPlane);
    }

    /// Turning: the axis from `a` to `b`, its plane facing the eye along `ray` (axes); none
    /// when too short.
    fn set_axis(&mut self, a: DVec3, b: DVec3, ray: DVec3) -> Vec<Command> {
        let Some(d) = (b - a).try_normalize().filter(|_| a.distance(b) >= MIN) else { return vec![] };
        // The plane through the axis most square to the eye; seen along the axis, any.
        let n = (ray - d * ray.dot(d)).try_normalize().map_or_else(|| d.any_orthonormal_vector(), |n| facing(n, ray));
        self.axis = Some(Axis { a, b, d, n: to_axis(n) });
        self.snap = None;
        vec![Command::ClearLocks]
    }

    /// Turning: what the input does before the outline (§ module doc).
    fn input_axis(&mut self, input: &ToolInput, cx: &Cx<'_>) -> Vec<Command> {
        let blocked = self.closed_at.is_some();
        // The part aimed at, before the axis's first point: where « Dessiner dans » draws, the
        // material « Pipette » takes (docs/tools/draw-options.md).
        let picking = self.axis_start.is_none();
        match input {
            ToolInput::Hover { px } => {
                if picking {
                    self.first.pick(cx, *px);
                }
                self.aim_at(cx, *px);
            }
            // The second click (and the double-click) of the one that closed the last profile.
            ToolInput::Click { .. } | ToolInput::DoubleClick { .. } if blocked => {}
            ToolInput::Click { px, .. } => {
                if picking {
                    self.first.pick(cx, *px);
                }
                self.aim_at(cx, *px);
                let Some(p) = self.aim else { return vec![] };
                return self.placed(p, cx.axes_ray(*px).dir);
            }
            // The axis's length, along the cursor's way.
            ToolInput::Value(VcbValue::Lengths(v)) => {
                if let (Some(a), None, Some(p)) = (self.axis_start, self.axis, self.aim)
                    && let Some(d) = (p - a).try_normalize()
                {
                    return self.set_axis(a, a + d * v[0], self.eye_at(cx, p));
                }
            }
            ToolInput::Value(VcbValue::Point(w)) => {
                let q = cx.to_axes(*w);
                let ray = self.eye_at(cx, q);
                self.aim_n = self.axis.map(|ax| ax.plane_through(q, ray));
                return self.placed(q, ray);
            }
            _ => {}
        }
        vec![]
    }

    /// The eye's way towards `p` (axes).
    fn eye_at(&self, cx: &Cx<'_>, p: DVec3) -> DVec3 {
        cx.axes_ray(cx.camera.project(cx.to_world(p), cx.size).unwrap_or(cx.size / 2.0)).dir
    }

    /// Turning: a point placed before the outline, `ray` the eye's way there.
    fn placed(&mut self, p: DVec3, ray: DVec3) -> Vec<Command> {
        match (self.axis_start, self.axis) {
            (None, _) => {
                self.axis_start = Some(p);
                self.snap = None;
                vec![Command::ClearLocks]
            }
            (Some(a), None) => self.set_axis(a, p, ray),
            (_, Some(ax)) => {
                // On the axis, no plane yet: the next corners give it (§ module doc).
                let n = self.aim_n.unwrap_or(ax.n);
                let free = ax.on(p);
                self.state = State::Corners(Corners { free, ..Corners::new(p, n, (!free).then_some(n), None) });
                self.cursor = None;
                self.snap = None;
                vec![Command::ClearLocks]
            }
        }
    }

    /// Turning: the outline just closed (in the height's state) turned about the axis, or back
    /// to its corners with a word when it crosses the axis.
    fn turned(&mut self, cx: &Cx<'_>) -> Vec<Command> {
        let State::Height { corners, f, profile: outline, .. } = std::mem::take(&mut self.state) else { return vec![] };
        let Some(ax) = self.axis else { return vec![] };
        let refuse = |me: &mut PrismTool, corners: Corners| {
            me.state = State::Corners(corners);
            vec![crate::tools::refuse(t!("tool.turn.say.across"))]
        };
        // The body's axes: Z along the axis, X towards the profile (its middle off the axis).
        let pts: Vec<DVec3> = outline.iter().map(|c| at3(&f, c.p)).collect();
        let centre = pts.iter().sum::<DVec3>() / pts.len() as f64;
        let off = centre - ax.a;
        let Some(x) = (off - ax.d * off.dot(ax.d)).try_normalize() else { return refuse(self, corners) };
        let (z, y) = (ax.d, ax.d.cross(x));
        // Arcs turn the same way in the body's XZ plane as in the drawing's when its normal is
        // the body's −Y (X × Z).
        let way = if f.n.dot(-y) >= 0.0 { 1.0 } else { -1.0 };
        let half: Vec<Corner> = outline
            .iter()
            .zip(&pts)
            .map(|(c, q)| {
                let l = *q - ax.a;
                let r = l.dot(x);
                Corner { p: DVec2::new(if r.abs() < ON { 0.0 } else { r }, l.dot(z)), bulge: c.bulge * way, ..*c }
            })
            .collect();
        let half = resolved(&half, cx.length(FILLET));
        if !profile::is_turnable(&half) {
            return refuse(self, corners);
        }
        self.state = State::First;
        self.axis_start = None;
        self.axis = None;
        self.aim = None;
        self.aim_n = None;
        let placement = DAffine3::from_cols(x, y, z, ax.a);
        vec![self.first.add_part(cx, Primitive::Revolution { origin: DVec3::ZERO, profile: half }, placement)]
    }

    /// Turning: the axis drawn as a guide line, endless (its origin marked, not its length:
    /// only its way matters), and the outline's sides `drawn` mirrored across it, dashed.
    fn preview_axis(&self, cx: &Cx<'_>, d: &mut Drawer<'_>, drawn: &[Vec<DVec3>]) {
        let (a, b) = match (self.axis, self.axis_start, self.aim) {
            (Some(ax), _, _) => (ax.a, ax.b),
            (None, Some(a), Some(p)) => (a, p),
            (None, Some(a), None) => (a, a),
            (None, None, _) => return,
        };
        let color = axis_color(b - a).unwrap_or(INK);
        if let Some(dir) = (cx.to_world(b) - cx.to_world(a)).try_normalize() {
            let shape = GuideShape::Line { origin: cx.to_world(a), dir };
            d.pen(Pen::guide(color)).guide(&shape);
        }
        d.marker(a, PointMarker::Point(color));
        if let Some(ax) = self.axis {
            for side in drawn {
                let mirrored: Vec<DVec3> = side.iter().map(|p| ax.mirror(*p)).collect();
                d.pen(pen(INK, true)).curve(&mirrored, false);
            }
        }
    }
}

/// The line the next side is held on: the arrow keys' axis or the line Shift keeps, unless it
/// leaves a plane already set.
fn side_lock(cx: &Cx<'_>, c: &Corners) -> Option<Lock> {
    cx.lock().filter(|l| !c.plane_set() || dir_to_axes(cx, l.dir).dot(c.n).abs() < SQUARE)
}

impl PrismTool {
    /// The cursor's point under `px` while placing corners (§ module doc), and what it snapped to.
    fn point_at(&self, cx: &Cx<'_>, px: DVec2, c: &Corners) -> Option<(Cursor, Option<Inference>)> {
        let a = c.anchor(self.reversed);
        let k = c.along.len();
        let ray = cx.axes_ray(px).dir;
        let cursor = |p: DVec3, n: DVec3, on_corner, aligned| Cursor { p, world: (cx.to_world(a), cx.to_world(p)), n, on_corner, aligned };
        let lock = side_lock(cx, c);
        // A placed corner near the cursor, once the outline can close (on the locked axis, its
        // foot).
        if self.closable(c) {
            let near = c
                .along
                .iter()
                .enumerate()
                .filter_map(|(i, p)| Some((i, cx.camera.project(cx.to_world(*p), cx.size)?.distance(px))))
                .filter(|(_, d)| *d <= CORNER_PX)
                .min_by(|x, y| x.1.total_cmp(&y.1));
            if let Some((i, _)) = near {
                let p = c.along[i];
                let p = match lock {
                    Some(l) => {
                        let d = dir_to_axes(cx, l.dir);
                        a + d * (p - a).dot(d)
                    }
                    None => p,
                };
                return Some((cursor(p, c.n, Some(i), None), None));
            }
        }
        // Turning, every corner on the axis: the point anywhere, as the first one, the plane
        // through the axis and it (kept while the cursor lies on the axis).
        if c.free
            && let Some(ax) = self.axis
        {
            let inf = off_axis_at(cx, px, &ax, a)?;
            let q = cx.to_axes(inf.point);
            let n = if ax.on(q) { c.n } else { ax.plane_through(q, ray) };
            return Some((cursor(q, n, None, None), Some(inf).filter(|i| i.kind != InferKind::OnPlane)));
        }
        let plane = (cx.to_world(a), dir_to_world(cx, c.n));
        // The placed corners as the inference's points (endpoints, their axes tracked): the
        // cursor aligns on them along an axis, and a locked line takes their foot.
        let points: Vec<DVec3> = c.along.iter().filter(|p| **p != a).map(|p| cx.to_world(*p)).collect();
        let mut inf = cx.infer_from_points(px, |_| true, Some(plane), cx.to_world(a), lock, &points)?;
        if inf.kind == InferKind::Endpoint
            && let Some(i) = c.along.iter().position(|p| cx.to_world(*p).distance(inf.point) < 1e-9)
        {
            // On a placed corner: closing there, once the outline can close; else not a point
            // to place (it would come back on a corner).
            if self.closable(c) {
                return Some((cursor(c.along[i], c.n, Some(i), None), None));
            }
            inf = cx.infer_from(px, |_| true, Some(plane), cx.to_world(a), lock)?;
        }
        let q = cx.to_axes(inf.point);
        let (mut p, n, snap) = match (k, c.locked) {
            // A plane locked: the point brought onto it ([`Cx::onto_plane`]).
            (_, Some(n)) => {
                let (p, snap) = cx.onto_plane(px, inf, a, n);
                (p, n, snap)
            }
            // Set (an arc drawn already): brought onto it.
            _ if c.plane_set() => {
                let (p, snap) = cx.onto_plane(px, inf, a, c.n);
                (p, c.n, snap)
            }
            // One corner: the box's second corner's plane through it.
            // One corner, the cursor's point on the plane's normal through it (up the blue axis
            // from the ground): no plane through both from the box's rule, which would bring it
            // back onto the first corner — kept, the side square to the plane, in the plane
            // through it the eye faces (an upright edge's).
            (1, None) if (q - a).length() >= MIN && (q - a - c.n * (q - a).dot(c.n)).length() < ON => (q, edge_plane(c.n, ray), Some(inf)),
            (1, None) => {
                let f = Frame::new(c.along[0], c.n, c.dir);
                let (g, p, snap) = second_plane(cx, px, &f, c.dir, inf);
                (p, g.n, snap)
            }
            // Two: the plane through both and the cursor's point.
            _ => {
                let n = (c.along[1] - c.along[0]).cross(q - c.along[0]).try_normalize().map_or(c.n, |n| facing(n, ray));
                (q, n, Some(inf))
            }
        };
        let mut snap = snap.filter(|i| i.kind != InferKind::OnPlane);
        // From two corners, off any feature: the foot of a placed corner on the line drawn.
        let mut aligned = None;
        if k >= 2
            && !snap.as_ref().is_some_and(|i| i.kind.is_feature())
            && let Some(d) = (p - a).try_normalize()
        {
            let feet = c.along.iter().filter(|q| **q != a).map(|q| (*q, a + d * (*q - a).dot(d)));
            let near = feet
                .filter_map(|(q, f)| Some((q, f, cx.camera.project(cx.to_world(f), cx.size)?.distance(px))))
                .filter(|(_, _, dist)| *dist <= ALIGN_PX)
                .min_by(|x, y| x.2.total_cmp(&y.2));
            if let Some((q, f, _)) = near {
                (p, aligned, snap) = (f, Some(q), None);
            }
        }
        Some((cursor(p, n, None, aligned), snap))
    }

    /// Can a click on a placed corner close the outline now: three corners, or two and an arc?
    fn closable(&self, c: &Corners) -> bool {
        c.along.len() >= 3 || c.along.len() == 2 && c.arcs()
    }

    /// The cursor under `px` while placing corners.
    fn cursor_at(&self, cx: &Cx<'_>, px: DVec2, c: &Corners) -> Option<(Cursor, Option<Inference>)> {
        self.point_at(cx, px, c)
    }

    /// A corner placed at `p` (with the plane `n`), the side to it through `mid`: added, the
    /// locks dropped.
    fn add(&mut self, mut c: Corners, p: DVec3, n: DVec3, mid: Option<DVec3>) -> Vec<Command> {
        if p.distance(c.anchor(self.reversed)) < MIN {
            self.state = State::Corners(c);
            return vec![];
        }
        c.add(p, n, mid, self.reversed);
        // Turning: the first corner (or arc) off the axis locks the plane through it.
        if c.free
            && let Some(ax) = self.axis
            && let Some(n) = ax.plane_at(p, n).or_else(|| mid.and_then(|m| ax.plane_at(m, n)))
        {
            c.free = false;
            c.locked = Some(n);
            c.n = n;
        }
        self.state = State::Corners(c);
        self.cursor = None;
        self.snap = None;
        vec![Command::ClearLocks]
    }

    /// The outline closed on the corner `end`, its closing side through `mid`: on to the height,
    /// or a word if it cannot be.
    fn close(&mut self, mut c: Corners, end: DVec3, mid: Option<DVec3>) -> Vec<Command> {
        let k = c.mids.len();
        c.mids[k - 1] = mid;
        if c.along.len() < 2 || c.along.len() == 2 && !c.arcs() {
            c.mids[k - 1] = None;
            self.state = State::Corners(c);
            return vec![crate::tools::refuse(t!("tool.prism.say.too_few"))];
        }
        let f = c.frame();
        let outline = profile::cleaned(&c.outline(&f));
        if !profile::is_simple(&outline) {
            c.mids[k - 1] = None;
            self.state = State::Corners(c);
            let why = if profile::is_folded(&outline) { t!("tool.prism.say.folded") } else { t!("tool.prism.say.crossed") };
            return vec![crate::tools::refuse(why)];
        }
        self.state = State::Height { corners: c, f, profile: outline, end, h: 0.0 };
        self.cursor = None;
        self.snap = None;
        vec![Command::ClearLocks]
    }

    /// Closes the outline (Enter, a double-click), its closing side straight.
    fn close_now(&mut self, c: Corners) -> Vec<Command> {
        let end = c.anchor(self.reversed);
        self.close(c, end, None)
    }

    /// A click at the cursor `cur` while placing corners: the outline closed on a placed corner,
    /// else a corner added.
    fn clicked(&mut self, c: Corners, cur: Cursor) -> Vec<Command> {
        if let Some(i) = cur.on_corner.filter(|&i| cur.p == c.along[i]) {
            let end = c.along[i];
            return self.close(c, end, None);
        }
        self.add(c, cur.p, cur.n, None)
    }

    /// The prism on `profile` (in `f`'s plane), pulled to `h`.
    fn finish(&mut self, cx: &Cx<'_>, f: Frame, outline: Vec<Corner>, h: f64) -> Vec<Command> {
        let (z0, z1) = span(h, self.pull_centered);
        if z1 - z0 < MIN {
            return vec![crate::tools::refuse(t!("tool.prism.say.empty"))];
        }
        // The outline made (§ module doc); the step stays when it cannot be.
        let outline = match made(cx, &outline) {
            Ok(o) => o,
            Err(e) => return vec![crate::tools::refuse(offset_refused(e))],
        };
        self.state = State::First;
        let (primitive, placement) = if f.aligned() {
            // In the axes: the corners as clicked, no rounding through a frame.
            (Primitive::Prism { origin: f.o + DVec3::Z * z0, profile: outline, height: z1 - z0 }, DAffine3::IDENTITY)
        } else {
            (Primitive::Prism { origin: DVec3::new(0.0, 0.0, z0), profile: outline, height: z1 - z0 }, f.placement())
        };
        vec![self.first.add_part(cx, primitive, placement), Command::RememberHeight(z1 - z0)]
    }

    /// The height step ends at `h`.
    fn pulled(&mut self, cx: &Cx<'_>, h: f64) -> Vec<Command> {
        let State::Height { f, profile, .. } = &self.state else { return vec![] };
        let (f, profile) = (*f, profile.clone());
        if h.abs() < MIN {
            if let State::Height { h: hh, .. } = &mut self.state {
                *hh = h;
            }
            return vec![crate::tools::refuse(t!("tool.prism.say.empty"))];
        }
        self.finish(cx, f, profile, h)
    }

    /// The guide from the anchor towards the cursor (Shift tapped).
    fn guide(&self, cx: &Cx<'_>, c: &Corners) -> Vec<Command> {
        let Some(cur) = self.cursor else { return vec![] };
        let a = c.anchor(self.reversed);
        let (wa, wp) = (cx.to_world(a), cx.to_world(cur.p));
        let Some(dir) = (wp - wa).try_normalize() else { return vec![] };
        let (component, frame) = cx.guide_owner();
        let shape = GuideShape::Line { origin: wa, dir };
        vec![Command::Apply(Operation::AddGuide { component, shape: shape.transformed(&frame.inverse()) })]
    }

    /// A value typed while placing corners.
    fn typed(&mut self, cx: &Cx<'_>, c: Corners, v: &VcbValue) -> Vec<Command> {
        let a = c.anchor(self.reversed);
        let Some(cur) = self.cursor else {
            self.state = State::Corners(c);
            return vec![];
        };
        // A typed point, brought onto the plane once it is set.
        let onto = |q: DVec3| if c.plane_set() { Frame::new(c.along[0], c.n, None).flatten(q) } else { q };
        match v {
            // A length along the cursor's direction: the next corner.
            VcbValue::Lengths(v) => {
                let Some(d) = (cur.p - a).try_normalize() else {
                    self.state = State::Corners(c);
                    return vec![];
                };
                let q = a + d * v[0];
                self.clicked(c, Cursor { p: q, on_corner: None, ..cur })
            }
            VcbValue::Point(w) => {
                let q = onto(cx.to_axes(*w));
                self.clicked(c, Cursor { p: q, on_corner: None, ..cur })
            }
            _ => {
                self.state = State::Corners(c);
                vec![]
            }
        }
    }
}

impl PrismTool {
    /// The grips of the part placed (§ module doc), each with where it is (axes) and whether it
    /// is set (a fillet made, a side bent); none before the plane is set.
    fn grips(&self, cx: &Cx<'_>, c: &Corners) -> Vec<(DrawGrip, DVec3, bool)> {
        let k = c.along.len();
        if !c.plane_set() || k < 2 {
            return vec![];
        }
        let f = c.frame();
        let p = c.drawn(&f, cx.length(FILLET));
        // Long enough on screen, the placed side leaving the corner `i`.
        let long =
            |i: usize| match (cx.camera.project(cx.to_world(c.along[i]), cx.size), cx.camera.project(cx.to_world(c.along[i + 1]), cx.size))
            {
                (Some(a), Some(b)) => a.distance(b) >= GRIP_SIDE_PX,
                _ => false,
            };
        let mut out = Vec::new();
        for i in 1..k - 1 {
            if !(long(i - 1) && long(i)) && c.fillets[i].is_none_or(|r| r <= 0.0) {
                continue;
            }
            let Some(bisector) = profile::fillet_bisector(&p, i) else { continue };
            match profile::fillet_effective(&p, i).and_then(|r| profile::fillet_middle(&p, i, r)) {
                Some(m) => out.push((DrawGrip::Round(i), at3(&f, m), true)),
                None => {
                    let inset = cx.camera.world_per_pixel(cx.size, cx.to_world(c.along[i])) * FILLET_INSET_PX;
                    out.push((DrawGrip::Round(i), at3(&f, p[i].p + bisector * inset), false));
                }
            }
        }
        for i in (0..k - 1).filter(|&i| long(i) || c.mids[i].is_some()) {
            out.push((DrawGrip::Bend(i), c.mids[i].unwrap_or((c.along[i] + c.along[i + 1]) / 2.0), c.mids[i].is_some()));
        }
        out
    }

    /// The grip under `px`, the nearest within reach; none on a placed corner the outline
    /// could close on (the click closes it).
    fn grip_under(&self, cx: &Cx<'_>, px: DVec2, c: &Corners) -> Option<DrawGrip> {
        let on_corner = self.closable(c)
            && c.along.iter().any(|p| cx.camera.project(cx.to_world(*p), cx.size).is_some_and(|q| q.distance(px) <= CORNER_PX));
        if on_corner {
            return None;
        }
        self.grips(cx, c)
            .into_iter()
            .filter_map(|(g, at, set)| Some((g, cx.camera.project(cx.to_world(at), cx.size)?.distance(px), set)))
            .filter(|(_, d, set)| *d <= if *set { GRIP_PX } else { UNSET_GRIP_PX })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(g, ..)| g)
    }

    /// The corners with the grip `held` brought by the cursor at `px`: a fillet through the
    /// cursor's point on its bisector (sharp near the corner), a side through it (straight near
    /// the chord, a half circle near one).
    fn grip_moved(&self, cx: &Cx<'_>, px: DVec2, held: &Held) -> Option<Corners> {
        let mut c = held.base.clone();
        let f = c.frame();
        let q = cx.axes_ray(px).hit_plane(c.along[0], c.n)?;
        let near = |p: DVec3| cx.camera.project(cx.to_world(p), cx.size).is_some_and(|w| w.distance(px) <= SNAP_PX);
        match held.grip {
            DrawGrip::Round(i) => {
                let p = held.base.drawn(&f, cx.length(FILLET));
                let bisector = profile::fillet_bisector(&p, i)?;
                let r = if near(c.along[i]) {
                    0.0
                } else {
                    let r = profile::fillet_through(&p, i, (local2(&f, q) - p[i].p).dot(bisector))?;
                    let screen = |m: DVec2| cx.camera.project(cx.to_world(at3(&f, m)), cx.size);
                    fillet_snapped(&p, i, r, |a, b| screen(a).zip(screen(b)).is_some_and(|(a, b)| a.distance(b) <= SNAP_PX))
                };
                c.fillets[i] = Some(if r < MIN { 0.0 } else { r });
            }
            DrawGrip::Bend(i) => {
                let (a, b) = (c.along[i], c.along[i + 1]);
                let chord = b - a;
                let left = c.n.cross(chord.try_normalize()?);
                let mid = a + chord / 2.0;
                let mut h = (q - a).dot(left);
                if near(mid) {
                    h = 0.0;
                } else if near(mid + left * (chord.length() / 2.0) * h.signum()) {
                    h = chord.length() / 2.0 * h.signum();
                }
                c.mids[i] = (h.abs() >= MIN).then(|| mid + left * h);
            }
        }
        Some(c)
    }

    /// A value typed while a grip is held: a fillet's radius; a side's sagitta (the way it bends
    /// now, a straight side's outwards, negative the other), or its radius with `r` (the
    /// shorter arc).
    fn typed_grip(&mut self, cx: &Cx<'_>, mut c: Corners, held: Held, v: &VcbValue) -> Vec<Command> {
        let f = c.frame();
        let sagitta = |c: &mut Corners, i: usize, h: f64| {
            let (a, b) = (c.along[i], c.along[i + 1]);
            let chord = b - a;
            let Some(u) = chord.try_normalize() else { return };
            let left = c.n.cross(u);
            let mid = a + chord / 2.0;
            let now = c.mids[i].map_or(0.0, |m| (m - mid).dot(left));
            let way = if now != 0.0 {
                now.signum()
            } else if profile::signed_area2(&c.outline(&f)) > 0.0 {
                -1.0
            } else {
                1.0
            };
            let way = if h < 0.0 { -way } else { way };
            c.mids[i] = (h.abs() >= MIN).then(|| mid + left * h.abs() * way);
        };
        match (held.grip, v) {
            (DrawGrip::Round(i), VcbValue::Lengths(v)) => c.fillets[i] = Some(if v[0].abs() < MIN { 0.0 } else { v[0].abs() }),
            (DrawGrip::Bend(i), VcbValue::Lengths(v)) if !self.by_radius => sagitta(&mut c, i, v[0]),
            (DrawGrip::Bend(i), VcbValue::Lengths(lengths) | VcbValue::Suffixed { suffix: 'r', lengths }) => {
                let (r, l) = (lengths[0].abs(), c.along[i].distance(c.along[i + 1]));
                if r < l / 2.0 - MIN {
                    self.state = State::Corners(c);
                    self.held = Some(held);
                    return vec![crate::tools::refuse(t!(
                        "tool.prism.say.radius_too_small",
                        min = crate::vcb::format(l / 2.0, cx.units())
                    ))];
                }
                sagitta(&mut c, i, (r - (r * r - l * l / 4.0).max(0.0).sqrt()).copysign(lengths[0]));
            }
            _ => {
                self.state = State::Corners(c);
                self.held = Some(held);
                return vec![];
            }
        }
        self.state = State::Corners(c);
        vec![]
    }
}

impl PrismTool {
    /// [`Tool::input`] for the outline and the height (the prism's).
    fn input_pulled(&mut self, input: &ToolInput, cx: &Cx<'_>) -> Vec<Command> {
        self.pull_centered = cx.toggle(PULL_CENTERED);
        self.reversed = cx.toggle(REVERSED);
        // Moved away from where the outline was closed.
        if let ToolInput::Hover { px } = input
            && self.closed_at.is_some_and(|c| c.distance(*px) > 0.5)
        {
            self.closed_at = None;
        }
        let state = std::mem::take(&mut self.state);
        match (input, state) {
            // ---- the first point
            (ToolInput::Key { key: Key::Shift, .. }, State::First) if cx.copy_down => {
                // The whole face (its outer outline) as the profile, the height next.
                let face = self.first.at.as_ref().and_then(|s| s.face.as_ref());
                match face.map(|face| (face, outer_loop(face))) {
                    Some((face, Some(lp))) => {
                        let n = dir_to_axes(cx, face.normal);
                        let along: Vec<DVec3> = lp.iter().map(|(p, _)| cx.to_axes(*p)).collect();
                        let mids = lp.iter().map(|(_, m)| m.map(|m| cx.to_axes(m))).collect();
                        let fillets = vec![None; along.len()];
                        let c = Corners { placed: along.clone(), along, mids, fillets, n, locked: Some(n), dir: None, free: false };
                        let (end, closing) = (c.along[0], c.mids[c.mids.len() - 1]);
                        self.first.from_corner = false;
                        return self.close(c, end, closing);
                    }
                    Some((_, None)) => return vec![crate::tools::refuse(t!("tool.prism.say.curved_face"))],
                    None => {}
                }
            }
            (ToolInput::Key { key, .. }, State::First) => return first_key(*key, &self.first).into_iter().collect(),
            (ToolInput::Hover { px }, State::First) => self.first.hover(cx, *px),
            (ToolInput::Click { px, .. }, State::First) => {
                if let Some(s) = start_at(cx, *px) {
                    self.state = State::Corners(Corners::new(s.f.o, s.f.n, locked_normal(cx), s.dir));
                    self.first.from_corner = false;
                    return vec![Command::ClearLocks];
                }
            }
            (ToolInput::Value(VcbValue::Lengths(v)), State::First) => {
                if let Some((f, dir)) = self.first.typed(v) {
                    self.state = State::Corners(Corners::new(f.o, f.n, locked_normal(cx), dir));
                    self.first.from_corner = false;
                    return vec![Command::ClearLocks];
                }
            }

            // ---- a grip of the outline drawn (§ module doc)
            (ToolInput::Hover { px } | ToolInput::Drag { px }, State::Corners(c)) if self.held.is_some() => {
                self.hover_px = Some(*px);
                let moved = self.held.as_ref().and_then(|h| self.grip_moved(cx, *px, h));
                self.state = State::Corners(moved.unwrap_or(c));
                return vec![];
            }
            (ToolInput::Click { .. } | ToolInput::DoubleClick { .. }, State::Corners(c)) if self.held.as_ref().is_some_and(|h| !h.drag) => {
                self.held = None;
                self.state = State::Corners(c);
                return vec![];
            }
            (ToolInput::DragEnd { .. }, State::Corners(c)) if self.held.as_ref().is_some_and(|h| h.drag) => {
                self.held = None;
                self.state = State::Corners(c);
                return vec![];
            }
            (ToolInput::Value(v), State::Corners(c)) if self.held.is_some() => {
                let held = self.held.take().expect("held");
                return self.typed_grip(cx, c, held, v);
            }
            (ToolInput::Click { px, .. } | ToolInput::DragStart { px, .. }, State::Corners(c))
                if self.grip_under(cx, *px, &c).is_some() =>
            {
                let grip = self.grip_under(cx, *px, &c).expect("a grip");
                let drag = matches!(input, ToolInput::DragStart { .. });
                self.held = Some(Held { grip, base: c.clone(), drag, option: cx.length(FILLET) });
                self.over = Some(grip);
                self.state = State::Corners(c);
                return vec![];
            }

            // ---- the corners
            // The copy modifier tapped on a diamond held: its measure turned, sagitta or radius.
            (ToolInput::Key { key: Key::Copy, .. }, State::Corners(c))
                if self.held.as_ref().is_some_and(|h| matches!(h.grip, DrawGrip::Bend(_))) =>
            {
                self.by_radius = !self.by_radius;
                self.state = State::Corners(c);
                return vec![];
            }
            (ToolInput::Key { key: Key::Copy, .. }, State::Corners(c)) => {
                self.state = State::Corners(c);
                return vec![Command::SetOption { key: REVERSED, value: OptionValue::Toggle(!self.reversed) }];
            }
            (ToolInput::Key { key: Key::Shift, .. }, State::Corners(c)) => {
                let commands = self.guide(cx, &c);
                self.state = State::Corners(c);
                return commands;
            }
            (ToolInput::Key { key: Key::Enter, .. }, State::Corners(c)) => {
                self.held = None;
                return self.close_now(c);
            }
            (ToolInput::Hover { px }, State::Corners(mut c)) => {
                self.hover_px = Some(*px);
                self.over = self.grip_under(cx, *px, &c);
                if let Some((cur, snap)) = self.cursor_at(cx, *px, &c) {
                    // Turning, no plane yet: the cursor's.
                    if c.free {
                        c.n = cur.n;
                    }
                    self.cursor = Some(cur);
                    self.snap = snap;
                }
                self.state = State::Corners(c);
            }
            (ToolInput::Click { px, .. }, State::Corners(c)) => {
                let Some((cur, _)) = self.cursor_at(cx, *px, &c) else {
                    self.state = State::Corners(c);
                    return vec![];
                };
                let closes = cur.on_corner.is_some_and(|i| cur.p == c.along[i]);
                let commands = self.clicked(c, cur);
                if closes && matches!(self.state, State::Height { .. }) {
                    self.closed_at = Some(*px);
                }
                return commands;
            }
            // A double-click: its second click has closed the outline already (or the corner is
            // added and that is all, under three).
            (ToolInput::DoubleClick { px, .. }, State::Corners(c)) if c.along.len() >= 3 => {
                self.closed_at = Some(*px);
                return self.close_now(c);
            }
            (ToolInput::Value(v), State::Corners(c)) => return self.typed(cx, c, v),

            // ---- the height
            (ToolInput::Key { key: Key::Copy, .. }, state @ State::Height { .. }) => {
                self.state = state;
                return vec![Command::SetOption { key: PULL_CENTERED, value: OptionValue::Toggle(!self.pull_centered) }];
            }
            (ToolInput::Hover { px }, State::Height { corners, f, profile, end, .. }) => {
                let m = middle(&profile);
                let (h, snap) = pull_at(cx, *px, &f, end, f.at(m.extend(0.0)), self.pull_centered);
                // No height yet (the cursor still on the plane): no way either, for a typed one.
                let h = if h.abs() < MIN { 0.0 } else { h };
                self.snap = snap;
                self.state = State::Height { corners, f, profile, end, h };
            }
            (ToolInput::Click { .. }, state @ State::Height { .. }) => {
                let State::Height { h, .. } = state else { unreachable!() };
                self.state = state;
                if self.closed_at.is_some() {
                    return vec![];
                }
                return self.pulled(cx, h);
            }
            (ToolInput::DoubleClick { .. }, state @ State::Height { .. }) => {
                self.state = state;
                if self.closed_at.take().is_some() {
                    return vec![];
                }
                if let Some(last) = cx.last_height {
                    return self.pulled(cx, pull_of(last, self.pull_centered));
                }
            }
            (ToolInput::Value(VcbValue::Lengths(v)), state @ State::Height { .. }) => {
                self.state = state;
                return self.pulled(cx, pull_of(v[0], self.pull_centered));
            }
            (_, state) => self.state = state,
        }
        vec![]
    }
}

impl Tool for PrismTool {
    /// Turning: the axis, once set — the profile's points infer on it and on its origin.
    fn infer_line(&self) -> Option<(DVec3, DVec3)> {
        self.axis.filter(|_| self.turning).map(|ax| (ax.a, ax.d))
    }

    fn kind(&self) -> ToolKind {
        if self.turning { ToolKind::Turn } else { ToolKind::Prism }
    }

    /// OCL's pencil, then its `STATE_PULL` (the prism's height).
    fn cursor(&self, _cx: &Cx<'_>) -> Option<crate::tools::Cursor> {
        Some(if matches!(self.state, State::Height { .. }) { crate::tools::Cursor::Pull } else { crate::tools::Cursor::PencilPolygon })
    }

    fn input(&mut self, input: &ToolInput, cx: &Cx<'_>) -> Vec<Command> {
        if !self.turning {
            return self.input_pulled(input, cx);
        }
        if let ToolInput::Hover { px } = input
            && self.closed_at.is_some_and(|c| c.distance(*px) > 0.5)
        {
            self.closed_at = None;
        }
        if matches!(self.state, State::First) {
            return self.input_axis(input, cx);
        }
        let mut commands = self.input_pulled(input, cx);
        // Closed: turned at once.
        if matches!(self.state, State::Height { .. }) {
            commands.extend(self.turned(cx));
        }
        commands
    }

    fn preview(&self, cx: &Cx<'_>) -> Preview {
        let mut drawing = Drawing::default();
        let d = &mut cx.axes_drawer(&mut drawing);
        // The module « Dessiner dans » draws in, at every step (docs/tools/draw-options.md).
        self.first.container_preview(cx, d);
        let mut inference = self.snap.clone();
        let mut body = None;
        // A placed corner's grip.
        let corner = |d: &mut Drawer<'_>, p: DVec3, radius: f32| {
            d.grip(p, radius, Some(INK), None, PointShape::Round);
        };
        // A side's line, its curve sampled (an arc's).
        let side = |d: &mut Drawer<'_>, pts: Vec<DVec3>, color: [f32; 4], dash: bool| {
            d.pen(pen(color, dash)).curve(&pts, false);
        };
        match &self.state {
            State::First if self.turning => {
                self.preview_axis(cx, d, &[]);
                // The profile's first point: its radius from the axis, dashed and measured, and
                // the circle it turns along, faint.
                if let (Some(ax), Some(p)) = (self.axis, self.aim) {
                    let foot = ax.a + ax.d * (p - ax.a).dot(ax.d);
                    d.pen(Pen::dimension(INK)).line(foot, p).length(foot, p, INK, None);
                    let (c, w) = (cx.to_world(foot), cx.to_world(p));
                    if let Some(normal) = (cx.to_world(foot + ax.d) - c).try_normalize().filter(|_| c.distance(w) >= MIN) {
                        let faint = [INK[0], INK[1], INK[2], INK[3] * RADIUS_CIRCLE_ALPHA];
                        let circle = GuideShape::Circle { center: c, normal, radius: c.distance(w) };
                        d.pen(Pen::guide(faint)).guide(&circle);
                    }
                }
            }
            State::First => {
                inference = self.first.inference();
                if let Some(s) = &self.first.at {
                    // OCL's small trapezoid at the cursor, in the plane it would take: its first
                    // corner on the cursor, 40 × 20 px along the plane's red and green sides.
                    // With an offset or a fillet, the one drawn dashed and the one made solid,
                    // offset out or in and rounded (their signs, not their sizes; after OCL's
                    // `_preview_shape_start`).
                    let f = s.f;
                    let w = d.px(f.o, GAUGE_PX);
                    let trapezoid = [(0.0, 0.0), (w, 0.0), (w / 2.0, w / 2.0), (0.0, w / 2.0)].map(|(x, y)| DVec2::new(x, y));
                    let fillet = if cx.length(FILLET) > 0.0 { GAUGE_FILLET * w } else { 0.0 };
                    gauge(d, &f, &trapezoid, gauge_offset(cx, w), fillet, plane_color(cx, &f));
                }
                self.first.preview(d);
            }
            State::Corners(c) => {
                let n = self.cursor.map_or(c.n, |cur| cur.n);
                let f = if c.plane_set() { c.frame() } else { Frame::new(c.along[0], n, None) };
                let color = if c.plane_set() || c.along.len() >= 2 { plane_color(cx, &f) } else { INK };
                // With an offset or a fillet, the outline drawn is dashed and the one made solid.
                let dash = changed(cx, &c.outline(&f));
                let k = c.along.len();
                // The outline as it would close with the cursor (as placed, a grip held): its
                // body's ghost, flat — turned, its half profile (no offset).
                let mut closed = c.clone();
                if let Some(cur) = self.cursor.filter(|cur| self.held.is_none() && cur.on_corner.is_none()) {
                    closed.add(cur.p, c.n, None, self.reversed);
                }
                let g = if closed.plane_set() { closed.frame() } else { f };
                let drawn = closed.outline(&g);
                if drawn.len() >= 3 {
                    let outline = if self.turning { Ok(resolved(&drawn, cx.length(FILLET))) } else { made(cx, &drawn) };
                    if let Ok(o) = outline {
                        body = super::body_ghost(cx, &g, &profile::rounded(&o), None);
                    }
                }
                for i in 0..k - 1 {
                    side(d, side_points(&f, c.along[i], c.mids[i], c.along[i + 1]), color, dash);
                }
                for p in &c.along {
                    corner(d, *p, 4.0);
                }
                // A grip held: the outline made as it would close now, no side to the cursor.
                if self.held.is_some()
                    && dash
                    && let Ok(o) = made(cx, &c.outline(&f))
                {
                    d.pen(pen(color, false)).curve(&ring(&f, &profile::rounded(&o), 0.0), true);
                }
                // A round held: its radius, the one asked too when made smaller, as the Profile
                // tool's.
                if let Some(DrawGrip::Round(i)) = self.held.as_ref().map(|h| h.grip) {
                    let f = c.frame();
                    asked(cx, d, &c.drawn(&f, cx.length(FILLET)), i, Some(0), |q| at3(&f, q));
                }
                // A diamond held: its measure dashed, the chord and the sagitta, or the radius
                // from the centre.
                if let Some(DrawGrip::Bend(i)) = self.held.as_ref().map(|h| h.grip) {
                    let (a, b) = (c.along[i], c.along[i + 1]);
                    let dim = Pen::dimension(INK);
                    match c.mids[i] {
                        Some(top) if self.by_radius => {
                            if let profile::Side::Arc { c: centre, .. } = side_in(&f, a, Some(top), b) {
                                let centre = at3(&f, centre);
                                d.pen(dim).line(centre, top).length_always(centre, top, INK, Some(0));
                            }
                        }
                        top => {
                            let mid = (a + b) / 2.0;
                            d.pen(dim).line(a, b);
                            if let Some(top) = top {
                                d.pen(dim).line(mid, top).length_always(mid, top, INK, Some(0));
                            }
                        }
                    }
                }
                // The grips of the part placed: set, under the cursor, held, or near it.
                let p = c.drawn(&c.frame(), cx.length(FILLET));
                for (g, at, set) in self.grips(cx, c) {
                    let hot = self.over == Some(g) || self.held.as_ref().is_some_and(|h| h.grip == g);
                    let near = self
                        .hover_px
                        .is_some_and(|h| cx.camera.project(cx.to_world(at), cx.size).is_some_and(|q| q.distance(h) <= NEAR_PX));
                    if !(set || hot || near) {
                        continue;
                    }
                    let (radius, shape) = match g {
                        // Made smaller than asked: a half moon.
                        DrawGrip::Round(i) if reduced(&p, i) => (4.0, PointShape::Half),
                        DrawGrip::Round(_) => (4.0, PointShape::Round),
                        DrawGrip::Bend(_) => (5.0, PointShape::Diamond),
                    };
                    let radius = if hot { radius + 2.0 } else { radius };
                    // Hovered, filled with its own colour, as the Profile tool's; a half moon keeps
                    // its white.
                    let fill = if hot && shape != PointShape::Half { MAGENTA } else { crate::tools::WHITE };
                    d.grip(at, radius, Some(fill), Some(MAGENTA), shape);
                }
                if let Some(cur) = self.cursor.filter(|_| self.held.is_none()) {
                    let a = c.anchor(self.reversed);
                    let to = c.other_end(self.reversed);
                    // OCL's: the endless guide from the last corner towards the cursor takes
                    // the axis colour when it runs along one (faint ink otherwise); the side keeps the plane's,
                    // bold in the colour of the line it is held on (an axis's, else magenta).
                    let along = axis_color(cur.p - a);
                    let held = side_lock(cx, c).map(|l| axis_color(dir_to_axes(cx, l.dir)).unwrap_or(MAGENTA));
                    let guide = |d: &mut Drawer<'_>| {
                        let (o, q) = (cx.to_world(a), cx.to_world(cur.p));
                        if let Some(dir) = (q - o).try_normalize().filter(|_| o.distance(q) >= MIN) {
                            d.pen(Pen::guide(along.unwrap_or([INK[0], INK[1], INK[2], INK[3] * GUIDE_ALPHA])))
                                .guide(&GuideShape::Line { origin: o, dir });
                        }
                    };
                    guide(d);
                    d.pen(pen(held.unwrap_or(color), dash).bold_if(held.is_some())).line(a, cur.p).length(a, cur.p, color, Some(0));
                    // Where the outline would close: from the cursor, or, on a placed corner (a
                    // click there closes it; right after a click, the corner just placed), the
                    // closing side itself.
                    if k >= 2 {
                        let from = if cur.on_corner.is_some() { a } else { cur.p };
                        // Solid as the other sides (dashed with them, under an offset or a fillet).
                        if from.distance(to) >= MIN {
                            side(d, side_points(&f, from, None, to), color, dash);
                        }
                    }
                    // The outline made, as it would close with the cursor.
                    if dash {
                        let mut closed = c.clone();
                        if cur.on_corner.is_none() {
                            closed.add(cur.p, c.n, None, self.reversed);
                        }
                        let drawn = closed.outline(&f);
                        if drawn.len() >= 3
                            && let Ok(o) = made(cx, &drawn)
                        {
                            d.pen(pen(color, false)).curve(&ring(&f, &profile::rounded(&o), 0.0), true);
                        }
                    }
                    if let Some(i) = cur.on_corner {
                        corner(d, c.along[i], 6.0);
                    }
                    // Aligned on a corner: where the tracked dash ends (no inference marks it).
                    if let Some(q) = cur.aligned {
                        d.marker(q, PointMarker::Tracked { to: Some(cur.p) });
                        d.mark(cur.p);
                    }
                    // On the axis of a placed corner: that corner ringed as a tracked point,
                    // the dashed line from it to the cursor.
                    if let Some(i) = &self.snap {
                        for (origin, _) in [i.line, i.line2].into_iter().flatten() {
                            if let Some(q) = c.along.iter().find(|q| **q != a && cx.to_world(**q).distance(origin) < 1e-9) {
                                d.marker(*q, PointMarker::Tracked { to: Some(cur.p) });
                            }
                        }
                    }
                }
            }
            State::Height { f, profile, end, h, .. } => {
                let color = plane_color(cx, f);
                let (z0, z1) = span(*h, self.pull_centered);
                let prism = |d: &mut Drawer<'_>, p: &[Corner], dash: bool| {
                    d.pen(pen(color, dash)).curve(&ring(f, p, z0), true).curve(&ring(f, p, z1), true);
                    d.segments(p.iter().map(|c| (f.at(c.p.extend(z0)), f.at(c.p.extend(z1)))));
                };
                // With an offset or a fillet, the outline drawn dashed and the prism made solid.
                let dash = changed(cx, profile);
                prism(d, profile, dash);
                if dash && let Ok(o) = made(cx, profile) {
                    prism(d, &profile::rounded(&o), false);
                }
                if let Ok(o) = made(cx, profile) {
                    body = super::body_ghost(cx, f, &profile::rounded(&o), (h.abs() >= MIN).then_some((z0, z1)));
                }
                let e = local2(f, *end);
                d.length(f.at(e.extend(z0)), f.at(e.extend(z1)), BLUE, Some(0));
            }
        }
        // Turning: the axis, and the outline's mirror (its sides, and the side to the cursor).
        if self.turning
            && let State::Corners(c) = &self.state
        {
            let f = c.frame();
            let k = c.along.len();
            let mut drawn: Vec<Vec<DVec3>> = (0..k - 1).map(|i| side_points(&f, c.along[i], c.mids[i], c.along[i + 1])).collect();
            // The side to the cursor and the closing one, as drawn above: the mirror closed.
            if let Some(cur) = self.cursor {
                let (a, to) = (c.anchor(self.reversed), c.other_end(self.reversed));
                let from = match cur.on_corner {
                    Some(_) => a,
                    None => {
                        drawn.push(side_points(&f, a, None, cur.p));
                        cur.p
                    }
                };
                if from.distance(to) >= MIN {
                    drawn.push(side_points(&f, from, None, to));
                }
            } else if k >= 2 {
                drawn.push(side_points(&f, c.along[k - 1], None, c.along[0]));
            }
            self.preview_axis(cx, d, &drawn);
        }
        // A fillet held where it meets a neighbour's: the point they touch at marked, said.
        let met = match (&self.state, self.held.as_ref().map(|h| h.grip)) {
            (State::Corners(c), Some(DrawGrip::Round(i))) if c.plane_set() => {
                let f = c.frame();
                fillet_met(&c.drawn(&f, cx.length(FILLET)), i).map(|t| at3(&f, t))
            }
            _ => None,
        };
        if let Some(touch) = met {
            cx.axes_drawer(&mut drawing).marker(touch, PointMarker::Point(endpoint_ink()));
        }
        let tip = met.map(|_| t!("tool.profile.met"));
        Preview { drawing, inference, body, tip, ..Default::default() }
    }

    fn status(&self) -> String {
        match &self.state {
            State::First if self.turning => match (self.axis_start, self.axis) {
                (None, _) => t!("tool.turn.hint.axis_start"),
                (Some(_), None) => t!("tool.turn.hint.axis_end"),
                (_, Some(_)) => t!("tool.turn.hint.first"),
            },
            State::First => t!("tool.prism.hint.first", copy_key = copy_key(), alt_key = alt_key()),
            State::Corners(_) => match self.held.as_ref().map(|h| h.grip) {
                Some(DrawGrip::Round(_)) => t!("tool.prism.hint.fillet"),
                Some(DrawGrip::Bend(_)) if self.by_radius => t!("tool.prism.hint.bend_radius", copy_key = copy_key()),
                Some(DrawGrip::Bend(_)) => t!("tool.prism.hint.bend", copy_key = copy_key()),
                None => t!("tool.prism.hint.corners", copy_key = copy_key()),
            },
            State::Height { .. } => t!("tool.shape.hint.height", copy_key = copy_key()),
        }
    }

    fn vcb(&self) -> Option<Vcb> {
        match &self.state {
            State::First if self.turning => match (self.axis_start, self.axis, self.aim) {
                (Some(a), None, aim) => {
                    Some(Vcb::new(t!("tool.turn.vcb.axis"), VcbKind::Lengths(vec![aim.map_or(0.0, |p| p.distance(a))])))
                }
                _ => None,
            },
            State::First => self.first.vcb(),
            State::Corners(c) if let Some(h) = &self.held => match h.grip {
                DrawGrip::Round(i) => Some(Vcb::new(t!("tool.prism.vcb.fillet"), VcbKind::Lengths(vec![c.fillets[i].unwrap_or(h.option)]))),
                DrawGrip::Bend(i) => {
                    let (a, b) = (c.along[i], c.along[i + 1]);
                    if self.by_radius {
                        let f = c.frame();
                        let r = match side_in(&f, a, c.mids[i], b) {
                            profile::Side::Arc { r, .. } => r,
                            profile::Side::Line { .. } => 0.0,
                        };
                        return Some(Vcb::new(t!("tool.prism.vcb.radius"), VcbKind::Lengths(vec![r])).suffixed(&['r']));
                    }
                    let mid = (a + b) / 2.0;
                    let h = c.mids[i].map_or(0.0, |m| m.distance(mid));
                    Some(Vcb::new(t!("tool.prism.vcb.bulge"), VcbKind::Lengths(vec![h])).suffixed(&['r']))
                }
            },
            State::Corners(c) => {
                let a = c.anchor(self.reversed);
                let point = self.cursor.map(|cur| PointRef { from: cur.world.0, to: cur.world.1 });
                let len = self.cursor.map_or(0.0, |cur| (cur.p - a).length());
                Some(Vcb { point, ..Vcb::new(t!("tool.prism.vcb.length"), VcbKind::Lengths(vec![len])) })
            }
            State::Height { h, .. } => Some(Vcb::new(t!("tool.prism.vcb.height"), VcbKind::Lengths(vec![whole(*h, self.pull_centered)]))),
        }
    }

    fn busy(&self) -> bool {
        !matches!(self.state, State::First) || self.axis_start.is_some()
    }

    fn options(&self, cx: &Cx<'_>) -> Vec<ToolOption> {
        let reversed = toggle(
            REVERSED,
            t!("tool.prism.option.reversed"),
            t!("tool.prism.option.reversed_tip", copy_key = copy_key()),
            cx.toggle(REVERSED),
            true,
            "measure_reversed",
        );
        if self.turning {
            return [fillet_option(cx), reversed].into_iter().chain(part_options(cx, &self.first)).collect();
        }
        [offset_option(cx), fillet_option(cx), reversed]
            .into_iter()
            .chain(shared_options(cx, &self.first))
            .chain(part_options(cx, &self.first))
            .collect()
    }

    fn set_option(&mut self, key: &str, value: &OptionValue) {
        match (key, value) {
            (REVERSED, OptionValue::Toggle(on)) => self.reversed = *on,
            (PULL_CENTERED, OptionValue::Toggle(on)) => self.pull_centered = *on,
            (FROM_CORNER, OptionValue::Toggle(on)) => self.first.from_corner = *on,
            _ => {}
        }
    }

    fn down_locks_face(&self) -> bool {
        !self.turning && matches!(self.state, State::First)
    }

    /// The press clicks for the first corner, and for the axis's start when turning (not for
    /// its end).
    fn drag_clicks(&self) -> DragClicks {
        let axis_end = self.turning && self.axis_start.is_some() && self.axis.is_none();
        match self.state {
            State::First if !axis_end => DragClicks::PressAndRelease,
            // A grip of the outline drawn under the cursor, or dragged: the tool's drag.
            State::Corners(_) if self.over.is_some() || self.held.as_ref().is_some_and(|h| h.drag) => DragClicks::No,
            _ => DragClicks::Release,
        }
    }

    fn length_suffix(&self, suffix: char) -> Option<&'static str> {
        match suffix {
            'x' if self.turning => None,
            'x' => Some(OFFSET),
            'r' => Some(FILLET),
            _ => None,
        }
    }

    fn leave(&mut self) {
        self.first.leave();
        self.aim = None;
        self.aim_n = None;
        self.cursor = None;
        self.snap = None;
        self.over = None;
        self.hover_px = None;
    }

    fn back(&mut self) {
        // A grip held: its gesture given back, and only that.
        if let Some(h) = self.held.take() {
            if matches!(self.state, State::Corners(_)) {
                self.state = State::Corners(h.base);
            }
            return;
        }
        self.state = match std::mem::take(&mut self.state) {
            State::Height { corners, .. } => State::Corners(corners),
            State::Corners(mut c) => {
                if c.remove_last() {
                    // Turning: back to corners all on the axis, the plane free again.
                    if let Some(ax) = self.axis.filter(|_| self.turning)
                        && c.along.iter().all(|p| ax.on(*p))
                        && c.mids.iter().all(Option::is_none)
                    {
                        c.free = true;
                        c.locked = None;
                    }
                    State::Corners(c)
                } else {
                    State::First
                }
            }
            // Turning: the axis taken back, its end first.
            State::First => {
                if self.axis.take().is_none() {
                    self.axis_start = None;
                }
                State::First
            }
        };
        self.cursor = None;
        self.snap = None;
    }

    fn reset(&mut self) {
        self.state = State::First;
        self.held = None;
        self.over = None;
        self.axis_start = None;
        self.axis = None;
        self.aim = None;
        self.aim_n = None;
        self.cursor = None;
        self.snap = None;
    }
}
