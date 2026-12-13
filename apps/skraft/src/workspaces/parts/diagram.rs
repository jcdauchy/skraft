//! A group's cutting diagram (docs/decisions/0066-cutting-plans-in-the-parts-list.md): it slides
//! over the parts list, as OpenCutList's; computed off the UI thread from the solver's instance
//! of the group, cached under that instance; its summary's tile heading its sheets or bars as
//! thumbnails, identical ones once with their count, beside the one chosen, drawn large, its
//! parts by their letter and listed under it.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

mod draw;
mod print;

use egui::{Sense, vec2};
use skraft_i18n::t;
use skraft_model::cutlist::{Group, GroupKind, Row, RowKey};
use skraft_model::cutting::{CuttingSettings, Instance, NoDiagram, instance};
use skraft_model::{FastMap, Units};
use skraft_packing::linear::{self, Linear};
use skraft_packing::sheet::guillotine::{self, Guillotine, Offcut, SawCut};
use skraft_packing::sheet::rectangle::Rectangle;
use skraft_packing::sheet::{Placement, RectItem, SheetStock};
use skraft_packing::{Reason, Solution, Unplaced};
use skraft_tools::Editor;

use super::table::{Cell, Sort};
use crate::commands::Action;
use crate::kit::paper::Canvas;
use crate::kit::style::Tip;
use draw::{Frame, Kerf, Look, mm};

/// A solution computed, or why not.
pub enum Solved {
    Sheets { instance: skraft_packing::Instance<Guillotine>, solution: Solution<Guillotine>, rows: Vec<usize> },
    Rectangle { instance: skraft_packing::Instance<Rectangle>, solution: Solution<Rectangle>, rows: Vec<usize> },
    Bars { instance: skraft_packing::Instance<Linear>, solution: Solution<Linear>, rows: Vec<usize> },
    Failed(String),
}

/// `instance` solved here (desktop: on a thread; the web solves in its worker).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn solve(instance: Instance) -> Solved {
    match instance {
        Instance::Sheets { instance, rows } => match skraft_packing::solve(&instance) {
            Ok(solution) => Solved::Sheets { instance, solution, rows },
            Err(e) => Solved::Failed(format!("{e:?}")),
        },
        Instance::Rectangle { instance, rows } => match skraft_packing::solve(&instance) {
            Ok(solution) => Solved::Rectangle { instance, solution, rows },
            Err(e) => Solved::Failed(format!("{e:?}")),
        },
        Instance::Bars { instance, rows } => match skraft_packing::solve(&instance) {
            Ok(solution) => Solved::Bars { instance, solution, rows },
            Err(e) => Solved::Failed(format!("{e:?}")),
        },
    }
}

/// The key of an instance: what a solution was computed from.
fn key(instance: &Instance) -> u64 {
    let mut h = DefaultHasher::new();
    format!("{instance:?}").hash(&mut h);
    h.finish()
}

/// A document's solutions: those computed, by their instance's key, and the one being computed:
/// on a thread (desktop), in the solvers' web worker (the web, docs/model/packing.md#in-skraft).
#[derive(Default)]
pub struct Solutions {
    cache: FastMap<u64, Arc<Solved>>,
    running: Option<(u64, Running)>,
    #[cfg(target_arch = "wasm32")]
    packer: crate::system::packing::Packer,
}

/// What is being computed: the thread's answer to come.
#[cfg(not(target_arch = "wasm32"))]
type Running = std::sync::mpsc::Receiver<Solved>;

/// What is being computed: the worker's diagram, and its instance, which the answer is read
/// against.
#[cfg(target_arch = "wasm32")]
struct Running {
    id: u32,
    instance: Instance,
}

impl Solutions {
    /// The solution of `instance`: the cached one, else none while it is computed (started here
    /// when it is not, the solution computed before for another instance given up).
    fn get(&mut self, instance: Instance, ctx: &egui::Context) -> Option<Arc<Solved>> {
        let k = key(&instance);
        self.receive();
        if let Some(solved) = self.cache.get(&k) {
            return Some(solved.clone());
        }
        if self.running.as_ref().is_none_or(|(rk, _)| *rk != k) {
            self.running = Some((k, self.start(instance, ctx)));
        }
        None
    }

    /// Caches the solution being computed once it has come.
    #[cfg(not(target_arch = "wasm32"))]
    fn receive(&mut self) {
        let Some((rk, rx)) = &self.running else { return };
        match rx.try_recv() {
            Ok(solved) => {
                self.cache.insert(*rk, Arc::new(solved));
                self.running = None;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.running = None,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn receive(&mut self) {
        for (id, answer) in self.packer.take() {
            if let Some((rk, running)) = self.running.take_if(|(_, r)| r.id == id) {
                self.cache.insert(rk, Arc::new(answered(running.instance, answer)));
            }
        }
    }

    /// Computes `instance` on a thread; what it computed before goes on, its solution dropped.
    #[cfg(not(target_arch = "wasm32"))]
    fn start(&mut self, instance: Instance, ctx: &egui::Context) -> Running {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(solve(instance));
            ctx.request_repaint();
        });
        rx
    }

    /// Sends `instance` to the worker, which gives up what it computed before.
    #[cfg(target_arch = "wasm32")]
    fn start(&mut self, instance: Instance, ctx: &egui::Context) -> Running {
        self.packer.stop();
        let (name, bytes) = request(&instance);
        Running { id: self.packer.solve(ctx, name, &bytes), instance }
    }
}

/// What the solvers' worker is sent for `instance` (the protocol of `apps/packing-worker`): its
/// problem's name, its solver's instance in MessagePack.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn request(instance: &Instance) -> (&'static str, Vec<u8>) {
    let (name, bytes) = match instance {
        Instance::Sheets { instance, .. } => ("guillotine", rmp_serde::to_vec(instance)),
        Instance::Rectangle { instance, .. } => ("rectangle", rmp_serde::to_vec(instance)),
        Instance::Bars { instance, .. } => ("linear", rmp_serde::to_vec(instance)),
    };
    // Plain data: it always encodes.
    (name, bytes.unwrap_or_default())
}

/// The solution of `instance` the worker answered (`Err`: why it gave none).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn answered(instance: Instance, answer: Result<Vec<u8>, String>) -> Solved {
    fn read<P: skraft_packing::Problem>(answer: Result<Vec<u8>, String>) -> Result<Solution<P>, String>
    where
        Solution<P>: serde::de::DeserializeOwned,
    {
        rmp_serde::from_slice::<Result<Solution<P>, String>>(&answer?).map_err(|e| format!("answer: {e}"))?
    }
    let solved = match instance {
        Instance::Sheets { instance, rows } => read(answer).map(|solution| Solved::Sheets { instance, solution, rows }),
        Instance::Rectangle { instance, rows } => read(answer).map(|solution| Solved::Rectangle { instance, solution, rows }),
        Instance::Bars { instance, rows } => read(answer).map(|solution| Solved::Bars { instance, solution, rows }),
    };
    solved.unwrap_or_else(Solved::Failed)
}

/// A part's colours on the diagrams (its fill, its outline), by its number in its group: the
/// list's « N° » column shows them too.
pub fn part_colors(ui: &egui::Ui, number: usize) -> (egui::Color32, egui::Color32) {
    Look::of(ui).part(number)
}

/// A part's colours on paper (its fill, its outline), by its number in its group: the light
/// theme's, or white outlined in the ink in black and white (docs/io/printing.md).
pub fn paper_part_colors(number: usize, colours: bool) -> (egui::Color32, egui::Color32) {
    Look::paper(colours).part(number)
}

/// The title of the diagram of `group`, in its face's title bar (« Calepinage · CP Bouleau / 18 »).
pub fn title(group: &Group, units: &Units) -> String {
    let GroupKind::Material { name, dim, .. } = &group.kind else { return String::new() };
    let shown = super::table::dim_text(*dim, units).map_or(String::new(), |d| format!(" / {d}"));
    t!("parts_list.diagram.title", group = format!("{name}{shown}"))
}

