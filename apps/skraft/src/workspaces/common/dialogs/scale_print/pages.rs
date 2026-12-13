//! A part's sheets and its overview drawn (docs/io/printing.md#parts-at-scale) on a
//! [`Canvas`]: the preview and the PDF come from the same code. Millimetres on paper, y down;
//! the canvas takes points.

use std::sync::Arc;

use egui::{Align2, Color32, FontId, Pos2, Stroke, pos2};
use glam::{DVec2, DVec3};
use skraft_i18n::t;
use skraft_model::Units;
use skraft_tools::hidden_lines::ViewLines;

use super::layout::{Layout, tile_id};
use crate::kit::paper::{Canvas, PT_PER_MM, PdfDocument, Picture, scale_label};

/// A part's drawing: its lines in its own frame (mm, from their top left, y down), its
/// thickness, how many are placed.
#[derive(Clone, Default)]
pub struct Piece {
    pub name: String,
    pub quantity: usize,
    pub mirrored: bool,
    pub size: DVec2,
    pub thickness: f64,
    pub lines: ViewLines,
    /// An assembly's box in the frame it is seen in (right, up, forward): what its picture is
    /// framed on.
    pub scene_box: Option<(DVec3, DVec3)>,
    /// The picture under its lines, over its whole box.
    pub picture: Option<Arc<Picture>>,
}

impl Piece {
    /// The drawing of `lines` (the part's axes, y up).
    pub fn new(name: String, quantity: usize, mirrored: bool, thickness: f64, lines: &ViewLines) -> Piece {
        let (lo, hi) = lines.bounds().unwrap_or((DVec2::ZERO, DVec2::ZERO));
        let flip = |v: &Vec<Vec<DVec2>>| v.iter().map(|l| l.iter().map(|p| DVec2::new(p.x - lo.x, hi.y - p.y)).collect()).collect();
        let lines = ViewLines { visible: flip(&lines.visible), hidden: flip(&lines.hidden), sources: Vec::new() };
        Piece { name, quantity, mirrored, size: hi - lo, thickness, lines, scene_box: None, picture: None }
    }
}

/// What the sheets show besides the drawing.
#[derive(Clone, Copy, Debug)]
pub struct Show {
    pub name: bool,
    pub thickness: bool,
    pub size: bool,
    pub frame: bool,
    pub marks: bool,
    pub grid: bool,
    pub hidden: bool,
    /// The lines drawn: not over an assembly rendered alone.
    pub lines: bool,
}

const INK: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
const HIDDEN_INK: Color32 = Color32::from_rgb(0x70, 0x70, 0x70);
const TEXT_INK: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
const MARK_INK: Color32 = Color32::from_rgb(0xc0, 0x39, 0x2b);
const NEIGHBOUR_INK: Color32 = Color32::from_rgb(0x27, 0x40, 0x8b);
const RULER_INK: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
const FRAME_INK: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
const GRID_INK: Color32 = Color32::from_rgb(0xe2, 0xe2, 0xe2);
const GRID_TEN_INK: Color32 = Color32::from_rgb(0xbb, 0xbb, 0xbb);
const SHEET_INK: Color32 = Color32::from_rgb(0x2e, 0x7d, 0x32);
const ID_INK: Color32 = Color32::from_rgb(0x1b, 0x5e, 0x20);

/// Where the drawing's lines go (mm).
const LINE: f64 = 0.3;
const HIDDEN_LINE: f64 = 0.18;
/// The least margin holding the header and the ruler (mm).
const HEADER_ROOM: f64 = 7.0;

/// A canvas taking millimetres.
struct Pen<'a> {
    c: &'a mut dyn Canvas,
}

fn pt(p: DVec2) -> Pos2 {
    pos2(p.x as f32 * PT_PER_MM, p.y as f32 * PT_PER_MM)
}

fn stroke(width: f64, color: Color32) -> Stroke {
    Stroke::new(width as f32 * PT_PER_MM, color)
}

