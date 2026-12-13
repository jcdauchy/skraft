//! Drawing for the screen and for paper alike (docs/io/printing.md#the-canvas): what is printed
//! is drawn once, on a [`Canvas`] — egui's painter on the screen, a PDF page ([`PdfCanvas`])
//! on paper —, in points, y down. Texts are laid out by egui's fonts on both, the PDF embedding
//! the same fonts (IBM Plex Sans, its semibold, the key symbols), so that a text placed by its
//! ink on the screen stands at the same spot on paper.

use std::sync::Arc;

use egui::{Color32, FontId, Galley, Pos2, Rect, Stroke, pos2, vec2};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Transform};
use krilla::num::NormalizedF32;
use krilla::paint::{Fill, LineCap, LineJoin, StrokeDash};
use krilla::text::{Font, Tag, TextDirection};

/// What a picture for the screen and for paper is drawn on: points, y down.
pub trait Canvas {
    /// `text` laid out on one line in `font`.
    fn layout(&self, text: String, font: FontId, color: Color32) -> Arc<Galley>;
    /// A rectangle filled with `fill`, its outline `stroke` centred on its edges.
    fn rect(&mut self, r: Rect, fill: Color32, stroke: Stroke);
    /// A polyline.
    fn line(&mut self, points: &[Pos2], stroke: Stroke);
    /// A polyline dashed, `dash` long, `gap` apart.
    fn dashed(&mut self, points: &[Pos2], stroke: Stroke, dash: f32, gap: f32);
    /// A text laid out, its top left at `at`, turned by `angle` (radians, clockwise on the
    /// screen) about it.
    fn galley(&mut self, at: Pos2, galley: Arc<Galley>, color: Color32, angle: f32);
    /// `picture` stretched over `at`, what of it lies within `clip`.
    fn picture(&mut self, picture: &Picture, at: Rect, clip: Rect);
}

/// The longest side of a picture's texture (pixels).
const MOST_ON_SCREEN: u32 = 1400;

/// `rgba`, `size` pixels, half as large each way, each pixel the mean of four.
fn halve(rgba: &[u8], size: [u32; 2]) -> (Vec<u8>, [u32; 2]) {
    let (w, h) = (size[0] as usize, size[1] as usize);
    let half = [w / 2, h / 2];
    let mut out = Vec::with_capacity(half[0] * half[1] * 4);
    for y in 0..half[1] {
        let (top, under) = (&rgba[2 * y * w * 4..], &rgba[(2 * y + 1) * w * 4..]);
        for x in 0..half[0] {
            for k in 0..4 {
                let i = 2 * x * 4 + k;
                let sum = u16::from(top[i]) + u16::from(top[i + 4]) + u16::from(under[i]) + u16::from(under[i + 4]);
                out.push((sum / 4) as u8);
            }
        }
    }
    (out, [half[0] as u32, half[1] as u32])
}

/// A picture drawn on a [`Canvas`]: its pixels for paper, its texture for the screen.
pub struct Picture {
    /// Width and height, pixels.
    size: [u32; 2],
    /// RGBA, rows top first, colours straight.
    rgba: Vec<u8>,
    texture: egui::TextureHandle,
}