/// The tools of the diagram's title bar, laid from its right end: « Fermer », then « Calepinage »
/// (its box again), its material's box. Whether to close it.
pub fn tools(ui: &mut egui::Ui, group: &Group, actions: &mut Vec<Action>) -> bool {
    let r = crate::kit::widgets::TextButton::new(t!("parts_list.diagram.close")).small().show(ui).tip(t!("parts_list.diagram.close_tip"));
    crate::kit::handles::publish(|| "parts_list_diagram:close".to_owned(), r.rect);
    let close = r.clicked();
    // Computed again: its box, on the settings it was computed with (decision 0067).
    if let GroupKind::Material { material, dim, .. } = &group.kind {
        let r = crate::kit::widgets::TextButton::new(format!("{}…", t!("parts_list.diagram.open")))
            .small()
            .show(ui)
            .tip(t!("parts_list.diagram.again_tip"));
        crate::kit::handles::publish(|| "parts_list_diagram:again".to_owned(), r.rect);
        if r.clicked() {
            actions.push(Action::OpenCutting(*material, *dim));
        }
    }
    // Printed, or written as a PDF: its box first (docs/io/printing.md#cutting-diagrams).
    let tips = [t!("parts_list.diagram.print_tip"), t!("parts_list.diagram.pdf_tip")];
    crate::workspaces::parts::dialogs::print::buttons(ui, tips, "parts_list_diagram", Action::PrintCutting, actions);
    super::table::edit(ui, group, "parts_list_diagram:edit".to_owned(), None, actions);
    close
}

/// The diagram of `group`, on the face sliding over the list (its title bar drawn).
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    editor: &Editor,
    group: &Group,
    solutions: &mut Solutions,
    units: &Units,
    defaults: &CuttingSettings,
    sort: &mut Sort,
    hovered: &mut Option<Vec<skraft_model::EntityPath>>,
    actions: &mut Vec<Action>,
) {
    let doc = editor.document();
    let GroupKind::Material { material, dim, .. } = &group.kind else { return };
    // The rows in their group's order: one instance, one key, whatever the list's sort.
    let mut ordered = group.clone();
    ordered.rows.sort_by_key(|r| r.number);
    // The group's settings, else the user's defaults (decision 0067).
    let settings = doc.cutting(*material, *dim).cloned().unwrap_or_else(|| defaults.clone());
    let tolerance = skraft_model::cutlist::tolerance(units);
    let inst = match instance(doc, &ordered, &settings, tolerance) {
        Ok(i) => i,
        Err(why) => {
            let text = match why {
                NoDiagram::NoStock => t!("parts_list.diagram.no_stock"),
                NoDiagram::Pending => t!("parts_list.diagram.pending"),
                NoDiagram::NotCut => t!("parts_list.diagram.not_cut"),
            };
            ui.weak(text);
            return;
        }
    };
    let Some(solved) = solutions.get(inst, ui.ctx()) else {
        computing(ui);
        return;
    };
    let currency = doc.settings().currency.symbol().to_owned();
    let ctx = Ctx { group: &ordered, units, settings: &settings, currency: &currency, lit: None };
    match bins_of(&solved) {
        Ok(bins) => browse(ui, bins.as_ref(), ctx, sort, hovered, actions),
        Err(e) => {
            ui.weak(t!("parts_list.diagram.failed", error = e));
        }
    }
}

/// A solution's bins as the diagram shows them, or why there is none.
fn bins_of(solved: &Solved) -> Result<Box<dyn Bins + '_>, &str> {
    Ok(match solved {
        Solved::Sheets { instance, solution, rows } => Box::new(Sheets {
            stock: &instance.stock,
            items: &instance.items,
            rows,
            laid: solution.bins.iter().map(|s| (s.stock, s.placements())).collect(),
            kept: Some(guillotine::kept_offcuts(instance, solution)),
            unplaced: skraft_packing::unplaced(instance, solution),
            saw: Some(solution.bins.iter().map(|s| s.layout.cuts()).collect()),
            spacing: instance.spacing,
            margin: instance.margin,
        }),
        // Laid freely: no cut tree, so neither cuts nor offcuts (`skraft-packing`'s decision 0003).
        Solved::Rectangle { instance, solution, rows } => Box::new(Sheets {
            stock: &instance.stock,
            items: &instance.items,
            rows,
            laid: solution.bins.iter().map(|s| (s.stock, s.layout.clone())).collect(),
            kept: None,
            saw: None,
            unplaced: skraft_packing::unplaced(instance, solution),
            spacing: instance.spacing,
            margin: instance.margin,
        }),
        Solved::Bars { instance, solution, rows } => {
            Box::new(Bars { instance, solution, rows, kept: linear::kept_offcuts(instance, solution) })
        }
        Solved::Failed(e) => return Err(e),
    })
}

/// The diagram of `group` printed (docs/io/printing.md#cutting-diagrams): its solution
/// computed already, else `Err`. `document`, the document's name in the pages' heading.
#[allow(clippy::too_many_arguments)]
pub fn pdf(
    egui_ctx: &egui::Context,
    editor: &Editor,
    group: &Group,
    solutions: &mut Solutions,
    defaults: &CuttingSettings,
    document: &str,
    page: egui::Vec2,
    colours: bool,
) -> Result<Vec<u8>, String> {
    let doc = editor.document();
    let units = &doc.settings().units;
    let GroupKind::Material { material, dim, .. } = &group.kind else { return Err(t!("parts_list.diagram.not_cut")) };
    let mut ordered = group.clone();
    ordered.rows.sort_by_key(|r| r.number);
    let settings = doc.cutting(*material, *dim).cloned().unwrap_or_else(|| defaults.clone());
    let tolerance = skraft_model::cutlist::tolerance(units);
    let inst = instance(doc, &ordered, &settings, tolerance).map_err(|_| t!("parts_list.diagram.not_cut"))?;
    let solved = solutions.get(inst, egui_ctx).ok_or_else(|| t!("parts_list.diagram.computing"))?;
    let bins = bins_of(&solved).map_err(|e| t!("parts_list.diagram.failed", error = e))?;
    let currency = doc.settings().currency.symbol().to_owned();
    let ctx = Ctx { group: &ordered, units, settings: &settings, currency: &currency, lit: None };
    let heading = print::Heading { title: title(group, units), document: document.to_owned(), date: crate::system::dates::today() };
    print::pdf(egui_ctx, bins.as_ref(), &ctx, &heading, page, colours)
}

/// What a diagram draws with: its group (its rows in their order), the settings it was
/// computed with, and the row hovered in its sheet's parts.
struct Ctx<'a> {
    group: &'a Group,
    units: &'a Units,
    settings: &'a CuttingSettings,
    currency: &'a str,
    /// The component of the row hovered under the sheet shown (the frame before): its pieces lit.
    lit: Option<RowKey>,
}

/// A solution's bins, sheets or bars, as the diagram shows them.
trait Bins {
    /// How many the solution uses.
    fn count(&self) -> usize;
    /// Bin `k`'s stock: its length, its width (none: a bar), whether an offcut of the shelf.
    fn stock(&self, k: usize) -> (i64, Option<i64>, bool);
    /// The items laid on bin `k`, in its order.
    fn items(&self, k: usize) -> Vec<usize>;
    /// Each stock that may be used: its length, its width, whether an offcut, how many there
    /// are (none: as many as needed).
    fn stocks(&self) -> Vec<(i64, Option<i64>, bool, Option<u32>)>;
    /// Which of them bin `k` is.
    fn stock_of(&self, k: usize) -> usize;
    /// The pieces the stock could not hold, item by item, with why (`skraft-packing`'s decision
    /// 0006: a short stock places what it can).
    fn unplaced(&self) -> Vec<Unplaced>;
    /// The parts' share of the stock used; none when none is.
    fn total_efficiency(&self) -> Option<f64>;
    /// The group's row of an item.
    fn row(&self, item: usize) -> usize;
    /// What tells identical bins apart.
    fn signature(&self, k: usize) -> String;
    /// The parts' share of bin `k`'s stock.
    fn efficiency(&self, k: usize) -> f64;
    /// The summary's figures after the stock used: the efficiency, the offcuts kept, the cuts,
    /// the cost.
    fn figures(&self, ctx: &Ctx) -> Vec<(String, String)>;
    /// Bin `k` small, on its ground: its pieces in their colours.
    fn thumb(&self, c: &mut dyn Canvas, look: &Look, frame: &Frame, ctx: &Ctx, k: usize);
    /// Bin `k`'s pieces in its order: where each is drawn, its group's row.
    fn pieces_at(&self, frame: &Frame, k: usize) -> Vec<(egui::Rect, usize)>;
    /// Bin `k`'s cuts as drawn, and whether a guillotine's (its first stage told apart); none
    /// when laid freely.
    fn cuts(&self, k: usize, settings: &CuttingSettings) -> Option<(Vec<Kerf>, bool)>;
    /// The saw's kerf.
    fn spacing(&self) -> i64;
    /// Bin `k` drawn on its ground: what its margins leave, its offcuts kept, its pieces in their
    /// colours (`lit.piece` and the row `ctx.lit` lit), its cuts (`lit.cut` lit).
    fn paint(&self, c: &mut dyn Canvas, look: &Look, frame: &Frame, ctx: &Ctx, k: usize, lit: Lit);
}