impl Pen<'_> {
    fn line(&mut self, points: &[DVec2], width: f64, color: Color32) {
        let points: Vec<Pos2> = points.iter().map(|p| pt(*p)).collect();
        self.c.line(&points, stroke(width, color));
    }

    fn dashed(&mut self, points: &[DVec2], width: f64, color: Color32, dash: f64, gap: f64) {
        let points: Vec<Pos2> = points.iter().map(|p| pt(*p)).collect();
        self.c.dashed(&points, stroke(width, color), dash as f32 * PT_PER_MM, gap as f32 * PT_PER_MM);
    }

    fn fill(&mut self, lo: DVec2, size: DVec2, color: Color32) {
        self.c.rect(egui::Rect::from_min_max(pt(lo), pt(lo + size)), color, Stroke::NONE);
    }

    /// `text` `height` millimetres high, anchored by `align` at `at`.
    fn text(&mut self, at: DVec2, align: Align2, text: String, height: f64, color: Color32, bold: bool) {
        let size = height as f32 * PT_PER_MM;
        let font = if bold { crate::kit::style::semibold(size) } else { FontId::proportional(size) };
        crate::kit::paper::text(self.c, pt(at), align, text, font, color);
    }

    fn ring(&mut self, centre: DVec2, radius: f64, width: f64, color: Color32) {
        let points: Vec<DVec2> =
            (0..=16).map(|k| centre + DVec2::from_angle(f64::from(k) * std::f64::consts::TAU / 16.0) * radius).collect();
        self.line(&points, width, color);
    }

    /// The drawing's picture, its top left at `at` (mm on paper), what of it lies within
    /// `lo`–`hi` of the page.
    fn picture(&mut self, piece: &Piece, ratio: f64, at: DVec2, (lo, hi): (DVec2, DVec2)) {
        if let Some(picture) = &piece.picture {
            let over = egui::Rect::from_min_max(pt(at), pt(at + piece.size * ratio));
            self.c.picture(picture, over, egui::Rect::from_min_max(pt(lo), pt(hi)));
        }
    }

    /// The part's lines, those within `lo`–`hi` of the drawing (mm on paper), put at `at`.
    fn drawing(&mut self, piece: &Piece, ratio: f64, clip: Option<(DVec2, DVec2)>, at: DVec2, hidden: bool, width: f64) {
        let clipped;
        let lines = match clip {
            Some((lo, hi)) => {
                clipped = piece.lines.clipped(lo / ratio, hi / ratio);
                &clipped
            }
            None => &piece.lines,
        };
        let placed = |l: &Vec<DVec2>| l.iter().map(|p| at + *p * ratio).collect::<Vec<_>>();
        if hidden {
            for l in &lines.hidden {
                self.dashed(&placed(l), width * HIDDEN_LINE / LINE, HIDDEN_INK, 2.0, 1.0);
            }
        }
        for l in &lines.visible {
            self.line(&placed(l), width, INK);
        }
    }
}

/// The sheet's header: what it is of, its size, its scale, its paper, its place in the mosaic.
fn info_line(piece: &Piece, l: &Layout, show: &Show, paper: &str, units: &Units, c: u32, r: u32) -> String {
    let mut parts = Vec::new();
    if show.name {
        let mut name = piece.name.clone();
        if piece.mirrored {
            name = t!("print_scale.mirrored", name = name);
        }
        if piece.quantity > 1 {
            name = format!("{name} × {}", piece.quantity);
        }
        parts.push(name);
    }
    if show.size {
        parts.push(format!("{} × {}", units.format(piece.size.x), units.format(piece.size.y)));
    }
    if show.thickness && piece.thickness > 0.0 {
        parts.push(t!("print_scale.thick", value = units.format(piece.thickness)));
    }
    parts.push(scale_label(l.ratio));
    let turned = if l.landscape { t!("print.landscape") } else { t!("print.portrait") };
    parts.push(format!("{paper} {turned}"));
    if l.pages() > 1 {
        let n = u64::from(r) * u64::from(l.cols) + u64::from(c) + 1;
        parts.push(t!("print_scale.sheet_of", id = tile_id(c, r), n = n, count = l.pages()));
    }
    parts.join("  ·  ")
}