impl Picture {
    pub fn new(ctx: &egui::Context, size: [u32; 2], rgba: Vec<u8>) -> Picture {
        // The screen's smaller: the GPU does not average a picture far larger than it shows it,
        // and its thin edges would break into dots.
        let (mut small, mut at) = (std::borrow::Cow::Borrowed(&rgba), size);
        while at[0].max(at[1]) > MOST_ON_SCREEN && at[0] >= 2 && at[1] >= 2 {
            let (halved, half) = halve(&small, at);
            (small, at) = (std::borrow::Cow::Owned(halved), half);
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([at[0] as usize, at[1] as usize], &small);
        let texture = ctx.load_texture("paper_picture", image, egui::TextureOptions::LINEAR);
        Picture { size, rgba, texture }
    }

    fn show(&self, painter: &egui::Painter, at: Rect, clip: Rect) {
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        painter.with_clip_rect(clip.intersect(painter.clip_rect())).image(self.texture.id(), at, uv, Color32::WHITE);
    }

    /// The pixels under `clip` when stretched over `at`, and where they go; none when `clip`
    /// misses it.
    fn cut(&self, at: Rect, clip: Rect) -> Option<([u32; 2], Vec<u8>, Rect)> {
        let seen = at.intersect(clip);
        if !seen.is_positive() || !at.is_positive() {
            return None;
        }
        let [w, h] = self.size;
        let pixel = vec2(at.width() / w as f32, at.height() / h as f32);
        let x0 = (((seen.min.x - at.min.x) / pixel.x).floor().max(0.0) as u32).min(w);
        let y0 = (((seen.min.y - at.min.y) / pixel.y).floor().max(0.0) as u32).min(h);
        let x1 = (((seen.max.x - at.min.x) / pixel.x).ceil().max(0.0) as u32).min(w);
        let y1 = (((seen.max.y - at.min.y) / pixel.y).ceil().max(0.0) as u32).min(h);
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let mut out = Vec::with_capacity((x1 - x0) as usize * (y1 - y0) as usize * 4);
        for y in y0..y1 {
            let row = (y * w) as usize * 4;
            out.extend_from_slice(&self.rgba[row + x0 as usize * 4..row + x1 as usize * 4]);
        }
        let to = Rect::from_min_max(
            at.min + vec2(x0 as f32 * pixel.x, y0 as f32 * pixel.y),
            at.min + vec2(x1 as f32 * pixel.x, y1 as f32 * pixel.y),
        );
        Some(([x1 - x0, y1 - y0], out, to))
    }
}

/// A text placed by its line's box at `pos`, as `egui::Painter::text`: where it went.
pub fn text(c: &mut dyn Canvas, pos: Pos2, align: egui::Align2, text: impl ToString, font: FontId, color: Color32) -> Rect {
    let galley = c.layout(text.to_string(), font, color);
    let r = align.anchor_size(pos, galley.size());
    c.galley(r.min, galley, color, 0.0);
    r
}

/// Where a text's glyphs are inked, from where it is drawn: its line's box less the room above
/// and under the figures.
pub fn ink_of(galley: &Galley) -> Rect {
    let mut ink = Rect::NOTHING;
    for row in &galley.rows {
        for g in &row.row.glyphs {
            if !g.uv_rect.is_nothing() {
                let min = row.pos + g.pos.to_vec2() + g.uv_rect.offset;
                ink = ink.union(Rect::from_min_size(min, g.uv_rect.size));
            }
        }
    }
    if ink.is_positive() { ink } else { Rect::from_min_size(Pos2::ZERO, galley.size()) }
}

impl Canvas for egui::Painter {
    fn picture(&mut self, picture: &Picture, at: Rect, clip: Rect) {
        picture.show(self, at, clip);
    }

    fn layout(&self, text: String, font: FontId, color: Color32) -> Arc<Galley> {
        self.layout_no_wrap(text, font, color)
    }

    fn rect(&mut self, r: Rect, fill: Color32, stroke: Stroke) {
        egui::Painter::rect(self, r, 0.0, fill, stroke, egui::StrokeKind::Middle);
    }

    fn line(&mut self, points: &[Pos2], stroke: Stroke) {
        self.add(egui::Shape::line(points.to_vec(), stroke));
    }

    fn dashed(&mut self, points: &[Pos2], stroke: Stroke, dash: f32, gap: f32) {
        self.extend(egui::Shape::dashed_line(points, stroke, dash, gap));
    }

    fn galley(&mut self, at: Pos2, galley: Arc<Galley>, color: Color32, angle: f32) {
        if angle == 0.0 {
            egui::Painter::galley(self, at, galley, color);
        } else {
            self.add(egui::epaint::TextShape::new(at, galley, color).with_angle(angle));
        }
    }
}

/// Points (PDF units) per millimetre.
pub const PT_PER_MM: f32 = 72.0 / 25.4;

/// A paper's size in millimetres, portrait: the office's (A4, A3, US Letter), and the larger
/// and American ones a part's drawing at scale is printed on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paper {
    #[default]
    A4,
    A3,
    Letter,
    A2,
    A1,
    Legal,
    Tabloid,
}

impl Paper {
    /// The office's: what a table or a diagram is printed on.
    pub const ALL: [Paper; 3] = [Paper::A4, Paper::A3, Paper::Letter];

    /// Every one of them, what a drawing at scale is printed on.
    pub const EVERY: [Paper; 7] = [Paper::A4, Paper::A3, Paper::A2, Paper::A1, Paper::Letter, Paper::Legal, Paper::Tabloid];