/// What is lit on a bin drawn: the piece hovered (its index in the bin), the cut hovered.
#[derive(Clone, Copy, Default)]
struct Lit {
    piece: Option<usize>,
    cut: Option<usize>,
}

/// A cut's rectangle on a bin drawn.
fn kerf_rect(frame: &Frame, c: &Kerf) -> egui::Rect {
    if c.across_x { frame.rect(c.x, c.y, c.thickness, c.length) } else { frame.rect(c.x, c.y, c.length, c.thickness) }
}

/// Bin `set[0]` drawn on the screen (`set`, the identical bins it stands for; `copy`, each
/// piece's occurrence, `copies`): its pieces and cuts hovered — lit, told in their tips, a
/// piece's occurrences marked in the view — and a piece clicked, its part's box.
#[allow(clippy::too_many_arguments)]
fn draw_bin(
    ui: &mut egui::Ui,
    painter: &mut egui::Painter,
    bins: &dyn Bins,
    look: &Look,
    frame: &Frame,
    ctx: &Ctx,
    set: &[usize],
    copy: &[Vec<usize>],
    hovered: &mut Option<Vec<skraft_model::EntityPath>>,
    actions: &mut Vec<Action>,
) {
    let k = set[0];
    let mut lit = Lit::default();
    let pieces: Vec<(egui::Response, usize)> = bins
        .pieces_at(frame, k)
        .into_iter()
        .enumerate()
        .map(|(j, (r, row))| (ui.interact(r, ui.scope_id().with(("diagram_part", k, j)), Sense::click()), row))
        .collect();
    lit.piece = pieces.iter().position(|(r, _)| r.hovered());
    let cuts = bins.cuts(k, ctx.settings);
    // Easy to hover however thin.
    let cut_hovers: Vec<egui::Response> = cuts
        .iter()
        .flat_map(|(kerfs, _)| kerfs.iter().enumerate())
        .map(|(i, c)| ui.interact(draw::at_least(kerf_rect(frame, c), 7.0), ui.scope_id().with(("diagram_cut", k, i)), Sense::hover()))
        .collect();
    lit.cut = cut_hovers.iter().position(egui::Response::hovered);
    bins.paint(painter, look, frame, ctx, k, lit);
    for (j, (response, row)) in pieces.into_iter().enumerate() {
        let row = &ctx.group.rows[row];
        let response = response.on_hover_text(format!("{} · {}", row.letter(), row.name));
        // Hovered: its occurrence marked in the view, on each identical bin.
        if response.hovered() {
            *hovered = Some(set.iter().filter_map(|s| row.paths.get(copy[*s][j]).cloned()).collect());
        }
        if response.clicked() {
            actions.push(Action::EditComponent(row.component));
        }
    }
    if let (Some((kerfs, firsts)), Some(i)) = (&cuts, lit.cut) {
        let c = &kerfs[i];
        let title = match c.stage {
            0 => t!("parts_list.diagram.cut_trim"),
            _ if !firsts => t!("parts_list.diagram.cut"),
            1 => t!("parts_list.diagram.cut_first"),
            s => t!("parts_list.diagram.cut_stage", stage = s),
        };
        // From the origin: the solver's own corner, the diagram mirrored to it.
        let units = ctx.units;
        let at = if c.across_x { c.x } else { c.y };
        let mut more = format!("{} : {}", t!("parts_list.diagram.cut_at"), units.format(mm(at)));
        if c.length > 0 {
            more += &format!("\n{} : {}", t!("parts_list.diagram.cut_length"), units.format(mm(c.length)));
        }
        more += &format!("\n{} : {}", t!("parts_list.diagram.cut_kerf"), units.format(mm(bins.spacing())));
        cut_hovers[i].clone().tip_more(&title, &more);
    }
}

/// A bin's cuts drawn, `lit` lit, the first ones when `highlight` (`firsts`: a guillotine's).
fn paint_kerfs(c: &mut dyn Canvas, look: &Look, frame: &Frame, kerfs: &[Kerf], firsts: bool, highlight: bool, lit: Option<usize>) {
    for (i, k) in kerfs.iter().enumerate() {
        let on = lit == Some(i) || (highlight && firsts && k.stage == 1);
        draw::kerf(c, look, kerf_rect(frame, k), on.then(|| draw::kerf_color(look, k, firsts)));
    }
}

/// The thumbnails' column, and under it the card too narrow for it: they go to a strip.
const COLUMN: f32 = 112.0;
const NARROW: f32 = 480.0;
/// A thumbnail's picture's width for the longest stock, its margin within its tile, a bar's
/// height in it (points).
const THUMB: f32 = 96.0;
const THUMB_PAD: f32 = 5.0;
const THUMB_BAR: f32 = 8.0;
/// The highest a thumbnail's picture goes: a sheet higher than long kept small.
const THUMB_HIGH: f32 = 120.0;
/// The room around the tables of the large column, on top and on the sides (points).
const TABLE_PAD: f32 = 4.0;
/// The room between the thumbnails and the sheet shown.
const SPLIT: f32 = 12.0;

/// A bin's name: « Panneau 2440 x 1220 », « Barre 2500 », « Chute … ».
fn bin_name((length, width, offcut): (i64, Option<i64>, bool), units: &Units) -> String {
    let what = match (offcut, width) {
        (true, _) => t!("parts_list.diagram.offcut"),
        (false, Some(_)) => t!("parts_list.diagram.sheet"),
        (false, None) => t!("parts_list.diagram.bar"),
    };
    match width {
        Some(w) => format!("{what} {} x {}", units.format(mm(length)), units.format(mm(w))),
        None => format!("{what} {}", units.format(mm(length))),
    }
}

/// A share as a percentage, `decimals` after the point.
fn percent(share: f64, decimals: usize) -> String {
    format!("{} %", skraft_i18n::number(&format!("{:.*}", decimals, share * 100.0)))
}

