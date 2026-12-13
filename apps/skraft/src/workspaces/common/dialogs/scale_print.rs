//! « Imprimer à l'échelle » (docs/io/printing.md#parts-at-scale), after VMS_Up's tool: full
//! size drawings, to glue on the wood or take to the bench — each part seen from its face, or
//! the parts ticked together as they stand, seen from a direction. The parts ticked in a list,
//! their scale, paper and mosaic, and beside them the preview — the whole mosaic, or every sheet —
//! drawn by the code that writes the PDF. An action box (decision 0067): its settings kept as
//! the last run's in the preferences, and in its presets ([`Choice`]); the parts are the run's.

mod assembly;
mod layout;
mod pages;

use std::sync::{Arc, OnceLock};

use assembly::Direction;
use glam::{DAffine3, DMat4, DVec2, DVec3};
use layout::{Layout, Setup};
use pages::{Piece, Show};
use serde::{Deserialize, Serialize};
use skraft_i18n::t;
use skraft_model::cutlist::{Row, rows};
use skraft_model::{ComponentKind, EntityPath, Units, measure};
use skraft_tools::Editor;
use skraft_tools::hidden_lines::{Look, ViewLines};

use crate::docs::DocId;
use crate::kit::paper::{Fitted, PT_PER_MM, Paper, Picture, scale_label};
use crate::kit::style::Tip;
use crate::kit::widgets::{
    ActionBox, BoxAnswer, BoxPart, ChoiceList, FormField, FormValue, PresetMenu, Segment, TextButton, Tick, form, segmented, tick,
    warning_box,
};
use crate::presets::{Preset, PresetEvent};

const ID: &str = "print_scale";

/// The scales listed, paper : real.
const SCALES: [[f64; 2]; 11] = [
    [10.0, 1.0],
    [5.0, 1.0],
    [2.0, 1.0],
    [1.0, 1.0],
    [1.0, 2.0],
    [1.0, 5.0],
    [1.0, 10.0],
    [1.0, 20.0],
    [1.0, 25.0],
    [1.0, 50.0],
    [1.0, 100.0],
];
/// The most sheets one run prints: past it, a scale typed wrong.
const MOST_PAGES: u64 = 500;
/// The box's width, and the settings' column in it (points).
const WIDTH: f32 = 940.0;
const SETTINGS: f32 = 350.0;

/// How the drawing is scaled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scale {
    /// One of the scales listed.
    #[default]
    Listed,
    /// Each part on one sheet, as large as it goes.
    Fit,
    /// A scale typed.
    Custom,
}

/// What is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Each part made on its own sheets, seen from its face.
    #[default]
    Parts,
    /// The parts ticked together, as they stand.
    Assembly,
}

/// How an assembly is drawn, as a sheet's view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// Its edges alone.
    Lines,
    /// Its picture, as in the 3D view.
    #[default]
    Rendered,
    /// Its picture, its edges over it.
    Hybrid,
}

/// How the sheet is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    #[default]
    Auto,
    Landscape,
    Portrait,
}

/// The box's settings: the last run's, the next box opens on them; a preset's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub mode: Mode,
    /// Where an assembly is seen from.
    pub direction: Direction,
    /// How it is drawn.
    pub style: Style,
    /// The parts' scale.
    pub scale: Scale,
    /// Paper and real of the listed or typed scale.
    pub ratio: [f64; 2],
    /// The assembly's scale, apart: a whole piece of furniture is seldom printed full size.
    pub view_scale: Scale,
    pub view_ratio: [f64; 2],
    pub paper: Paper,
    pub orientation: Orientation,
    /// Millimetres.
    pub margin: f64,
    pub tile: bool,
    pub overlap: f64,
    pub name: bool,
    pub thickness: bool,
    pub size: bool,
    pub frame: bool,
    pub marks: bool,
    pub grid: bool,
    /// The parts' hidden edges.
    pub hidden: bool,
    /// The assembly's, apart: a whole piece of furniture with them reads as an X-ray.
    pub view_hidden: bool,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice {
            mode: Mode::Parts,
            direction: Direction::Current,
            style: Style::Rendered,
            scale: Scale::Listed,
            ratio: [1.0, 1.0],
            view_scale: Scale::Fit,
            view_ratio: [1.0, 10.0],
            paper: Paper::A4,
            orientation: Orientation::Auto,
            margin: 10.0,
            tile: true,
            overlap: 10.0,
            name: true,
            thickness: true,
            size: true,
            frame: true,
            marks: true,
            grid: false,
            hidden: true,
            view_hidden: false,
        }
    }
}

impl Preset for Choice {
    const DICTIONARY: &'static str = "print_scale";

    /// Full size on A4, 10 mm of margin and of overlap; US Letter and ⅜″ in inches.
    fn origin(units: &Units) -> Self {
        if crate::presets::imperial(units) {
            Choice { paper: Paper::Letter, margin: 9.525, overlap: 9.525, ..Choice::default() }
        } else {
            Choice::default()
        }
    }
}

impl Choice {
    fn show(&self) -> Show {
        Show {
            name: self.name,
            thickness: self.thickness,
            size: self.size,
            frame: self.frame,
            marks: self.marks,
            grid: self.grid,
            hidden: match self.mode {
                Mode::Parts => self.hidden,
                Mode::Assembly => self.view_hidden,
            },
            lines: !(self.mode == Mode::Assembly && self.style == Style::Rendered),
        }
    }

