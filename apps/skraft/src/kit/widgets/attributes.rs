//! A form's list of values at standards (docs/ui/interface.md#forms), OpenCutList's editor of
//! standard attributes (`jquery.ladb.editor-std-attributes.js`): a value by default, then a value
//! at each standard chosen, each an amount and its unit (`jquery.ladb.textinput-number-with-unit.js`).
//! Its rows are a [`list_frame`]'s, its values [`TextInput`]s, as a [`size_list`](super::size_list)'s.

use super::button::OPTION_HEIGHT;
use super::choice::{ChoiceList, choice_item};
use super::form::LABEL_GAP;
use super::input::{TextInput, Tool, ToolKind, grip};
use super::size::{Framed, ListLook, RowOut, cell, cell_id, list_frame};
use crate::kit::handles;

/// The grip's room before a standard (points).
const GRIP: f32 = 16.0;

/// A row of a [`std_attributes`]: the default's (no standard) or a standard's.
pub(crate) struct AttrRow<'a> {
    /// Among the list's standards; none: the default, the first row.
    pub(crate) key: Option<usize>,
    /// As typed: empty, none.
    pub(crate) amount: &'a mut String,
    /// Among `units`.
    pub(crate) unit: usize,
    /// The units it may be given in, those from `imperial_from` after a line.
    pub(crate) units: &'a [String],
    pub(crate) imperial_from: usize,
    /// What is typed cannot be read.
    pub(crate) bad: bool,
}

/// What the user did in a [`std_attributes`] this frame, other than typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AttrEvent {
    Add,
    Remove(usize),
    /// The row takes this standard.
    Key(usize, usize),
    /// The row takes this unit.
    Unit(usize, usize),
    /// The row dragged by its grip goes to this place (never before the default).
    Move(usize, usize),
}

/// A standard a value is given at, as its list and its field show it: its first part, then its
/// second after a bar, if any (OpenCutList's `19mm | 2800mm x 2070mm`).
pub(crate) struct StdKey {
    pub(crate) first: String,
    pub(crate) then: Option<String>,
}

impl StdKey {
    /// Laid out: the first part in bold and the second faint in the field (`field`), both plain
    /// in the list.
    fn job(&self, ui: &egui::Ui, field: bool) -> egui::text::LayoutJob {
        let size = egui::TextStyle::Body.resolve(ui.style()).size;
        let (ink, weak) = (ui.visuals().text_color(), ui.visuals().weak_text_color());
        let format =
            |font: egui::FontId, color| egui::TextFormat { font_id: font, color, valign: egui::Align::Center, ..Default::default() };
        let plain = egui::FontId::proportional(size);
        let mut job = egui::text::LayoutJob::default();
        let first = if field { crate::kit::style::semibold(size) } else { plain.clone() };
        job.append(&self.first, 0.0, format(first, ink));
        if let Some(then) = &self.then {
            job.append("|", 8.0, format(plain.clone(), weak.gamma_multiply(0.6)));
            job.append(then, 8.0, format(plain, if field { weak } else { ink }));
        }
        job
    }
}

/// The texts of a [`std_attributes`].
pub(crate) struct AttrTexts<'a> {
    /// The attribute's name, the default's label (« Masse volumique »).
    pub(crate) label: &'a str,
    pub(crate) add: &'a str,
    pub(crate) remove: &'a str,
    /// What the values are for, under a « ? » beside the default (empty: none).
    pub(crate) help: &'a str,
}