/// The diagram (docs/ui/parts-list.md#a-groups-cutting-diagram): its summary's tile, then the
/// bins' thumbnails, identical ones once, in a column (a strip when the card is narrow) beside
/// what is chosen, large: the summary, or a bin drawn, its parts listed under it; all the bins
/// at one scale.
fn browse(
    ui: &mut egui::Ui,
    bins: &dyn Bins,
    mut ctx: Ctx,
    sort: &mut Sort,
    hovered: &mut Option<Vec<skraft_model::EntityPath>>,
    actions: &mut Vec<Action>,
) {
    let sets = alike((0..bins.count()).map(|k| bins.signature(k)));
    let copy = copies((0..bins.count()).map(|k| bins.items(k).into_iter()));
    // What is chosen, per group, kept while the diagram is computed again: 0 the summary, then
    // the bins; the summary when there are fewer.
    let id = egui::Id::unique(("parts_list_diagram_bin", title(ctx.group, ctx.units)));
    let lit_id = id.with("lit");
    let mut chosen = ui.data(|d| d.get_temp::<usize>(id)).unwrap_or(0);
    if chosen > sets.len() {
        chosen = 0;
    }
    ctx.lit = ui.data(|d| d.get_temp::<Option<RowKey>>(lit_id)).flatten();
    let whole = ui.available_rect_before_wrap();
    // The arrows go from one to the next while the pointer is over the diagram, nothing typed.
    let mut moved = false;
    if ui.rect_contains_pointer(whole) && ui.memory(|m| m.focused().is_none()) {
        let none = egui::Modifiers::NONE;
        let (back, on) = ui.input_mut(|i| {
            let back = i.consume_key(none, egui::Key::ArrowUp) | i.consume_key(none, egui::Key::ArrowLeft);
            let on = i.consume_key(none, egui::Key::ArrowDown) | i.consume_key(none, egui::Key::ArrowRight);
            (back, on)
        });
        let was = chosen;
        if back {
            chosen = chosen.saturating_sub(1);
        }
        if on {
            chosen = (chosen + 1).min(sets.len());
        }
        moved = chosen != was;
    }
    let look = Look::of(ui);
    let summary = Summary::of(bins, &ctx);
    // One scale for every bin, the thumbnails' and the large one's: their proportions kept
    // from one to the next, the longest across, the widest (a sheet higher than long too) at
    // most as high as given.
    let longest = (0..bins.count()).map(|k| bins.stock(k).0).max().unwrap_or(1).max(1);
    let widest = (0..bins.count()).filter_map(|k| bins.stock(k).1).max();
    let scale_for = |across: f32, high: f32| {
        let fit = across / mm(longest) as f32;
        widest.map_or(fit, |w| fit.min(high / mm(w) as f32))
    };
    let scale = scale_for(THUMB, THUMB_HIGH);
    let inner = crate::kit::style::card_scroll_bar(ui);
    let mut thumbs = |ui: &mut egui::Ui| {
        let r = summary_tile(ui, &summary, &look, chosen == 0);
        if r.clicked() {
            chosen = 0;
        }
        if moved && chosen == 0 {
            r.scroll_to_me(None);
        }
        for (i, set) in sets.iter().enumerate() {
            let r = thumb(ui, bins, &ctx, &look, i, set, scale, chosen == i + 1);
            if r.clicked() {
                chosen = i + 1;
            }
            if moved && chosen == i + 1 {
                r.scroll_to_me(None);
            }
        }
    };
    let strip = whole.width() < NARROW;
    let detail_rect = if strip {
        // The thumbnails in a strip on top, the sheet across the whole width.
        let source = crate::kit::touch::scroll(ui.ctx());
        egui::ScrollArea::horizontal().id_salt("parts_list_diagram_bins").scroll_source(source).show(ui, |ui| {
            ui.spacing_mut().scroll = inner;
            ui.horizontal_top(|ui| thumbs(ui));
        });
        ui.add_space(4.0);
        let r = ui.available_rect_before_wrap();
        ui.painter().hline(r.x_range(), r.top(), ui.visuals().widgets.noninteractive.bg_stroke);
        r.with_min_y(r.top() + 6.0)
    } else {
        let column = egui::Rect::from_min_size(whole.min, vec2(COLUMN, whole.height()));
        let mut left = ui.new_child(egui::UiBuilder::new().max_rect(column).layout(egui::Layout::top_down(egui::Align::Min)));
        left.spacing_mut().scroll = inner;
        let area = egui::ScrollArea::vertical().id_salt("parts_list_diagram_bins").auto_shrink(false);
        area.scroll_source(crate::kit::touch::scroll(ui.ctx())).show(&mut left, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            thumbs(ui)
        });
        let x = column.right() + SPLIT / 2.0;
        ui.painter().vline(x, whole.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
        whole.with_min_x(column.right() + SPLIT)
    };
    ui.advance_cursor_after_rect(whole);
    ui.data_mut(|d| d.insert_temp(id, chosen));
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(detail_rect).layout(egui::Layout::top_down(egui::Align::Min)));
    // Across the column, the widest seen whole with its name under it.
    let side = draw::STOCK_DIMS;
    let large = scale_for((detail_rect.width() - 2.0 * side).max(100.0), (detail_rect.height() - 48.0 - side).max(120.0));
    // Under a finger both ways, the pieces' block as wide as its columns (docs/ui/touch.md#lists).
    let finger = crate::kit::touch::finger(ui.ctx());
    let area = if finger { egui::ScrollArea::both() } else { egui::ScrollArea::vertical() };
    let lit = area
        .id_salt(("parts_list_diagram", chosen))
        .auto_shrink(false)
        .scroll_source(crate::kit::touch::scroll(ui.ctx()))
        .show(&mut right, |ui| match chosen {
            0 => {
                summary.show(ui, &ctx);
                None
            }
            i => detail(ui, bins, &ctx, &look, &sets[i - 1], &copy, large, sort, hovered, actions),
        })
        .inner;
    ui.data_mut(|d| d.insert_temp(lit_id, lit));
}

/// The diagram's summary, as OpenCutList's: the stock, each format or offcut available, how
/// many used and left; the figures; the parts the stock could not hold.
struct Summary {
    /// Each stock's name, how many there are (none: as many as needed), how many used.
    stock: Vec<(String, Option<u32>, usize)>,
    figures: Vec<(String, String)>,
    /// The parts' efficiency, and how many bins.
    efficiency: Option<f64>,
    bins: usize,
    sheets: bool,
    /// Each part not placed, its row, how many and why.
    unplaced: Vec<(usize, usize, Reason)>,
}

impl Summary {
    fn of(bins: &dyn Bins, ctx: &Ctx) -> Summary {
        let mut used = vec![0usize; bins.stocks().len()];
        for k in 0..bins.count() {
            used[bins.stock_of(k)] += 1;
        }
        let stock = bins
            .stocks()
            .into_iter()
            .zip(used)
            .map(|((l, w, offcut, copies), n)| (bin_name((l, w, offcut), ctx.units), copies, n))
            .collect();
        // The solvers' pieces left out, by row and reason (a row's items may be several).
        let mut unplaced: Vec<(usize, usize, Reason)> = Vec::new();
        for u in bins.unplaced() {
            let row = bins.row(u.item);
            match unplaced.iter_mut().find(|(r, _, why)| *r == row && *why == u.reason) {
                Some((_, m, _)) => *m += u.copies as usize,
                None => unplaced.push((row, u.copies as usize, u.reason)),
            }
        }
        Summary {
            stock,
            figures: bins.figures(ctx),
            efficiency: bins.total_efficiency(),
            bins: bins.count(),
            sheets: bins.stocks().first().is_some_and(|s| s.1.is_some()),
            unplaced,
        }
    }