    /// Is what is drawn a picture?
    fn pictured(&self) -> bool {
        self.mode == Mode::Assembly && self.style != Style::Lines
    }

    /// The scale of what is drawn, and its ratio.
    fn scaled(&self) -> (Scale, [f64; 2]) {
        match self.mode {
            Mode::Parts => (self.scale, self.ratio),
            Mode::Assembly => (self.view_scale, self.view_ratio),
        }
    }

    fn scaled_mut(&mut self) -> (&mut Scale, &mut [f64; 2]) {
        match self.mode {
            Mode::Parts => (&mut self.scale, &mut self.ratio),
            Mode::Assembly => (&mut self.view_scale, &mut self.view_ratio),
        }
    }

    fn setup(&self) -> Setup {
        let (scale, ratio) = self.scaled();
        let [w, h] = self.paper.mm();
        Setup {
            paper: DVec2::new(f64::from(w), f64::from(h)),
            landscape: match self.orientation {
                Orientation::Auto => None,
                Orientation::Landscape => Some(true),
                Orientation::Portrait => Some(false),
            },
            margin: self.margin,
            tile: self.tile,
            overlap: self.overlap,
            ratio: (scale != Scale::Fit).then(|| ratio[0] / ratio[1]),
        }
    }

    fn layout(&self, piece: &Piece) -> Layout {
        layout::layout(piece.size, &self.setup())
    }
}

/// A part of the list: its row, ticked or not, and its drawing once computed.
struct Entry {
    row: Row,
    /// Its occurrences selected when the box opened.
    selected: Vec<EntityPath>,
    checked: bool,
    /// Its drawing, asked for when it is shown.
    piece: Option<Slot>,
}

impl Entry {
    /// Its occurrences printed: all of them, or those selected alone.
    fn paths(&self, selection_only: bool) -> &[EntityPath] {
        if selection_only { &self.selected } else { &self.row.paths }
    }

    /// Is it in the list: a part bought is in an assembly alone, one not selected out of the
    /// selection's list.
    fn listed(&self, mode: Mode, selection_only: bool) -> bool {
        (mode == Mode::Assembly || !self.row.article) && !self.paths(selection_only).is_empty()
    }
}

/// A drawing being made, empty until it is there.
type Slot = Arc<OnceLock<Arc<Piece>>>;

/// A drawing to make, from what was taken of the document.
type Job = Box<dyn FnOnce() -> Piece + Send>;

/// `job` run on a thread of its own, the interface going on; the box is drawn again once done.
/// The web has no thread: run at once.
fn start(ctx: &egui::Context, job: Job) -> Slot {
    let slot = Slot::default();
    let (out, ctx) = (slot.clone(), ctx.clone());
    let run = move || {
        let _ = out.set(Arc::new(job()));
        ctx.request_repaint();
    };
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(run);
    #[cfg(target_arch = "wasm32")]
    run();
    slot
}

/// The drawing of a slot, once there.
fn ready(slot: Option<&Slot>) -> Option<&Arc<Piece>> {
    slot.and_then(|s| s.get())
}

/// What an assembly's drawing depends on: the direction, the parts, the selection's alone.
type AssemblyKey = (Direction, Vec<bool>, bool);

/// What the preview shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Preview {
    Overview,
    Sheets,
}

/// Printed, or written as a PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Print,
    Pdf,
}

/// The settings' fields as typed.
#[derive(Default)]
struct Texts {
    paper: String,
    real: String,
    margin: String,
    overlap: String,
}

/// The picture asked of the renderer.
pub struct PictureAsk {
    pub parts: assembly::Parts,
    pub camera: (DMat4, glam::Mat4),
    pub size: [u32; 2],
    /// Pixels per point: its edges' width.
    pub ppp: f32,
}

/// What draws a picture: its width, height and pixels (RGBA, rows top first).
pub type Render<'a> = dyn FnMut(PictureAsk) -> Option<(u32, u32, Vec<u8>)> + 'a;

/// What an assembly's picture depends on: its drawing, its pixels, the textures ready.
type PictureKey = (AssemblyKey, [u32; 2], usize);

/// The pictures' resolution on paper, and their longest side at most.
const DPI: f64 = 200.0;
const MOST_PIXELS: f64 = 4096.0;

/// The pixels of a picture `size` millimetres large on paper, in steps of a fifth, so that a
/// change of scale draws it again only past a step.
fn pixels(size: DVec2) -> [u32; 2] {
    let longest = (size.max_element() * DPI / 25.4).max(64.0);
    let stepped = 1.2f64.powf((longest.ln() / 1.2f64.ln()).ceil()).min(MOST_PIXELS);
    let per = stepped / size.max_element().max(1e-9);
    [(size.x * per).round().max(1.0) as u32, (size.y * per).round().max(1.0) as u32]
}

/// The box open on a document.
pub struct Dialog {
    pub doc: DocId,
    pub choice: Choice,
    texts: Texts,
    entries: Vec<Entry>,
    /// Was something selected when the box opened, and is the list the selection's alone.
    had_selection: bool,
    selection_only: bool,
    /// The assembly's drawing, and what it was made for.
    assembly: Option<(AssemblyKey, Slot)>,
    /// The assembly with its picture, and what it was made for.
    pictured: Option<(PictureKey, Arc<Piece>)>,
    /// The textures ready, out of all.
    textures: (usize, usize),
    /// The part previewed.
    current: usize,
    preview: Preview,
    menu: PresetMenu,
}

