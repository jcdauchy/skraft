//! What the 2D stages draw on screen over their content, the 3D view's and the drawing sheet's
//! alike (docs/render/drawer.md#screen-overlays): the dashes by what they mean, the selection
//! rectangle, the capture frame, the square grip, the grips of the tools, the cross, a turned
//! text, the markers of the points inferred; and the leader and the arrow of the interface's
//! figures (the mouse of the Preferences, « Empreindre »'s tenon, a texture's grain).

use skraft_theme::Theme;

use crate::workspaces::common::viewport::color;

/// A dash pattern, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dash {
    pub on: f32,
    pub off: f32,
}

/// What is being selected or marked: the selection rectangle, the zoom window, a marked column.
pub const SELECTION: Dash = Dash { on: 5.0, off: 4.0 };
/// A view's frame, a column without a sheet.
pub const FRAME: Dash = Dash { on: 6.0, off: 4.0 };
/// Where a click would place something.
pub const GHOST: Dash = Dash { on: 4.0, off: 4.0 };
/// An alignment followed, a circle's radius being drawn.
pub const ALIGNMENT: Dash = Dash { on: 3.0, off: 3.0 };
/// The line between two tracked points.
pub const TRACKED: Dash = Dash { on: 4.0, off: 3.0 };
/// The box around the composition being edited.
pub const LEVEL: Dash = Dash { on: 5.0, off: 3.0 };

/// A drawing's leader from a part of a figure to its text: a dot at `anchor`, a slant, then a
/// shelf `shelf` long to `end` (its text's start), level with it.
pub fn leader(painter: &egui::Painter, anchor: egui::Pos2, end: egui::Pos2, shelf: f32, stroke: egui::Stroke) {
    let back = if end.x >= anchor.x { -shelf } else { shelf };
    painter.add(egui::Shape::line(vec![anchor, egui::pos2(end.x + back, end.y), end], stroke));
    painter.circle_filled(anchor, 2.0, stroke.color);
}

/// An arrow from `from` to `to`, its open head `head` long, drawn with its line's stroke
/// (a texture's grain in the material box).
pub fn arrow(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, head: f32, stroke: egui::Stroke) {
    let dir = (to - from).normalized();
    let back = -dir * head;
    let side = dir.rot90() * head * 0.5;
    painter.line_segment([from, to], stroke);
    painter.add(egui::Shape::line(vec![to + back + side, to, to + back - side], stroke));
}

/// The polyline `path`, dashed.
pub fn dashed(painter: &egui::Painter, path: &[egui::Pos2], stroke: egui::Stroke, dash: Dash) {
    painter.extend(egui::Shape::dashed_line(path, stroke, dash.on, dash.off));
}

/// The outline of `r`, dashed.
pub fn dashed_rect(painter: &egui::Painter, r: egui::Rect, stroke: egui::Stroke, dash: Dash) {
    dashed(painter, &[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], stroke, dash);
}

/// The outline of the four corners `q`, dashed.
pub fn dashed_quad(painter: &egui::Painter, q: [egui::Pos2; 4], stroke: egui::Stroke, dash: Dash) {
    dashed(painter, &[q[0], q[1], q[2], q[3], q[0]], stroke, dash);
}

/// The selection rectangle: solid when it takes what it encloses (drawn left to right), dashed
/// when it takes what it touches (`crossing`, right to left), as in SketchUp.
pub fn marquee(painter: &egui::Painter, r: egui::Rect, crossing: bool, theme: &Theme) {
    painter.rect_filled(r, 0.0, color(theme.marquee_fill));
    let stroke = egui::Stroke::new(1.0, color(theme.marquee_stroke));
    if crossing {
        dashed_rect(painter, r, stroke, SELECTION);
    } else {
        painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Inside);
    }
}

/// A capture frame's handle's side (points).
pub const CAPTURE_HANDLE: f32 = 9.0;

