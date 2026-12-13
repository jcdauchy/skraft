//! The colour tokens Skraft draws with (docs/render/look.md): named colours,
//! in linear RGBA, in a light and a dark theme. No UI toolkit: `render` gets them through its
//! frame, `tools` uses the axis colours, the app turns the rest — the interface's tokens
//! ([`UiTokens`]) among them — into egui's visuals.
//!
//! The 3D view's background is a token of the palette ([`UiTokens::view`]), not a setting of
//! the document: a file never sets how the app looks. Light in the light mode, dark in the dark
//! one: what is drawn on it takes the mode's inks ([`Theme::ink`]).

use serde::{Deserialize, Serialize};

/// A colour, linear RGB, `a` its opacity (or how much of it is mixed in, for a tint).
pub type Rgba = [f32; 4];

/// The theme a user picks (`System` follows the operating system).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    #[default]
    System,
    Light,
    Dark,
}

/// The interface's colours (docs/render/look.md), each in a light and a dark variant: the theme
/// [`Choice`] picks the variant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Palette {
    /// Navy-tinted greys, a blue accent (`Neutral` in the preferences 0.1.0 wrote).
    #[serde(alias = "Neutral")]
    Navy,
    /// Warm greys, an amber accent.
    #[default]
    Warm,
    /// Cool, deeper greys, a teal accent.
    Graphite,
}

impl Palette {
    pub const ALL: [Palette; 3] = [Palette::Navy, Palette::Warm, Palette::Graphite];
}

/// A theme as drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

/// How a highlighted part is drawn again: its faces and its edges tinted (`a`: how much).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkColors {
    pub face: Rgba,
    pub edge: Rgba,
}

/// The inks the tools draw with over the view (docs/render/look.md#view-background): their
/// preview lines, the axes' colours, a line along no axis, what a tool picked. The tools name
/// them by the light mode's ([`GUIDE_INK`], [`AXIS_X`]…); [`Theme::ink`] gives the mode's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub tool: Rgba,
    pub axis_x: Rgba,
    pub axis_y: Rgba,
    pub axis_z: Rgba,
    pub free_line: Rgba,
    pub pick: Rgba,
    /// What is selected or picked, as the view marks it (`Theme::selected`'s edges): the
    /// outline a tool edits.
    pub selection: Rgba,
}

impl Inks {
    /// For a light ground: deep enough to be read on it.
    pub const LIGHT: Inks =
        Inks { tool: GUIDE_INK, axis_x: AXIS_X, axis_y: AXIS_Y, axis_z: AXIS_Z, free_line: FREE_LINE, pick: PICK, selection: SELECTION };

    /// For a dark ground: the same hues, light.
    pub fn dark() -> Inks {
        Inks {
            tool: srgb(226, 228, 233),
            axis_x: srgb(255, 92, 82),
            axis_y: srgb(84, 214, 96),
            axis_z: srgb(98, 150, 255),
            free_line: srgb(242, 104, 232),
            pick: srgb(255, 146, 52),
            selection: srgb(70, 140, 255),
        }
    }

    fn all(&self) -> [Rgba; 7] {
        [self.tool, self.axis_x, self.axis_y, self.axis_z, self.free_line, self.pick, self.selection]
    }
}

/// The interface's tokens: the colours and sizes of panels and widgets, of one [`Palette`] in
/// one [`Mode`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiTokens {
    /// Panels and windows.
    pub panel: Rgba,
    /// Buttons at rest, headers, a floating window's title bar.
    pub panel_header: Rgba,
    /// Text fields and other sunken areas.
    pub field: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    /// Secondary text (hints, disabled labels).
    pub text_dim: Rgba,
    /// A hovered widget's fill: a neutral of the palette, the accent being the selection's.
    pub hover: Rgba,
    /// The accent: selected text's outline, focused widgets.
    pub accent: Rgba,
    /// The accent as a fill: selected items, a pressed button.
    pub accent_soft: Rgba,
    /// The accent on the drawing's paper, white in either mode: the palette's light one.
    pub paper_accent: Rgba,
    /// Corner radii, in points: widgets, windows and menus.
    pub radius_sm: u8,
    pub radius_md: u8,
    /// Space between widgets (x, y), and inside a button, in points.
    pub item_spacing: [f32; 2],
    pub button_padding: [f32; 2],
    /// The title bar: dark in both modes, its text light.
    pub title_bar: TitleBarTokens,
    /// The 3D view's background, and the text drawn on it (the shown file tab, which opens onto
    /// the view): light in the light mode, a dark grey a little lighter than the panels in the
    /// dark one (the tools' inks then the mode's, [`Theme::ink`]).
    pub view: Rgba,
    pub view_text: Rgba,
}