    /// Its width and height, portrait (millimetres).
    pub fn mm(self) -> [f32; 2] {
        match self {
            Paper::A4 => [210.0, 297.0],
            Paper::A3 => [297.0, 420.0],
            Paper::Letter => [215.9, 279.4],
            Paper::A2 => [420.0, 594.0],
            Paper::A1 => [594.0, 841.0],
            Paper::Legal => [215.9, 355.6],
            Paper::Tabloid => [279.4, 431.8],
        }
    }

    /// Its size in points, landscape or portrait.
    pub fn points(self, landscape: bool) -> egui::Vec2 {
        let [w, h] = self.mm();
        let v = vec2(w, h) * PT_PER_MM;
        if landscape { vec2(v.y, v.x) } else { v }
    }

    /// Its name as the system's print dialogs give it.
    pub fn name(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::Letter => "Letter",
            Paper::A2 => "A2",
            Paper::A1 => "A1",
            Paper::Legal => "Legal",
            Paper::Tabloid => "Tabloid",
        }
    }
}

/// « 1:10 », « 2:1 »: paper over real.
pub fn scale_label(scale: f64) -> String {
    let n = |v: f64| if (v - v.round()).abs() < 1e-9 { format!("{}", v.round()) } else { format!("{v:.3}") };
    if scale >= 1.0 { format!("{}:1", n(scale)) } else { format!("1:{}", n(1.0 / scale)) }
}

/// A [`Canvas`] on egui's painter, moved and scaled: a page shown small on the screen. What it
/// takes is in the page's points; texts are laid out again at the size shown, so they stay sharp.
pub struct Fitted {
    painter: egui::Painter,
    origin: Pos2,
    scale: f32,
}

impl Fitted {
    /// The page's origin at `origin` on the screen, `scale` screen points per page point.
    pub fn new(painter: egui::Painter, origin: Pos2, scale: f32) -> Fitted {
        Fitted { painter, origin, scale }
    }

    fn at(&self, p: Pos2) -> Pos2 {
        self.origin + p.to_vec2() * self.scale
    }

    fn pen(&self, stroke: Stroke) -> Stroke {
        Stroke::new(stroke.width * self.scale, stroke.color)
    }
}

/// Under it, a text shown is a blur: left out (screen points).
const LEAST_TEXT: f32 = 2.0;

impl Canvas for Fitted {
    fn picture(&mut self, picture: &Picture, at: Rect, clip: Rect) {
        let shown = |r: Rect| Rect::from_min_max(self.at(r.min), self.at(r.max));
        picture.show(&self.painter, shown(at), shown(clip));
    }

    fn layout(&self, text: String, font: FontId, color: Color32) -> Arc<Galley> {
        self.painter.layout_no_wrap(text, font, color)
    }

    fn rect(&mut self, r: Rect, fill: Color32, stroke: Stroke) {
        let r = Rect::from_min_max(self.at(r.min), self.at(r.max));
        self.painter.rect(r, 0.0, fill, self.pen(stroke), egui::StrokeKind::Middle);
    }

    fn line(&mut self, points: &[Pos2], stroke: Stroke) {
        let points = points.iter().map(|p| self.at(*p)).collect();
        self.painter.add(egui::Shape::line(points, self.pen(stroke)));
    }

    fn dashed(&mut self, points: &[Pos2], stroke: Stroke, dash: f32, gap: f32) {
        let points: Vec<Pos2> = points.iter().map(|p| self.at(*p)).collect();
        // No shorter than a screen point, or the dashes are without number.
        let (dash, gap) = ((dash * self.scale).max(1.0), (gap * self.scale).max(1.0));
        self.painter.extend(egui::Shape::dashed_line(&points, self.pen(stroke), dash, gap));
    }

    fn galley(&mut self, at: Pos2, galley: Arc<Galley>, color: Color32, angle: f32) {
        let mut job = (*galley.job).clone();
        for section in &mut job.sections {
            section.format.font_id.size *= self.scale;
            if section.format.font_id.size < LEAST_TEXT {
                return;
            }
        }
        let shown = self.painter.layout_job(job);
        let at = self.at(at);
        egui::Painter::add(&self.painter, egui::epaint::TextShape::new(at, shown, color).with_angle(angle));
    }
}

