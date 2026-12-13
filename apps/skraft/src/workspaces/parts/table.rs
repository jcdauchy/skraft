//! The parts list, the stage of the « Liste des pièces » workspace (docs/ui/parts-list.md): one
//! row per part made and component bought placed in the model, its material, its dimensions (its
//! final B-rep's box along its red, green and blue axes) and how many are placed; grouped by
//! material and standard dimension (docs/decisions/0064-material-standards-and-parts-list-groups.md),
//! as OpenCutList's cut list: a summary of the groups, then each group its own block — its
//! category's band, its title and total, off standard its flag and « Ajouter », its columns its
//! category's, the cutting dimensions when it has allowances —, hidden or not; sorted within
//! each block by a column's header; a row chosen selects its occurrences in the view, one
//! selected in the view lights its row.

use std::cmp::Ordering;

use egui::{Align, Layout, Sense, vec2};
use egui_extras::{Column as TableColumn, TableBuilder};
use skraft_i18n::t;
use skraft_model::{EntityPath, FastMap, FastSet, Fit, Operation, Spec, StdDim, TypeSpec, Units};
use skraft_tools::Editor;

use crate::commands::Action;
use crate::kit::style::Tip;

use skraft_model::cutlist::{
    Category, Group, GroupKey, GroupKind, PartKey, PartsSort, Row, RowKey, Total, dim_key, groups, rows, tolerance,
};

mod print;

/// The summary's key in the groups hidden: hidden, its title alone.
fn summary_key() -> egui::Id {
    egui::Id::unique("parts_list_summary")
}

/// A group's key among its document's groups: what it gathers.
fn group_key(g: &Group) -> egui::Id {
    egui::Id::unique("parts_list_group").with(format!("{:?}", g.kind))
}

/// Sorts the groups and their rows by the strategy `s`, then letters the rows in that order
/// (docs/decisions/0081-parts-list-sort-strategy.md): the materials' groups by its keys, then
/// the parts without material, then the components bought, last; equal on every key, as they
/// came.
/// Lengths compared as shown, rounded to `step` (mm, the document's last decimal): 18 and
/// 18.0004 are one thickness.
pub fn arrange(groups: &mut [Group], s: &PartsSort, step: f64) {
    let shown = |x: f64| if step > 0.0 && x.is_finite() { (x / step).round() } else { x };
    let text = skraft_tools::search::NameKey::new;
    let rank = |g: &Group| match &g.kind {
        GroupKind::Material { .. } => 0,
        GroupKind::None => 1,
        GroupKind::Bought => 2,
    };
    // A material's type in OpenCutList's order; a standard's width and thickness (a profile's
    // section both, a sheet's or solid wood's a thickness only).
    let kind = |g: &Group| match g.category {
        Category::Solid => 0,
        Category::Sheet => 1,
        Category::Profile => 2,
        Category::Generic => 3,
        Category::Bought => 4,
    };
    let std = |g: &Group| match &g.kind {
        GroupKind::Material { dim: StdDim::Section([w, t]), .. } => (*w, *t),
        GroupKind::Material { dim, .. } => (0.0, dim_key(*dim)[0]),
        _ => (0.0, 0.0),
    };
    let by_group = |a: &Group, b: &Group, k: GroupKey| match k {
        GroupKey::Type => kind(a).cmp(&kind(b)),
        GroupKey::Name => match (&a.kind, &b.kind) {
            (GroupKind::Material { name: x, .. }, GroupKind::Material { name: y, .. }) => text(x).cmp(&text(y)),
            _ => Ordering::Equal,
        },
        GroupKey::Width => shown(std(a).0).total_cmp(&shown(std(b).0)),
        GroupKey::Thickness => shown(std(a).1).total_cmp(&shown(std(b).1)),
    };
    groups.sort_by(|a, b| {
        s.groups.iter().fold(rank(a).cmp(&rank(b)), |o, k| {
            o.then_with(|| {
                let o = by_group(a, b, k.key);
                if k.ascending { o } else { o.reverse() }
            })
        })
    });
    let dim = |r: &Row, i: usize| r.dims.map_or(f64::NEG_INFINITY, |d| shown(d[i]));
    let by_part = |a: &Row, b: &Row, k: PartKey| match k {
        PartKey::Thickness => dim(a, 2).total_cmp(&dim(b, 2)),
        PartKey::Length => dim(a, 0).total_cmp(&dim(b, 0)),
        PartKey::Width => dim(a, 1).total_cmp(&dim(b, 1)),
        PartKey::Quantity => a.quantity().cmp(&b.quantity()),
        PartKey::Name => text(&a.name).cmp(&text(&b.name)),
    };
    for g in groups {
        g.rows.sort_by(|a, b| {
            s.parts.iter().fold(Ordering::Equal, |o, k| {
                o.then_with(|| {
                    let o = by_part(a, b, k.key);
                    if k.ascending { o } else { o.reverse() }
                })
            })
        });
        for (k, r) in g.rows.iter_mut().enumerate() {
            r.number = k;
        }
    }
}

/// A group's columns, as OpenCutList's per type: a sheet's thickness and a profile's section are
/// its title's; the cutting dimensions (with the allowances) before the part's, when it has
/// allowances; a bought item counted alone.
pub(super) fn columns(g: &Group) -> Vec<Column> {
    let mut out = vec![Column::Number, Column::Name, Column::Quantity];
    let cut = g.cut.is_some();
    match g.category {
        Category::Bought => {}
        Category::Solid | Category::Sheet => {
            if cut {
                out.extend([Column::CutLength, Column::CutWidth]);
            }
            out.extend([Column::Length, Column::Width]);
            if g.category == Category::Solid {
                out.push(Column::Thickness);
            }
        }
        Category::Profile => {
            if cut {
                out.push(Column::CutLength);
            }
            out.push(Column::Length);
        }
        Category::Generic => out.extend([Column::Length, Column::Width, Column::Thickness]),
    }
    out
}

/// A category's band, OpenCutList's colours of its material types.
fn band(category: Category) -> egui::Color32 {
    match category {
        Category::Solid => egui::Color32::from_rgb(0x4c, 0xaf, 0x50),
        Category::Sheet => egui::Color32::from_rgb(0xed, 0xa2, 0x00),
        Category::Profile => egui::Color32::from_rgb(0xf5, 0x59, 0xac),
        Category::Bought => egui::Color32::from_rgb(0x55, 0x55, 0x55),
        Category::Generic => egui::Color32::from_rgb(0x7f, 0x7f, 0x7f),
    }
}

/// A total in the document's system, its number and its unit apart (the summary's cell and its
/// column's header): m², m³, m — ft², ft³, ft in inches or feet.
fn total_value(total: Total, units: &Units) -> (String, String) {
    let imperial = matches!(units.length, skraft_model::LengthUnit::Inch | skraft_model::LengthUnit::Foot);
    let (unit, mm) = if imperial { ("ft", 304.8) } else { ("m", 1000.0) };
    // A volume in m³ is small: three decimals.
    let (value, power, decimals) = match total {
        Total::Area(a) => (a / (mm * mm), "²", 2),
        Total::Volume(v) => (v / (mm * mm * mm), "³", 3),
        Total::Length(l) => (l / mm, "", 2),
    };
    (skraft_i18n::number(&format!("{value:.decimals$}")), format!("{unit}{power}"))
}

/// A total's kind, its summary column: 0 area, 1 volume, 2 length.
fn total_kind(total: Total) -> usize {
    match total {
        Total::Area(_) => 0,
        Total::Volume(_) => 1,
        Total::Length(_) => 2,
    }
}

/// A standard dimension as shown: `18`, `45 x 70`.
pub(crate) fn dim_text(dim: StdDim, units: &Units) -> Option<String> {
    match dim {
        StdDim::None => None,
        StdDim::Thickness(t) => Some(units.format(t)),
        StdDim::Section([w, t]) => Some(format!("{} x {}", units.format(w), units.format(t))),
    }
}

/// The columns a block may have, in their order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Column {
    /// The row's letter on the diagrams (decision 0066).
    Number,
    #[default]
    Name,
    Quantity,
    /// The dimensions to cut: the part's and its material's allowances.
    CutLength,
    CutWidth,
    Length,
    Width,
    Thickness,
}

impl Column {
    fn label(self) -> String {
        match self {
            Column::Number => t!("parts_list.column.number"),
            Column::Name => t!("parts_list.column.name"),
            Column::Quantity => t!("parts_list.column.quantity"),
            Column::CutLength => t!("parts_list.column.cut_length"),
            Column::CutWidth => t!("parts_list.column.cut_width"),
            Column::Length => t!("parts_list.column.length"),
            Column::Width => t!("parts_list.column.width"),
            Column::Thickness => t!("parts_list.column.thickness"),
        }
    }