/// What the user did in the box this frame.
pub enum Answer {
    Open,
    Cancel,
    Run(Output),
    /// The presets' menu decided this, on the box's settings.
    Preset(PresetEvent, Choice),
}

/// A number typed, more than 0.
fn positive(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0)
}

/// A length typed, 0 or more (mm).
fn length(text: &str, units: &Units) -> Option<f64> {
    measure::length(text, units, 0.0).ok().filter(|x| x.is_finite() && *x >= 0.0)
}

/// The drawing of the part of `row`, `quantity` of it, to make: its lines seen from its face, a
/// mirrored row's mirrored. None while its mesh is not there.
fn part_job(editor: &Editor, row: &Row, quantity: usize) -> Option<Job> {
    let ComponentKind::Part(part) = &editor.document().component(row.component).ok()?.kind else { return None };
    let shape = part.shape().clone();
    let meshes: Vec<_> = editor.scene().definition_mesh(row.component)?.parts.iter().map(|p| p.mesh.clone()).collect();
    let (name, mirrored, thickness) = (row.name.clone(), row.mirrored, row.dims.map_or(0.0, |d| d[2]));
    Some(Box::new(move || {
        let place = if mirrored { DAffine3::from_scale(DVec3::new(1.0, -1.0, 1.0)) } else { DAffine3::IDENTITY };
        let look = Look { right: DVec3::X, up: DVec3::Y, forward: DVec3::NEG_Z, lens: None };
        let lines = exact(&shape, place, &look).unwrap_or_else(|| {
            let meshes: Vec<_> = meshes.into_iter().map(|m| (m, place)).collect();
            skraft_tools::hidden_lines::hidden_lines(&meshes, &look)
        });
        Piece::new(name, quantity, mirrored, thickness, &lines)
    }))
}

#[cfg(not(target_arch = "wasm32"))]
fn exact(solid: &skraft_model::kernel::Solid, place: DAffine3, look: &Look) -> Option<ViewLines> {
    let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        skraft_kernel::drawing::part_lines(solid, &place, look.right, look.up, look.forward)
    }));
    let (visible, hidden, _) = drawn.ok()?.ok()?;
    Some(ViewLines { visible, hidden, sources: Vec::new() })
}

/// SolidCore's lines are the desktop's.
#[cfg(target_arch = "wasm32")]
fn exact(_solid: &skraft_model::kernel::Solid, _place: DAffine3, _look: &Look) -> Option<ViewLines> {
    None
}

impl Dialog {
    /// The box on `editor`'s parts, all ticked, the selection's alone when it holds some; none
    /// when there is no part.
    pub fn new(doc: DocId, editor: &Editor, choice: Choice) -> Option<Dialog> {
        let scene = editor.scene();
        let listed = rows(editor.document(), |shape| scene.bounds_of(shape).or_else(|| shape.vertex_bounds()));
        let chosen = crate::workspaces::common::selection_rows::selected(editor, &listed).unwrap_or_default();
        if listed.is_empty() {
            return None;
        }
        let entries = listed
            .into_iter()
            .map(|row| {
                let selected = chosen.iter().find(|c| c.key() == row.key()).map_or_else(Vec::new, |c| c.paths.clone());
                Entry { row, selected, checked: true, piece: None }
            })
            .collect();
        let had_selection = !chosen.is_empty();
        let mut dialog = Dialog {
            doc,
            choice,
            texts: Texts::default(),
            entries,
            had_selection,
            selection_only: had_selection,
            assembly: None,
            pictured: None,
            textures: (0, 0),
            current: 0,
            preview: Preview::Overview,
            menu: PresetMenu::default(),
        };
        dialog.fill(choice, &editor.document().settings().units);
        Some(dialog)
    }

    /// The box filled with `choice` (opened, a preset restored).
    pub fn fill(&mut self, choice: Choice, units: &Units) {
        self.choice = choice;
        let plain = |x: f64| if x.fract() == 0.0 { format!("{x:.0}") } else { x.to_string() };
        let (_, ratio) = choice.scaled();
        self.texts = Texts {
            paper: plain(ratio[0]),
            real: plain(ratio[1]),
            margin: units.exact_number(choice.margin),
            overlap: units.exact_number(choice.overlap),
        };
    }

    /// The entries ticked in the list shown.
    fn ticks(&self) -> impl Iterator<Item = &Entry> {
        let (mode, only) = (self.choice.mode, self.selection_only);
        self.entries.iter().filter(move |e| e.checked && e.listed(mode, only))
    }

    /// What the assembly shown depends on.
    fn assembly_key(&self) -> AssemblyKey {
        (self.choice.direction, self.entries.iter().map(|e| e.checked).collect(), self.selection_only)
    }

    /// The assembly of the parts ticked, to make.
    fn assembly_job(&self, editor: &Editor) -> Option<Job> {
        let only = self.selection_only;
        let paths: Vec<EntityPath> = self.ticks().flat_map(|e| e.paths(only).iter().cloned()).collect();
        let name = t!("print_scale.assembly_name", direction = self.choice.direction.label());
        assembly::job(editor, &paths, self.choice.direction, name)
    }