/// The title bar's colours: a dark band whatever the mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleBarTokens {
    pub ground: Rgba,
    pub text: Rgba,
    pub text_dim: Rgba,
    /// Its separators.
    pub border: Rgba,
    /// A lit button or the shown tab: a surface lifted from the bar.
    pub lit: Rgba,
}

impl UiTokens {
    pub fn of(palette: Palette, mode: Mode) -> Self {
        match (palette, mode) {
            (Palette::Navy, Mode::Light) => Self::light(),
            (Palette::Navy, Mode::Dark) => Self::dark(),
            (Palette::Warm, Mode::Light) => Self::warm_light(),
            (Palette::Warm, Mode::Dark) => Self::warm_dark(),
            (Palette::Graphite, Mode::Light) => Self::graphite_light(),
            (Palette::Graphite, Mode::Dark) => Self::graphite_dark(),
        }
    }

    /// The navy palette, light: blue-tinted greys, a blue accent.
    pub fn light() -> Self {
        UiTokens {
            panel: srgb(244, 251, 255),
            panel_header: srgb(225, 239, 255),
            field: srgb(255, 255, 255),
            border: srgb(196, 213, 237),
            text: srgb(23, 40, 65),
            text_dim: srgb(90, 107, 133),
            hover: srgb(218, 225, 235),
            accent: srgb(27, 102, 197),
            accent_soft: srgb(206, 229, 255),
            paper_accent: srgb(27, 102, 197),
            radius_sm: 4,
            radius_md: 6,
            item_spacing: [6.0, 4.0],
            button_padding: [6.0, 3.0],
            title_bar: TitleBarTokens {
                ground: srgb(29, 46, 71),
                text: srgb(226, 238, 254),
                text_dim: srgb(162, 178, 202),
                border: srgb(67, 83, 107),
                lit: srgb(52, 70, 96),
            },
            view: srgb(236, 245, 255),
            view_text: srgb(23, 40, 65),
        }
    }

    /// The navy palette, dark.
    pub fn dark() -> Self {
        UiTokens {
            panel: srgb(24, 39, 62),
            panel_header: srgb(33, 49, 73),
            field: srgb(13, 28, 51),
            border: srgb(53, 70, 95),
            text: srgb(217, 228, 244),
            text_dim: srgb(145, 161, 184),
            hover: srgb(52, 62, 78),
            accent: srgb(99, 162, 250),
            accent_soft: srgb(32, 64, 108),
            paper_accent: srgb(27, 102, 197),
            title_bar: TitleBarTokens {
                ground: srgb(8, 23, 45),
                border: srgb(39, 55, 79),
                lit: srgb(52, 62, 78),
                ..Self::light().title_bar
            },
            view: srgb(43, 58, 81),
            view_text: srgb(217, 228, 244),
            ..Self::light()
        }
    }

    pub fn warm_light() -> Self {
        UiTokens {
            panel: srgb(251, 250, 247),
            panel_header: srgb(240, 236, 228),
            field: srgb(255, 255, 255),
            border: srgb(221, 213, 200),
            text: srgb(47, 42, 36),
            text_dim: srgb(118, 108, 95),
            hover: srgb(232, 228, 221),
            accent: srgb(184, 106, 30),
            accent_soft: srgb(246, 227, 203),
            paper_accent: srgb(184, 106, 30),
            title_bar: TitleBarTokens {
                ground: srgb(58, 52, 46),
                text: srgb(240, 233, 222),
                text_dim: srgb(176, 164, 148),
                border: srgb(92, 83, 73),
                lit: srgb(82, 73, 63),
            },
            view: srgb(245, 243, 238),
            view_text: srgb(47, 42, 36),
            ..Self::light()
        }
    }