    /// Its header: a length's says the unit when the document shows it.
    pub(super) fn header(self, units: &Units) -> String {
        match self {
            Column::Number | Column::Name | Column::Quantity => self.label(),
            _ if units.symbol => t!("parts_list.column.with_unit", name = self.label(), unit = units.length.symbol()),
            _ => self.label(),
        }
    }

    pub(super) fn numeric(self) -> bool {
        self != Column::Name
    }

    /// Which of a part's dimensions it shows, and whether with the allowance.
    fn dim(self) -> Option<(usize, bool)> {
        match self {
            Column::CutLength => Some((0, true)),
            Column::CutWidth => Some((1, true)),
            Column::Length => Some((0, false)),
            Column::Width => Some((1, false)),
            Column::Thickness => Some((2, false)),
            Column::Number | Column::Name | Column::Quantity => None,
        }
    }

    /// A row's cell, the group's allowances `cut` added for a cutting dimension.
    pub(super) fn cell(self, row: &Row, cut: Option<[f64; 2]>, units: &Units) -> String {
        match self.dim() {
            Some((k, with)) => {
                row.dims.map_or_else(|| "—".to_owned(), |d| units.number(d[k] + if with { cut.map_or(0.0, |c| c[k]) } else { 0.0 }))
            }
            None if self == Column::Quantity => row.quantity().to_string(),
            None if self == Column::Number => row.letter(),
            None => row.name.clone(),
        }
    }
}

/// A document's groups as built: at a revision, a strategy, a selection ([`selection_key`]) and
/// a filter.
struct Built {
    revision: u64,
    strategy: PartsSort,
    selected: u64,
    filter: Filter,
    groups: Vec<Group>,
}

/// What the list keeps of the model's parts, beside the selection
/// (docs/decisions/0082-parts-list-filter.md): for the session, never in the file. The text
/// typed now; edges, badges and attributes join it with their features.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    /// The words a part's name or its material's must each hold (case and accents ignored).
    pub text: String,
}

impl Filter {
    /// Does it leave anything out?
    pub fn is_active(&self) -> bool {
        !self.text.trim().is_empty()
    }

    /// Does it keep `row`?
    fn keeps(&self, row: &Row) -> bool {
        let names = std::iter::once(row.name.as_str()).chain(row.material_name.as_deref());
        skraft_tools::search::Matcher::new(&self.text).words(names)
    }
}

/// A document's parts list as shown: its sort strategy, its groups hidden,
/// the block to scroll to, and its groups kept for the history's revision (built again while a
/// shape is not known yet: the kernel is computing it).
#[derive(Default)]
pub struct PartsListState {
    /// The document's sort strategy, kept beside it (`FileView::parts_sort`); none: the user's
    /// defaults.
    pub strategy: Option<PartsSort>,
    /// The user's defaults (« Mes valeurs par défaut » of the options' box), for a document
    /// without a strategy: given by the app each frame.
    pub defaults: PartsSort,
    hidden: FastSet<egui::Id>,
    scroll_to: Option<egui::Id>,
    /// The block last scrolled to and when (`egui`'s time): lit a moment, to be found at once.
    flash: Option<(egui::Id, f64)>,
    /// The groups built, and whether they are the selection's only.
    groups: Option<Built>,
    filtered: bool,
    /// The search over the list, for the session (decision 0082).
    pub filter: Filter,
    /// The group whose cutting diagram slides over the list, and the solutions computed
    /// (docs/decisions/0066-cutting-plans-in-the-parts-list.md).
    slide: Option<egui::Id>,
    /// The group whose diagram is drawn while it slides out, back to the list.
    shown: Option<egui::Id>,
    /// The diagram to show once the list is drawn again: the group of this material at this
    /// dimension, its box just run.
    asked: Option<(skraft_model::Id, skraft_model::StdDim)>,
    solutions: super::diagram::Solutions,
}

impl PartsListState {
    /// Shows the diagram of the group of `material` at `dim` (its box run): it slides in, or is
    /// computed again in place.
    pub fn show_diagram(&mut self, material: skraft_model::Id, dim: skraft_model::StdDim) {
        self.asked = Some((material, dim));
    }

    /// The group of `material` at `dim`, among the list's.
    fn group_of(&mut self, editor: &Editor, material: skraft_model::Id, dim: skraft_model::StdDim) -> Option<egui::Id> {
        let same = |g: &&Group| matches!(&g.kind, GroupKind::Material { material: m, dim: d, .. } if *m == material && dim_key(*d) == dim_key(dim));
        self.groups(editor).iter().find(same).map(group_key)
    }

    /// The sort strategy the list follows: the document's, else the user's defaults.
    pub fn strategy(&self) -> PartsSort {
        self.strategy.clone().unwrap_or_else(|| self.defaults.clone())
    }

    fn groups(&mut self, editor: &Editor) -> &[Group] {
        let revision = editor.history().revision();
        let selected = selection_key(editor);
        let strategy = self.strategy();
        let fresh = self.groups.as_ref().is_some_and(|b| {
            b.revision == revision
                && b.strategy == strategy
                && b.selected == selected
                && b.filter == self.filter
                && b.groups.iter().flat_map(|g| &g.rows).all(|r| r.dims.is_some())
        });
        if !fresh {
            let scene = editor.scene();
            let doc = editor.document();
            let tolerance = tolerance(&doc.settings().units);
            let all = rows(doc, |shape| scene.bounds_of(shape).or_else(|| shape.vertex_bounds()));
            // The whole model's groups, in the strategy's order, lettered (decision 0081).
            let mut whole = groups(doc, all.clone(), tolerance);
            arrange(&mut whole, &strategy, 2.0 * tolerance);
            // The selection's parts only, as OpenCutList's list of a selection: each row its
            // occurrences selected; a selection holding none, the whole model.
            let chosen: Vec<Row> = all
                .iter()
                .filter_map(|r| {
                    let paths: Vec<EntityPath> = r.paths.iter().filter(|p| selected_path(editor, p)).cloned().collect();
                    (!paths.is_empty()).then(|| Row { paths, ..r.clone() })
                })
                .collect();
            self.filtered = !chosen.is_empty();
            let groups = if self.filtered || self.filter.is_active() {
                // What the selection and the search leave, each part its whole model's letter
                // (decision 0082).
                let kept = if self.filtered { chosen } else { all };
                let kept: Vec<Row> = kept.into_iter().filter(|r| self.filter.keeps(r)).collect();
                let mut groups = groups(doc, kept, tolerance);
                arrange(&mut groups, &strategy, 2.0 * tolerance);
                keep_letters(&mut groups, &whole);
                groups
            } else {
                whole
            };
            self.groups = Some(Built { revision, strategy, selected, filter: self.filter.clone(), groups });
        }
        self.groups.as_ref().map_or(&[], |b| &b.groups)
    }
}

/// Is the occurrence `p` (from the root) selected: picked at any depth, itself or a module
/// above it, or under an occurrence selected in the context edited?
fn selected_path(editor: &Editor, p: &EntityPath) -> bool {
    let context = editor.context();
    let (selection, deep) = (editor.selection(), editor.deep_selection());
    // The occurrence of the context's module a part is placed under: the next one of its
    // chain after the context's.
    let under = p.occurrences.starts_with(context).then(|| p.occurrences.get(context.len()).copied().unwrap_or(p.entity));
    deep.iter().any(|d| leads_to(d, p)) || under.is_some_and(|id| selection.contains(&id))
}

/// Does the path `d` lead to `p`: `p` itself, or a module above it (a level of its path
/// picked in the tree drop-up)?
fn leads_to(d: &EntityPath, p: &EntityPath) -> bool {
    let chain = |e: &EntityPath| e.occurrences.iter().copied().chain([e.entity]).collect::<Vec<_>>();
    chain(p).starts_with(&chain(d))
}

/// What the list's filter depends on: the context, the selection in it and at any depth.
fn selection_key(editor: &Editor) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    editor.context().hash(&mut h);
    editor.selection().hash(&mut h);
    for d in editor.deep_selection() {
        d.occurrences.hash(&mut h);
        d.entity.hash(&mut h);
    }
    h.finish()
}

const ROW_HEIGHT: f32 = 22.0;
/// A table's header row: a little taller than its rows.
const HEADER_HEIGHT: f32 = 28.0;
/// The room between two blocks (points).
const GAP: f32 = 10.0;
const QUANTITY_WIDTH: f32 = 56.0;
/// The « N° » column: a letter or two.
const NUMBER_WIDTH: f32 = 40.0;
/// The side of a summary row's type mark, its icon's square (points).
const KIND_SIDE: f32 = 20.0;
/// A group's type's icon's side (points), in the summary and in its block's title.
const KIND_ICON: f32 = 16.0;
/// The summary's type column's width (points): its mark's, no header text widening it.
const TYPE_WIDTH: f32 = KIND_SIDE + 4.0;
const NAME_WIDTH: f32 = 120.0;
/// The room of a summary row's mini-tools: to its block, its material's box, its eye.
const MINI_TOOLS: f32 = 3.0 * MINI_SIDE + 2.0 * MINI_GAP + 8.0;
/// The room between a number and its column's right border (points).
const CELL_PAD: f32 = 4.0;
/// The room in a cell around its contents (`egui_extras`' cell margin): across only, the rows
/// as high as asked, the borders on their edges ([`grid`]); on the table's outer edges too, the
/// block's body having none, so that a row's hover and selection fills reach its frame.
const CELL_MARGIN: egui::Margin = egui::Margin::symmetric(4, 0);