/// The fonts a PDF embeds: the app's.
pub struct PdfFonts {
    regular: Font,
    semibold: Font,
    symbols: Font,
    /// Which characters Plex Sans draws: the others go to the key symbols' font, as egui falls
    /// back to it.
    plex: ttf_parser::Face<'static>,
}

impl PdfFonts {
    pub fn new() -> Result<PdfFonts, String> {
        let plex = krilla::Data::from(crate::kit::style::PLEX_SANS.to_vec());
        let weight = |w: f32| Font::new_variable(plex.clone(), 0, &[(Tag::new(b"wght"), w)]).ok_or("font");
        Ok(PdfFonts {
            regular: weight(400.0)?,
            semibold: weight(600.0)?,
            symbols: Font::new(krilla::Data::from(crate::kit::style::KEY_SYMBOLS.to_vec()), 0).ok_or("font")?,
            plex: ttf_parser::Face::parse(crate::kit::style::PLEX_SANS, 0).map_err(|e| e.to_string())?,
        })
    }
}

/// A PDF of pages drawn on [`PdfCanvas`]es, texts laid out by `ctx`'s fonts.
pub struct PdfDocument {
    document: krilla::Document,
    fonts: PdfFonts,
    ctx: egui::Context,
}

impl PdfDocument {
    pub fn new(ctx: &egui::Context) -> Result<PdfDocument, String> {
        Ok(PdfDocument { document: krilla::Document::new(), fonts: PdfFonts::new()?, ctx: ctx.clone() })
    }

    /// A page `size` points large, drawn by `draw`.
    pub fn page(&mut self, size: egui::Vec2, draw: impl FnOnce(&mut PdfCanvas)) -> Result<(), String> {
        let settings = krilla::page::PageSettings::from_wh(size.x, size.y).ok_or("paper")?;
        let mut page = self.document.start_page_with(settings);
        let mut surface = page.surface();
        {
            let mut c = PdfCanvas { surface: &mut surface, fonts: &self.fonts, ctx: &self.ctx };
            draw(&mut c);
        }
        surface.finish();
        page.finish();
        Ok(())
    }

    pub fn finish(self) -> Result<Vec<u8>, String> {
        self.document.finish().map_err(|e| format!("{e:?}"))
    }
}

/// A PDF page as a [`Canvas`].
pub struct PdfCanvas<'a, 'b> {
    surface: &'a mut krilla::surface::Surface<'b>,
    fonts: &'a PdfFonts,
    ctx: &'a egui::Context,
}

/// A colour and its opacity, as the PDF takes them.
fn paint(c: Color32) -> (krilla::paint::Paint, NormalizedF32) {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    (rgb::Color::new(r, g, b).into(), NormalizedF32::new(a as f32 / 255.0).unwrap_or(NormalizedF32::ONE))
}

fn point(p: Pos2) -> Point {
    Point::from_xy(p.x, p.y)
}

impl PdfCanvas<'_, '_> {
    fn stroke(stroke: Stroke, dash: Option<[f32; 2]>) -> krilla::paint::Stroke {
        let (paint, opacity) = paint(stroke.color);
        krilla::paint::Stroke {
            paint,
            opacity,
            width: stroke.width,
            line_cap: LineCap::Butt,
            line_join: LineJoin::Miter,
            dash: dash.map(|[a, b]| StrokeDash { array: vec![a, b], offset: 0.0 }),
            ..krilla::paint::Stroke::default()
        }
    }

    fn polyline(&mut self, points: &[Pos2], stroke: krilla::paint::Stroke) {
        let Some((first, rest)) = points.split_first() else { return };
        let mut pb = PathBuilder::new();
        pb.move_to(first.x, first.y);
        for p in rest {
            pb.line_to(p.x, p.y);
        }
        let Some(path) = pb.finish() else { return };
        self.surface.set_fill(None);
        self.surface.set_stroke(Some(stroke));
        self.surface.draw_path(&path);
        self.surface.set_stroke(None);
    }
}

impl Canvas for PdfCanvas<'_, '_> {
    fn picture(&mut self, picture: &Picture, at: Rect, clip: Rect) {
        let Some(([w, h], rgba, to)) = picture.cut(at, clip) else { return };
        let Some(size) = krilla::geom::Size::from_wh(to.width(), to.height()) else { return };
        self.surface.push_transform(&Transform::from_translate(to.min.x, to.min.y));
        self.surface.draw_image(krilla::image::Image::from_rgba8(rgba, w, h), size);
        self.surface.pop();
    }