    pub fn warm_dark() -> Self {
        UiTokens {
            panel: srgb(46, 42, 38),
            panel_header: srgb(55, 50, 45),
            field: srgb(36, 33, 30),
            border: srgb(74, 67, 59),
            text: srgb(236, 230, 221),
            text_dim: srgb(168, 157, 143),
            hover: srgb(66, 59, 52),
            accent: srgb(224, 149, 74),
            accent_soft: srgb(90, 65, 40),
            paper_accent: srgb(184, 106, 30),
            title_bar: TitleBarTokens {
                ground: srgb(32, 29, 26),
                border: srgb(62, 56, 49),
                lit: srgb(66, 59, 52),
                ..Self::warm_light().title_bar
            },
            view: srgb(60, 55, 50),
            view_text: srgb(236, 230, 221),
            ..Self::light()
        }
    }

    pub fn graphite_light() -> Self {
        UiTokens {
            panel: srgb(245, 246, 247),
            panel_header: srgb(228, 231, 234),
            field: srgb(255, 255, 255),
            border: srgb(197, 203, 209),
            text: srgb(31, 36, 40),
            text_dim: srgb(98, 108, 118),
            hover: srgb(219, 223, 227),
            accent: srgb(15, 138, 138),
            accent_soft: srgb(205, 235, 234),
            paper_accent: srgb(15, 138, 138),
            title_bar: TitleBarTokens {
                ground: srgb(40, 45, 49),
                text: srgb(228, 232, 235),
                text_dim: srgb(152, 162, 170),
                border: srgb(70, 77, 83),
                lit: srgb(62, 71, 78),
            },
            view: srgb(238, 240, 242),
            view_text: srgb(31, 36, 40),
            ..Self::light()
        }
    }

    pub fn graphite_dark() -> Self {
        UiTokens {
            panel: srgb(30, 33, 36),
            panel_header: srgb(39, 43, 47),
            field: srgb(22, 24, 26),
            border: srgb(58, 64, 70),
            text: srgb(227, 231, 234),
            text_dim: srgb(149, 158, 166),
            hover: srgb(47, 54, 59),
            accent: srgb(43, 179, 177),
            accent_soft: srgb(29, 74, 74),
            paper_accent: srgb(15, 138, 138),
            title_bar: TitleBarTokens {
                ground: srgb(20, 22, 24),
                border: srgb(46, 51, 56),
                lit: srgb(47, 54, 59),
                ..Self::graphite_light().title_bar
            },
            view: srgb(44, 48, 52),
            view_text: srgb(227, 231, 234),
            ..Self::light()
        }
    }
}