/// A group's title: its material and dimension (« CP Bouleau / 18 »), else what it gathers.
fn title(g: &Group, units: &Units) -> (String, Option<String>) {
    match &g.kind {
        GroupKind::Material { name, dim, .. } => (name.clone(), dim_text(*dim, units)),
        GroupKind::Bought => (t!("parts_list.group.bought"), None),
        GroupKind::None => (t!("parts_list.group.no_material"), None),
    }
}

/// A row's mini-tools' side and the room between them (points): close together, as
/// OpenCutList's.
const MINI_SIDE: f32 = 16.0;
const MINI_GAP: f32 = 2.0;

/// A mini-tool's look: a summary row's (`Some`, lit while its row is hovered), else plain.
fn mini_look(row: Option<bool>) -> crate::kit::widgets::Look {
    match row {
        Some(hot) => crate::kit::widgets::Look::Mini { hot },
        None => crate::kit::widgets::Look::Plain,
    }
}

/// The eye that hides a group or shows it again, published as `handle`; a row's mini-tool
/// when `row` is given ([`mini_look`]).
fn eye(ui: &mut egui::Ui, key: egui::Id, hidden: &mut FastSet<egui::Id>, handle: String, row: Option<bool>) {
    let shown = !hidden.contains(&key);
    let (icon, tip) = if shown {
        (crate::kit::icons::EYE, t!("parts_list.group.hide_tip"))
    } else {
        (crate::kit::icons::EYE_OFF, t!("parts_list.group.show_tip"))
    };
    let side = if row.is_some() { MINI_SIDE } else { 18.0 };
    let r = crate::kit::widgets::IconButton::new(icon, side, 14.0).look(mini_look(row)).show(ui).tip(tip);
    crate::kit::handles::publish(|| handle, r.rect);
    if r.clicked() {
        if shown {
            hidden.insert(key);
        } else {
            hidden.remove(&key);
        }
    }
}

/// The pencil that opens the box of a group's material, published as `handle`; none for a
/// group without one (docs/decisions/0069-resource-editors-in-modal-boxes.md). A row's
/// mini-tool when `row` is given ([`mini_look`]).
pub(crate) fn edit(ui: &mut egui::Ui, g: &Group, handle: String, row: Option<bool>, actions: &mut Vec<Action>) {
    let GroupKind::Material { material, name, .. } = &g.kind else { return };
    let side = if row.is_some() { MINI_SIDE } else { 18.0 };
    let r = crate::kit::widgets::IconButton::new(crate::kit::icons::EDIT, side, 14.0)
        .look(mini_look(row))
        .show(ui)
        .tip(format!("{}…", t!("parts_list.group.edit_tip", material = name)));
    crate::kit::handles::publish(|| handle, r.rect);
    if r.clicked() {
        actions.push(Action::EditMaterial(*material));
    }
}

impl PartsListState {
    /// Whether a group's diagram is open over the list (decision 0068): the one whose box was just
    /// run, else the one open. Its group is drawn until it has slid out ([`Self::diagram_closed`]).
    pub fn diagram_open(&mut self, editor: &Editor) -> bool {
        if let Some((material, dim)) = self.asked.take()
            && let Some(key) = self.group_of(editor, material, dim)
        {
            self.slide = Some(key);
        }
        if self.slide.is_some() {
            self.shown = self.slide;
        }
        self.slide.is_some()
    }

    /// The diagram has slid out: the list is drawn alone.
    pub fn diagram_closed(&mut self) {
        self.shown = None;
    }

    /// The group whose diagram is drawn; None when it is gone (its parts changed): back to the
    /// list.
    fn shown_group(&mut self, editor: &Editor) -> Option<Group> {
        let key = self.shown?;
        let group = self.groups(editor).iter().find(|g| group_key(g) == key).cloned();
        if group.is_none() {
            (self.slide, self.shown) = (None, None);
        }
        group
    }

    /// The tools of the list's title bar, from its right end: its options' (decision 0081), then
    /// the printer's and the export's icons (docs/io/printing.md#the-parts-list).
    pub fn list_tools(&self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let r = crate::kit::widgets::IconButton::new(crate::kit::icons::SETTINGS, 18.0, 14.0)
            .show(ui)
            .tip(format!("{}…", t!("parts_list.options_tip")));
        crate::kit::handles::publish(|| "parts_list:options".to_owned(), r.rect);
        if r.clicked() {
            actions.push(Action::PartsOptions);
        }
        let tips = [t!("parts_list.print_tip"), t!("parts_list.pdf_tip")];
        super::dialogs::print::buttons(ui, tips, "parts_list", Action::PrintList, actions);
    }

    /// The list as shown — the selection's parts when it holds some, the summary and the groups
    /// not hidden, in their order — as a PDF of pages `page` large (docs/io/printing.md#the-parts-list).
    pub fn list_pdf(
        &mut self,
        ctx: &egui::Context,
        editor: &Editor,
        document: &str,
        page: egui::Vec2,
        colours: bool,
        per_group: bool,
    ) -> Result<Vec<u8>, String> {
        let hidden = self.hidden.clone();
        let shown: Vec<Group> = self.groups(editor).iter().filter(|g| !hidden.contains(&group_key(g))).cloned().collect();
        let summary = !hidden.contains(&summary_key());
        print::pdf(ctx, editor, &shown, document, &crate::system::dates::today(), page, colours, per_group, summary)
    }

    /// The diagram shown as a PDF of pages `page` large (docs/io/printing.md#cutting-diagrams):
    /// `Err` while it is computed, or when there is none.
    pub fn diagram_pdf(
        &mut self,
        ctx: &egui::Context,
        editor: &Editor,
        defaults: &skraft_model::cutting::CuttingSettings,
        document: &str,
        page: egui::Vec2,
        colours: bool,
    ) -> Result<Vec<u8>, String> {
        let g = self.shown_group(editor).ok_or_else(|| t!("parts_list.diagram.none"))?;
        super::diagram::pdf(ctx, editor, &g, &mut self.solutions, defaults, document, page, colours)
    }

    /// The title of the diagram's face (« Calepinage · CP Bouleau / 18 »).
    pub fn diagram_title(&mut self, editor: &Editor) -> String {
        let units = &editor.document().settings().units;
        self.shown_group(editor).map_or_else(String::new, |g| super::diagram::title(&g, units))
    }

    /// The tools of the diagram's title bar, from its right end; « Fermer » closes it (it then
    /// slides out).
    pub fn diagram_tools(&mut self, ui: &mut egui::Ui, editor: &Editor, actions: &mut Vec<Action>) {
        if let Some(g) = self.shown_group(editor)
            && super::diagram::tools(ui, &g, actions)
        {
            self.slide = None;
        }
    }

    /// The diagram of the group shown, under its title bar.
    pub fn diagram(
        &mut self,
        ui: &mut egui::Ui,
        editor: &Editor,
        defaults: &skraft_model::cutting::CuttingSettings,
        actions: &mut Vec<Action>,
    ) {
        let units = editor.document().settings().units.clone();
        // A part hovered in the diagram: its occurrences marked in the view, as a row's.
        let mut hovered = None;
        if let Some(g) = self.shown_group(editor) {
            super::diagram::show(ui, editor, &g, &mut self.solutions, &units, defaults, &mut hovered, actions);
        }
        actions.push(Action::HoverParts(hovered.unwrap_or_default()));
    }
}