    fn layout(&self, text: String, font: FontId, color: Color32) -> Arc<Galley> {
        self.ctx.fonts_mut(|f| f.layout(text, font, color, f32::INFINITY))
    }

    fn rect(&mut self, r: Rect, fill: Color32, stroke: Stroke) {
        let Some(rect) = krilla::geom::Rect::from_xywh(r.left(), r.top(), r.width().max(0.01), r.height().max(0.01)) else { return };
        let mut pb = PathBuilder::new();
        pb.push_rect(rect);
        let Some(path) = pb.finish() else { return };
        if fill.a() > 0 {
            let (paint, opacity) = paint(fill);
            self.surface.set_stroke(None);
            self.surface.set_fill(Some(Fill { paint, opacity, ..Fill::default() }));
            self.surface.draw_path(&path);
        }
        if stroke.width > 0.0 && stroke.color.a() > 0 {
            self.surface.set_fill(None);
            self.surface.set_stroke(Some(Self::stroke(stroke, None)));
            self.surface.draw_path(&path);
            self.surface.set_stroke(None);
        }
        self.surface.set_fill(Some(Fill::default()));
    }

    fn line(&mut self, points: &[Pos2], stroke: Stroke) {
        self.polyline(points, Self::stroke(stroke, None));
    }

    fn dashed(&mut self, points: &[Pos2], stroke: Stroke, dash: f32, gap: f32) {
        self.polyline(points, Self::stroke(stroke, Some([dash, gap])));
    }

    fn galley(&mut self, at: Pos2, galley: Arc<Galley>, color: Color32, angle: f32) {
        let Some(section) = galley.job.sections.first() else { return };
        let size = section.format.font_id.size;
        let bold = section.format.font_id.family == crate::kit::style::semibold(size).family;
        let (paint, opacity) = paint(color);
        self.surface.push_transform(&Transform::from_translate(at.x, at.y));
        if angle != 0.0 {
            self.surface.push_transform(&Transform::from_rotate(angle.to_degrees()));
        }
        self.surface.set_stroke(None);
        self.surface.set_fill(Some(Fill { paint, opacity, ..Fill::default() }));
        // Each row in runs of one font: Plex Sans, else the key symbols, as egui falls back.
        for row in &galley.rows {
            let glyphs = &row.row.glyphs;
            let mut i = 0;
            while i < glyphs.len() {
                let plex = self.fonts.plex.glyph_index(glyphs[i].chr).is_some();
                let mut j = i + 1;
                while j < glyphs.len() && self.fonts.plex.glyph_index(glyphs[j].chr).is_some() == plex {
                    j += 1;
                }
                let run: String = glyphs[i..j].iter().map(|g| g.chr).collect();
                let font = match (plex, bold) {
                    (false, _) => self.fonts.symbols.clone(),
                    (true, false) => self.fonts.regular.clone(),
                    (true, true) => self.fonts.semibold.clone(),
                };
                let start = row.pos + glyphs[i].pos.to_vec2();
                if !run.trim().is_empty() {
                    self.surface.draw_text(point(start), font, size, &run, false, TextDirection::Auto);
                }
                i = j;
            }
        }
        if angle != 0.0 {
            self.surface.pop();
        }
        self.surface.pop();
    }
}

/// A printed table: its headers, its rows of cells; laid by [`Table::layout`] across a width,
/// drawn a slice of rows at a time ([`Table::draw`]) so that it breaks across pages.
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<TableCell>>,
    /// Each column's text aligned right (numbers), else left.
    pub right: Vec<bool>,
    /// The column taking what the others leave of the width (a name).
    pub fill: usize,
}

/// A cell of a [`Table`]: its text, faint or bold, and a chip's fill and outline behind it (a
/// part's letter in its colour).
#[derive(Clone, Default)]
pub struct TableCell {
    pub text: String,
    pub weak: bool,
    pub strong: bool,
    pub chip: Option<(Color32, Color32)>,
}

impl TableCell {
    pub fn new(text: impl Into<String>) -> TableCell {
        TableCell { text: text.into(), ..TableCell::default() }
    }

    pub fn weak(text: impl Into<String>) -> TableCell {
        TableCell { text: text.into(), weak: true, ..TableCell::default() }
    }

    /// In the titles' bold (a total).
    pub fn strong(text: impl Into<String>) -> TableCell {
        TableCell { text: text.into(), strong: true, ..TableCell::default() }
    }
}