/// A millimetre grid over the printable area, the centimetres darker.
fn grid(p: &mut Pen, l: &Layout) {
    let lo = DVec2::splat(l.margin);
    for (axis, other) in [(DVec2::X, DVec2::Y), (DVec2::Y, DVec2::X)] {
        let length = l.area.dot(axis);
        let mut k = 0.0;
        while k <= length + 1e-6 {
            let ten = (k as u64).is_multiple_of(10);
            let from = lo + axis * k;
            let (width, ink) = if ten { (0.15, GRID_TEN_INK) } else { (0.06, GRID_INK) };
            p.line(&[from, from + other * l.area.dot(other)], width, ink);
            k += 1.0;
        }
    }
}

/// The 100 mm (4″) ruler to check the print's size, in the bottom margin.
fn ruler(p: &mut Pen, l: &Layout, units: &Units) {
    let (length, step, label) =
        if crate::presets::imperial(units) { (101.6, 25.4, "4″") } else { (100.0, 10.0, "100 mm") };
    let x = l.margin;
    if x + length > l.page.x - l.margin + 0.01 {
        return;
    }
    let y = l.page.y - l.margin * 0.5;
    p.line(&[DVec2::new(x, y), DVec2::new(x + length, y)], 0.25, RULER_INK);
    let mut k = 0;
    while f64::from(k) * step / 2.0 <= length + 1e-6 {
        let at = x + f64::from(k) * step / 2.0;
        let half = if k % 2 == 0 { 1.6 } else { 0.9 };
        p.line(&[DVec2::new(at, y - half), DVec2::new(at, y + half)], 0.25, RULER_INK);
        k += 1;
    }
    p.text(DVec2::new(x + length + 2.0, y), Align2::LEFT_CENTER, label.to_owned(), 2.6, RULER_INK, false);
}