/// The parts list of the shown document, filling `ui`: the summary of its groups, then a block
/// per group, one narrower than its columns scrolled sideways on its own. With `sideways` (a
/// phone's) or under a finger (docs/ui/touch.md#lists), the whole list as wide as its widest
/// block, scrolled both ways.
pub fn list(ui: &mut egui::Ui, editor: &Editor, state: &mut PartsListState, sideways: bool, actions: &mut Vec<Action>) {
    let units = editor.document().settings().units.clone();
    let mut hidden = std::mem::take(&mut state.hidden);
    let mut scroll_to = state.scroll_to.take();
    let mut flash = state.flash.take();
    // The search over the list, above it, not scrolled (decision 0082).
    crate::kit::search::field(ui, egui::Id::unique("parts_list_search"), "parts_list", &mut state.filter.text, |_, _| {});
    ui.add_space(GAP / 2.0);
    let groups = state.groups(editor).to_vec();
    let (filtered, searched) = (state.filtered, state.filter.is_active());
    let mut opened = None;
    let mut hovered: Option<Vec<EntityPath>> = None;
    let groups = groups.as_slice();
    if groups.is_empty() {
        let empty = if searched { t!("parts_list.search_empty") } else { t!("parts_list.empty") };
        ui.centered_and_justified(|ui| ui.weak(empty));
        state.hidden = hidden;
        return;
    }
    let dim_width_of = header_width(ui, &units);
    let dim_width = |c: Column| dim_width_of(c.header(&units));
    let spacing = ui.spacing().item_spacing.x;
    let least = |g: &Group| least_width(spacing, g, &dim_width);
    // A phone's, or under a finger (docs/ui/touch.md#lists): the whole list as wide as its
    // widest block, scrolled both ways, the drag of a finger the area's; else each block too
    // wide scrolls on its own.
    let sideways = sideways || crate::kit::touch::finger(ui.ctx());
    let widest = if sideways {
        let (kinds, extra) = summary_columns(editor, groups, &units);
        let summary = summary_least(spacing, &kinds, &extra, &dim_width_of);
        groups.iter().map(&least).fold(summary, f32::max)
    } else {
        0.0
    };
    let area = if sideways { egui::ScrollArea::both() } else { egui::ScrollArea::vertical() };
    let area = area.id_salt("parts_list").auto_shrink(false).scroll_source(crate::kit::touch::scroll(ui.ctx()));
    let inner = crate::kit::style::card_scroll_bar(ui);
    area.show(ui, |ui| {
        // The blocks scrolled sideways keep their bar within them.
        ui.spacing_mut().scroll = inner;
        if sideways {
            ui.set_width(widest.max(ui.available_width()));
        }
        // The selection's parts only, the search's: said first, as OpenCutList's list of a
        // selection.
        if filtered {
            ui.label(crate::kit::style::caption(t!("parts_list.selection_only")));
        }
        if searched {
            ui.label(crate::kit::style::caption(t!("parts_list.search_only")));
        }
        if filtered || searched {
            ui.add_space(GAP / 2.0);
        }
        summary(ui, editor, groups, &units, &dim_width_of, &mut hidden, &mut scroll_to, actions);
        let first = groups.iter().position(|g| !hidden.contains(&group_key(g)));
        for (k, g) in groups.iter().enumerate() {
            ui.add_space(GAP);
            let key = group_key(g);
            let dimmed = hidden.contains(&key);
            // The title's actions apart: both closures cannot hold `actions`.
            let mut added = Vec::new();
            let r = crate::kit::widgets::band_block(
                ui,
                Some(band(g.category)),
                if dimmed { crate::kit::widgets::BlockLook::Dimmed } else { crate::kit::widgets::BlockLook::Plain },
                |ui| block_title(ui, editor, g, k, &units, &mut hidden, &mut opened, &mut added),
                |ui| {
                    let least = least(g);
                    if ui.available_width() < least {
                        egui::ScrollArea::horizontal()
                            .id_salt(("parts_list_block_scroll", k))
                            .scroll_source(crate::kit::touch::nested_scroll(ui.ctx()))
                            .show(ui, |ui| {
                                ui.set_width(least);
                                block_table(
                                    ui,
                                    g,
                                    "parts_list",
                                    Some((k, first == Some(k))),
                                    &units,
                                    &dim_width,
                                    &|r| r.paths.clone(),
                                    &mut hovered,
                                    actions,
                                );
                            });
                    } else {
                        block_table(
                            ui,
                            g,
                            "parts_list",
                            Some((k, first == Some(k))),
                            &units,
                            &dim_width,
                            &|r| r.paths.clone(),
                            &mut hovered,
                            actions,
                        );
                    }
                },
            );
            actions.extend(added);
            crate::kit::handles::publish(|| format!("parts_list_block:{k}"), r.rect);
            if scroll_to == Some(key) {
                r.scroll_to_me(Some(Align::TOP));
                scroll_to = None;
                flash = Some((key, ui.input(|i| i.time)));
            }
            if let Some((lit, since)) = flash
                && lit == key
                && !light_up(ui, r.rect, since)
            {
                flash = None;
            }
        }
        ui.add_space(GAP);
    });
    state.hidden = hidden;
    state.scroll_to = scroll_to;
    state.flash = flash;
    actions.push(Action::HoverParts(hovered.unwrap_or_default()));
    // « Calepinage »: its box first (decision 0067), the diagram once it is run.
    if let Some(key) = opened
        && let Some(GroupKind::Material { material, dim, .. }) = groups.iter().find(|g| group_key(g) == key).map(|g| &g.kind)
    {
        actions.push(Action::OpenCutting(*material, *dim));
    }
}

/// A column's width for its `header`: the widest number at the document's decimals, else the
/// header's text.
fn header_width(ui: &egui::Ui, units: &Units) -> impl Fn(String) -> f32 + use<> {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let painter = ui.painter().clone();
    let width = move |text: String| painter.layout_no_wrap(text, font.clone(), egui::Color32::WHITE).size().x;
    // The widest number at these decimals, rounded; not measured on the rows, at every frame.
    let numbers = width(format!("{}00000,{}", skraft_model::APPROX, "0".repeat(units.decimals.max(1) as usize)));
    move |header: String| numbers.max(width(header)).max(56.0) + 4.0 + CELL_PAD
}

/// The summary's columns after the group's and the quantity: the totals the groups need, each
/// its header with its unit, then the mass and the cost when a group has them.
fn summary_columns(editor: &Editor, groups: &[Group], units: &Units) -> (Vec<(usize, String)>, Vec<String>) {
    // The totals' columns the groups need, each its header with its unit.
    let mut kinds: Vec<(usize, String)> = Vec::new();
    for g in groups {
        if let Some(t) = g.total
            && !kinds.iter().any(|(k, _)| *k == total_kind(t))
        {
            let unit = total_value(t, units).1;
            let header = match t {
                Total::Area(_) => t!("parts_list.summary_column.area", unit = unit),
                Total::Volume(_) => t!("parts_list.summary_column.volume", unit = unit),
                Total::Length(_) => t!("parts_list.summary_column.length", unit = unit),
            };
            kinds.push((total_kind(t), header));
        }
    }
    kinds.sort_by_key(|(k, _)| *k);
    // The mass and the cost, when a group has them; their totals in a last row.
    let has_mass = groups.iter().any(|g| g.mass.is_some());
    let has_cost = groups.iter().any(|g| g.cost.is_some());
    let currency = editor.document().settings().currency.symbol().to_owned();
    let mut extra: Vec<String> = Vec::new();
    if has_mass {
        extra.push(t!("parts_list.summary_column.mass"));
    }
    if has_cost {
        extra.push(t!("parts_list.summary_column.cost", currency = currency));
    }
    (kinds, extra)
}

/// The summary's least width: its columns', the margins.
fn summary_least(spacing: f32, kinds: &[(usize, String)], extra: &[String], width_of: &dyn Fn(String) -> f32) -> f32 {
    TYPE_WIDTH
        + NAME_WIDTH
        + MINI_TOOLS
        + QUANTITY_WIDTH
        + kinds.iter().map(|(_, h)| h).chain(extra).map(|h| width_of(h.clone())).sum::<f32>()
        + (kinds.len() + extra.len() + 3) as f32 * spacing
        + 16.0
}

/// A block's least width: its columns', the band and the margins.
fn least_width(spacing: f32, g: &Group, dim_width: &dyn Fn(Column) -> f32) -> f32 {
    let columns = columns(g);
    let dims: f32 = columns.iter().filter(|c| c.dim().is_some()).map(|c| dim_width(*c)).sum();
    NUMBER_WIDTH + NAME_WIDTH + QUANTITY_WIDTH + dims + (columns.len() as f32 + 1.0) * spacing + 16.0
}

/// Gives the rows of `groups` (what a selection or a search leaves) their letters in `whole`
/// (the whole model's groups): a part keeps its letter whatever is left (decision 0082).
fn keep_letters(groups: &mut [Group], whole: &[Group]) {
    let letters: FastMap<RowKey, usize> = whole.iter().flat_map(|g| &g.rows).map(|r| (r.key(), r.number)).collect();
    for r in groups.iter_mut().flat_map(|g| &mut g.rows) {
        r.number = letters.get(&r.key()).copied().unwrap_or(r.number);
    }
}

/// How long a block scrolled to stays lit, then fades out (seconds).
const FLASH_HOLD: f64 = 0.6;
const FLASH_FADE: f64 = 0.9;

