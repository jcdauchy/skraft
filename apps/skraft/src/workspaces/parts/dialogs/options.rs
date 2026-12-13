//! The parts list's options (docs/ui/parts-list.md#sorting): its « Tri » tab, the groups' and the
//! parts' sort strategies, OpenCutList's (docs/decisions/0081-parts-list-sort-strategy.md). An
//! action box (decision 0067): what it validates is the document's, kept beside it; its presets
//! and « Mes valeurs par défaut » the user's.

use skraft_i18n::t;
use skraft_model::cutlist::{GroupKey, PartKey, PartsSort, SortKey};

use crate::docs::DocId;
use crate::kit::widgets::{ActionBox, BoxAnswer, BoxPart, PresetMenu, SortEvent, SortRow, SortTexts, form, move_row, sort_list};
use crate::presets::{Preset, PresetEvent};

impl Preset for PartsSort {
    const DICTIONARY: &'static str = "parts_sort";

    /// OpenCutList's strategies ([`PartsSort::default`]).
    fn origin(_units: &skraft_model::Units) -> Self {
        PartsSort::default()
    }
}

/// A group key's name.
fn group_label(k: GroupKey) -> String {
    match k {
        GroupKey::Type => t!("parts_options.group_key.type"),
        GroupKey::Name => t!("parts_options.group_key.name"),
        GroupKey::Width => t!("parts_options.group_key.width"),
        GroupKey::Thickness => t!("parts_options.group_key.thickness"),
    }
}

/// A part key's name.
fn part_label(k: PartKey) -> String {
    match k {
        PartKey::Thickness => t!("parts_options.part_key.thickness"),
        PartKey::Length => t!("parts_options.part_key.length"),
        PartKey::Width => t!("parts_options.part_key.width"),
        PartKey::Quantity => t!("parts_options.part_key.quantity"),
        PartKey::Name => t!("parts_options.part_key.name"),
    }
}

/// The box open on a document's parts list.
pub struct Dialog {
    pub doc: DocId,
    pub sort: PartsSort,
    menu: PresetMenu,
}

/// What the user did in the box this frame.
pub enum Answer {
    Open,
    Cancel,
    /// Validated: the document's strategy.
    Run(PartsSort),
    /// The presets' menu decided this, on the box's strategy.
    Preset(PresetEvent, PartsSort),
}

impl Dialog {
    pub fn new(doc: DocId, sort: PartsSort) -> Dialog {
        Dialog { doc, sort, menu: PresetMenu::default() }
    }

    /// Draws the box; `names`, the named presets of the strategies.
    pub fn show(&mut self, ctx: &egui::Context, names: &[String]) -> Answer {
        let mut menu = std::mem::take(&mut self.menu);
        let box_ = ActionBox::new("parts_options", t!("parts_options.title"), t!("parts_options.ok"))
            .subject(t!("parts_list.title"))
            .tabs(vec![t!("parts_options.tab_sort")])
            .guide("parts");
        let (answer, event) = box_.show(ctx, Some((&mut menu, names)), |ui, part| {
            if part == BoxPart::Tab(0) {
                form(ui, |f| {
                    let texts = (t!("parts_options.ascending_tip"), t!("parts_options.descending_tip"));
                    let texts = SortTexts { ascending: &texts.0, descending: &texts.1 };
                    // Across the form, as OpenCutList's: each key a box.
                    f.section(&t!("parts_options.groups"));
                    f.wide(|ui, _| {
                        centred(ui, &t!("parts_options.groups_note"), |ui| {
                            strategy(ui, "parts_options:groups", &texts, &mut self.sort.groups, group_label)
                        })
                    });
                    f.section(&t!("parts_options.parts"));
                    f.wide(|ui, _| {
                        centred(ui, &t!("parts_options.parts_note"), |ui| {
                            strategy(ui, "parts_options:parts", &texts, &mut self.sort.parts, part_label)
                        })
                    });
                });
            }
        });
        self.menu = menu;
        if let Some(event) = event {
            return Answer::Preset(event, self.sort.clone());
        }
        match answer {
            BoxAnswer::Open | BoxAnswer::Side => Answer::Open,
            BoxAnswer::Cancel => Answer::Cancel,
            BoxAnswer::Run => Answer::Run(self.sort.clone()),
        }
    }
}

/// `note` then `add`, in a column two thirds of `ui`'s width, centred (OpenCutList's: 8 of 12).
fn centred(ui: &mut egui::Ui, note: &str, add: impl FnOnce(&mut egui::Ui)) {
    let width = ui.available_width();
    let column = (width * 8.0 / 12.0).round();
    ui.horizontal(|ui| {
        ui.add_space(((width - column) / 2.0).round());
        ui.allocate_ui_with_layout(egui::vec2(column, 0.0), egui::Layout::top_down(egui::Align::Center), |ui| {
            ui.set_width(column);
            ui.add(egui::Label::new(crate::kit::style::caption(note)).wrap());
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), add);
        });
    });
}

/// A strategy's keys as a [`sort_list`], published as `id`: dragged into their order, each its
/// direction turned.
fn strategy<K: Copy>(ui: &mut egui::Ui, id: &str, texts: &SortTexts, keys: &mut Vec<SortKey<K>>, label: fn(K) -> String) {
    let labels: Vec<String> = keys.iter().map(|k| label(k.key)).collect();
    let rows: Vec<SortRow> = keys.iter().zip(&labels).map(|(k, l)| SortRow { label: l, ascending: k.ascending }).collect();
    match sort_list(ui, id, texts, &rows) {
        Some(SortEvent::Move(from, to)) => move_row(keys, from, to),
        Some(SortEvent::Flip(k)) => keys[k].ascending = !keys[k].ascending,
        None => {}
    }
}