/// « Capturer »'s frame `frame` over the view `view` (docs/ui/capture.md): what lies outside it
/// dimmed, its outline, its corners' handles when it is free (`handles`, the one at `hovered`
/// — right, below — lit in the accent), and `label` (the image's size) under its right corner.
pub fn capture_frame(
    painter: &egui::Painter,
    view: egui::Rect,
    frame: egui::Rect,
    handles: Option<Option<(bool, bool)>>,
    label: &str,
    theme: &Theme,
) {
    let veil = egui::Color32::from_black_alpha(110);
    let (v, f) = (view, frame.intersect(view));
    for r in [
        egui::Rect::from_min_max(v.min, egui::pos2(v.max.x, f.min.y)),
        egui::Rect::from_min_max(egui::pos2(v.min.x, f.max.y), v.max),
        egui::Rect::from_min_max(egui::pos2(v.min.x, f.min.y), egui::pos2(f.min.x, f.max.y)),
        egui::Rect::from_min_max(egui::pos2(f.max.x, f.min.y), egui::pos2(v.max.x, f.max.y)),
    ] {
        painter.rect_filled(r, 0.0, veil);
    }
    painter.rect_stroke(frame, 0.0, egui::Stroke::new(1.0, egui::Color32::WHITE), egui::StrokeKind::Outside);
    if let Some(hovered) = handles {
        let ink = egui::Stroke::new(1.0, egui::Color32::from_black_alpha(200));
        for right in [false, true] {
            for below in [false, true] {
                let at = egui::pos2(if right { frame.max.x } else { frame.min.x }, if below { frame.max.y } else { frame.min.y });
                let fill = if hovered == Some((right, below)) { color(theme.ui.accent) } else { egui::Color32::WHITE };
                square_grip(painter, at, CAPTURE_HANDLE, fill, ink);
            }
        }
    }
    let font = egui::FontId::proportional(12.0);
    let at = egui::pos2(frame.max.x, frame.max.y + CAPTURE_HANDLE);
    painter.text(at + egui::vec2(1.0, 1.0), egui::Align2::RIGHT_TOP, label, font.clone(), egui::Color32::from_black_alpha(160));
    painter.text(at, egui::Align2::RIGHT_TOP, label, font, egui::Color32::WHITE);
}

/// A square grip `side` points wide, centred on `at`.
pub fn square_grip(painter: &egui::Painter, at: egui::Pos2, side: f32, fill: egui::Color32, stroke: egui::Stroke) {
    painter.rect(egui::Rect::from_center_size(at, egui::Vec2::splat(side)), 0.0, fill, stroke, egui::StrokeKind::Middle);
}

/// A grip a tool draws: what a click takes and moves, not what a point is (that is a
/// [`Marker`]); its shape tells what moving it does (docs/render/drawer.md#screen-overlays).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// A disc: a point moved freely.
    Round,
    /// A disc whose lower half is filled with the ring's colour (a half moon): a value made
    /// other than the one recorded (a fillet made smaller than its radius,
    /// docs/tools/prism.md#fillet-grip).
    Half,
    /// A square, the radius half its side (a corner kept on its sides' lines).
    Square,
    /// A rectangle along `along` (a unit direction on the screen), longer than wide by
    /// `BAR_LENGTHEN` each way (a side moved across itself); a square without a direction.
    Bar { along: Option<egui::Vec2> },
    /// A diamond: an arc's grip. Outlined on white, apart from [`Marker::OnFace`]'s filled one.
    Diamond,
    /// A closed padlock: something locked, a click unlocks it.
    Padlock,
    /// The mirror's badge (OpenCutList's): a rounded square in the fill, two triangles facing a
    /// dashed axis in the stroke's colour.
    Mirror,
}

/// How much longer than wide a [`Grip::Bar`] is, each way (points).
const BAR_LENGTHEN: f32 = 4.0;

/// The grip `g` on `at`, `radius` points (half its height), filled with `fill`, ringed with
/// `stroke`.
pub fn grip(painter: &egui::Painter, at: egui::Pos2, g: Grip, radius: f32, fill: egui::Color32, stroke: egui::Stroke) {
    let r = radius;
    match g {
        Grip::Round => {
            painter.circle(at, r, fill, stroke);
        }
        Grip::Half => {
            painter.circle_filled(at, r, fill);
            let half: Vec<egui::Pos2> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI * i as f32 / 16.0;
                    at + egui::vec2(a.cos(), a.sin()) * r
                })
                .collect();
            painter.add(egui::Shape::convex_polygon(half, stroke.color, egui::Stroke::NONE));
            painter.circle_stroke(at, r, stroke);
        }
        Grip::Square => square_grip(painter, at, 2.0 * r, fill, stroke),
        Grip::Bar { along } => {
            let (u, long) = along.map_or((egui::vec2(1.0, 0.0), r), |u| (u, r + BAR_LENGTHEN));
            let v = u.rot90();
            let corners = vec![at - u * long - v * r, at + u * long - v * r, at + u * long + v * r, at - u * long + v * r];
            painter.add(egui::Shape::convex_polygon(corners, fill, stroke));
        }
        Grip::Diamond => {
            let corners = vec![at + egui::vec2(0.0, -r), at + egui::vec2(r, 0.0), at + egui::vec2(0.0, r), at + egui::vec2(-r, 0.0)];
            painter.add(egui::Shape::convex_polygon(corners, fill, stroke));
        }
        Grip::Padlock => padlock(painter, at, r, fill, stroke),
        Grip::Mirror => mirror(painter, at, r, fill, stroke.color),
    }
}