/// Lights `rect` (a block scrolled to `since`, `egui`'s time) in the selection's colour: its
/// outline and a faint fill, held a moment then fading out, so that the eye finds it. Whether
/// it is still lit.
fn light_up(ui: &egui::Ui, rect: egui::Rect, since: f64) -> bool {
    let age = ui.input(|i| i.time) - since;
    if age >= FLASH_HOLD + FLASH_FADE {
        return false;
    }
    let alpha = if age < FLASH_HOLD { 1.0 } else { 1.0 - ((age - FLASH_HOLD) / FLASH_FADE) as f32 };
    let accent = ui.visuals().selection.stroke.color;
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, ui.visuals().selection.bg_fill.gamma_multiply(0.15 * alpha));
    painter.rect_stroke(rect, 0.0, egui::Stroke::new(2.0, accent.gamma_multiply(alpha)), egui::StrokeKind::Inside);
    ui.ctx().request_repaint();
    true
}

/// A cutting diagram's sheet or bar's parts (docs/ui/parts-list.md#a-groups-cutting-diagram):
/// a block as a group's, under `title`, `g`'s rows (their quantities on it), sorted as the
/// list's, a row hovered marking `marks` of it in the view; the component of the row hovered.
#[allow(clippy::too_many_arguments)]
pub(super) fn pieces_block(
    ui: &mut egui::Ui,
    g: &Group,
    title: &str,
    units: &Units,
    marks: &dyn Fn(&Row) -> Vec<EntityPath>,
    hovered: &mut Option<Vec<EntityPath>>,
    actions: &mut Vec<Action>,
) -> Option<RowKey> {
    let dim_width_of = header_width(ui, units);
    let dim_width = |c: Column| dim_width_of(c.header(units));
    let least = least_width(ui.spacing().item_spacing.x, g, &dim_width);
    let mut lit = None;
    let heading = |ui: &mut egui::Ui| {
        ui.label(bold(ui, title));
    };
    // Under a finger the diagram's area scrolls both ways (docs/ui/touch.md#lists): the block as
    // wide as its columns, scrolled with it.
    let finger = crate::kit::touch::finger(ui.ctx());
    if finger && ui.available_width() < least {
        ui.set_min_width(least);
    }
    let body = |ui: &mut egui::Ui| {
        let handles = "parts_list_diagram";
        if ui.available_width() < least {
            egui::ScrollArea::horizontal()
                .id_salt("parts_list_diagram_pieces_scroll")
                .scroll_source(crate::kit::touch::nested_scroll(ui.ctx()))
                .show(ui, |ui| {
                    ui.set_width(least);
                    lit = block_table(ui, g, handles, None, units, &dim_width, marks, hovered, actions);
                });
        } else {
            lit = block_table(ui, g, handles, None, units, &dim_width, marks, hovered, actions);
        }
    };
    // No category's band: the diagram's group says it.
    let r = crate::kit::widgets::band_block(ui, None, crate::kit::widgets::BlockLook::Plain, heading, body);
    crate::kit::handles::publish(|| "parts_list_diagram_pieces".to_owned(), r.rect);
    lit
}

/// A cell of a [`text_table`]: its text, faint or not.
pub(super) struct Cell {
    pub text: String,
    pub weak: bool,
}

/// A table of texts drawn as a block's (its borders, its headers; none when they are all
/// empty), its first column the remainder, the others as wide as their header, a number or
/// their widest text, right-aligned.
pub(super) fn text_table(ui: &mut egui::Ui, salt: &str, units: &Units, headers: &[String], rows: &[Vec<Cell>]) {
    let width_of = header_width(ui, units);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let painter = ui.painter().clone();
    let measure = |t: &str| painter.layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::WHITE).size().x;
    let clip = ui.clip_rect();
    let last = headers.len().saturating_sub(1);
    let mut table = TableBuilder::new(ui)
        .id_salt(salt)
        .vscroll(false)
        .striped(false)
        .cell_margin(CELL_MARGIN)
        .resizable(false)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(TableColumn::remainder().at_least(NAME_WIDTH).clip(true));
    for (i, h) in headers.iter().enumerate().skip(1) {
        let widest = rows.iter().filter_map(|r| r.get(i)).map(|c| measure(&c.text)).fold(0.0, f32::max);
        table = table.column(TableColumn::exact((width_of(h.clone()) - 14.0).max(widest + 2.0 * CELL_PAD + 4.0)));
    }
    let titled = headers.iter().any(|h| !h.is_empty());
    let body = |body: egui_extras::TableBody| {
        body.rows(ROW_HEIGHT, rows.len(), |mut row| {
            let bottom = row.index() + 1 == rows.len();
            for (i, cell) in rows[row.index()].iter().enumerate() {
                row.col(|ui| {
                    grid(ui, clip, i == last, bottom);
                    let text = egui::RichText::new(&cell.text);
                    let text = if cell.weak { text.weak() } else { text };
                    let layout = if i == 0 { Layout::left_to_right(Align::Center) } else { Layout::right_to_left(Align::Center) };
                    ui.with_layout(layout, |ui| {
                        // A number off the right border; the first column's text under its header.
                        if i > 0 {
                            ui.add_space(CELL_PAD);
                        }
                        ui.add(egui::Label::new(text).selectable(false).truncate());
                    });
                });
            }
        });
    };
    if !titled {
        table.body(body);
        return;
    }
    table
        .header(HEADER_HEIGHT, |mut header| {
            for (i, h) in headers.iter().enumerate() {
                header.col(|ui| {
                    grid(ui, clip, i == last, false);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        if i > 0 {
                            centre(ui, h);
                        }
                        ui.add(egui::Label::new(egui::RichText::new(h).strong()).selectable(false));
                    });
                });
            }
        })
        .body(body);
}

