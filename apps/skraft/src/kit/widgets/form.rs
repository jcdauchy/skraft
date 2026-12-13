//! A modal box's form (docs/ui/interface.md#forms): two columns, the labels against the fields,
//! which all start at the same place; titled sections; a warning in a tinted box.

use super::button::OPTION_HEIGHT;
use super::choice::ChoiceList;
use super::field::{FieldLook, live_field};
use super::size;
use crate::kit::style;

/// A form's width in columns: the labels' take four ([`form_columns`]: as many as asked), the
/// fields' the next ones, the last stays empty but for a list's « − » and « + » and the « ? »;
/// and the room between the labels and the fields (points).
const COLUMNS: f32 = 12.0;
const LABEL_COLUMNS: f32 = 4.0;
pub(super) const LABEL_GAP: f32 = 12.0;
/// The room between two rows, and above a section but the first (points).
const ROW_GAP: f32 = 6.0;
const SECTION_GAP: f32 = 8.0;

/// A form being drawn, from its top: every room between its parts is its own, the caller adds
/// none.
pub(crate) struct Form<'u> {
    ui: &'u mut egui::Ui,
    /// The labels' column's width, its room to the fields included, and the fields' (points).
    labels: f32,
    fields: f32,
    /// Its rows depend on the one before them ([`Form::under`]).
    under: bool,
    /// Nothing drawn yet: a first section has no room above.
    first: bool,
}

/// A form across what `ui` has left, drawn by `add`: its rows one under the other, beside a
/// figure too (`ui` then laid out from left to right).
pub(crate) fn form<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut Form) -> R) -> R {
    form_columns(ui, LABEL_COLUMNS, add)
}

/// A [`form`] whose labels take `labels` columns of the twelve, the fields the rest but the last
/// (values at standards: 6, their standards chosen across the labels' column, as OpenCutList's).
pub(crate) fn form_columns<R>(ui: &mut egui::Ui, labels: f32, add: impl FnOnce(&mut Form) -> R) -> R {
    let column = ui.available_width() / COLUMNS;
    let (labels, fields) = (column * labels, column * (COLUMNS - 1.0 - labels));
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        add(&mut Form { ui, labels, fields, under: false, first: true })
    })
    .inner
}