/// Every token.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub mode: Mode,
    /// Panels and widgets.
    pub ui: UiTokens,
    /// The front of a face with no material, and the back of every face (SketchUp's
    /// convention: warm white, blue-grey).
    pub face_front: Rgba,
    pub face_back: Rgba,
    /// B-rep edges and silhouettes.
    pub edge: Rgba,
    /// The grid's lines, mixed over the view (a little of it, more for its tens).
    pub grid: Rgba,
    /// How much of the background covers what is outside the context being edited.
    pub fade: f32,
    /// How much darker than its part a section cap is (0: the same colour).
    pub cap_shade: f32,
    /// How opaque a section cap's hatches are, in the edges' ink.
    pub hatch_opacity: f32,
    /// How opaque an open part's blank is while its machinings show (docs/model/opening-a-part.md).
    pub ghost_opacity: f32,
    /// How opaque the edges of what the eraser would take are (its faces: `ghost_opacity`).
    pub ghost_edge_opacity: f32,
    /// The tools of an open part's machinings (ghosts, a little more opaque than its blanks:
    /// `machining_opacity`), and those that failed to cut (opaque).
    pub machining: Rgba,
    pub machining_opacity: f32,
    pub machining_failed: Rgba,
    /// Its intersections (∩ bodies, docs/decisions/0045-intersection-a-third-sign.md): ghosts as its
    /// machinings, in a hue of their own.
    pub intersect: Rgba,
    /// The selection: its edges only, its faces keeping their colour (face tint alpha 0).
    pub selected: MarkColors,
    pub hover: MarkColors,
    /// Picked by a two-step tool as what it changes (the solid tools' targets): the selection's
    /// (docs/tools/solid-tools.md); what makes the change is drawn as the body it becomes.
    pub picked: MarkColors,
    /// The other occurrences of a target picked, which change with it: its edges, lighter.
    pub picked_related: MarkColors,
    /// The selection where the move tool would put it.
    pub ghost: MarkColors,
    /// The other occurrences a change reaches.
    pub related: MarkColors,
    /// The dashed box around the module being edited.
    pub context_box: Rgba,
    /// Construction guides (docs/tools/tape-measure.md); those outside the active context are faded like
    /// the parts.
    pub guide: Rgba,
    pub marquee_fill: Rgba,
    pub marquee_stroke: Rgba,
    /// Inference markers (docs/tools/inferences.md).
    pub endpoint: Rgba,
    pub midpoint: Rgba,
    pub third: Rgba,
    pub center: Rgba,
    pub origin: Rgba,
    pub on_edge: Rgba,
    pub on_face: Rgba,
    pub tracked: Rgba,
    /// The light edge that keeps a tracked point's ring readable over edges and dark faces.
    pub tracked_halo: Rgba,
    /// The markers' outline, white as SketchUp's: it parts them from the edges they sit on,
    /// their fills telling them from the faces.
    pub marker_outline: Rgba,
    pub tooltip_fill: Rgba,
    pub tooltip_text: Rgba,
    pub tooltip_border: Rgba,
    /// The tools' inks over the view, for its ground.
    pub inks: Inks,
}

/// The axes' colours, the same in every theme (red, green, blue: x, y, z).
pub const AXIS_X: Rgba = [0.85, 0.05, 0.05, 1.0];
/// A deep green: a bright one has the light view's luminance and fades into it.
pub const AXIS_Y: Rgba = [0.007, 0.262, 0.007, 1.0];
pub const AXIS_Z: Rgba = [0.05, 0.1, 0.85, 1.0];
/// A line along no axis (parallel, perpendicular, tangent…).
pub const FREE_LINE: Rgba = [0.8, 0.05, 0.75, 1.0];
/// Tools' preview lines.
pub const GUIDE_INK: Rgba = [0.05, 0.05, 0.08, 1.0];
/// What a tool picked (a deep orange, for the same reason as [`AXIS_Y`]).
pub const PICK: Rgba = [0.68, 0.127, 0.0, 1.0];
/// What is selected or picked: the edges the view marks so (a saturated blue).
pub const SELECTION: Rgba = [0.005, 0.035, 1.0, 1.0];

impl Theme {
    /// The theme of `mode`, its interface in `palette`.
    pub fn of(palette: Palette, mode: Mode) -> Self {
        let base = match mode {
            Mode::Light => Self::light(),
            Mode::Dark => Self::dark(),
        };
        Theme { ui: UiTokens::of(palette, mode), ..base }
    }