/// The summary: a row per group, its title and at its right its mini-tools (to its block, its
/// material's box, its eye: OpenCutList's), its count, its total in its column (area, volume, length: those the groups have); a
/// click on the row goes to its block, as its first mini-tool.
#[allow(clippy::too_many_arguments)]
fn summary(
    ui: &mut egui::Ui,
    editor: &Editor,
    groups: &[Group],
    units: &Units,
    width_of: &dyn Fn(String) -> f32,
    hidden: &mut FastSet<egui::Id>,
    scroll_to: &mut Option<egui::Id>,
    actions: &mut Vec<Action>,
) {
    // Its eye in its title, as a group's: hidden, its title alone. Its own set: the title and
    // the rows' eyes cannot both hold `hidden`.
    let key = summary_key();
    let mut own: FastSet<egui::Id> = hidden.iter().copied().filter(|k| *k == key).collect();
    let dimmed = own.contains(&key);
    let heading = |ui: &mut egui::Ui| {
        eye(ui, key, &mut own, "parts_list_summary_hide".to_owned(), None);
        ui.label(bold(ui, &t!("parts_list.summary")));
    };
    let (kinds, extra) = summary_columns(editor, groups, units);
    let has_mass = groups.iter().any(|g| g.mass.is_some());
    let has_cost = groups.iter().any(|g| g.cost.is_some());
    let totals_row = has_mass || has_cost;
    let rows = groups.len() + usize::from(totals_row);
    let money = |x: f64| skraft_i18n::number(&format!("{x:.2}"));
    let last_col = kinds.len() + extra.len() + 2;
    // Its least width: its columns'; narrower, it scrolls sideways on its own, as a block.
    let least = summary_least(ui.spacing().item_spacing.x, &kinds, &extra, width_of);
    let mut table =
        |ui: &mut egui::Ui| {
            let clip = ui.clip_rect();
            let mut table = TableBuilder::new(ui)
                .id_salt("parts_list_summary")
                .vscroll(false)
                .striped(false)
                .cell_margin(CELL_MARGIN)
                .resizable(false)
                .sense(Sense::click())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(TableColumn::exact(TYPE_WIDTH))
                .column(TableColumn::remainder().at_least(NAME_WIDTH + MINI_TOOLS).clip(true))
                .column(TableColumn::exact(QUANTITY_WIDTH));
            for header in kinds.iter().map(|(_, h)| h).chain(&extra) {
                table = table.column(TableColumn::exact(width_of(header.clone())));
            }
            table
                .header(HEADER_HEIGHT, |mut header| {
                    // The type's column untitled: its marks say it.
                    let mut titles = vec![String::new(), t!("parts_list.summary_column.group"), t!("parts_list.column.quantity")];
                    titles.extend(kinds.iter().map(|(_, h)| h.clone()));
                    titles.extend(extra.iter().cloned());
                    for (i, text) in titles.into_iter().enumerate() {
                        header.col(|ui| {
                            grid(ui, clip, i == last_col, false);
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                // Centred but the groups' column, as the blocks' headers.
                                if i != 1 {
                                    centre(ui, &text);
                                }
                                ui.add(egui::Label::new(egui::RichText::new(text).strong()).selectable(false));
                            });
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_HEIGHT, rows, |mut row| {
                        let k = row.index();
                        let bottom = k + 1 == rows;
                        // The totals' row: the mass and the cost summed, in bold.
                        if k == groups.len() {
                            let total = |f: fn(&Group) -> Option<f64>| groups.iter().filter_map(f).sum::<f64>();
                            let mut cells = vec![(String::new(), false), (t!("parts_list.summary_total"), false), (String::new(), true)];
                            cells.extend(kinds.iter().map(|_| (String::new(), true)));
                            if has_mass {
                                cells.push((money(total(|g| g.mass)), true));
                            }
                            if has_cost {
                                cells.push((money(total(|g| g.cost)), true));
                            }
                            let n = cells.len();
                            for (i, (text, right)) in cells.into_iter().enumerate() {
                                row.col(|ui| {
                                    grid(ui, clip, i + 1 == n, true);
                                    let layout =
                                        if right { Layout::right_to_left(Align::Center) } else { Layout::left_to_right(Align::Center) };
                                    ui.with_layout(layout, |ui| {
                                        ui.add_space(CELL_PAD);
                                        ui.add(egui::Label::new(bold(ui, &text)).selectable(false));
                                    });
                                });
                            }
                            return;
                        }
                        let g = &groups[k];
                        let key = group_key(g);
                        let shown = !hidden.contains(&key);
                        let ink = |text: String| if shown { egui::RichText::new(text) } else { egui::RichText::new(text).weak() };
                        // Its type's icon in a column of its own (OpenCutList's), its category's
                        // band down its left edge, as its block's; faint while it is hidden.
                        row.col(|ui| {
                            grid(ui, clip, false, bottom);
                            let fade = if shown { 1.0 } else { 0.5 };
                            let cell = ui.max_rect() + ui.visuals().table.cell_margin;
                            crate::kit::widgets::row_band(ui, cell, band(g.category).gamma_multiply(fade));
                            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                                ui.add_space(((ui.available_height() - KIND_SIDE) / 2.0).max(0.0));
                                kind_mark(ui, editor, g, shown);
                            });
                        });
                        row.col(|ui| {
                            grid(ui, clip, false, bottom);
                            // Its mini-tools at the cell's right end: to its block — lit
                            // while the row is hovered, a click on it going there too —,
                            // its material's box, its eye.
                            let hot = row_hovered(ui, clip);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let spacing = ui.spacing().item_spacing.x;
                                ui.spacing_mut().item_spacing.x = MINI_GAP;
                                eye(ui, key, hidden, format!("parts_list_eye:{k}"), Some(false));
                                edit(ui, g, format!("parts_list_edit:{k}"), Some(false), actions);
                                let go = crate::kit::widgets::IconButton::new(crate::kit::icons::ARROW_DOWN, MINI_SIDE, 14.0)
                                    .look(crate::kit::widgets::Look::Mini { hot })
                                    .show(ui)
                                    .tip(t!("parts_list.group.go_tip"));
                                crate::kit::handles::publish(|| format!("parts_list_go:{k}"), go.rect);
                                // A group hidden is shown again: there would be nothing to go to.
                                if go.clicked() {
                                    hidden.remove(&key);
                                    *scroll_to = Some(key);
                                }
                                ui.add_space(spacing - MINI_GAP);
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.spacing_mut().item_spacing.x = spacing;
                                    // The bought items' swatch is empty, their titles lined up.
                                    swatch(ui, editor, g);
                                    // As its block's title: off standard, the dimension in the
                                    // warning's colour, its mark after it — its room kept, the
                                    // title cut before it rather than over the tools.
                                    let off = matches!(g.kind, GroupKind::Material { fit: Fit::Off, .. });
                                    let (name, dim) = title(g, units);
                                    let job = summary_title(ui, &name, dim.as_deref(), off, shown);
                                    let room = if off { 14.0 + ui.spacing().item_spacing.x } else { 0.0 };
                                    let width = (ui.available_width() - room).max(0.0);
                                    let r = ui
                                        .allocate_ui(vec2(width, ui.available_height()), |ui| {
                                            ui.add(egui::Label::new(job).selectable(false).truncate())
                                        })
                                        .inner;
                                    crate::kit::handles::publish(|| format!("parts_list_summary:{k}"), r.rect);
                                    if off {
                                        warning(ui, t!("parts_list.group.off_tip"));
                                    }
                                });
                            });
                        });
                        let mut cells = vec![g.quantity().to_string()];
                        cells.extend(kinds.iter().map(|(kind, _)| {
                            g.total.filter(|t| total_kind(*t) == *kind).map_or(String::new(), |t| total_value(t, units).0)
                        }));
                        if has_mass {
                            cells.push(g.mass.map_or(String::new(), money));
                        }
                        if has_cost {
                            cells.push(g.cost.map_or(String::new(), money));
                        }
                        let n = cells.len();
                        for (i, text) in cells.into_iter().enumerate() {
                            row.col(|ui| {
                                grid(ui, clip, i + 1 == n, bottom);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.add_space(CELL_PAD);
                                    ui.add(egui::Label::new(ink(text)).selectable(false));
                                });
                            });
                        }
                        // A click on the row, but on a mini-tool: to its block, the default tool.
                        let response = row.response().on_hover_cursor(egui::CursorIcon::PointingHand);
                        if response.clicked() {
                            hidden.remove(&key);
                            *scroll_to = Some(key);
                        }
                    });
                });
        };
    let body = |ui: &mut egui::Ui| {
        if ui.available_width() < least {
            egui::ScrollArea::horizontal()
                .id_salt("parts_list_summary_scroll")
                .scroll_source(crate::kit::touch::nested_scroll(ui.ctx()))
                .show(ui, |ui| {
                    ui.set_width(least);
                    table(ui)
                });
        } else {
            table(ui)
        }
    };
    let look = if dimmed { crate::kit::widgets::BlockLook::StrongDimmed } else { crate::kit::widgets::BlockLook::Strong };
    let r = crate::kit::widgets::band_block(ui, None, look, heading, body);
    crate::kit::handles::publish(|| "parts_list_summary".to_owned(), r.rect);
    if own.contains(&key) {
        hidden.insert(key);
    } else {
        hidden.remove(&key);
    }
}

/// A cell's borders, as OpenCutList's tables, rather than striped rows: a line under it but
/// for the last row (`bottom`: the block's frame closes it) and, but for the last column, one
/// at its right, in the outlines' colour, within `clip` (the list's view). Drawn on the cell's
/// outer rect — its `Ui`'s, the table's cell margin around it (`egui_extras` ≥ 0.38) —, where
/// it meets its neighbours' outer rects.
fn grid(ui: &egui::Ui, clip: egui::Rect, last: bool, bottom: bool) {
    let r = ui.max_rect() + ui.visuals().table.cell_margin;
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(clip);
    if !bottom {
        painter.hline(r.x_range(), r.bottom(), stroke);
    }
    if !last {
        painter.vline(r.right(), r.y_range(), stroke);
    }
}

/// The room before a header's `text` that centres it in the cell.
fn centre(ui: &mut egui::Ui, text: &str) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = ui.painter().layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE).size().x;
    ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
}

/// `text` in the bold of the titles (the kit's semibold, at the body's size).
fn bold(ui: &egui::Ui, text: &str) -> egui::RichText {
    let size = egui::TextStyle::Body.resolve(ui.style()).size;
    egui::RichText::new(text).font(crate::kit::style::semibold(size))
}

/// A summary row's title (« CP Bouleau / 25 »): off standard, the dimension in the warning's
/// colour, as its block's title; faint while the group is hidden.
fn summary_title(ui: &egui::Ui, name: &str, dim: Option<&str>, off: bool, shown: bool) -> egui::text::LayoutJob {
    let v = ui.visuals();
    let (ink, warn) = if shown { (v.text_color(), v.warn_fg_color) } else { (v.weak_text_color(), v.warn_fg_color.gamma_multiply(0.5)) };
    let font = egui::TextStyle::Body.resolve(ui.style());
    let format = |color| egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    match dim {
        Some(d) => {
            // The catalog's order, the dimension found in it with its slash, as the block's
            // title colours them: « %{material} / %{dim} ».
            let full = t!("parts_list.group.title", material = name, dim = d);
            let at = full.rfind(d).unwrap_or(full.len());
            let at = full[..at].rfind('/').unwrap_or(at);
            job.append(&full[..at], 0.0, format(ink));
            job.append(&full[at..], 0.0, format(if off { warn } else { ink }));
        }
        None => job.append(name, 0.0, format(ink)),
    }
    job
}

/// A group's mark before its title, its texts lined up: its material's swatch; the « Aucune »
/// swatch without material, its room empty for the bought items (their type's mark says them).
fn swatch(ui: &mut egui::Ui, editor: &Editor, g: &Group) {
    let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
    let materials = crate::workspaces::common::cards::materials::paint_material;
    match &g.kind {
        GroupKind::Material { material, .. } => materials(ui, editor.document(), rect, *material, 2.0),
        GroupKind::None => crate::workspaces::common::cards::materials::paint_none(ui, rect, ui.visuals().weak_text_color(), 2.0),
        // No material: its type's mark says it ([`kind_of`]).
        GroupKind::Bought => {}
    }
}