    /// Asks for the drawing shown, once: the part previewed, or the assembly. The others wait to
    /// be shown or printed.
    fn draw_shown(&mut self, ctx: &egui::Context, editor: &Editor) {
        let only = self.selection_only;
        match self.choice.mode {
            Mode::Parts => {
                let Some(entry) = self.entries.get_mut(self.current) else { return };
                if entry.piece.is_none() && entry.checked && entry.listed(Mode::Parts, only) {
                    let quantity = entry.paths(only).len();
                    entry.piece = part_job(editor, &entry.row, quantity).map(|job| start(ctx, job));
                }
            }
            Mode::Assembly => {
                let key = self.assembly_key();
                if self.assembly.as_ref().is_some_and(|(k, _)| *k == key) {
                    return;
                }
                self.assembly = self.assembly_job(editor).map(|job| (key, start(ctx, job)));
            }
        }
    }

    /// What is printed, its drawings made now where they are not yet.
    fn drawings(&self, editor: &Editor) -> Vec<Arc<Piece>> {
        let only = self.selection_only;
        match self.choice.mode {
            Mode::Parts => self
                .ticks()
                .filter_map(|e| {
                    ready(e.piece.as_ref())
                        .cloned()
                        .or_else(|| part_job(editor, &e.row, e.paths(only).len()).map(|job| Arc::new(job())))
                })
                .collect(),
            Mode::Assembly => {
                let key = self.assembly_key();
                let made = self.assembly.as_ref().filter(|(k, _)| *k == key).and_then(|(_, s)| s.get().cloned());
                made.or_else(|| self.assembly_job(editor).map(|job| Arc::new(job()))).into_iter().collect()
            }
        }
    }

    /// The assembly drawn as `drawing` with its picture, asked of `render` unless it is there.
    fn picture(&mut self, ctx: &egui::Context, editor: &Editor, drawing: &Piece, render: &mut Render<'_>) -> Option<Arc<Piece>> {
        let bx = drawing.scene_box?;
        let on_paper = drawing.size * self.choice.layout(drawing).ratio;
        let size = pixels(on_paper);
        let key = (self.assembly_key(), size, self.textures.0);
        if let Some((k, piece)) = &self.pictured
            && *k == key
        {
            return Some(piece.clone());
        }
        let only = self.selection_only;
        let paths: Vec<EntityPath> = self.ticks().flat_map(|e| e.paths(only).iter().cloned()).collect();
        // Its edges as wide as a sheet view's.
        let dpi = f64::from(size[0]) / (on_paper.x / 25.4).max(1e-9);
        let ask = PictureAsk {
            parts: assembly::parts(editor, &paths),
            camera: assembly::camera(&self.choice.direction.of(editor), bx),
            size,
            ppp: (dpi / 150.0).clamp(0.5, 4.0) as f32,
        };
        let (w, h, rgba) = render(ask)?;
        let mut piece = drawing.clone();
        piece.picture = Some(Arc::new(Picture::new(ctx, [w, h], rgba)));
        let piece = Arc::new(piece);
        self.pictured = Some((key, piece.clone()));
        Some(piece)
    }

    /// Makes what is shown before the box is drawn: its lines, then its picture. `textures`:
    /// those ready, out of all.
    pub fn prepare(&mut self, ctx: &egui::Context, editor: &Editor, textures: (usize, usize), render: &mut Render<'_>) {
        self.textures = textures;
        self.draw_shown(ctx, editor);
        if self.choice.pictured()
            && self.ticks().next().is_some()
            && let Some(drawing) = ready(self.assembly.as_ref().map(|(_, s)| s)).cloned()
        {
            self.picture(ctx, editor, &drawing, render);
        }
    }

    /// The assembly shown: its drawing, with its picture when it has one.
    fn shown_assembly(&self) -> Option<Arc<Piece>> {
        let (key, slot) = self.assembly.as_ref()?;
        let drawing = slot.get()?;
        if !self.choice.pictured() {
            return Some(drawing.clone());
        }
        let (made, piece) = self.pictured.as_ref()?;
        (made.0 == *key).then(|| piece.clone())
    }

    /// The sheets of each drawing: a part's from its dimensions, known before it is drawn; the
    /// assembly's once it is.
    fn layouts(&self) -> Vec<Layout> {
        let setup = self.choice.setup();
        match self.choice.mode {
            Mode::Parts => {
                self.ticks().filter_map(|e| e.row.dims).map(|d| layout::layout(DVec2::new(d[0], d[1]), &setup)).collect()
            }
            Mode::Assembly => ready(self.assembly.as_ref().map(|(_, s)| s))
                .filter(|_| self.ticks().next().is_some())
                .map(|p| self.choice.layout(p))
                .into_iter()
                .collect(),
        }
    }

    /// Why nothing can be printed, if nothing can.
    fn why_not(&self, units: &Units) -> Option<String> {
        let t = &self.texts;
        let custom = self.choice.scaled().0 == Scale::Custom;
        if custom && (positive(&t.paper).is_none() || positive(&t.real).is_none()) {
            return Some(t!("print_scale.bad_scale"));
        }
        if length(&t.margin, units).is_none() || (self.choice.tile && length(&t.overlap, units).is_none()) {
            return Some(t!("print_scale.bad_length"));
        }
        if self.ticks().next().is_none() {
            return Some(t!("print_scale.none_ticked"));
        }
        let pages: u64 = self.layouts().iter().map(Layout::pages).sum();
        (pages > MOST_PAGES).then(|| t!("print_scale.too_many", pages = pages, most = MOST_PAGES))
    }