impl Form<'_> {
    /// A section's title over a line: when the form has several.
    pub(crate) fn section(&mut self, title: &str) {
        self.section_gap();
        style::section_title(self.ui, title);
        self.section_line();
    }

    /// A section without a title, its line alone: rows of the section before, set apart, that no
    /// name would say better than their own labels.
    pub(crate) fn divider(&mut self) {
        self.section_gap();
        self.section_line();
    }

    fn section_gap(&mut self) {
        if !std::mem::take(&mut self.first) {
            self.ui.add_space(SECTION_GAP);
        }
    }

    fn section_line(&mut self) {
        let (_, line) = self.ui.allocate_space(egui::vec2(self.ui.available_width(), 1.0));
        self.ui.painter().hline(line.x_range(), line.top(), self.ui.visuals().widgets.noninteractive.bg_stroke);
    }

    /// Rows shown for the value of the one before them: right under it, their labels faint (an
    /// indent would not read against the fields).
    pub(crate) fn under<R>(&mut self, add: impl FnOnce(&mut Form) -> R) -> R {
        add(&mut Form { ui: self.ui, labels: self.labels, fields: self.fields, under: true, first: false })
    }

    /// A row: `label` against the fields' column, where `field` draws. What it answers, and
    /// where the label is.
    pub(crate) fn row<R>(&mut self, label: &str, lit: bool, field: impl FnOnce(&mut egui::Ui) -> R) -> (R, egui::Rect) {
        self.row_help(label, lit, "", field)
    }

    /// A [`row`](Self::row), what it is for under a « ? » in the last column (empty: none), as a
    /// list's.
    fn row_help<R>(&mut self, label: &str, lit: bool, help: &str, field: impl FnOnce(&mut egui::Ui) -> R) -> (R, egui::Rect) {
        let faint = self.under;
        self.first = false;
        let (labels, fields) = (self.labels, self.fields);
        let ui = &mut *self.ui;
        let row = egui::vec2(ui.available_width(), OPTION_HEIGHT);
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_ui_with_layout(row, layout, |ui| {
            let spacing = std::mem::take(&mut ui.spacing_mut().item_spacing.x);
            let label = label_column(ui, labels, label, lit, faint);
            ui.spacing_mut().item_spacing.x = spacing;
            let inner = ui.allocate_ui_with_layout(egui::vec2(fields, OPTION_HEIGHT), layout, field).inner;
            if !help.is_empty() {
                // The field already took the row's spacing after it: the rest of a list's room.
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space((size::GAP - spacing).max(0.0));
                size::help(ui, help);
            }
            (inner, label)
        })
        .inner
    }

    /// Several rows of fields under one `label`, level with the first: a
    /// [`size_list`](super::size_list), its fields as wide as the others, its « − » and « + »
    /// in the last column, its rows' grips between the label and them.
    pub(crate) fn rows<R>(&mut self, label: &str, fields: impl FnOnce(&mut egui::Ui) -> R) -> R {
        self.beside(label, 0.0, fields)
    }

    /// What is taller than a row under one `label`, level with its top, across the fields'
    /// column and the last (a material's colour and texture, a sequence's coats).
    pub(crate) fn block<R>(&mut self, label: &str, fields: impl FnOnce(&mut egui::Ui) -> R) -> R {
        self.beside(label, 0.0, fields)
    }

    /// What spans the form's whole width, its labels' column included: `add` gets the labels'
    /// column's width, its room to the fields included ([`std_attributes`](super::std_attributes),
    /// whose standards are chosen there).
    pub(crate) fn wide<R>(&mut self, add: impl FnOnce(&mut egui::Ui, f32) -> R) -> R {
        self.first = false;
        let (labels, width) = (self.labels, self.labels + self.fields + size::TOOLS);
        self.ui.allocate_ui_with_layout(egui::vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| add(ui, labels)).inner
    }

    /// [`rows`](Self::rows) and [`block`](Self::block): `room` between the label's column and
    /// the fields, taken from the label's.
    fn beside<R>(&mut self, label: &str, room: f32, fields: impl FnOnce(&mut egui::Ui) -> R) -> R {
        self.first = false;
        let (labels, faint) = (self.labels, self.under);
        let width = self.fields + size::TOOLS;
        self.ui
            .horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                label_column(ui, labels - room, label, false, faint);
                ui.add_space(room);
                ui.allocate_ui_with_layout(egui::vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), fields).inner
            })
            .inner
    }

    /// A number (`text`, in the egui field `id`), its unit within the field, across the fields'
    /// column as every field. Where its label is, for a figure's leader to it.
    pub(crate) fn number(&mut self, id: egui::Id, text: &mut String, f: FormField) -> egui::Rect {
        let field = |ui: &mut egui::Ui| {
            let look = FieldLook {
                hint: None,
                tip: None,
                // Across the fields' column, as every field of a form.
                width: ui.available_width(),
                align: egui::Align2::RIGHT_CENTER,
                lit: false,
                bad: f.bad,
                addon: None,
                unit: f.unit,
                handle: Some(f.handle.to_owned()),
                // A number: its « × » puts 0 back.
                reset: Some("0"),
            };
            live_field(ui, id, text, look)
        };
        self.row_help(f.label, f.lit, f.help, field).1
    }

    /// A choice among values listed, across the fields' column (`values[chosen]` shown): the
    /// index of one picked other than the chosen one. Published as `handle`, its values as
    /// `<handle>:<k>`.
    pub(crate) fn list(&mut self, label: &str, values: &[FormValue], chosen: usize, handle: &str) -> Option<usize> {
        self.list_icons(label, values, &[], chosen, handle)
    }

    /// [`Self::list`], each value `icons`' icon before its label (a material's type), the value
    /// chosen's before it in the field; none given, none shown.
    pub(crate) fn list_icons(
        &mut self,
        label: &str,
        values: &[FormValue],
        icons: &[egui::ImageSource<'static>],
        chosen: usize,
        handle: &str,
    ) -> Option<usize> {
        let pick = |ui: &mut egui::Ui| {
            let mut picked = None;
            let shown = values.get(chosen).map(|v| v.label.clone()).unwrap_or_default();
            let mut field = ChoiceList::new(handle, shown).handle(handle).width(ui.available_width());
            if let Some(icon) = icons.get(chosen) {
                field = field.icon(icon.clone());
            }
            field.show(ui, |list| {
                for (i, v) in values.iter().enumerate() {
                    let clicked = if icons.is_empty() {
                        list.option(i == chosen, v.enabled, &v.label, &v.help)
                    } else {
                        list.option_icon(i == chosen, v.enabled, icons.get(i).cloned(), &v.label, &v.help)
                    };
                    if clicked && i != chosen {
                        picked = Some(i);
                    }
                }
            });
            picked
        };
        self.row(label, false, pick).0
    }

    /// A small faint line in the fields' column: what the values above make.
    pub(crate) fn note(&mut self, text: impl Into<String>) {
        self.first = false;
        let (labels, fields) = (self.labels, self.fields);
        self.ui.horizontal_top(|ui| {
            // As high as its text, not as a button.
            ui.spacing_mut().interact_size.y = 0.0;
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(labels);
            ui.allocate_ui_with_layout(egui::vec2(fields, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.add(egui::Label::new(style::caption(text.into())).wrap());
            });
        });
    }
}