    /// In the large column: its blocks, the stock, the figures, the parts not placed.
    fn show(&self, ui: &mut egui::Ui, ctx: &Ctx) {
        let margin = egui::Margin::symmetric(TABLE_PAD as i8, 0);
        let bold = |ui: &egui::Ui, text: String| {
            let size = egui::TextStyle::Body.resolve(ui.style()).size;
            egui::RichText::new(text).font(crate::kit::style::semibold(size))
        };
        egui::Frame::NONE.inner_margin(margin).show(ui, |ui| {
            ui.add_space(TABLE_PAD);
            let r = crate::kit::widgets::band_block(
                ui,
                None,
                crate::kit::widgets::BlockLook::Plain,
                |ui| {
                    ui.label(bold(ui, t!("parts_list.diagram.stock")));
                },
                |ui| {
                    let headers = [
                        t!("parts_list.diagram.format"),
                        t!("parts_list.diagram.available"),
                        t!("parts_list.diagram.used"),
                        t!("parts_list.diagram.left"),
                    ];
                    let count = |c: Option<u32>, f: &dyn Fn(u32) -> String| c.map_or_else(|| "—".to_owned(), f);
                    let rows: Vec<Vec<Cell>> = self
                        .stock
                        .iter()
                        .map(|(name, copies, used)| {
                            let weak = *used == 0;
                            vec![
                                Cell { text: name.clone(), weak },
                                Cell { text: count(*copies, &|c| c.to_string()), weak },
                                Cell { text: used.to_string(), weak },
                                Cell { text: count(*copies, &|c| (c as usize).saturating_sub(*used).to_string()), weak },
                            ]
                        })
                        .collect();
                    super::table::text_table(ui, "parts_list_diagram_stock", ctx.units, &headers, &rows);
                },
            );
            crate::kit::handles::publish(|| "parts_list_diagram_stock".to_owned(), r.rect);
            ui.add_space(10.0);
            let r = crate::kit::widgets::band_block(
                ui,
                None,
                crate::kit::widgets::BlockLook::Plain,
                |ui| {
                    ui.label(bold(ui, t!("parts_list.diagram.result")));
                },
                |ui| {
                    let rows: Vec<Vec<Cell>> = self
                        .figures
                        .iter()
                        .map(|(label, value)| vec![Cell { text: label.clone(), weak: true }, Cell { text: value.clone(), weak: false }])
                        .collect();
                    super::table::text_table(ui, "parts_list_diagram_figures", ctx.units, &[String::new(), String::new()], &rows);
                },
            );
            crate::kit::handles::publish(|| "parts_list_diagram_figures".to_owned(), r.rect);
            if !self.unplaced.is_empty() {
                ui.add_space(10.0);
                let error = ui.visuals().error_fg_color;
                crate::kit::widgets::band_block(
                    ui,
                    Some(error),
                    crate::kit::widgets::BlockLook::Plain,
                    |ui| {
                        ui.label(bold(ui, t!("parts_list.diagram.unplaced")).color(error));
                    },
                    |ui| {
                        let headers = [t!("parts_list.column.name"), t!("parts_list.column.quantity"), t!("parts_list.diagram.reason")];
                        let rows: Vec<Vec<Cell>> = self
                            .unplaced
                            .iter()
                            .map(|(row, n, reason)| {
                                let row = &ctx.group.rows[*row];
                                let name = format!("{} · {}", row.letter(), row.name);
                                let why = match reason {
                                    Reason::TooLarge => t!("parts_list.diagram.too_large"),
                                    Reason::OutOfStock => t!("parts_list.diagram.out_of_stock"),
                                };
                                vec![
                                    Cell { text: name, weak: false },
                                    Cell { text: n.to_string(), weak: false },
                                    Cell { text: why, weak: true },
                                ]
                            })
                            .collect();
                        super::table::text_table(ui, "parts_list_diagram_unplaced", ctx.units, &headers, &rows);
                    },
                );
            }
        });
    }
}

/// The summary's tile, heading the thumbnails: the efficiency, how many bins, « Récapitulatif »
/// under it (in the error's colour when parts could not be placed).
fn summary_tile(ui: &mut egui::Ui, summary: &Summary, look: &Look, chosen: bool) -> egui::Response {
    let small = egui::TextStyle::Small.resolve(ui.style());
    let tile = vec2(THUMB + 2.0 * THUMB_PAD, 52.0);
    let (rect, response) = ui.allocate_exact_size(tile + vec2(0.0, small.size + 4.0), Sense::click());
    let tile = egui::Rect::from_min_size(rect.min, tile);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let big = crate::kit::style::semibold(18.0);
        let efficiency = summary.efficiency.map_or_else(|| "—".to_owned(), |e| percent(e, 1));
        painter.text(tile.center() - vec2(0.0, 8.0), egui::Align2::CENTER_CENTER, efficiency, big, look.strong);
        let count = if summary.sheets {
            skraft_i18n::tp!("parts_list.diagram.sheets", summary.bins)
        } else {
            skraft_i18n::tp!("parts_list.diagram.bars", summary.bins)
        };
        painter.text(tile.center() + vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, count, small.clone(), look.weak);
        crate::kit::widgets::tile_outline(ui, tile, chosen, response.hovered());
        let ink = if !summary.unplaced.is_empty() {
            look.error
        } else if chosen {
            look.strong
        } else {
            look.weak
        };
        let at = egui::pos2(tile.center().x, tile.bottom() + 2.0);
        ui.painter().text(at, egui::Align2::CENTER_TOP, t!("parts_list.summary"), small, ink);
    }
    crate::kit::handles::publish(|| "parts_list_diagram_summary".to_owned(), tile);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The `i`-th thumbnail, of the bins `set` (identical ones, their count on its corner), at
/// `scale` (one for all: their sizes compare), its number and efficiency under it.
#[allow(clippy::too_many_arguments)]
fn thumb(ui: &mut egui::Ui, bins: &dyn Bins, ctx: &Ctx, look: &Look, i: usize, set: &[usize], scale: f32, chosen: bool) -> egui::Response {
    let k = set[0];
    let stock = bins.stock(k);
    let (length, width, _) = stock;
    let picture = vec2(mm(length) as f32 * scale, width.map_or(THUMB_BAR, |w| mm(w) as f32 * scale));
    let tile = vec2(THUMB + 2.0 * THUMB_PAD, picture.y.max(THUMB_BAR) + 2.0 * THUMB_PAD);
    let small = egui::TextStyle::Small.resolve(ui.style());
    let caption = small.size + 4.0;
    let (rect, response) = ui.allocate_exact_size(tile + vec2(0.0, caption), Sense::click());
    let tile = egui::Rect::from_min_size(rect.min, tile);
    if ui.is_rect_visible(rect) {
        let r = egui::Rect::from_center_size(tile.center(), picture);
        let mut painter = ui.painter_at(tile);
        painter.rect_filled(r, 0.0, look.ground);
        let frame = Frame { rect: r, scale, length, width, origin: ctx.settings.origin };
        bins.thumb(&mut painter, look, &frame, ctx, k);
        painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, look.weak), egui::StrokeKind::Outside);
        crate::kit::widgets::tile_outline(ui, tile, chosen, response.hovered());
        if set.len() > 1 {
            crate::kit::widgets::count_badge(ui, tile, set.len() as u64, look.weak);
        }
        let text = format!("{} · {}", i + 1, percent(bins.efficiency(k), 0));
        let ink = if chosen { look.strong } else { look.weak };
        let at = egui::pos2(tile.center().x, tile.bottom() + 2.0);
        ui.painter().text(at, egui::Align2::CENTER_TOP, text, small, ink);
    }
    crate::kit::handles::publish(|| format!("parts_list_diagram_bin:{i}"), tile);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(bin_name(stock, ctx.units))
}