    /// The fields read into the settings, those that can be.
    fn read(&mut self, units: &Units) {
        let (scale, ratio) = self.choice.scaled_mut();
        if *scale == Scale::Custom
            && let (Some(paper), Some(real)) = (positive(&self.texts.paper), positive(&self.texts.real))
        {
            *ratio = [paper, real];
        }
        if let Some(m) = length(&self.texts.margin, units) {
            self.choice.margin = m;
        }
        if let Some(o) = length(&self.texts.overlap, units) {
            self.choice.overlap = o;
        }
    }

    /// The sheets as a PDF.
    pub fn pdf(&mut self, ctx: &egui::Context, editor: &Editor, render: &mut Render<'_>) -> Result<Vec<u8>, String> {
        let units = editor.document().settings().units.clone();
        let mut drawings = self.drawings(editor);
        if self.choice.pictured() {
            for drawing in &mut drawings {
                *drawing = self.picture(ctx, editor, drawing, render).ok_or_else(|| t!("print_scale.no_picture"))?;
            }
        }
        let pieces: Vec<(&Piece, Layout)> = drawings.iter().map(|p| (&**p, self.choice.layout(p))).collect();
        pages::pdf(ctx, &pieces, &self.choice.show(), self.choice.paper.name(), &units)
    }

    pub fn show(&mut self, ctx: &egui::Context, editor: &Editor, names: &[String]) -> Answer {
        let units = editor.document().settings().units.clone();
        // A picture without its textures would print as its materials' plain colours.
        let loading = self.choice.pictured() && self.textures.0 < self.textures.1;
        if loading {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        let why = self.why_not(&units).or_else(|| loading.then(|| t!("loading.textures")));
        let before = self.state();
        let mut menu = std::mem::take(&mut self.menu);
        let action = ActionBox::new(ID, t!("print_scale.title"), t!("print.print"))
            .width(WIDTH)
            .side(t!("print.title_pdf"))
            .run_enabled(why.is_none())
            .message(why.clone())
            .guide("print-scale");
        let (answer, event) = action.show(ctx, Some((&mut menu, names)), |ui, part| {
            if part == BoxPart::Tab(0) {
                self.body(ui, &units);
            }
        });
        self.menu = menu;
        // What the frame changed is shown by the next one.
        if self.state() != before {
            ctx.request_repaint();
        }
        if let Some(event) = event {
            return Answer::Preset(event, self.choice);
        }
        match answer {
            BoxAnswer::Open => Answer::Open,
            BoxAnswer::Cancel => Answer::Cancel,
            BoxAnswer::Run => Answer::Run(Output::Print),
            BoxAnswer::Side if why.is_none() => Answer::Run(Output::Pdf),
            BoxAnswer::Side => Answer::Open,
        }
    }

    /// What the preview and the message depend on.
    fn state(&self) -> (Choice, usize, Preview, Vec<bool>, bool) {
        (self.choice, self.current, self.preview, self.entries.iter().map(|e| e.checked).collect(), self.selection_only)
    }

    /// The settings at the left, the preview at the right; one under the other when narrow.
    fn body(&mut self, ui: &mut egui::Ui, units: &Units) {
        if ui.available_width() < 2.0 * SETTINGS {
            self.settings(ui, units);
            self.read(units);
            ui.add_space(12.0);
            self.preview(ui, units);
            return;
        }
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(SETTINGS, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(SETTINGS);
                self.settings(ui, units);
                self.read(units);
            });
            ui.add_space(20.0);
            ui.vertical(|ui| self.preview(ui, units));
        });
    }

    /// The parts, ticked or not.
    fn parts(&mut self, ui: &mut egui::Ui, units: &Units) {
        if self.had_selection {
            ui.horizontal(|ui| {
                let r = tick(ui, if self.selection_only { Tick::Yes } else { Tick::No });
                crate::kit::handles::publish(|| format!("{ID}:selection_only"), r.rect);
                let label = ui.add(egui::Label::new(t!("print_scale.selection_only")).sense(egui::Sense::click()));
                if r.clicked() || label.clicked() {
                    self.selection_only = !self.selection_only;
                    // Their numbers change.
                    for entry in &mut self.entries {
                        entry.piece = None;
                    }
                }
            });
        }
        let (mode, only) = (self.choice.mode, self.selection_only);
        egui::ScrollArea::vertical().id_salt("print_scale.parts").max_height(110.0).auto_shrink([false, true]).show(ui, |ui| {
            for (k, entry) in self.entries.iter_mut().enumerate() {
                if !entry.listed(mode, only) {
                    continue;
                }
                let quantity = entry.paths(only).len();
                let row = &entry.row;
                let mut name = row.name.clone();
                if row.mirrored {
                    name = t!("print_scale.mirrored", name = name);
                }
                if quantity > 1 {
                    name = format!("{name} × {quantity}");
                }
                let size = row.dims.map(|d| d.map(|x| units.number(x)).join(" × "));
                ui.horizontal(|ui| {
                    let r = tick(ui, if entry.checked { Tick::Yes } else { Tick::No });
                    crate::kit::handles::publish(|| format!("{ID}:part:{k}"), r.rect);
                    let label = ui.add(egui::Label::new(name).truncate().sense(egui::Sense::click()));
                    if r.clicked() || label.clicked() {
                        entry.checked = !entry.checked;
                        self.current = k;
                    }
                    if let Some(size) = size {
                        ui.add(egui::Label::new(crate::kit::style::caption(size)).truncate());
                    }
                });
            }
        });
        ui.horizontal(|ui| {
            let all = TextButton::new(t!("print_scale.all")).small().show(ui);
            crate::kit::handles::publish(|| format!("{ID}:all"), all.rect);
            let none = TextButton::new(t!("print_scale.no_part")).small().show(ui);
            crate::kit::handles::publish(|| format!("{ID}:none"), none.rect);
            if all.clicked() || none.clicked() {
                for entry in &mut self.entries {
                    entry.checked = all.clicked();
                }
            }
        });
    }

    fn settings(&mut self, ui: &mut egui::Ui, units: &Units) {
        let unit = units.length.symbol().to_owned();
        let value = |label: String, help: &str| FormValue { label, help: help.to_owned(), enabled: true };
        const MODES: [Mode; 2] = [Mode::Parts, Mode::Assembly];
        let modes = [
            Segment::new(&t!("print_scale.mode_parts"), &t!("print_scale.mode_parts_tip"), None, self.choice.mode == MODES[0]),
            Segment::new(&t!("print_scale.mode_assembly"), &t!("print_scale.mode_assembly_tip"), None, self.choice.mode == MODES[1]),
        ];
        if let Some(k) = segmented(ui, egui::Id::unique("print_scale.mode"), &modes, |k| format!("{ID}:mode:{k}")) {
            self.choice.mode = MODES[k];
            self.fill(self.choice, units);
        }
        crate::kit::style::section_title(ui, &t!("print_scale.section.parts"));
        self.parts(ui, units);
        let mut scales: Vec<FormValue> = SCALES.iter().map(|[a, b]| value(format!("{a} : {b}"), "")).collect();
        let (fit, fit_tip) = match self.choice.mode {
            Mode::Parts => (t!("print_scale.fit"), t!("print_scale.fit_tip")),
            Mode::Assembly => (t!("print_scale.fit_assembly"), t!("print_scale.fit_assembly_tip")),
        };
        scales.push(value(fit, &fit_tip));
        scales.push(value(t!("print_scale.custom"), ""));
        let (scale, ratio) = self.choice.scaled();
        let listed = SCALES.iter().position(|s| *s == ratio).unwrap_or(3);
        let scale_at = match scale {
            Scale::Listed => listed,
            Scale::Fit => SCALES.len(),
            Scale::Custom => SCALES.len() + 1,
        };
        let number = |f: &mut crate::kit::widgets::Form, salt: &str, label: String, unit: &str, text: &mut String, bad: bool| {
            let id = egui::Id::unique("print_scale.field").with(salt);
            let handle = format!("{ID}:{salt}");
            f.number(id, text, FormField { label: &label, unit, lit: false, bad, handle: &handle, help: "" });
        };
        let Dialog { choice, texts, .. } = self;
        form(ui, |f| {
            f.divider();
            if choice.mode == Mode::Assembly {
                let directions: Vec<FormValue> = Direction::ALL.iter().map(|d| value(d.label(), &d.help())).collect();
                let at = Direction::ALL.iter().position(|d| *d == choice.direction).unwrap_or(0);
                if let Some(k) = f.list(&t!("print_scale.direction"), &directions, at, "print_scale:direction") {
                    choice.direction = Direction::ALL[k];
                }
                const STYLES: [Style; 3] = [Style::Lines, Style::Rendered, Style::Hybrid];
                let styles = [
                    value(t!("menu.drawing.style_lines"), &t!("print_scale.style_lines_tip")),
                    value(t!("menu.drawing.style_rendered"), &t!("print_scale.style_rendered_tip")),
                    value(t!("menu.drawing.style_hybrid"), &t!("print_scale.style_hybrid_tip")),
                ];
                let at = STYLES.iter().position(|s| *s == choice.style).unwrap_or(1);
                if let Some(k) = f.list(&t!("print_scale.style"), &styles, at, "print_scale:style") {
                    choice.style = STYLES[k];
                }
            }
            if let Some(k) = f.list(&t!("print_scale.scale"), &scales, scale_at, "print_scale:scale") {
                let (scale, ratio) = choice.scaled_mut();
                match k.cmp(&SCALES.len()) {
                    std::cmp::Ordering::Less => {
                        *scale = Scale::Listed;
                        *ratio = SCALES[k];
                    }
                    std::cmp::Ordering::Equal => *scale = Scale::Fit,
                    std::cmp::Ordering::Greater => {
                        *scale = Scale::Custom;
                        texts.paper = ratio[0].to_string();
                        texts.real = ratio[1].to_string();
                    }
                }
            }
            if choice.scaled().0 == Scale::Custom {
                f.under(|f| {
                    let (bad_paper, bad_real) = (positive(&texts.paper).is_none(), positive(&texts.real).is_none());
                    number(f, "on_paper", t!("print_scale.on_paper"), "", &mut texts.paper, bad_paper);
                    number(f, "real", t!("print_scale.real"), "", &mut texts.real, bad_real);
                });
            }
            let papers: Vec<FormValue> = Paper::EVERY
                .iter()
                .map(|p| {
                    let [w, h] = p.mm();
                    value(format!("{} — {w} × {h} mm", p.name()), &t!("print.paper_tip"))
                })
                .collect();
            let paper_at = Paper::EVERY.iter().position(|p| *p == choice.paper).unwrap_or(0);
            if let Some(k) = f.list(&t!("print.paper"), &papers, paper_at, "print_scale:paper") {
                choice.paper = Paper::EVERY[k];
            }
            const TURNS: [Orientation; 3] = [Orientation::Auto, Orientation::Landscape, Orientation::Portrait];
            let turns = [
                value(t!("print_scale.auto"), &t!("print_scale.auto_tip")),
                value(t!("print.landscape"), ""),
                value(t!("print.portrait"), ""),
            ];
            let turn_at = TURNS.iter().position(|o| *o == choice.orientation).unwrap_or(0);
            if let Some(k) = f.list(&t!("print.orientation"), &turns, turn_at, "print_scale:orientation") {
                choice.orientation = TURNS[k];
            }
            let bad = length(&texts.margin, units).is_none();
            number(f, "margin", t!("print_scale.margin"), &unit, &mut texts.margin, bad);
            f.divider();
            let (clicked, rect) = f.row(&t!("print_scale.tile"), false, |ui| {
                tick(ui, if choice.tile { Tick::Yes } else { Tick::No }).tip(t!("print_scale.tile_tip")).clicked()
            });
            crate::kit::handles::publish(|| format!("{ID}:tile"), rect);
            if clicked {
                choice.tile = !choice.tile;
            }
            if choice.tile {
                f.under(|f| {
                    let bad = length(&texts.overlap, units).is_none();
                    number(f, "overlap", t!("print_scale.overlap"), &unit, &mut texts.overlap, bad);
                });
            }
            f.divider();
            f.block(&t!("print_scale.options"), |ui| {
                let options = [
                    ("name", t!("print_scale.show_name"), &mut choice.name),
                    ("size", t!("print_scale.show_size"), &mut choice.size),
                    ("thickness", t!("print_scale.show_thickness"), &mut choice.thickness),
                    (
                        "hidden",
                        t!("print_scale.show_hidden"),
                        match choice.mode {
                            Mode::Parts => &mut choice.hidden,
                            Mode::Assembly => &mut choice.view_hidden,
                        },
                    ),
                    ("frame", t!("print_scale.show_frame"), &mut choice.frame),
                    ("marks", t!("print_scale.show_marks"), &mut choice.marks),
                    ("grid", t!("print_scale.show_grid"), &mut choice.grid),
                ];
                // An assembly has no thickness of its own; rendered, no lines to show hidden.
                let assembly = choice.mode == Mode::Assembly;
                let rendered = assembly && choice.style == Style::Rendered;
                let shown = |salt: &str| !(assembly && salt == "thickness" || rendered && salt == "hidden");
                for (salt, label, on) in options.into_iter().filter(|(salt, ..)| shown(salt)) {
                    ui.horizontal(|ui| {
                        let r = tick(ui, if *on { Tick::Yes } else { Tick::No });
                        crate::kit::handles::publish(|| format!("{ID}:{salt}"), r.rect);
                        let label = ui.add(egui::Label::new(label).sense(egui::Sense::click()));
                        if r.clicked() || label.clicked() {
                            *on = !*on;
                        }
                    });
                }
            });
        });
    }

    fn preview(&mut self, ui: &mut egui::Ui, units: &Units) {
        let width = ui.available_width();
        ui.set_width(width);
        let height = (ui.ctx().content_rect().height() - 340.0).clamp(240.0, 560.0);
        // The part previewed: the one chosen if ticked, else the first ticked.
        let only = self.selection_only;
        let ticked: Vec<usize> = (0..self.entries.len())
            .filter(|&k| self.entries[k].checked && self.entries[k].listed(self.choice.mode, only))
            .collect();
        if !ticked.contains(&self.current)
            && let Some(&first) = ticked.first()
        {
            self.current = first;
        }
        ui.horizontal(|ui| {
            const VIEWS: [Preview; 2] = [Preview::Overview, Preview::Sheets];
            let segments = [
                Segment::new(&t!("print_scale.overview"), &t!("print_scale.overview_tip"), None, self.preview == VIEWS[0]),
                Segment::new(&t!("print_scale.sheets"), &t!("print_scale.sheets_tip"), None, self.preview == VIEWS[1]),
            ];
            if let Some(k) = segmented(ui, egui::Id::unique("print_scale.view"), &segments, |k| format!("{ID}:view:{k}")) {
                self.preview = VIEWS[k];
            }
            if self.choice.mode == Mode::Parts && ticked.len() > 1 {
                let shown = self.entries[self.current].row.name.clone();
                ChoiceList::new("print_scale.piece", shown).handle("print_scale:piece").width(ui.available_width()).show(ui, |list| {
                    for &k in &ticked {
                        if list.item(k == self.current, self.entries[k].row.name.clone()) {
                            self.current = k;
                        }
                    }
                });
            }
        });
        let piece = match self.choice.mode {
            Mode::Parts => {
                ticked.contains(&self.current).then(|| ready(self.entries[self.current].piece.as_ref()).cloned()).flatten()
            }
            Mode::Assembly => self.shown_assembly().filter(|_| !ticked.is_empty()),
        };
        let Some(piece) = piece else {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
            let weak = ui.visuals().weak_text_color();
            let text = if ticked.is_empty() { t!("print_scale.none_ticked") } else { t!("print_scale.drawing") };
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(12.0), weak);
            return;
        };
        let l = self.choice.layout(&piece);
        let turned = if l.landscape { t!("print.landscape") } else { t!("print.portrait") };
        let summary = t!(
            "print_scale.summary",
            sheets = l.pages(),
            cols = l.cols,
            rows = l.rows,
            paper = format!("{} {turned}", self.choice.paper.name()),
            scale = scale_label(l.ratio),
            size = format!("{} × {}", units.format(l.size.x), units.format(l.size.y)),
        );
        ui.label(summary);
        if self.choice.mode == Mode::Parts && ticked.len() > 1 {
            let total: u64 = self.layouts().iter().map(Layout::pages).sum();
            ui.label(crate::kit::style::caption(t!("print_scale.total", sheets = total)));
        }
        for (there, text) in [
            (l.overflow, t!("print_scale.overflow")),
            (l.overlap_cut, t!("print_scale.overlap_cut")),
            (l.margin_bad, t!("print_scale.margin_bad")),
        ] {
            if there {
                warning_box(ui, &text);
            }
        }
        match self.preview {
            Preview::Overview => self.overview(ui, &piece, &l, egui::vec2(width, height)),
            Preview::Sheets => self.sheets(ui, &piece, &l, units, egui::vec2(width, height)),
        }
    }

    fn overview(&self, ui: &mut egui::Ui, piece: &Piece, l: &Layout, size: egui::Vec2) {
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        crate::kit::handles::publish(|| format!("{ID}:preview"), rect);
        let shown = pages::overview_size(l);
        let points = egui::vec2(shown.x as f32, shown.y as f32) * PT_PER_MM;
        let scale = (size.x / points.x).min(size.y / points.y);
        let at = rect.center() - points * scale / 2.0;
        let paper = egui::Rect::from_min_size(at, points * scale);
        ui.painter().rect_filled(paper, 0.0, egui::Color32::WHITE);
        let mut canvas = Fitted::new(ui.painter_at(rect), at, scale);
        // A screen point, in millimetres on paper.
        let point = 1.0 / f64::from(scale * PT_PER_MM);
        pages::overview(&mut canvas, piece, l, &self.choice.show(), point);
    }

    fn sheets(&self, ui: &mut egui::Ui, piece: &Piece, l: &Layout, units: &Units, size: egui::Vec2) {
        const GAP: f32 = 10.0;
        const CAPTION: f32 = 16.0;
        let page = egui::vec2(l.page.x as f32, l.page.y as f32) * PT_PER_MM;
        let thumb = if l.landscape { 190.0 } else { 134.0 };
        let thumb = egui::vec2(thumb, thumb * page.y / page.x);
        let per_row = (((size.x + GAP) / (thumb.x + GAP)) as u64).max(1);
        let rows = l.pages().min(MOST_PAGES).div_ceil(per_row) as usize;
        let show = self.choice.show();
        let paper = self.choice.paper.name();
        egui::ScrollArea::vertical().id_salt("print_scale.sheets").max_height(size.y).auto_shrink([false, false]).show_rows(
            ui,
            thumb.y + CAPTION,
            rows,
            |ui, visible| {
                for row in visible {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        let from = row as u64 * per_row;
                        for n in from..(from + per_row).min(l.pages()) {
                            let (c, r) = ((n % u64::from(l.cols)) as u32, (n / u64::from(l.cols)) as u32);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(thumb.x, thumb.y + CAPTION), egui::Sense::hover());
                            let sheet = egui::Rect::from_min_size(rect.min, thumb);
                            let mut canvas = Fitted::new(ui.painter_at(sheet), sheet.min, thumb.x / page.x);
                            pages::sheet(&mut canvas, piece, l, &show, paper, units, c, r);
                            let outline = ui.visuals().widgets.noninteractive.bg_stroke;
                            ui.painter().rect_stroke(sheet, 0.0, outline, egui::StrokeKind::Inside);
                            let caption = format!("{} ({}/{})", layout::tile_id(c, r), n + 1, l.pages());
                            let weak = ui.visuals().weak_text_color();
                            let below = egui::pos2(sheet.center().x, sheet.bottom() + 2.0);
                            ui.painter().text(below, egui::Align2::CENTER_TOP, caption, egui::FontId::proportional(11.0), weak);
                        }
                    });
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_number_takes_a_comma_and_is_more_than_0() {
        assert_eq!(positive("2,5"), Some(2.5));
        assert_eq!(positive("0"), None);
        assert_eq!(positive("a"), None);
    }

    #[test]
    fn a_picture_is_as_fine_as_200_dpi_and_no_larger_than_the_gpu_takes() {
        let [w, h] = pixels(DVec2::new(254.0, 127.0));
        assert!((2000..=2400).contains(&w) && w.abs_diff(2 * h) <= 1, "{w} × {h}");
        assert_eq!(pixels(DVec2::new(5000.0, 100.0))[0], MOST_PIXELS as u32);
    }

    #[test]
    fn full_size_on_a4_is_the_apps_choice() {
        let c = Choice::origin(&Units::default());
        assert_eq!((c.ratio, c.paper, c.tile), ([1.0, 1.0], Paper::A4, true));
        assert_eq!(c.setup().ratio, Some(1.0));
        assert_eq!(Choice { scale: Scale::Fit, ..c }.setup().ratio, None);
    }

    #[test]
    fn an_assembly_has_its_own_scale_on_one_sheet_at_first() {
        let c = Choice { mode: Mode::Assembly, ..Choice::default() };
        assert_eq!(c.setup().ratio, None);
        assert!(!c.show().hidden, "its hidden edges left out");
        assert!(c.pictured() && !c.show().lines, "rendered at first");
        assert!(Choice { style: Style::Hybrid, ..c }.show().lines);
        assert_eq!(c.scale, Scale::Listed, "the parts' is kept");
    }
}