/// Values at standards, as OpenCutList lays them in a form ([`Form::wide`](super::Form::wide),
/// `labels` its labels' column): the default first, `label` in the labels' column, its field in
/// the fields'; then a row per standard, its standard chosen among `keys` across the labels'
/// column (each once: those of the other rows greyed), its grip before it, its value under the
/// default's. A value's field holds its unit, a pill on the left listing the others, its amount
/// on the right, its « × ». « + » adds a row, greyed once every standard has one, not shown
/// without any.
/// Handles: `<id>:<row>` the value, `<id>:<row>:key`, `<id>:<row>:unit` and its menu's `…:<k>`,
/// `<id>:<row>:clear`, `<id>:grip:<row>`, `<id>:remove:<row>`, `<id>:add`.
pub(crate) fn std_attributes(
    ui: &mut egui::Ui,
    id: &str,
    texts: &AttrTexts,
    labels: f32,
    keys: &[StdKey],
    rows: &mut [AttrRow],
) -> Option<AttrEvent> {
    let used: Vec<usize> = rows.iter().filter_map(|r| r.key).collect();
    let more = used.len() < keys.len();
    let count = rows.len();
    let fixed = usize::from(rows.first().is_some_and(|r| r.key.is_none()));
    // Without standards, only the default: no « + ».
    let look =
        ListLook { add: texts.add, remove: texts.remove, none: None, fixed, addable: !keys.is_empty(), removable: true, help: texts.help };
    // The grip and the standard across the labels' column, then the room to the fields.
    let key_width = (labels - GRIP - LABEL_GAP).max(40.0);
    let mut event = None;
    let framed = list_frame(ui, id, count, more, &look, |ui, k, width, show_grip| {
        let row = &mut rows[k];
        let grip = if show_grip {
            Some(grip(ui, GRIP))
        } else {
            ui.add_space(GRIP);
            None
        };
        match row.key {
            None => {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(key_width, OPTION_HEIGHT), egui::Sense::hover());
                let font = egui::TextStyle::Body.resolve(ui.style());
                let ink = ui.visuals().text_color();
                ui.painter_at(rect).text(rect.right_center(), egui::Align2::RIGHT_CENTER, texts.label, font, ink);
            }
            Some(key) => {
                let jobs: Vec<egui::text::LayoutJob> = keys.iter().map(|std| std.job(ui, false)).collect();
                let mut list = ChoiceList::new((id, k, "key"), "").width(key_width).handle(format!("{id}:{k}:key"));
                if let Some(shown) = keys.get(key) {
                    list = list.rich(shown.job(ui, true));
                }
                list.show(ui, |list| {
                    for (i, job) in jobs.into_iter().enumerate() {
                        // A line between the groups of one first part, as OpenCutList's.
                        if i > 0 && keys[i].first != keys[i - 1].first {
                            list.separator();
                        }
                        let free = i == key || !used.contains(&i);
                        if list.option(i == key, free, job, "") && i != key {
                            event = Some(AttrEvent::Key(k, i));
                        }
                    }
                });
            }
        }
        ui.add_space(LABEL_GAP);
        let field = (width - GRIP - key_width - LABEL_GAP).max(60.0);
        if let Some(e) = amount_field(ui, id, k, field, row) {
            event = event.or(Some(e));
        }
        RowOut { add: false, grip }
    });
    let event = match framed {
        Some(Framed::Add) => Some(AttrEvent::Add),
        Some(Framed::Remove(k)) => Some(AttrEvent::Remove(k)),
        Some(Framed::Move(from, to)) => Some(AttrEvent::Move(from, to)),
        None => event,
    };
    // A row added takes the focus.
    if event == Some(AttrEvent::Add) {
        ui.memory_mut(|m| m.request_focus(cell_id(id, count, 0)));
    }
    event
}

/// A row's value, a [`TextInput`] `width` wide: its unit a pill on the left, a click on it
/// listing the others; its amount typed on the right; its « × ».
fn amount_field(ui: &mut egui::Ui, id: &str, k: usize, width: f32, row: &mut AttrRow) -> Option<AttrEvent> {
    let menu_id = egui::Id::unique("std_attributes_unit").with((id, k));
    let focused = ui.memory(|m| m.has_focus(cell_id(id, k, 0)));
    let open = egui::Popup::is_id_open(ui.ctx(), menu_id);
    let unit = row.units.get(row.unit).map_or("", String::as_str);
    let clear = skraft_i18n::t!("common.clear");
    let shown = TextInput::new(egui::Id::unique("std_attributes_field").with((id, k)), width)
        .state(focused || open, false)
        .bad(row.bad)
        .handle(Some(format!("{id}:{k}")))
        .left(Tool::Pill(unit))
        .right(Tool::Clear { tip: &clear })
        .show(ui, |ui, at| {
            cell(ui, id, (k, 0), at, row.amount, ("", ""), None, false);
        });
    let mut event = None;
    if shown.clicked(ToolKind::Clear) {
        row.amount.clear();
        ui.memory_mut(|m| m.request_focus(cell_id(id, k, 0)));
    }
    if let Some(pill) = shown.tool(ToolKind::Pill) {
        egui::Popup::menu(pill).id(menu_id).style(crate::kit::style::menu).show(|ui| {
            for (i, label) in row.units.iter().enumerate() {
                if i == row.imperial_from && i > 0 {
                    ui.separator();
                }
                let r = choice_item(ui, i == row.unit, label.as_str());
                handles::publish(|| format!("{id}:{k}:unit:{i}"), r.rect);
                if r.clicked() && i != row.unit {
                    event = Some(AttrEvent::Unit(k, i));
                }
            }
        });
    }
    if shown.frame.clicked() {
        ui.memory_mut(|m| m.request_focus(cell_id(id, k, 0)));
    }
    event
}