/// A table's look on paper: its font size, its row height, the room in its cells.
pub const TABLE_FONT: f32 = 9.0;
pub const TABLE_ROW: f32 = 15.0;
const TABLE_PAD: f32 = 5.0;

/// The ink of a printed page.
#[derive(Clone, Copy)]
pub struct Inks {
    pub ink: Color32,
    pub weak: Color32,
    pub rule: Color32,
}

impl Inks {
    pub const PAPER: Inks = Inks {
        ink: Color32::from_rgb(0x20, 0x20, 0x20),
        weak: Color32::from_rgb(0x70, 0x70, 0x70),
        rule: Color32::from_rgb(0xb0, 0xb0, 0xb0),
    };
}

impl Table {
    /// Its columns' widths across `width`: each as wide as its widest text, but [`Self::fill`],
    /// which takes what is left.
    pub fn layout(&self, c: &dyn Canvas, width: f32) -> Vec<f32> {
        let font = FontId::proportional(TABLE_FONT);
        let bold = crate::kit::style::semibold(TABLE_FONT);
        let n = self.headers.len();
        let mut widths: Vec<f32> = (0..n)
            .map(|i| {
                let header = c.layout(self.headers[i].clone(), bold.clone(), Color32::BLACK).size().x;
                let cells = self
                    .rows
                    .iter()
                    .filter_map(|r| r.get(i))
                    .map(|cell| c.layout(cell.text.clone(), font.clone(), Color32::BLACK).size().x);
                cells.fold(header, f32::max) + 2.0 * TABLE_PAD + 2.0
            })
            .collect();
        if self.fill < n {
            let others: f32 = widths.iter().enumerate().filter(|(i, _)| *i != self.fill).map(|(_, w)| w).sum();
            widths[self.fill] = (width - others).max(widths[self.fill].min(width / 2.0));
        }
        widths
    }

    /// The height of its header and `rows` rows.
    pub fn height(&self, rows: usize) -> f32 {
        let header = if self.headers.iter().all(String::is_empty) { 0.0 } else { TABLE_ROW };
        header + rows as f32 * TABLE_ROW
    }