/// Is the row of the cell `ui` hovered, the pointer anywhere across `clip` (the table's) on its
/// height, over this layer (not a box above it)?
fn row_hovered(ui: &egui::Ui, clip: egui::Rect) -> bool {
    let row = egui::Rect::from_x_y_ranges(clip.x_range(), ui.max_rect().y_range());
    ui.ctx().pointer_hover_pos().is_some_and(|p| row.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id()))
}

/// A summary row's type, in its column (OpenCutList's): its material's type's icon, the bought
/// mark for the bought items, none without material; in the text's ink, faint while the group
/// is hidden.
fn kind_mark(ui: &mut egui::Ui, editor: &Editor, g: &Group, shown: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(KIND_SIDE, KIND_SIDE), Sense::hover());
    let Some(icon) = kind_of(editor, g) else { return };
    let ink = if shown { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let glyph = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(KIND_ICON));
    egui::Image::new(icon).tint(ink).paint_at(ui, glyph);
}

/// A group's type's icon: its material's type's, the bought mark for the bought items, none
/// without material.
fn kind_of(editor: &Editor, g: &Group) -> Option<egui::ImageSource<'static>> {
    match &g.kind {
        GroupKind::Material { material, .. } => {
            editor.document().material(*material).ok().and_then(|m| crate::workspaces::common::cards::kind_icon(m.kind()))
        }
        GroupKind::Bought => Some(crate::kit::icons::BOUGHT),
        GroupKind::None => None,
    }
}

/// The warning mark, `tip` under the pointer.
/// A row's handle: its component, `:mirrored` after it for its mirrored occurrences' row.
fn row_handle(r: &Row) -> String {
    if r.mirrored { format!("{}:mirrored", r.component.0) } else { r.component.0.to_string() }
}

/// The mark of a row of mirrored occurrences (OpenCutList's flipped part): the copy tools'
/// mirror icon, an info mark, at the name's right end before its pencil.
fn mirrored(ui: &mut egui::Ui) {
    if let Some(icon) = crate::kit::icons::option("mirror") {
        crate::kit::widgets::info_mark(ui, icon, t!("parts_list.mirrored_tip"));
    }
}

fn warning(ui: &mut egui::Ui, tip: String) {
    let (rect, mark) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    egui::Image::new(crate::kit::icons::WARNING).tint(ui.visuals().warn_fg_color).paint_at(ui, rect);
    mark.on_hover_text(tip);
}

/// A block's title: its eye first, its swatch, its material and dimension in bold (off
/// standard: the dimension in the warning's colour, « non standard » and « Ajouter »); its count
/// and total are the summary's.
#[allow(clippy::too_many_arguments)]
fn block_title(
    ui: &mut egui::Ui,
    editor: &Editor,
    g: &Group,
    k: usize,
    units: &Units,
    hidden: &mut FastSet<egui::Id>,
    opened: &mut Option<egui::Id>,
    actions: &mut Vec<Action>,
) {
    eye(ui, group_key(g), hidden, format!("parts_list_hide:{k}"), None);
    // Its type's icon between its eye and its swatch, as its summary row's.
    if let Some(icon) = kind_of(editor, g) {
        let (rect, _) = ui.allocate_exact_size(vec2(KIND_ICON, KIND_ICON), Sense::hover());
        egui::Image::new(icon).tint(ui.visuals().text_color()).paint_at(ui, rect);
    }
    if g.kind != GroupKind::Bought {
        swatch(ui, editor, g);
    }
    let (name, dim) = title(g, units);
    let r = ui.add(egui::Label::new(bold(ui, &name)).selectable(false));
    crate::kit::handles::publish(|| format!("parts_list_group:{k}"), r.rect);
    let off = matches!(g.kind, GroupKind::Material { fit: Fit::Off, .. });
    if let Some(d) = &dim {
        let text = bold(ui, &format!("/ {d}"));
        ui.label(if off { text.color(ui.visuals().warn_fg_color) } else { text });
    }
    if let GroupKind::Material { material, dim: std, fit: Fit::Off, name } = &g.kind {
        let (flag, tip) = match std {
            StdDim::Section(_) => (
                t!("parts_list.group.off_section"),
                t!("parts_list.group.add_section_tip", dim = dim.clone().unwrap_or_default(), material = name),
            ),
            _ => (
                t!("parts_list.group.off_thickness"),
                t!("parts_list.group.add_thickness_tip", dim = dim.clone().unwrap_or_default(), material = name),
            ),
        };
        // The warning and its « + », one zone (OpenCutList's).
        let spec = editor.document().material(*material).ok().and_then(|m| match &m.spec {
            Spec::Material { kind, .. } => Some(kind.with_standard(*std)),
            _ => None,
        });
        let add = crate::kit::widgets::warning_flag(ui, &flag, spec.is_some().then_some((crate::kit::icons::ADD, tip)));
        if let (Some(add), Some(spec)) = (add, spec) {
            crate::kit::handles::publish(|| format!("parts_list_add:{k}"), add.rect);
            if add.clicked() {
                actions.push(Action::Apply(Operation::SetMaterialSpec { material: *material, spec: TypeSpec::Material(spec) }));
            }
        }
    }
    // A sheet's or a profile's group: its cutting diagram, at the title's right end.
    if matches!(g.category, Category::Sheet | Category::Profile) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let r = crate::kit::widgets::TextButton::new(format!("{}…", t!("parts_list.diagram.open")))
                .icon(crate::kit::icons::CUTTING_DIAGRAM)
                .small()
                .plain()
                .show(ui)
                .tip(t!("parts_list.diagram.open_tip"));
            crate::kit::handles::publish(|| format!("parts_list_diagram:{k}"), r.rect);
            if r.clicked() {
                *opened = Some(group_key(g));
            }
        });
    }
}

/// A block's table: its columns (its category's), its rows in the strategy's order (decision
/// 0081: its headers sort nothing), a cutting dimension in bold; a row hovered marking
/// `marks` of it in the view. Its handles `<handles>_header:…`, `<handles>_row:…`; `block`, the
/// list's block it is, its headers' handles numbered, the first's (`Some((k, true))`) also
/// published without. The component of the row hovered.
#[allow(clippy::too_many_arguments)]
fn block_table(
    ui: &mut egui::Ui,
    g: &Group,
    handles: &str,
    block: Option<(usize, bool)>,
    units: &Units,
    dim_width: &dyn Fn(Column) -> f32,
    marks: &dyn Fn(&Row) -> Vec<EntityPath>,
    hovered: &mut Option<Vec<EntityPath>>,
    actions: &mut Vec<Action>,
) -> Option<RowKey> {
    let mut lit = None;
    let columns = columns(g);
    let clip = ui.clip_rect();
    let last = columns.len() - 1;
    let mut table = TableBuilder::new(ui)
        .id_salt((handles, "block", block.map(|(k, _)| k)))
        .vscroll(false)
        .striped(false)
        .cell_margin(CELL_MARGIN)
        .resizable(false)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center));
    for c in &columns {
        table = table.column(match c {
            Column::Name => TableColumn::remainder().at_least(NAME_WIDTH).clip(true),
            Column::Quantity => TableColumn::exact(QUANTITY_WIDTH),
            Column::Number => TableColumn::exact(NUMBER_WIDTH),
            _ => TableColumn::exact(dim_width(*c)),
        });
    }
    table
        .header(HEADER_HEIGHT, |mut header| {
            for (i, c) in columns.iter().enumerate() {
                let c = *c;
                header.col(|ui| {
                    grid(ui, clip, i == last, false);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        // Centred but the name.
                        if c.numeric() {
                            centre(ui, &c.header(units));
                        }
                        let label = egui::Label::new(egui::RichText::new(c.header(units)).strong()).selectable(false);
                        let response = ui.add(label);
                        let name = format!("{c:?}").to_lowercase();
                        match block {
                            Some((k, first)) => {
                                crate::kit::handles::publish(|| format!("{handles}_header:{k}:{name}"), response.rect);
                                if first {
                                    crate::kit::handles::publish(|| format!("{handles}_header:{name}"), response.rect);
                                }
                            }
                            None => crate::kit::handles::publish(|| format!("{handles}_header:{name}"), response.rect),
                        }
                    });
                });
            }
        })
        .body(|body| {
            body.rows(ROW_HEIGHT, g.rows.len(), |mut row| {
                let bottom = row.index() + 1 == g.rows.len();
                let r = &g.rows[row.index()];
                for (i, c) in columns.iter().enumerate() {
                    let c = *c;
                    row.col(|ui| {
                        grid(ui, clip, i == last, bottom);
                        // In the list, its letter alone; on a diagram's list, on its colour there,
                        // as a chip: the colours are the diagram's.
                        if c == Column::Number && block.is_some() {
                            let text = c.cell(r, g.cut, units);
                            ui.centered_and_justified(|ui| ui.add(egui::Label::new(text).selectable(false)));
                            return;
                        }
                        if c == Column::Number {
                            let (fill, outline) = super::diagram::part_colors(ui, r.number);
                            let text = c.cell(r, g.cut, units);
                            let galley = ui.painter().layout_no_wrap(
                                text,
                                egui::TextStyle::Body.resolve(ui.style()),
                                ui.visuals().strong_text_color(),
                            );
                            let size = egui::vec2((galley.size().x + 10.0).max(20.0), ROW_HEIGHT - 6.0);
                            let chip = egui::Rect::from_center_size(ui.max_rect().center(), size);
                            let p = ui.painter();
                            p.rect(chip, 3.0, fill, egui::Stroke::new(1.0, outline), egui::StrokeKind::Inside);
                            p.galley(chip.center() - galley.size() / 2.0, galley, ui.visuals().strong_text_color());
                            return;
                        }
                        if c == Column::Name {
                            // Its pencil at the cell's right end, as a group's (its box): lit
                            // while the row is hovered, a click on it opening the box too.
                            let hot = row_hovered(ui, clip);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let r_edit = crate::kit::widgets::IconButton::new(crate::kit::icons::EDIT, MINI_SIDE, 14.0)
                                    .look(crate::kit::widgets::Look::Mini { hot })
                                    .show(ui)
                                    .tip(format!("{}…", t!("parts_list.row_edit_tip", part = r.name)));
                                crate::kit::handles::publish(|| format!("{handles}_row_edit:{}", row_handle(r)), r_edit.rect);
                                if r_edit.clicked() {
                                    actions.push(Action::EditComponent(r.component));
                                }
                                // What it is, at the right end before the actions, a small
                                // separator between (OpenCutList's): mirrored, and a warning
                                // in its colour (its axes to check).
                                if r.mirrored || r.suspect {
                                    crate::kit::widgets::info_separator(ui);
                                }
                                if r.mirrored {
                                    mirrored(ui);
                                }
                                if r.suspect {
                                    warning(ui, t!("parts_list.suspect_tip"));
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    ui.add(egui::Label::new(&r.name).selectable(false).truncate());
                                });
                            });
                            return;
                        }
                        let text = egui::RichText::new(c.cell(r, g.cut, units));
                        let text = if c.dim().is_some_and(|(_, cut)| cut) { text.strong() } else { text };
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.add_space(CELL_PAD);
                            ui.add(egui::Label::new(text).selectable(false))
                        });
                    });
                }
                // A click opens its box, as OpenCutList's (decision 0069): the 3D selection
                // filters the list, the list selects nothing.
                let response = row.response().on_hover_cursor(egui::CursorIcon::PointingHand);
                crate::kit::handles::publish(|| format!("{handles}_row:{}", row_handle(r)), response.rect);
                if response.clicked() {
                    actions.push(Action::EditComponent(r.component));
                }
                // Hovered: its parts marked in the view, as the navigator's rows.
                if response.hovered() {
                    *hovered = Some(marks(r));
                    lit = Some(r.key());
                }
            });
        });
    lit
}