/// The sheet `(c, r)` of `piece` laid out `l`, on a page `l.page` large.
#[allow(clippy::too_many_arguments)]
pub fn sheet(canvas: &mut dyn Canvas, piece: &Piece, l: &Layout, show: &Show, paper: &str, units: &Units, c: u32, r: u32) {
    let p = &mut Pen { c: canvas };
    let (m, area) = (l.margin, l.area);
    let lo = DVec2::splat(m);
    let tile = l.tile(c, r);
    let at = lo - tile;
    p.fill(DVec2::ZERO, l.page, Color32::WHITE);
    // Under the grid and the strips: it is opaque.
    p.picture(piece, l.ratio, at, (lo, lo + area));
    if show.grid {
        grid(p, l);
    }
    // The strips also printed on the sheet next to this one.
    let (left, right, top, bottom) = (c > 0, c + 1 < l.cols, r > 0, r + 1 < l.rows);
    let ov = l.overlap;
    if show.marks && ov > 0.0 {
        let tint = Color32::from_rgba_unmultiplied(0x9d, 0xb8, 0xe0, 72);
        let strips = [
            (left, lo, DVec2::new(ov, area.y)),
            (right, lo + DVec2::new(area.x - ov, 0.0), DVec2::new(ov, area.y)),
            (top, lo, DVec2::new(area.x, ov)),
            (bottom, lo + DVec2::new(0.0, area.y - ov), DVec2::new(area.x, ov)),
        ];
        for (there, at, size) in strips {
            if there {
                p.fill(at, size, tint);
            }
        }
    }
    if show.frame {
        let hi = lo + area;
        let ring = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y), lo];
        p.dashed(&ring, 0.3, FRAME_INK, 3.0, 3.0);
    }
    if show.lines {
        p.drawing(piece, l.ratio, Some((tile, tile + area)), at, show.hidden, LINE);
    }
    // The marks to lay the sheets on one another: their corners, and those of the neighbours
    // falling within this one.
    if show.marks && l.pages() > 1 {
        let mut xs = vec![0.0, area.x];
        let mut ys = vec![0.0, area.y];
        if left {
            xs.push(ov);
        }
        if right {
            xs.push(l.step.x);
        }
        if top {
            ys.push(ov);
        }
        if bottom {
            ys.push(l.step.y);
        }
        let k = 4.0f64.min(area.min_element() / 8.0);
        for &x in &xs {
            for &y in &ys {
                let at = lo + DVec2::new(x, y);
                p.line(&[at - DVec2::X * k, at + DVec2::X * k], 0.25, MARK_INK);
                p.line(&[at - DVec2::Y * k, at + DVec2::Y * k], 0.25, MARK_INK);
                p.ring(at, k * 0.45, 0.2, MARK_INK);
            }
        }
        // Which sheet goes on each side.
        let neighbours = [
            (right, lo + DVec2::new(area.x - 1.5, area.y / 2.0), Align2::RIGHT_CENTER, "→", c + 1, r),
            (left, lo + DVec2::new(1.5, area.y / 2.0), Align2::LEFT_CENTER, "←", c.wrapping_sub(1), r),
            (bottom, lo + DVec2::new(area.x / 2.0, area.y - 1.5), Align2::CENTER_BOTTOM, "↓", c, r + 1),
            (top, lo + DVec2::new(area.x / 2.0, 1.5), Align2::CENTER_TOP, "↑", c, r.wrapping_sub(1)),
        ];
        for (there, at, align, arrow, c, r) in neighbours {
            if there {
                p.text(at, align, format!("{arrow} {}", tile_id(c, r)), 3.0, NEIGHBOUR_INK, false);
            }
        }
    }
    // The sheet's name, large and faint, on a mosaic.
    if l.pages() > 1 {
        let faint = Color32::from_rgba_unmultiplied(0, 0, 0, 18);
        p.text(l.page / 2.0, Align2::CENTER_CENTER, tile_id(c, r), area.min_element() * 0.35, faint, true);
    }
    if m >= HEADER_ROOM {
        let line = info_line(piece, l, show, paper, units, c, r);
        p.text(DVec2::new(m, (m * 0.5).max(2.5)), Align2::LEFT_CENTER, line, 3.2, TEXT_INK, false);
        ruler(p, l, units);
    }
}

/// The overview's room around the mosaic (mm).
const OVERVIEW_PAD: f64 = 6.0;

/// The overview's size (mm): the whole mosaic and its drawing.
pub fn overview_size(l: &Layout) -> DVec2 {
    l.total.max(l.size) + DVec2::splat(2.0 * OVERVIEW_PAD)
}