    pub fn light() -> Self {
        Theme {
            mode: Mode::Light,
            ui: UiTokens::light(),
            face_front: [0.92, 0.91, 0.87, 1.0],
            face_back: [0.55, 0.60, 0.72, 1.0],
            edge: [0.02, 0.02, 0.03, 1.0],
            grid: [0.3, 0.3, 0.3, 1.0],
            fade: 0.7,
            cap_shade: 0.25,
            hatch_opacity: 0.5,
            ghost_opacity: 0.15,
            ghost_edge_opacity: 0.35,
            machining: srgb(215, 75, 60),
            machining_opacity: 0.3,
            machining_failed: srgb(150, 20, 110),
            intersect: srgb(30, 160, 150),
            selected: MarkColors { face: [0.05, 0.2, 1.0, 0.0], edge: SELECTION },
            hover: MarkColors { face: [0.07, 0.25, 1.0, 0.2], edge: [0.01, 0.1, 1.0, 0.75] },
            picked: MarkColors { face: [0.05, 0.2, 1.0, 0.0], edge: SELECTION },
            picked_related: MarkColors { face: [0.05, 0.2, 1.0, 0.0], edge: [0.005, 0.035, 1.0, 0.4] },
            ghost: MarkColors { face: [0.1, 0.25, 1.0, 0.4], edge: [0.005, 0.035, 1.0, 1.0] },
            related: MarkColors { face: [1.0, 0.4, 0.02, 0.28], edge: [0.89, 0.17, 0.01, 0.65] },
            context_box: [0.45, 0.45, 0.48, 1.0],
            guide: srgb(70, 70, 90),
            marquee_fill: srgba(60, 110, 230, 25),
            marquee_stroke: srgb(40, 80, 200),
            endpoint: srgb(40, 190, 60),
            midpoint: srgb(40, 200, 220),
            third: srgb(250, 220, 40),
            center: srgb(230, 70, 150),
            origin: srgb(245, 135, 25),
            on_edge: srgb(220, 40, 40),
            on_face: srgb(60, 90, 230),
            tracked: srgb(150, 40, 160),
            tracked_halo: srgb(255, 255, 255),
            marker_outline: srgb(255, 255, 255),
            tooltip_fill: srgb(255, 250, 215),
            tooltip_text: srgb(20, 20, 20),
            tooltip_border: srgb(120, 120, 120),
            inks: Inks::LIGHT,
        }
    }

    /// The dark theme: the interface and what is drawn over the model, on a dark view
    /// ([`UiTokens::view`]). The model keeps its faces' colours and its black edges (read
    /// against its faces); what is drawn on the view itself takes light inks.
    pub fn dark() -> Self {
        Theme {
            mode: Mode::Dark,
            ui: UiTokens::dark(),
            selected: MarkColors { face: [0.1, 0.3, 1.0, 0.0], edge: srgb(70, 140, 255) },
            picked: MarkColors { face: [0.1, 0.3, 1.0, 0.0], edge: srgb(70, 140, 255) },
            picked_related: MarkColors { face: [0.1, 0.3, 1.0, 0.0], edge: srgba(70, 140, 255, 102) },
            hover: MarkColors { face: [0.07, 0.25, 1.0, 0.2], edge: [0.12, 0.3, 1.0, 0.85] },
            ghost: MarkColors { face: [0.1, 0.25, 1.0, 0.4], edge: srgb(70, 140, 255) },
            context_box: srgb(170, 172, 180),
            grid: srgb(128, 133, 143),
            guide: srgb(170, 172, 192),
            inks: Inks::dark(),
            marquee_fill: srgba(90, 140, 255, 35),
            marquee_stroke: srgb(120, 160, 255),
            tooltip_fill: srgb(45, 46, 52),
            tooltip_text: srgb(235, 235, 235),
            tooltip_border: srgb(110, 110, 120),
            ..Self::light()
        }
    }
}

impl Theme {
    /// `c` in this theme's inks: a tool's ink named by the light mode's ([`GUIDE_INK`],
    /// [`AXIS_X`]…, of any opacity) becomes the mode's, its opacity kept; any other colour is
    /// itself.
    pub fn ink(&self, c: Rgba) -> Rgba {
        let light = Inks::LIGHT.all();
        match light.iter().position(|l| l[..3] == c[..3]) {
            Some(i) => {
                let [r, g, b, _] = self.inks.all()[i];
                [r, g, b, c[3]]
            }
            None => c,
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

/// The colours of a part on the cutting diagrams
/// (docs/ui/parts-list.md#a-groups-cutting-diagram), by its number in its group (0: A): its
/// fill, soft, and its outline, deeper. A letter always takes
/// the same hue, whatever its group (OpenCutList derives it from the number too); one hue to
/// the next turns by the golden angle, so that neighbours differ. Lightness and chroma are
/// fixed per mode, in OKLCH, for an even softness: pale on a light ground, muted on a dark one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartColors {
    pub fill: Rgba,
    pub outline: Rgba,
}

/// The golden angle, degrees.
const GOLDEN_ANGLE: f32 = 137.507_77;
/// A's hue (degrees, OKLCH): a pale rose.
const FIRST_HUE: f32 = 20.0;

pub fn part_colors(number: usize, mode: Mode) -> PartColors {
    let hue = (FIRST_HUE + number as f32 * GOLDEN_ANGLE).rem_euclid(360.0);
    let (fill, outline) = match mode {
        Mode::Light => ((0.89, 0.05), (0.55, 0.09)),
        Mode::Dark => ((0.40, 0.05), (0.70, 0.08)),
    };
    PartColors { fill: oklch(fill.0, fill.1, hue), outline: oklch(outline.0, outline.1, hue) }
}

/// An OKLCH colour (`l` 0–1, `c`, `h` degrees), as a linear token, clamped into sRGB.
fn oklch(l: f32, c: f32, h: f32) -> Rgba {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3;
    let b = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;
    [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), 1.0]
}

/// An sRGB byte, to linear.
pub fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// A linear value, to an sRGB byte.
pub fn srgb_byte(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round() as u8
}

/// An opaque sRGB colour, as a token.
pub fn srgb(r: u8, g: u8, b: u8) -> Rgba {
    [linear(r), linear(g), linear(b), 1.0]
}

/// An sRGB colour and its opacity (0–255), as a token.
pub fn srgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    [linear(r), linear(g), linear(b), a as f32 / 255.0]
}