#[cfg(test)]
mod tests {
    use super::*;
    use skraft_model::{EntityPath, Id};

    #[test]
    fn a_part_is_selected_by_its_path_or_a_module_above_it() {
        let part = EntityPath::new(vec![Id(1), Id(2)], Id(3));
        assert!(leads_to(&part, &part));
        assert!(leads_to(&EntityPath::new(vec![Id(1)], Id(2)), &part), "its module, from the drop-up");
        assert!(leads_to(&EntityPath::root(Id(1)), &part), "the module at the top");
        assert!(!leads_to(&EntityPath::new(vec![Id(1)], Id(4)), &part), "another branch");
        assert!(!leads_to(&EntityPath::new(vec![Id(1), Id(2), Id(3)], Id(5)), &part), "below it");
    }

    #[test]
    fn a_total_is_its_number_and_its_unit() {
        assert_eq!(total_value(Total::Area(2.5e6), &Units::default()), (skraft_i18n::number("2.50"), "m²".to_owned()));
        assert_eq!(total_value(Total::Volume(1.5e6), &Units::default()).1, "m³");
    }

    #[test]
    fn a_length_header_says_the_unit_when_the_document_shows_it() {
        let mut units = Units { length: skraft_model::LengthUnit::Inch, ..Default::default() };
        assert_eq!(Column::Length.header(&units), Column::Length.label());
        units.symbol = true;
        assert!(Column::Length.header(&units).ends_with("(in)"));
        assert_eq!(Column::Quantity.header(&units), Column::Quantity.label());
    }

    #[test]
    fn the_strategy_orders_the_groups_and_letters_the_rows() {
        use skraft_model::cutlist::{GroupKey, PartKey, PartsSort, SortKey};
        let row = |name: &str, dims: [f64; 3], n: usize| Row {
            component: Id(0),
            material: None,
            name: name.into(),
            material_name: None,
            article: false,
            dims: Some(dims),
            paths: vec![EntityPath::new(Vec::new(), Id(1)); n],
            suspect: false,
            mirrored: false,
            number: 9,
        };
        let group = |name: &str, dim: StdDim, category: Category, rows: Vec<Row>| Group {
            kind: GroupKind::Material { material: Id(1), name: name.into(), dim, fit: Fit::Standard },
            category,
            cut: None,
            rows,
            total: None,
            mass: None,
            cost: None,
        };
        let bought =
            Group { kind: GroupKind::Bought, category: Category::Bought, cut: None, rows: vec![], total: None, mass: None, cost: None };
        // Thicknesses equal as shown, at 0.1: the length decides.
        let parts = vec![row("b", [100.0, 50.0, 18.0004], 1), row("a", [300.0, 50.0, 17.9998], 4), row("c", [300.0, 60.0, 18.0], 2)];
        let mut groups = vec![
            bought.clone(),
            group("Pin", StdDim::Thickness(27.0), Category::Solid, vec![]),
            group("CP", StdDim::Thickness(18.0), Category::Sheet, parts),
            group("CP", StdDim::Thickness(22.0), Category::Sheet, vec![]),
        ];
        let title = |g: &Group| match &g.kind {
            GroupKind::Material { name, dim, .. } => format!("{name} {}", dim_key(*dim)[0]),
            _ => "bought".to_owned(),
        };
        // OpenCutList's: by type, name, then the thickest first; the bought items last.
        arrange(&mut groups, &PartsSort::default(), 0.1);
        assert_eq!(groups.iter().map(title).collect::<Vec<_>>(), ["Pin 27", "CP 22", "CP 18", "bought"]);
        // Its rows the longest first, then the widest; lettered in that order.
        let rows = &groups[2].rows;
        assert_eq!(
            rows.iter().map(|r| (r.name.as_str(), r.letter())).collect::<Vec<_>>(),
            [("c", "A".to_owned()), ("a", "B".into()), ("b", "C".into())]
        );
        // Another: names first, the thinnest groups first.
        let s =
            PartsSort { groups: vec![SortKey::new(GroupKey::Thickness, true)], parts: vec![SortKey::new(PartKey::Name, true)] }.complete();
        arrange(&mut groups, &s, 0.1);
        assert_eq!(groups.iter().map(title).collect::<Vec<_>>(), ["CP 18", "CP 22", "Pin 27", "bought"]);
        assert_eq!(groups[0].rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert_eq!(groups[0].rows[0].letter(), "A");
    }

    #[test]
    fn a_part_keeps_its_whole_model_letter_when_filtered() {
        let row = |c: u64, name: &str, length: f64| Row {
            component: Id(c),
            material: None,
            name: name.into(),
            material_name: Some("Chêne".into()),
            article: false,
            dims: Some([length, 50.0, 18.0]),
            paths: vec![EntityPath::new(Vec::new(), Id(1))],
            suspect: false,
            mirrored: false,
            number: 0,
        };
        let group = |rows: Vec<Row>| Group {
            kind: GroupKind::Material { material: Id(1), name: "Chêne".into(), dim: StdDim::Thickness(18.0), fit: Fit::Standard },
            category: Category::Solid,
            cut: None,
            rows,
            total: None,
            mass: None,
            cost: None,
        };
        let s = PartsSort::default();
        let mut whole = vec![group(vec![row(1, "Montant", 800.0), row(2, "Tablette", 600.0), row(3, "Pied", 400.0)])];
        arrange(&mut whole, &s, 0.1);
        // « Tablette » alone: still B, not A.
        let filter = Filter { text: "TABLE".into() };
        let kept: Vec<Row> = whole[0].rows.iter().filter(|r| filter.keeps(r)).cloned().collect();
        let mut left = vec![group(kept)];
        arrange(&mut left, &s, 0.1);
        keep_letters(&mut left, &whole);
        assert_eq!(left[0].rows.iter().map(|r| (r.name.as_str(), r.letter())).collect::<Vec<_>>(), [("Tablette", "B".to_owned())]);
        // The material's name is searched too.
        assert!(Filter { text: "chene mont".into() }.keeps(&whole[0].rows[0]));
    }
}