/// A closed padlock centred on `at`, `r` its half height: its body and its shackle alike,
/// filled and ringed (the shackle a band of the fill outlined by the ring).
fn padlock(painter: &egui::Painter, at: egui::Pos2, r: f32, fill: egui::Color32, stroke: egui::Stroke) {
    let body = egui::Rect::from_center_size(at + egui::vec2(0.0, r * 0.35), egui::vec2(r * 1.6, r * 1.2));
    // The shackle: an arch over the body, its legs into it — narrow enough that, outline
    // included, it stands on the body's straight top, clear of its rounded corners.
    let (radius, top) = (r * 0.28, body.top());
    let centre = egui::pos2(at.x, top - r * 0.35);
    let mut arch = vec![egui::pos2(at.x - radius, top)];
    arch.extend((0..=12).map(|i| {
        let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
        centre + egui::vec2(a.cos(), a.sin()) * radius
    }));
    arch.push(egui::pos2(at.x + radius, top));
    let ink = if stroke.color == egui::Color32::TRANSPARENT { fill } else { stroke.color };
    painter.add(egui::Shape::line(arch.clone(), egui::Stroke::new(r * 0.24 + 2.0 * stroke.width, ink)));
    painter.add(egui::Shape::line(arch, egui::Stroke::new(r * 0.24, fill)));
    painter.rect(body, r * 0.2, fill, stroke, egui::StrokeKind::Middle);
    // The keyhole.
    painter.circle_filled(body.center() - egui::vec2(0.0, r * 0.1), r * 0.15, ink);
}

/// The mirror's badge (OpenCutList's motif): a square of half side `r` in `fill`, inside it two
/// triangles facing a dashed axis, in `ink`.
fn mirror(painter: &egui::Painter, at: egui::Pos2, r: f32, fill: egui::Color32, ink: egui::Color32) {
    painter.rect_filled(egui::Rect::from_center_size(at, egui::vec2(2.0 * r, 2.0 * r)), r * 0.25, fill);
    // The motif in a unit square, padded by a fifth of the badge on each side.
    let inner = r * 0.6;
    let p = |x: f32, y: f32| at + egui::vec2((x - 0.5) * 2.0 * inner, (y - 0.5) * 2.0 * inner);
    let stroke = egui::Stroke::new(1.5, ink);
    for (a, b) in [(0.0, 0.2), (0.4, 0.6), (0.8, 1.0)] {
        painter.line_segment([p(0.5, a), p(0.5, b)], stroke);
    }
    for (side, tip) in [(0.0, 0.3), (1.0, 0.7)] {
        painter.add(egui::Shape::closed_line(vec![p(side, 0.2), p(tip, 0.5), p(side, 0.8)], stroke));
    }
}

/// The marker of a point inferred (docs/tools/inferences.md#visual-feedback): its shape tells
/// what the point is — a disc a point, a square on a curve, an × where two cross —, its colour
/// the kind or the line; violet is kept for the temporary points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Marker {
    /// A point (an endpoint, a midpoint, the origin, a corner of the box of what the tool
    /// takes): a disc.
    Point(egui::Color32),
    /// A third of an edge: a triangle.
    Third(egui::Color32),
    /// A centre: a disc with a small cross.
    Center(egui::Color32),
    /// Where two cross (two lines, a line or a guide and an edge, edges and faces of the
    /// solids, a line through a face): an ×, in the colour that tells most (a line's).
    Cross(egui::Color32),
    /// On a curve (an edge, a line, a guide): a square, in its colour.
    OnCurve(egui::Color32),
    /// On a face: a diamond.
    OnFace(egui::Color32),
    /// A tracked point: a violet ring, wide enough to surround the marker of the point there.
    Tracked,
    /// The middle of the tracked points: a small violet dot, ringed when aimed at.
    TrackedMiddle { aimed: bool },
}