/// A row's label in its column, `width` wide with its room to the fields' column: where the
/// label is.
fn label_column(ui: &mut egui::Ui, width: f32, label: &str, lit: bool, faint: bool) -> egui::Rect {
    let mut text = egui::RichText::new(label);
    if lit {
        let size = egui::TextStyle::Body.resolve(ui.style()).size;
        text = text.font(style::semibold(size)).color(ui.visuals().selection.stroke.color);
    } else if faint {
        text = text.color(ui.visuals().weak_text_color());
    }
    let width = (width - LABEL_GAP).max(0.0);
    let column = egui::vec2(width, OPTION_HEIGHT);
    let rect = ui
        .allocate_ui_with_layout(column, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.set_min_width(width);
            ui.add(egui::Label::new(text).truncate()).rect
        })
        .inner;
    ui.add_space(LABEL_GAP);
    rect
}

/// A number's row in a form ([`Form::number`]).
pub(crate) struct FormField<'a> {
    pub(crate) label: &'a str,
    /// Within the field, after the number, faint (`mm`).
    pub(crate) unit: &'a str,
    /// Its value being typed, read in a figure beside the form: the label in semibold, in the
    /// accent's ink, as the figure's leader to it.
    pub(crate) lit: bool,
    /// What is typed cannot be read: the field outlined in the error colour.
    pub(crate) bad: bool,
    /// Its name among the named handles (docs/control-protocol.md).
    pub(crate) handle: &'a str,
    /// What it is for, under a « ? » in the last column (empty: none).
    pub(crate) help: &'a str,
}

/// A value of a form's list ([`Form::list`]): its label, what it does (the open list's note), whether it can be
/// chosen.
pub(crate) struct FormValue {
    pub(crate) label: String,
    pub(crate) help: String,
    pub(crate) enabled: bool,
}