/// The bins `set` chosen, drawn large at `scale` (the diagram's), centred across the column,
/// its name, count and efficiency under it, its parts listed under them. The component of the row hovered there.
#[allow(clippy::too_many_arguments)]
fn detail(
    ui: &mut egui::Ui,
    bins: &dyn Bins,
    ctx: &Ctx,
    look: &Look,
    set: &[usize],
    copy: &[Vec<usize>],
    scale: f32,
    sort: &mut Sort,
    hovered: &mut Option<Vec<skraft_model::EntityPath>>,
    actions: &mut Vec<Action>,
) -> Option<RowKey> {
    let k = set[0];
    let stock = bins.stock(k);
    let (length, width, _) = stock;
    let size = vec2(mm(length) as f32 * scale, width.map_or(BAR, |w| mm(w) as f32 * scale));
    let under = if width.is_none() { BAR_DIMS } else { 0.0 };
    // Across the column, centred, its size outside it on the origin's sides: the same room on
    // both sides, the parts' table and the caption within it too.
    let side = draw::STOCK_DIMS;
    let below = width.is_some() && ctx.settings.origin.bottom();
    let (above, beneath) = if below { (4.0, side) } else { (side, 4.0) };
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), above + size.y + under + beneath), Sense::hover());
    let rect = egui::Rect::from_min_size(egui::pos2(row.center().x - size.x / 2.0, row.top() + above), size);
    let frame = Frame { rect, scale, length, width, origin: ctx.settings.origin };
    let mut painter = ui.painter_at(row);
    painter.rect_filled(rect, 0.0, look.ground);
    painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.0, look.ink), egui::StrokeKind::Outside);
    draw_bin(ui, &mut painter, bins, look, &frame, ctx, set, copy, hovered, actions);
    draw::origin_mark(&mut painter, look, &frame);
    let width_text = width.map(|w| dim(ctx.units, w));
    draw::stock_size(&mut painter, look, &frame, &dim(ctx.units, length), width_text.as_deref());
    let area = rect;
    crate::kit::handles::publish(|| "parts_list_diagram_shown".to_owned(), area);
    // Under it, across the column: its name and count at the left, its efficiency at the right;
    // one under the other when both do not fit.
    let n = set.len();
    let name = bin_name(stock, ctx.units);
    let name = if n > 1 { format!("{name} · × {n}") } else { name };
    let efficiency = format!("{} {}", t!("parts_list.diagram.efficiency"), percent(bins.efficiency(k), 1));
    let body = egui::TextStyle::Body.resolve(ui.style());
    let strong = crate::kit::style::semibold(body.size);
    let name_job = ui.painter().layout_no_wrap(name.clone(), strong.clone(), look.strong);
    let efficiency_job = ui.painter().layout_no_wrap(efficiency.clone(), body, look.weak);
    let room = ui.available_width() - 2.0 * side;
    let name = egui::Label::new(egui::RichText::new(name).font(strong)).selectable(false).truncate();
    let efficiency = egui::Label::new(egui::RichText::new(efficiency).weak()).selectable(false);
    if name_job.size().x + efficiency_job.size().x + 16.0 <= room {
        ui.horizontal(|ui| {
            ui.add_space(side);
            ui.add(name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(side);
                ui.add(efficiency);
            });
        });
    } else {
        ui.horizontal(|ui| {
            ui.add_space(side);
            ui.add(name);
        });
        ui.horizontal(|ui| {
            ui.add_space(side);
            ui.add(efficiency);
        });
    }
    ui.add_space(12.0);
    let margin = egui::Margin::symmetric(TABLE_PAD as i8, 0);
    egui::Frame::NONE.inner_margin(margin).show(ui, |ui| pieces(ui, bins, ctx, set, copy, sort, hovered, actions)).inner
}

/// The parts of the bins `set`, a row per part, its quantity on one of them; hovered, its pieces
/// on them all marked in the view. The component of the row hovered.
#[allow(clippy::too_many_arguments)]
fn pieces(
    ui: &mut egui::Ui,
    bins: &dyn Bins,
    ctx: &Ctx,
    set: &[usize],
    copy: &[Vec<usize>],
    sort: &mut Sort,
    hovered: &mut Option<Vec<skraft_model::EntityPath>>,
    actions: &mut Vec<Action>,
) -> Option<RowKey> {
    let (mut group, marks) = bin_group(bins, ctx, set, copy);
    super::table::sort(&mut group.rows, *sort);
    let marks = |r: &Row| marks.iter().find(|(k, _)| *k == r.key()).map(|(_, m)| m.clone()).unwrap_or_default();
    super::table::pieces_block(ui, &group, &t!("parts_list.diagram.pieces"), ctx.units, sort, &marks, hovered, actions)
}

/// The parts of the bins `set` as a group of their own, a row per part, its quantity on one of
/// them; and each row's pieces on them all.
#[allow(clippy::type_complexity)]
fn bin_group(bins: &dyn Bins, ctx: &Ctx, set: &[usize], copy: &[Vec<usize>]) -> (Group, Vec<(RowKey, Vec<skraft_model::EntityPath>)>) {
    let k = set[0];
    let mut group = ctx.group.clone();
    group.rows.clear();
    let mut marks: Vec<(RowKey, Vec<skraft_model::EntityPath>)> = Vec::new();
    for (j, item) in bins.items(k).into_iter().enumerate() {
        let row = &ctx.group.rows[bins.row(item)];
        let i = match group.rows.iter().position(|r| r.key() == row.key()) {
            Some(i) => i,
            None => {
                group.rows.push(Row { paths: Vec::new(), ..row.clone() });
                marks.push((row.key(), Vec::new()));
                group.rows.len() - 1
            }
        };
        if let Some(p) = row.paths.get(copy[k][j]) {
            group.rows[i].paths.push(p.clone());
        }
        marks[i].1.extend(set.iter().filter_map(|s| row.paths.get(copy[*s][j]).cloned()));
    }
    (group, marks)
}

/// « Calcul du calepinage » and its spinner, in the middle of the face.
fn computing(ui: &mut egui::Ui) {
    let text = t!("parts_list.diagram.computing");
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui.painter().layout_no_wrap(text.clone(), font, egui::Color32::WHITE).size().x;
    let spinner = ui.spacing().interact_size.y;
    let area = ui.available_rect_before_wrap();
    let size = vec2(spinner + ui.spacing().item_spacing.x + width, spinner);
    let rect = egui::Rect::from_center_size(area.center(), size);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.spinner();
        ui.weak(text);
    });
    ui.allocate_rect(area, Sense::hover());
}

/// A dimension on a diagram: its value without the « ~ » of a rounded one (OpenCutList's).
fn dim(units: &Units, x: i64) -> String {
    units.format(mm(x)).trim_start_matches('~').trim().to_owned()
}

/// The sheets or bars alike, by their signature: each kind's indices, in the diagram's order.
fn alike(signatures: impl Iterator<Item = String>) -> Vec<Vec<usize>> {
    let mut seen: Vec<(String, Vec<usize>)> = Vec::new();
    for (k, sig) in signatures.enumerate() {
        match seen.iter_mut().find(|(g, _)| *g == sig) {
            Some((_, ks)) => ks.push(k),
            None => seen.push((sig, vec![k])),
        }
    }
    seen.into_iter().map(|(_, ks)| ks).collect()
}

/// Which copy of its item each piece is, sheet by sheet (or bar by bar) in the diagram's order:
/// the n-th piece of an item laid is its row's n-th occurrence, as OpenCutList numbers its
/// instances (`position_in_batch`). The copies of an item are alike, the solver never tells
/// them apart: dealt in order, a piece of the diagram is one occurrence of the model.
fn copies<I: Iterator<Item = usize>>(stocks: impl Iterator<Item = I>) -> Vec<Vec<usize>> {
    let mut next: FastMap<usize, usize> = FastMap::default();
    stocks
        .map(|items| {
            items
                .map(|item| {
                    let n = next.entry(item).or_insert(0);
                    *n += 1;
                    *n - 1
                })
                .collect()
        })
        .collect()
}

/// The solution's cost when every stock used has a price: hundredths of the currency.
fn money(cents: i64, currency: &str) -> String {
    format!("{} {currency}", skraft_i18n::number(&format!("{:.2}", cents as f64 / 100.0)))
}

/// Sheets laid, by a guillotine solution or freely: each its stock and its pieces; the offcuts
/// kept and each sheet's cuts, when the solution knows them.
struct Sheets<'a> {
    stock: &'a [SheetStock],
    items: &'a [RectItem],
    /// The group's row of each item.
    rows: &'a [usize],
    laid: Vec<(usize, Vec<Placement>)>,
    kept: Option<Vec<Offcut>>,
    saw: Option<Vec<Vec<SawCut>>>,
    unplaced: Vec<Unplaced>,
    spacing: i64,
    margin: i64,
}

impl Sheets<'_> {
    /// Sheet `k`'s cuts as drawn: the origin's trims, the tree's cuts.
    fn kerfs(&self, k: usize, settings: &CuttingSettings) -> Option<Vec<Kerf>> {
        let saw = self.saw.as_ref()?;
        let stock = &self.stock[self.laid[k].0];
        Some(draw::sheet_kerfs(&saw[k], stock.length, stock.width, self.margin, self.spacing, settings.guillotine.first_cuts))
    }
}

/// An area in mm².
fn area(l: i64, w: i64) -> f64 {
    mm(l) * mm(w)
}