/// A token, as sRGB bytes and its opacity as a byte.
pub fn to_srgba8(c: Rgba) -> [u8; 4] {
    [srgb_byte(c[0]), srgb_byte(c[1]), srgb_byte(c[2]), (c[3].clamp(0.0, 1.0) * 255.0).round() as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Relative luminance of a linear colour (WCAG).
    fn luminance(c: Rgba) -> f32 {
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
    }

    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn part_colors_are_soft_distinct_and_readable() {
        let ink = |mode| if mode == Mode::Light { srgb(0, 0, 0) } else { srgb(255, 255, 255) };
        for mode in [Mode::Light, Mode::Dark] {
            let colors: Vec<_> = (0..26).map(|n| part_colors(n, mode)).collect();
            for (n, c) in colors.iter().enumerate() {
                // In sRGB without clamping a channel to its end: the hue kept.
                assert!(c.fill[..3].iter().all(|x| *x > 0.0 && *x < 1.0), "{mode:?} {n} in gamut");
                assert!(contrast(ink(mode), c.fill) >= 7.0, "{mode:?} {n} letter readable");
                assert!(contrast(c.outline, c.fill) >= 2.0, "{mode:?} {n} outline seen");
            }
            for w in colors.windows(2) {
                let d: f32 = (0..3).map(|k| (w[0].fill[k] - w[1].fill[k]).abs()).sum();
                assert!(d > 0.02, "{mode:?} neighbours differ");
            }
            assert_eq!(part_colors(3, mode), colors[3], "a letter keeps its colour");
        }
    }

    #[test]
    fn every_palette_keeps_its_text_readable() {
        for palette in Palette::ALL {
            for mode in [Mode::Light, Mode::Dark] {
                let t = UiTokens::of(palette, mode);
                for ground in [t.panel, t.panel_header, t.field, t.hover, t.accent_soft] {
                    assert!(contrast(t.text, ground) >= 7.0, "{palette:?} {mode:?} text");
                    assert!(contrast(t.text_dim, ground) >= 3.0, "{palette:?} {mode:?} dim text");
                }
                assert_eq!(t.paper_accent, UiTokens::of(palette, Mode::Light).accent, "{palette:?} {mode:?} paper accent");
                assert!(contrast(t.paper_accent, srgb(255, 255, 255)) >= 3.0, "{palette:?} {mode:?} accent on the paper");
                let bar = t.title_bar;
                for ground in [bar.ground, bar.lit] {
                    assert!(contrast(bar.text, ground) >= 7.0, "{palette:?} {mode:?} title bar text");
                    assert!(contrast(bar.text_dim, ground) >= 3.0, "{palette:?} {mode:?} title bar dim text");
                }
                assert!(luminance(bar.ground) < 0.1, "{palette:?} {mode:?} title bar is dark");
                let dark = luminance(t.panel) < 0.2;
                assert_eq!(dark, mode == Mode::Dark, "{palette:?} {mode:?} is the mode it says");
            }
        }
    }

    #[test]
    fn the_view_keeps_the_inks_drawn_on_it_readable() {
        for palette in Palette::ALL {
            for mode in [Mode::Light, Mode::Dark] {
                let (th, t) = (Theme::of(palette, mode), UiTokens::of(palette, mode));
                let i = th.inks;
                for (ink, what) in [(i.tool, "tools' ink"), (th.guide, "guides")] {
                    assert!(contrast(ink, t.view) >= 4.0, "{palette:?} {mode:?} {what}: {:.2}", contrast(ink, t.view));
                }
                // The edges are read against the faces; on the light view against it too (the
                // silhouettes), the dark one showing the model by its faces.
                assert!(contrast(th.edge, th.face_front) >= 4.0, "{palette:?} {mode:?} edges on the faces");
                if mode == Mode::Light {
                    assert!(contrast(th.edge, t.view) >= 4.0, "{palette:?} {mode:?} edges");
                }
                // The markers' outline parts them from the edges they sit on.
                assert!(contrast(th.marker_outline, th.edge) >= 4.0, "{palette:?} {mode:?} markers' outline on the edges");
                assert!(contrast(t.view_text, t.view) >= 4.5, "{palette:?} {mode:?} the shown tab's text");
                // The axes and the tools' coloured lines: saturated, thin, told apart by their hue
                // too, but never of the view's luminance.
                for (ink, what) in
                    [(i.axis_x, "x axis"), (i.axis_y, "y axis"), (i.axis_z, "z axis"), (i.free_line, "free line"), (i.pick, "pick")]
                {
                    assert!(contrast(ink, t.view) >= 2.0, "{palette:?} {mode:?} {what}: {:.2}", contrast(ink, t.view));
                }
                // The view is not the panels: the cards floating over it stand out.
                assert!(contrast(t.view, t.panel) >= 1.02, "{palette:?} {mode:?} view against the panels");
            }
            let (light, dark) = (UiTokens::of(palette, Mode::Light), UiTokens::of(palette, Mode::Dark));
            assert!(luminance(dark.view) < 0.05 && luminance(light.view) > 0.5, "{palette:?}: a dark view in the dark mode");
        }
    }

    #[test]
    fn a_tool_ink_takes_the_mode_s() {
        let (light, dark) = (Theme::light(), Theme::dark());
        assert_eq!(light.ink(AXIS_Y), AXIS_Y);
        let faint = [AXIS_Y[0], AXIS_Y[1], AXIS_Y[2], 0.35];
        let [r, g, b, _] = Inks::dark().axis_y;
        assert_eq!(dark.ink(faint), [r, g, b, 0.35], "its opacity kept");
        let other = [0.5, 0.5, 0.5, 1.0];
        assert_eq!(dark.ink(other), other, "not a tool's ink");
    }

    #[test]
    fn a_palette_changes_the_interface_only() {
        let (n, w) = (Theme::of(Palette::Navy, Mode::Light), Theme::of(Palette::Warm, Mode::Light));
        assert_ne!(n.ui, w.ui);
        assert_eq!(Theme { ui: n.ui, ..w }, n);
    }

    #[test]
    fn srgb_round_trips() {
        for c in [0u8, 1, 10, 60, 128, 200, 255] {
            assert_eq!(srgb_byte(linear(c)), c);
        }
        assert_eq!(to_srgba8(srgba(60, 110, 230, 25)), [60, 110, 230, 25]);
    }

    #[test]
    fn the_dark_theme_keeps_the_model_colours() {
        let (l, d) = (Theme::light(), Theme::dark());
        assert_eq!((l.face_front, l.face_back, l.edge), (d.face_front, d.face_back, d.edge));
        assert_ne!(l.tooltip_fill, d.tooltip_fill);
        assert_eq!(Theme::of(Palette::Navy, Mode::Dark), d);
        assert_ne!(l.ui.panel, d.ui.panel);
        assert_eq!((l.ui.radius_sm, l.ui.item_spacing), (d.ui.radius_sm, d.ui.item_spacing));
    }
}