/// A warning in a box tinted with the error colour, its sign before it, wrapped to the width.
pub(crate) fn warning_box(ui: &mut egui::Ui, text: &str) {
    let error = ui.visuals().error_fg_color;
    egui::Frame::new()
        .fill(error.gamma_multiply(0.08))
        .stroke(egui::Stroke::new(1.0, error.gamma_multiply(0.35)))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.add(super::warning(ui));
                ui.add(egui::Label::new(text).wrap());
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::widgets::ChoiceList;

    /// Tab goes from a field's text to the next field, Shift+Tab back: never on a frame, its
    /// « × », a row's grip, its « − » or « + ».
    #[test]
    fn tab_goes_from_field_to_field() {
        use super::super::field::live_area;
        let ctx = egui::Context::default();
        let ids = ["a", "b", "area", "c"].map(egui::Id::unique);
        let list = std::cell::Cell::new(egui::Id::NULL);
        let mut texts = ["1", "2", "x", "3"].map(String::from);
        let mut rows = [["10", "20", "1"].map(String::from), Default::default()];
        let mut frame = |modifiers| {
            let tab = egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers };
            for events in [vec![tab], Vec::new()] {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 600.0))),
                    events,
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| {
                    let [a, b, area, c] = &mut texts;
                    let field = |label| FormField { label, unit: "mm", lit: false, bad: false, handle: "", help: "" };
                    form(ui, |f| {
                        f.number(ids[0], a, field("A"));
                        f.row("L", false, |ui| list.set(ChoiceList::new("list", "x").show(ui, |_| {}).id));
                        f.number(ids[1], b, field("B"));
                        let texts =
                            size::SizeTexts { unit: "mm", quantity: "Q", hints: ["", "", ""], none: "", add: "", remove: "", help: "" };
                        f.rows("S", |ui| {
                            let mut shown: Vec<size::SizeRow> = rows
                                .iter_mut()
                                .map(|[l, w, q]| size::SizeRow { dims: vec![l, w], quantity: Some(q), bad: (false, false) })
                                .collect();
                            size::size_list(ui, "sizes", &texts, None, true, &mut shown)
                        });
                        f.block("D", |ui| {
                            let look = FieldLook {
                                hint: None,
                                tip: None,
                                width: ui.available_width(),
                                align: egui::Align2::LEFT_TOP,
                                lit: false,
                                bad: false,
                                addon: None,
                                unit: "",
                                handle: None,
                                reset: None,
                            };
                            live_area(ui, ids[2], area, look, 3)
                        });
                        f.number(ids[3], c, field("C"));
                    });
                })
                .textures_delta
                .clear();
            }
            ctx.memory(|m| m.focused())
        };
        frame(egui::Modifiers::NONE);
        ctx.memory_mut(|m| m.request_focus(ids[0]));
        let cell = |k, c| size::cell_id("sizes", k, c);
        let order = [ids[0], list.get(), ids[1], cell(0, 0), cell(0, 1), cell(0, 2), cell(1, 0), cell(1, 1), cell(1, 2), ids[2], ids[3]];
        for next in &order[1..] {
            assert_eq!(frame(egui::Modifiers::NONE), Some(*next));
        }
        for back in order[..order.len() - 1].iter().rev() {
            assert_eq!(frame(egui::Modifiers::SHIFT), Some(*back));
        }
        assert_eq!(texts[2], "x", "Tab types nothing in a text of several lines");
    }

    #[test]
    fn rows_stay_one_under_the_other_beside_a_figure() {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(470.0, 300.0))),
            ..Default::default()
        };
        let mut fields = Vec::new();
        ctx.run_ui(input, |ui| {
            fields.clear();
            ui.horizontal_top(|ui| {
                ui.allocate_space(egui::vec2(116.0, 92.0));
                form(ui, |f| {
                    for label in ["One", "A longer one"] {
                        fields.push(f.row(label, false, |ui| ui.allocate_space(egui::vec2(50.0, 20.0)).1).0);
                    }
                });
            });
        })
        .textures_delta
        .clear();
        let [a, b] = fields[..] else { panic!("{fields:?}") };
        assert_eq!(a.left(), b.left(), "the fields start at the same place");
        assert!(a.left() > 116.0 + LABEL_GAP && b.top() > a.bottom(), "{a:?} {b:?}");
    }
}