/// The marker `m` on `at`, outlined in the theme's ink for markers.
pub fn marker(painter: &egui::Painter, at: egui::Pos2, m: Marker, theme: &Theme) {
    use egui::{Stroke, vec2};
    let outline = Stroke::new(1.0, color(theme.marker_outline));
    // Violet on a light edge: readable over edges and dark faces.
    let ring = |radius: f32| {
        painter.circle_stroke(at, radius, Stroke::new(3.0, color(theme.tracked_halo)));
        painter.circle_stroke(at, radius, Stroke::new(1.5, color(theme.tracked)));
    };
    match m {
        Marker::Point(c) => {
            painter.circle(at, 5.0, c, outline);
        }
        Marker::Third(c) => {
            let pts = vec![at + vec2(0.0, -6.0), at + vec2(5.5, 4.0), at + vec2(-5.5, 4.0)];
            painter.add(egui::Shape::convex_polygon(pts, c, outline));
        }
        Marker::Center(c) => {
            painter.circle(at, 5.0, c, outline);
            cross(painter, at, 3.0, outline);
        }
        Marker::Cross(c) => x_mark(painter, at, 5.0, 1.5, c, outline),
        Marker::OnCurve(c) => square_grip(painter, at, 8.0, c, outline),
        Marker::OnFace(c) => {
            let d = 5.0;
            let pts = vec![at + vec2(0.0, -d), at + vec2(d, 0.0), at + vec2(0.0, d), at + vec2(-d, 0.0)];
            painter.add(egui::Shape::convex_polygon(pts, c, outline));
        }
        Marker::Tracked => ring(7.0),
        Marker::TrackedMiddle { aimed } => {
            if aimed {
                ring(7.0);
            }
            painter.circle(at, 2.5, color(theme.tracked), Stroke::new(1.0, color(theme.tracked_halo)));
        }
    }
}

/// An `×` on `at`, each arm `arm` points long: `fill` lines `width` wide over a wider
/// `outline`, readable on any background.
fn x_mark(painter: &egui::Painter, at: egui::Pos2, arm: f32, width: f32, fill: egui::Color32, outline: egui::Stroke) {
    let d = arm / std::f32::consts::SQRT_2;
    let arms = [[at + egui::vec2(-d, -d), at + egui::vec2(d, d)], [at + egui::vec2(-d, d), at + egui::vec2(d, -d)]];
    for a in arms {
        painter.line_segment(a, egui::Stroke::new(width + 2.0 * outline.width, outline.color));
    }
    for a in arms {
        painter.line_segment(a, egui::Stroke::new(width, fill));
    }
}

/// A `+` on `at`, each arm `arm` points long.
pub fn cross(painter: &egui::Painter, at: egui::Pos2, arm: f32, stroke: egui::Stroke) {
    painter.line_segment([at - egui::vec2(arm, 0.0), at + egui::vec2(arm, 0.0)], stroke);
    painter.line_segment([at - egui::vec2(0.0, arm), at + egui::vec2(0.0, arm)], stroke);
}

/// `text` from its bottom left corner `at`, turned about it by `angle` (on screen); what it
/// covers on screen, and its size before it is turned.
pub fn turned_text(
    painter: &egui::Painter,
    at: egui::Pos2,
    angle: f32,
    text: String,
    font: egui::FontId,
    color: egui::Color32,
) -> (egui::Rect, egui::Vec2) {
    if angle == 0.0 {
        let r = painter.text(at, egui::Align2::LEFT_BOTTOM, text, font, color);
        return (r, r.size());
    }
    let galley = painter.layout_no_wrap(text, font, color);
    let size = galley.size();
    let rot = egui::emath::Rot2::from_angle(angle);
    let top_left = at + rot * egui::vec2(0.0, -size.y);
    let corners = [top_left, top_left + rot * egui::vec2(size.x, 0.0), top_left + rot * size, top_left + rot * egui::vec2(0.0, size.y)];
    painter.add(egui::epaint::TextShape::new(top_left, galley, color).with_angle(angle));
    (egui::Rect::from_points(&corners), size)
}