    /// Its header and rows `rows` at `at` (top left), columns `widths`: where it ends.
    pub fn draw(&self, c: &mut dyn Canvas, at: Pos2, widths: &[f32], rows: std::ops::Range<usize>, inks: Inks) -> f32 {
        let total: f32 = widths.iter().sum();
        let font = FontId::proportional(TABLE_FONT);
        let bold = crate::kit::style::semibold(TABLE_FONT);
        let rule = Stroke::new(0.5, inks.rule);
        let mut y = at.y;
        let cell_text = |c: &mut dyn Canvas, x: f32, y: f32, i: usize, text: &str, font: &FontId, color: Color32| {
            let galley = c.layout(text.to_owned(), font.clone(), color);
            let gx = if self.right.get(i).copied().unwrap_or(false) { x + widths[i] - TABLE_PAD - galley.size().x } else { x + TABLE_PAD };
            let gy = y + (TABLE_ROW - galley.size().y) / 2.0;
            c.galley(pos2(gx, gy), galley.clone(), color, 0.0);
            Rect::from_min_size(pos2(gx, gy), galley.size())
        };
        if !self.headers.iter().all(String::is_empty) {
            let mut x = at.x;
            for (i, h) in self.headers.iter().enumerate() {
                cell_text(c, x, y, i, h, &bold, inks.ink);
                x += widths[i];
            }
            y += TABLE_ROW;
            c.line(&[pos2(at.x, y), pos2(at.x + total, y)], Stroke::new(0.8, inks.ink));
        }
        for row in &self.rows[rows] {
            let mut x = at.x;
            for (i, cell) in row.iter().enumerate() {
                let color = if cell.weak { inks.weak } else { inks.ink };
                if let Some((fill, outline)) = cell.chip {
                    let galley = c.layout(cell.text.clone(), font.clone(), color);
                    let size = vec2((galley.size().x + 8.0).max(16.0), TABLE_ROW - 4.0);
                    let chip = Rect::from_center_size(pos2(x + widths[i] / 2.0, y + TABLE_ROW / 2.0), size);
                    c.rect(chip, fill, Stroke::new(0.8, outline));
                    c.galley(chip.center() - galley.size() / 2.0, galley, color, 0.0);
                } else {
                    cell_text(c, x, y, i, &cell.text, if cell.strong { &bold } else { &font }, color);
                }
                x += widths[i];
            }
            y += TABLE_ROW;
            c.line(&[pos2(at.x, y), pos2(at.x + total, y)], rule);
        }
        y
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A PDF's pages, counted by their dictionaries.
    pub(crate) fn pages(bytes: &[u8]) -> usize {
        let text = String::from_utf8_lossy(bytes);
        text.match_indices("/Type")
            .filter(|(i, _)| {
                let rest = text[i + 5..].trim_start();
                rest.starts_with("/Page") && !rest.starts_with("/Pages")
            })
            .count()
    }

    /// A context whose fonts are the app's, ready to lay out.
    pub(crate) fn context() -> egui::Context {
        let ctx = egui::Context::default();
        crate::kit::style::install_fonts(&ctx);
        ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
        ctx
    }

    #[test]
    fn a_page_of_texts_rects_and_lines_is_a_pdf() {
        let ctx = context();
        let mut doc = PdfDocument::new(&ctx).unwrap();
        doc.page(Paper::A4.points(true), |c| {
            c.rect(Rect::from_min_size(pos2(20.0, 20.0), vec2(100.0, 50.0)), Color32::LIGHT_BLUE, Stroke::new(1.0, Color32::BLACK));
            c.dashed(&[pos2(20.0, 80.0), pos2(200.0, 80.0)], Stroke::new(0.5, Color32::GRAY), 4.0, 4.0);
            text(c, pos2(30.0, 30.0), egui::Align2::LEFT_TOP, "Panneau 2440 × 1220 ↻", FontId::proportional(11.0), Color32::BLACK);
            let g = c.layout("1220".into(), crate::kit::style::semibold(10.0), Color32::BLACK);
            c.galley(pos2(10.0, 200.0), g, Color32::BLACK, -std::f32::consts::FRAC_PI_2);
        })
        .unwrap();
        let bytes = doc.finish().unwrap();
        assert!(bytes.starts_with(b"%PDF"), "a PDF");
        assert!(bytes.len() > 2_000, "its fonts embedded: {} bytes", bytes.len());
    }

    #[test]
    fn a_table_takes_its_width_and_its_rows_height() {
        let ctx = context();
        let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
        let table = Table {
            headers: vec!["Nom".into(), "Qté".into(), "Longueur".into()],
            rows: vec![vec![TableCell::new("Côté"), TableCell::new("2"), TableCell::new("720")]; 3],
            right: vec![false, true, true],
            fill: 0,
        };
        let widths = table.layout(&painter, 400.0);
        assert!((widths.iter().sum::<f32>() - 400.0).abs() < 0.01, "{widths:?}");
        assert!(widths[1] < widths[2], "a column as wide as its widest text");
        assert_eq!(table.height(3), 4.0 * TABLE_ROW);
    }

    #[test]
    fn a_sheet_takes_its_part_of_a_picture() {
        let ctx = context();
        // 4 × 2 pixels over 40 × 20 points; a clip over its right half.
        let picture = Picture::new(&ctx, [4, 2], (0..32).collect());
        let at = Rect::from_min_size(Pos2::ZERO, vec2(40.0, 20.0));
        let clip = Rect::from_min_max(pos2(25.0, 0.0), pos2(100.0, 100.0));
        let (size, rgba, to) = picture.cut(at, clip).unwrap();
        assert_eq!((size, to), ([2, 2], Rect::from_min_max(pos2(20.0, 0.0), pos2(40.0, 20.0))));
        assert_eq!(rgba[..8], [8, 9, 10, 11, 12, 13, 14, 15]);
        assert!(picture.cut(at, clip.translate(vec2(100.0, 0.0))).is_none());
        assert_eq!(halve(&[0, 0, 0, 0, 4, 4, 4, 4, 8, 8, 8, 8, 12, 12, 12, 12], [2, 2]), (vec![6; 4], [1, 1]));
    }

    #[test]
    fn papers_turn_landscape() {
        let a4 = Paper::A4.points(false);
        assert!((a4.x - 595.28).abs() < 0.1 && (a4.y - 841.89).abs() < 0.1, "{a4:?}");
        assert_eq!(Paper::A4.points(true), vec2(a4.y, a4.x));
    }
}