impl Bins for Sheets<'_> {
    fn count(&self) -> usize {
        self.laid.len()
    }

    fn stock(&self, k: usize) -> (i64, Option<i64>, bool) {
        let s = &self.stock[self.laid[k].0];
        (s.length, Some(s.width), s.offcut)
    }

    fn items(&self, k: usize) -> Vec<usize> {
        self.laid[k].1.iter().map(|p| p.item).collect()
    }

    fn stocks(&self) -> Vec<(i64, Option<i64>, bool, Option<u32>)> {
        self.stock.iter().map(|s| (s.length, Some(s.width), s.offcut, s.copies)).collect()
    }

    fn stock_of(&self, k: usize) -> usize {
        self.laid[k].0
    }

    fn unplaced(&self) -> Vec<Unplaced> {
        self.unplaced.clone()
    }

    fn total_efficiency(&self) -> Option<f64> {
        let stock: f64 = self.laid.iter().map(|(s, _)| area(self.stock[*s].length, self.stock[*s].width)).sum();
        let parts: f64 = self.laid.iter().flat_map(|(_, p)| p).map(|p| area(self.items[p.item].length, self.items[p.item].width)).sum();
        (stock > 0.0).then(|| parts / stock)
    }

    fn row(&self, item: usize) -> usize {
        self.rows[item]
    }

    fn signature(&self, k: usize) -> String {
        let (s, placements) = &self.laid[k];
        format!("{s}:{placements:?}")
    }

    fn efficiency(&self, k: usize) -> f64 {
        let (s, placements) = &self.laid[k];
        let parts: f64 = placements.iter().map(|p| area(self.items[p.item].length, self.items[p.item].width)).sum();
        parts / area(self.stock[*s].length, self.stock[*s].width).max(1.0)
    }

    fn figures(&self, ctx: &Ctx) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let stock_area: f64 = self.laid.iter().map(|(s, _)| area(self.stock[*s].length, self.stock[*s].width)).sum();
        let parts_area: f64 =
            self.laid.iter().flat_map(|(_, p)| p).map(|p| area(self.items[p.item].length, self.items[p.item].width)).sum();
        if stock_area > 0.0 {
            out.push((t!("parts_list.diagram.efficiency"), percent(parts_area / stock_area, 1)));
        }
        if let Some(kept) = &self.kept {
            let kept_area: f64 = kept.iter().map(|o| area(o.length, o.width)).sum::<f64>() / 1e6;
            out.push((t!("parts_list.diagram.kept"), format!("{} · {} m²", kept.len(), skraft_i18n::number(&format!("{kept_area:.2}")))));
        }
        // Counted as drawn: the origin's trims, the tree's cuts.
        if self.saw.is_some() {
            let kerfs: Vec<Kerf> = (0..self.count()).flat_map(|k| self.kerfs(k, ctx.settings).unwrap_or_default()).collect();
            let metres = kerfs.iter().map(|c| mm(c.length)).sum::<f64>() / 1000.0;
            out.push((t!("parts_list.diagram.cuts"), format!("{} · {} m", kerfs.len(), skraft_i18n::number(&format!("{metres:.2}")))));
        }
        // An offcut of the shelf is free; a format without a price, no cost at all.
        let cost: Option<i64> = self.laid.iter().map(|(s, _)| if self.stock[*s].offcut { Some(0) } else { self.stock[*s].cost }).sum();
        if let Some(c) = cost {
            out.push((t!("parts_list.diagram.cost"), money(c, ctx.currency)));
        }
        out
    }

    fn thumb(&self, c: &mut dyn Canvas, look: &Look, frame: &Frame, ctx: &Ctx, k: usize) {
        for p in &self.laid[k].1 {
            let (l, w) = self.items[p.item].size(p.turned);
            let (fill, outline) = look.part(ctx.group.rows[self.rows[p.item]].number);
            c.rect(frame.rect(p.x, p.y, l, w).shrink(0.25), fill, egui::Stroke::new(0.5, outline));
        }
    }

    fn pieces_at(&self, frame: &Frame, k: usize) -> Vec<(egui::Rect, usize)> {
        let at = |p: &Placement| {
            let (l, w) = self.items[p.item].size(p.turned);
            (frame.rect(p.x, p.y, l, w), self.rows[p.item])
        };
        self.laid[k].1.iter().map(at).collect()
    }

    fn cuts(&self, k: usize, settings: &CuttingSettings) -> Option<(Vec<Kerf>, bool)> {
        self.kerfs(k, settings).map(|kerfs| (kerfs, true))
    }

    fn spacing(&self) -> i64 {
        self.spacing
    }

    fn paint(&self, c: &mut dyn Canvas, look: &Look, frame: &Frame, ctx: &Ctx, k: usize, lit: Lit) {
        let units = ctx.units;
        let origin = ctx.settings.origin;
        let cut = ctx.group.cut.unwrap_or([0.0, 0.0]);
        draw::trim_frame(c, look, frame, self.margin);
        // The kept offcuts, hatched, their sizes.
        for o in self.kept.iter().flatten().filter(|o| o.sheet == k) {
            let r = frame.rect(o.x, o.y, o.length, o.width);
            draw::hatch(c, r, look.weak);
            let (l, w) = (dim(units, o.length), dim(units, o.width));
            draw::dimensions(c, look, r, [(&l, false), (&w, false)], None, look.weak, origin);
        }
        // The parts in their letter's colour, their letter, their cutting dimensions.
        for (j, p) in self.laid[k].1.iter().enumerate() {
            let (l, w) = self.items[p.item].size(p.turned);
            let r = frame.rect(p.x, p.y, l, w);
            let row = &ctx.group.rows[self.rows[p.item]];
            let (fill, outline) = look.part(row.number);
            let fill = if lit.piece == Some(j) || ctx.lit == Some(row.key()) { look.hover } else { fill };
            c.rect(r.shrink(0.5), fill, egui::Stroke::new(1.0, outline));
            let at = draw::label(c, look, r, &row.letter());
            // Along the screen's x, its length, or its width when turned.
            let (x_cut, y_cut) = if p.turned { (cut[1] != 0.0, cut[0] != 0.0) } else { (cut[0] != 0.0, cut[1] != 0.0) };
            let (x_text, y_text) = (dim(units, l), dim(units, w));
            draw::dimensions(c, look, r, [(&x_text, x_cut), (&y_text, y_cut)], Some(at), look.ink, origin);
            if p.turned {
                draw::turned(c, look, r, origin);
            }
        }
        // The saw's cuts, over the parts: a guillotine solution's.
        if let Some(kerfs) = self.kerfs(k, ctx.settings) {
            paint_kerfs(c, look, frame, &kerfs, true, ctx.settings.guillotine.highlight_first_cuts, lit.cut);
        }
    }
}

/// A bar's height on the diagram, and the band under it for its pieces' lengths (points).
const BAR: f32 = 26.0;
const BAR_DIMS: f32 = 14.0;

/// Bars cut: each its stock and its pieces, the offcuts kept.
struct Bars<'a> {
    instance: &'a skraft_packing::Instance<Linear>,
    solution: &'a Solution<Linear>,
    /// The group's row of each item.
    rows: &'a [usize],
    kept: Vec<linear::Offcut>,
}

impl Bars<'_> {
    /// Bar `k`'s cuts as drawn: the origin's trim, a cut past each piece short of the far margin.
    fn kerfs(&self, k: usize) -> Vec<Kerf> {
        let b = &self.solution.bins[k];
        let pieces: Vec<(i64, i64)> = b.layout.iter().map(|p| (p.offset, self.instance.items[p.item].length)).collect();
        draw::bar_kerfs(&pieces, self.instance.stock[b.stock].length, self.instance.margin, self.instance.spacing)
    }
}