/// The whole drawing with the mosaic over it, on [`overview_size`]; `point` millimetres per
/// screen point, the lines no thinner than a point there.
pub fn overview(canvas: &mut dyn Canvas, piece: &Piece, l: &Layout, show: &Show, point: f64) {
    let p = &mut Pen { c: canvas };
    // The drawing's top left, within the room.
    let origin = DVec2::splat(OVERVIEW_PAD) + (l.total.max(l.size) - l.size) / 2.0;
    let line = point.max(LINE);
    let many = l.pages() > 1;
    // Past this, the sheets are too small to tell apart: the outline alone.
    let tiles = l.pages() <= 400;
    let at = |c: u32, r: u32| origin + l.tile(c, r);
    if tiles {
        for r in 0..l.rows {
            for c in 0..l.cols {
                let tint = if (c + r) % 2 == 1 { Color32::from_rgb(0xcf, 0xe3, 0xc8) } else { Color32::from_rgb(0xe6, 0xf0, 0xe1) };
                p.fill(at(c, r), l.area, tint);
            }
        }
        if l.overlap > 0.0 {
            let blue = Color32::from_rgba_unmultiplied(0x4a, 0x78, 0xc2, 46);
            for r in 0..l.rows {
                for c in 0..l.cols {
                    if c + 1 < l.cols {
                        p.fill(at(c, r) + DVec2::new(l.step.x, 0.0), DVec2::new(l.overlap, l.area.y), blue);
                    }
                    if r + 1 < l.rows {
                        p.fill(at(c, r) + DVec2::new(0.0, l.step.y), DVec2::new(l.area.x, l.overlap), blue);
                    }
                }
            }
        }
    }
    p.picture(piece, l.ratio, origin, (DVec2::ZERO, overview_size(l)));
    if tiles {
        for r in 0..l.rows {
            for c in 0..l.cols {
                let lo = at(c, r);
                let hi = lo + l.area;
                p.line(&[lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y), lo], point, SHEET_INK);
            }
        }
    }
    if show.lines {
        p.drawing(piece, l.ratio, None, origin, show.hidden, line);
    }
    let hi = origin + l.size;
    let ring = [origin, DVec2::new(hi.x, origin.y), hi, DVec2::new(origin.x, hi.y), origin];
    p.dashed(&ring, point, MARK_INK, point * 3.0, point * 2.0);
    if tiles && many {
        let height = (l.area.min_element() * 0.22).max(point * 9.0);
        let ink = Color32::from_rgba_unmultiplied(ID_INK.r(), ID_INK.g(), ID_INK.b(), 140);
        for r in 0..l.rows {
            for c in 0..l.cols {
                p.text(at(c, r) + l.area / 2.0, Align2::CENTER_CENTER, tile_id(c, r), height, ink, true);
            }
        }
    }
}

/// The sheets of `pieces`, each laid out, as one PDF.
pub fn pdf(ctx: &egui::Context, pieces: &[(&Piece, Layout)], show: &Show, paper: &str, units: &Units) -> Result<Vec<u8>, String> {
    let mut doc = PdfDocument::new(ctx)?;
    for (piece, l) in pieces {
        let size = egui::vec2(l.page.x as f32 * PT_PER_MM, l.page.y as f32 * PT_PER_MM);
        for r in 0..l.rows {
            for c in 0..l.cols {
                doc.page(size, |canvas| sheet(canvas, piece, l, show, paper, units, c, r))?;
            }
        }
    }
    doc.finish()
}

#[cfg(test)]
mod tests {
    use super::super::layout::{Setup, layout};
    use super::*;
    use crate::kit::paper::tests::{context, pages};

    fn board() -> Piece {
        let outline = vec![
            DVec2::new(-500.0, 0.0),
            DVec2::new(500.0, 0.0),
            DVec2::new(500.0, 90.0),
            DVec2::new(-500.0, 90.0),
            DVec2::new(-500.0, 0.0),
        ];
        let lines = ViewLines {
            visible: vec![outline],
            hidden: vec![vec![DVec2::new(0.0, 0.0), DVec2::new(0.0, 90.0)]],
            sources: vec![None],
        };
        Piece::new("Traverse".to_owned(), 2, false, 18.0, &lines)
    }

    #[test]
    fn a_piece_stands_from_its_top_left() {
        let p = board();
        assert_eq!(p.size, DVec2::new(1000.0, 90.0));
        assert_eq!(p.lines.visible[0][0], DVec2::new(0.0, 90.0), "its low left corner, y down");
    }

    #[test]
    fn a_page_per_sheet_of_the_mosaic() {
        let piece = board();
        let l = layout(
            piece.size,
            &Setup { paper: DVec2::new(210.0, 297.0), landscape: None, margin: 10.0, tile: true, overlap: 10.0, ratio: Some(1.0) },
        );
        let show = Show { name: true, thickness: true, size: true, frame: true, marks: true, grid: true, hidden: true, lines: true };
        let bytes = pdf(&context(), &[(&piece, l)], &show, "A4", &Units::default()).unwrap();
        assert_eq!(pages(&bytes) as u64, l.pages());
        assert_eq!(l.pages(), 4);
    }
}