impl Bins for Bars<'_> {
    fn count(&self) -> usize {
        self.solution.bins.len()
    }

    fn stock(&self, k: usize) -> (i64, Option<i64>, bool) {
        let s = &self.instance.stock[self.solution.bins[k].stock];
        (s.length, None, s.offcut)
    }

    fn items(&self, k: usize) -> Vec<usize> {
        self.solution.bins[k].layout.iter().map(|p| p.item).collect()
    }

    fn stocks(&self) -> Vec<(i64, Option<i64>, bool, Option<u32>)> {
        self.instance.stock.iter().map(|s| (s.length, None, s.offcut, s.copies)).collect()
    }

    fn stock_of(&self, k: usize) -> usize {
        self.solution.bins[k].stock
    }

    fn unplaced(&self) -> Vec<Unplaced> {
        skraft_packing::unplaced(self.instance, self.solution)
    }

    fn total_efficiency(&self) -> Option<f64> {
        let bins = &self.solution.bins;
        let stock: i64 = bins.iter().map(|b| self.instance.stock[b.stock].length).sum();
        let parts: i64 = bins.iter().flat_map(|b| &b.layout).map(|p| self.instance.items[p.item].length).sum();
        (stock > 0).then(|| parts as f64 / stock as f64)
    }

    fn row(&self, item: usize) -> usize {
        self.rows[item]
    }

    fn signature(&self, k: usize) -> String {
        let b = &self.solution.bins[k];
        format!("{}:{:?}", b.stock, b.layout.iter().map(|p| (p.item, p.offset)).collect::<Vec<_>>())
    }

    fn efficiency(&self, k: usize) -> f64 {
        let b = &self.solution.bins[k];
        let parts: i64 = b.layout.iter().map(|p| self.instance.items[p.item].length).sum();
        parts as f64 / self.instance.stock[b.stock].length.max(1) as f64
    }

    fn figures(&self, ctx: &Ctx) -> Vec<(String, String)> {
        let (instance, solution) = (self.instance, self.solution);
        let mut out = Vec::new();
        let stock_length: f64 = solution.bins.iter().map(|b| mm(instance.stock[b.stock].length)).sum();
        let parts_length: f64 = solution.bins.iter().flat_map(|b| &b.layout).map(|p| mm(instance.items[p.item].length)).sum();
        if stock_length > 0.0 {
            out.push((t!("parts_list.diagram.efficiency"), percent(parts_length / stock_length, 1)));
        }
        let kept_length: f64 = self.kept.iter().map(|o| mm(o.length)).sum::<f64>() / 1000.0;
        out.push((t!("parts_list.diagram.kept"), format!("{} · {} m", self.kept.len(), skraft_i18n::number(&format!("{kept_length:.2}")))));
        let cuts: usize = (0..self.count()).map(|k| self.kerfs(k).len()).sum();
        out.push((t!("parts_list.diagram.cuts"), cuts.to_string()));
        let cost: Option<i64> =
            solution.bins.iter().map(|b| if instance.stock[b.stock].offcut { Some(0) } else { instance.stock[b.stock].cost }).sum();
        if let Some(c) = cost {
            out.push((t!("parts_list.diagram.cost"), money(c, ctx.currency)));
        }
        out
    }

    fn thumb(&self, c: &mut dyn Canvas, look: &Look, frame: &Frame, ctx: &Ctx, k: usize) {
        for p in &self.solution.bins[k].layout {
            let r = frame.rect(p.offset, 0, self.instance.items[p.item].length, 0);
            let (fill, outline) = look.part(ctx.group.rows[self.rows[p.item]].number);
            c.rect(r.shrink(0.25), fill, egui::Stroke::new(0.5, outline));
        }
    }

    fn pieces_at(&self, frame: &Frame, k: usize) -> Vec<(egui::Rect, usize)> {
        let layout = &self.solution.bins[k].layout;
        layout.iter().map(|p| (frame.rect(p.offset, 0, self.instance.items[p.item].length, 0), self.rows[p.item])).collect()
    }

    fn cuts(&self, k: usize, _settings: &CuttingSettings) -> Option<(Vec<Kerf>, bool)> {
        Some((self.kerfs(k), false))
    }

    fn spacing(&self) -> i64 {
        self.instance.spacing
    }

    fn paint(&self, c: &mut dyn Canvas, look: &Look, frame: &Frame, ctx: &Ctx, k: usize, lit: Lit) {
        let units = ctx.units;
        let cut = ctx.group.cut.unwrap_or([0.0, 0.0]);
        let rect = frame.rect;
        draw::trim_frame(c, look, frame, self.instance.margin);
        // A length under its rectangle, when it fits.
        let under = |c: &mut dyn Canvas, r: egui::Rect, text: String, color: egui::Color32| {
            let galley = c.layout(text, egui::FontId::proportional(10.0), color);
            if galley.size().x <= r.width() {
                c.galley(egui::pos2(r.center().x - galley.size().x / 2.0, rect.bottom() + 2.0), galley, color, 0.0);
            }
        };
        for o in self.kept.iter().filter(|o| o.bar == k) {
            let r = frame.rect(o.offset, 0, o.length, 0);
            draw::hatch(c, r, look.weak);
            under(c, r, dim(units, o.length), look.weak);
        }
        for (j, p) in self.solution.bins[k].layout.iter().enumerate() {
            let length = self.instance.items[p.item].length;
            let r = frame.rect(p.offset, 0, length, 0);
            let row = &ctx.group.rows[self.rows[p.item]];
            let (fill, outline) = look.part(row.number);
            let fill = if lit.piece == Some(j) || ctx.lit == Some(row.key()) { look.hover } else { fill };
            c.rect(r.shrink(0.5), fill, egui::Stroke::new(1.0, outline));
            draw::label(c, look, r, &row.letter());
            under(c, r, dim(units, length), if cut[0] != 0.0 { look.error } else { look.ink });
        }
        paint_kerfs(c, look, frame, &self.kerfs(k), false, false, lit.cut);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_piece_is_one_occurrence_dealt_in_order() {
        // Two sheets: A, B, A then A, A.
        let copy = copies([vec![0, 1, 0], vec![0, 0]].into_iter().map(Vec::into_iter));
        assert_eq!(copy, [vec![0, 0, 1], vec![2, 3]]);
        let seen = alike(["x", "y", "x"].into_iter().map(String::from));
        assert_eq!(seen, [vec![0, 2], vec![1]], "identical sheets together, in order");
    }

    /// What the web sends its solvers' worker reads there, and its answer here: the worker's
    /// own `run`, natively, in between.
    #[test]
    fn the_worker_answers_what_it_is_sent() {
        use skraft_packing::linear::{LinearItem, LinearStock};
        let sheets = skraft_packing::Instance {
            stock: vec![SheetStock::format(25000, 12500)],
            spacing: 40,
            margin: 100,
            keep: Some((0, 0)),
            items: vec![RectItem { length: 8000, width: 4000, copies: 3, rotate: true }],
            rules: Guillotine::default(),
        };
        let bars = skraft_packing::Instance {
            stock: vec![LinearStock::format(24000)],
            spacing: 40,
            margin: 0,
            keep: None,
            items: vec![LinearItem { length: 7000, copies: 4 }],
            rules: Linear,
        };
        let cases = [
            Instance::Rectangle {
                instance: skraft_packing::Instance {
                    stock: sheets.stock.clone(),
                    spacing: sheets.spacing,
                    margin: sheets.margin,
                    keep: sheets.keep,
                    items: sheets.items.clone(),
                    rules: Rectangle,
                },
                rows: vec![0],
            },
            Instance::Sheets { instance: sheets, rows: vec![0] },
            Instance::Bars { instance: bars, rows: vec![0] },
        ];
        for instance in cases.clone() {
            let (name, bytes) = request(&instance);
            let here = solve(instance.clone());
            let there = answered(instance, skraft_packing_worker::run(name, &bytes));
            match (here, there) {
                (Solved::Sheets { solution: a, .. }, Solved::Sheets { solution: b, .. }) => assert_eq!(a, b),
                (Solved::Rectangle { solution: a, .. }, Solved::Rectangle { solution: b, .. }) => assert_eq!(a, b),
                (Solved::Bars { solution: a, .. }, Solved::Bars { solution: b, .. }) => assert_eq!(a, b),
                _ => panic!("{name}: not the same answer"),
            }
        }
        let failed = answered(cases[2].clone(), Err("trap".into()));
        assert!(matches!(failed, Solved::Failed(why) if why == "trap"));
    }
}
