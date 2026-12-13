//! A form's list of sizes (docs/ui/interface.md#forms), OpenCutList's sizes editor
//! (`jquery.ladb.editor-sizes.js`, `jquery.ladb.textinput-size.js`), and the frame of a form's
//! lists of rows, the values at standards' too ([`list_frame`]).

use super::button::{IconButton, Look, OPTION_HEIGHT};
use super::field::{field_stroke, select_all};
use super::input::{TextInput, Tool, ToolKind};
use super::menu::MenuEntry;
use crate::kit::style::Tip;
use crate::kit::{handles, icons};

/// The room between two rows, and between a row and its « − » (points).
pub(super) const GAP: f32 = 6.0;
/// The side of « + » and « − » (points).
const TOOL: f32 = 20.0;
/// What a list's « − » takes after its fields, its room before it included (points).
pub(super) const TOOLS: f32 = GAP + TOOL;
/// The margin within a field, and the room of its « x » (points).
const PAD: f32 = 6.0;
const CROSS: f32 = 28.0;
/// The room between a size's unit and its quantity's label: each value reads as a zone of its
/// own (points).
const ZONE: f32 = 12.0;
const QUANTITY: f32 = 34.0;

/// A faint « ? » in a form's last column (a list's, a field's), `text` under the pointer;
/// nothing for no text.
pub(super) fn help(ui: &mut egui::Ui, text: &str) {
    if text.is_empty() {
        return;
    }
    let ink = ui.visuals().weak_text_color();
    IconButton::new(icons::HELP, TOOL, 14.0).inert(true).ink(ink).show(ui).tip(text);
}

/// A row of a [`size_list`]: one size, and how many there are.
pub(crate) struct SizeRow<'a> {
    /// Its length, and its width when it has one: as typed, or as shown when it is picked.
    pub(crate) dims: Vec<&'a mut String>,
    /// None: a size without quantity (a standard size, a size alone: [`size_input`]).
    pub(crate) quantity: Option<&'a mut String>,
    /// What cannot be read: one of its dimensions, its quantity.
    pub(crate) bad: (bool, bool),
}

/// What the user did in a [`size_list`] this frame, other than typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SizeEvent {
    Add,
    Remove(usize),
    /// The row takes the offered size of this index.
    Pick(usize, usize),
    /// The row dragged by its grip goes to this place, the others moving up or down.
    Move(usize, usize),
    /// The last entry of the menu of sizes.
    Action,
}

/// The sizes picked in a [`size_list`] rather than typed.
pub(crate) struct Offered<'a> {
    /// Those no row has yet.
    pub(crate) sizes: &'a [String],
    /// The menu's last entry, after a separator (« Ajouter une taille »).
    pub(crate) action: &'a str,
}

/// The texts of a [`size_list`].
pub(crate) struct SizeTexts<'a> {
    /// Within each field, faint: after a dimension, and before the quantity (« Qté »).
    pub(crate) unit: &'a str,
    pub(crate) quantity: &'a str,
    /// Shown faint in an empty cell: the length's, the width's, the quantity's (« ∞ »).
    pub(crate) hints: [&'a str; 3],
    /// Shown for no row (« Aucune »).
    pub(crate) none: &'a str,
    pub(crate) add: &'a str,
    pub(crate) remove: &'a str,
    /// What the list is for, under a « ? » beside « + » (empty: none).
    pub(crate) help: &'a str,
}

/// A list of sizes, each with its quantity, in one field a row: « 2440 mm x 1220 mm Qté ∞ ».
/// Typed, `x` (or `;`) goes to the next cell, its « × » empties it; `offered`, a click lists the
/// sizes left. The rows are a [`list_frame`]'s, their grips inside their fields when `sortable`
/// (not for values kept sorted: a material's standards). The keys `+` and
/// `-` add and remove rows in a cell. A click on « Aucun » adds the first. Handles: `<id>:<row>`
/// the field, `<id>:<row>:<cell>` its typed cells, `<id>:<row>:clear`, `<id>:grip:<row>`,
/// `<id>:remove:<row>`, `<id>:add`, `<id>:pick:<k>` and `<id>:action` in its menu.
pub(crate) fn size_list(
    ui: &mut egui::Ui,
    id: &str,
    texts: &SizeTexts,
    offered: Option<Offered>,
    sortable: bool,
    rows: &mut [SizeRow],
) -> Option<SizeEvent> {
    let mut event = None;
    let count = rows.len();
    let more = offered.as_ref().is_none_or(|o| !o.sizes.is_empty());
    let look = ListLook {
        add: texts.add,
        remove: texts.remove,
        none: Some(texts.none),
        fixed: 0,
        addable: true,
        removable: true,
        help: texts.help,
    };
    let framed = list_frame(ui, id, count, more, &look, |ui, k, width, grip| {
        let (e, grip) = size_field(ui, id, k, width, texts, offered.as_ref(), &mut rows[k], (true, grip && sortable));
        let add = e == Some(SizeEvent::Add);
        event = event.or(e);
        RowOut { add, grip }
    });
    let event = match framed {
        Some(Framed::Add) => Some(SizeEvent::Add),
        Some(Framed::Remove(k)) => Some(SizeEvent::Remove(k)),
        Some(Framed::Move(from, to)) => Some(SizeEvent::Move(from, to)),
        None => event.filter(|e| *e != SizeEvent::Add || more),
    };
    // A typed row added takes the focus, and the last one left does once one is removed by
    // its key.
    if offered.is_none() {
        let typing = (0..count).any(|k| (0..3).any(|c| ui.memory(|m| m.has_focus(cell_id(id, k, c)))));
        match event {
            Some(SizeEvent::Add) => ui.memory_mut(|m| m.request_focus(cell_id(id, count, 0))),
            Some(SizeEvent::Remove(_)) if typing && count > 1 => ui.memory_mut(|m| m.request_focus(cell_id(id, count - 2, 0))),
            _ => {}
        }
    }
    event
}

/// Moves the item `from` of `items` to `to`, the others in between shifting: what a list's
/// [`SizeEvent::Move`] or `AttrEvent::Move` asks of the values behind its rows.
pub(crate) fn move_row<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from < items.len() && to < items.len() {
        let item = items.remove(from);
        items.insert(to, item);
    }
}

/// What a list's frame says ([`list_frame`]): its « + » or a row's ask, a row's « − », a row
/// dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Framed {
    Add,
    Remove(usize),
    /// The row dragged by its grip goes to this place.
    Move(usize, usize),
}

/// The texts of a list's frame, and how many of its first rows have no « − » nor grip (a
/// default).
pub(super) struct ListLook<'a> {
    pub(super) add: &'a str,
    pub(super) remove: &'a str,
    /// The field shown for no row, a click adding the first; none: nothing.
    pub(super) none: Option<&'a str>,
    pub(super) fixed: usize,
    /// Whether rows can be added at all: else no « + » (values at standards, none being any).
    pub(super) addable: bool,
    /// Whether its rows can be taken out: else no « − » (a sort's keys, all always there).
    pub(super) removable: bool,
    /// What the list is for, under a « ? » in the last column: on its first row when it does not
    /// move (a default), else beside « + » (empty: none).
    pub(super) help: &'a str,
}

/// What a row of a [`list_frame`] tells it: it asked for one more (a key), its grip.
pub(super) struct RowOut {
    pub(super) add: bool,
    pub(super) grip: Option<egui::Response>,
}

/// The one mould of a form's lists of rows, OpenCutList's editors': each row drawn by `row` (its
/// index, the width it takes exactly, whether it shows a grip) then, after the same room, its
/// « − » — or the list's « ? » on a default row —; « + » under them, under the rows' right end,
/// enabled when `more`, the « ? » after it. With two rows or more that can move, `row` shows a
/// grip and gives it back: dragged, a line shows where the row goes, put there on release
/// (OpenCutList's `sortable`). A row added keeps « + » in sight. Handles: `<id>:grip:<row>`,
/// `<id>:remove:<row>`, `<id>:add`, `<id>:none`.
pub(super) fn list_frame(
    ui: &mut egui::Ui,
    id: &str,
    count: usize,
    more: bool,
    look: &ListLook,
    mut row: impl FnMut(&mut egui::Ui, usize, f32, bool) -> RowOut,
) -> Option<Framed> {
    let mut event = None;
    // No « − » nor « + »: the rows as wide as the list.
    let tools = if look.removable || look.addable { TOOLS } else { 0.0 };
    let width = (ui.available_width() - tools).max(60.0);
    ui.scope(|ui| {
        // Every room its own: the rows' parts laid edge to edge, the rows `GAP` apart.
        ui.spacing_mut().item_spacing = egui::vec2(0.0, GAP);
        if count == 0
            && let Some(none) = look.none
        {
            let (rect, response) = ui.allocate_exact_size(egui::vec2(width, OPTION_HEIGHT), egui::Sense::click());
            // Tab's stop while the list is empty, Space adding its first row.
            let focused = ui.memory(|m| m.has_focus(response.id));
            let v = ui.visuals();
            let stroke = field_stroke(v, focused, false, response.hovered());
            ui.painter().rect(rect, v.widgets.inactive.corner_radius, v.extreme_bg_color, stroke, egui::StrokeKind::Inside);
            text(ui, rect.shrink2(egui::vec2(PAD, 0.0)), egui::Align2::LEFT_CENTER, none);
            handles::publish(|| format!("{id}:none"), rect);
            if response.clicked() {
                event = Some(Framed::Add);
            }
        }
        let movable = count.saturating_sub(look.fixed) > 1;
        let dragged_id = egui::Id::unique("list_frame_dragged").with(id);
        let dragged = ui.data(|d| d.get_temp::<usize>(dragged_id)).filter(|k| *k < count);
        let mut rects = Vec::with_capacity(count);
        for k in 0..count {
            let r = ui.horizontal(|ui| {
                let out = row(ui, k, width, movable && k >= look.fixed);
                if out.add {
                    event = event.or(Some(Framed::Add));
                }
                if let Some(grip) = out.grip {
                    handles::publish(|| format!("{id}:grip:{k}"), grip.rect);
                    if grip.drag_started() {
                        ui.data_mut(|d| d.insert_temp(dragged_id, k));
                    }
                }
                ui.add_space(GAP);
                if k < look.fixed {
                    if k == 0 {
                        help(ui, look.help);
                    }
                    return;
                }
                if !look.removable {
                    return;
                }
                let r = IconButton::new(icons::MINUS, TOOL, 12.0).look(Look::Framed).untabbed().show(ui).tip(look.remove);
                handles::publish(|| format!("{id}:remove:{k}"), r.rect);
                if r.clicked() {
                    event = Some(Framed::Remove(k));
                }
            });
            rects.push(r.response.rect);
        }
        // A row dragged: where it would go, shown by a line between the rows; put there on
        // release.
        if let Some(from) = dragged {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let y = ui.ctx().pointer_latest_pos().map_or(rects[from].center().y, |p| p.y);
            let place = (look.fixed..count).filter(|k| rects[*k].center().y < y).count() + look.fixed;
            let line_y = match place {
                p if p >= count => rects[count - 1].bottom() + GAP / 2.0,
                p => rects[p].top() - GAP / 2.0,
            };
            let x = rects[from].left()..=rects[from].left() + width;
            ui.painter().hline(x, line_y, egui::Stroke::new(2.0, ui.visuals().selection.stroke.color));
            if ui.input(|i| i.pointer.any_released()) {
                ui.data_mut(|d| d.remove::<usize>(dragged_id));
                let to = if place > from { place - 1 } else { place };
                if to != from {
                    event = Some(Framed::Move(from, to));
                }
            }
        }
        // Nothing to add, ever: no « + » (greyed, it says that all are there for now).
        if !look.addable {
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space((width - TOOL).max(0.0));
            let r = IconButton::new(icons::ADD, TOOL, 12.0).look(Look::Framed).enabled(more).untabbed().show(ui).tip(look.add);
            handles::publish_enabled(|| format!("{id}:add"), r.rect, more);
            // The row added pushes the button down: kept in sight, to add another.
            let added = egui::Id::unique("size_list_added").with(id);
            if ui.data(|d| d.get_temp::<usize>(added)).is_some_and(|before| count > before) {
                ui.data_mut(|d| d.remove::<usize>(added));
                r.scroll_to_me(None);
            }
            if r.clicked() {
                event = Some(Framed::Add);
            }
            if look.fixed == 0 {
                ui.add_space(GAP);
                help(ui, look.help);
            }
            if event == Some(Framed::Add) {
                if more {
                    ui.data_mut(|d| d.insert_temp(added, count));
                } else {
                    event = None;
                }
            }
        });
    });
    event
}

/// A size alone, across `ui`, in one field: « 500 mm x 300 mm », `x` (or `;`) going from the
/// length to the width, its « × » emptying it. `bad`: it cannot be read. Handles as a
/// [`size_list`]'s row 0.
pub(crate) fn size_input(ui: &mut egui::Ui, id: &str, unit: &str, hints: [&str; 2], dims: Vec<&mut String>, bad: bool) {
    let texts = SizeTexts { unit, quantity: "", hints: [hints[0], hints[1], ""], none: "", add: "", remove: "", help: "" };
    let width = ui.available_width();
    size_field(ui, id, 0, width, &texts, None, &mut SizeRow { dims, quantity: None, bad: (bad, false) }, (false, false));
}

/// The quantity's cell.
const QUANTITY_CELL: usize = 2;

/// The egui field of a cell: 0 the length, 1 the width, 2 the quantity.
pub(super) fn cell_id(id: &str, row: usize, cell: usize) -> egui::Id {
    egui::Id::unique("size_list").with((id, row, cell))
}

/// One row's field, `width` wide, a [`TextInput`]: its grip on its left when `grip`, its « × »
/// (typed) or its menu's chevron (`offered`) on its right; `listed`, in a list (its keys `+` and
/// `-`). What the user did, and the grip's response.
#[allow(clippy::too_many_arguments)]
fn size_field(
    ui: &mut egui::Ui,
    id: &str,
    k: usize,
    width: f32,
    texts: &SizeTexts,
    offered: Option<&Offered>,
    row: &mut SizeRow,
    (listed, grip): (bool, bool),
) -> (Option<SizeEvent>, Option<egui::Response>) {
    let focused = (0..3).any(|c| ui.memory(|m| m.has_focus(cell_id(id, k, c))));
    let menu_id = egui::Id::unique("size_list_menu").with((id, k));
    let open = egui::Popup::is_id_open(ui.ctx(), menu_id);
    let clear = skraft_i18n::t!("common.clear");
    let mut input = TextInput::new(egui::Id::unique("size_list_field").with((id, k)), width)
        .state(focused || open, false)
        .bad(row.bad.0 || row.bad.1)
        .handle(Some(format!("{id}:{k}")));
    if grip {
        input = input.left(Tool::Grip);
    }
    input = match offered {
        Some(_) => input.right(Tool::Chevron),
        None => input.right(Tool::Clear { tip: &clear }),
    };
    let alone = row.quantity.is_none();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let shown = input.show(ui, |ui, inner| {
        // From the right: the quantity, its label; the dimensions share the rest.
        let mut right = inner.right();
        let mut take = |w: f32| {
            right -= w;
            egui::Rect::from_x_y_ranges(right..=right + w, inner.y_range())
        };
        let quantity = take(if alone { 0.0 } else { QUANTITY });
        let wide = |t: &str| ui.painter().layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::PLACEHOLDER).size().x;
        if !alone {
            let label = take(wide(texts.quantity) + ZONE);
            text(ui, label, egui::Align2::RIGHT_CENTER, texts.quantity);
        }
        let n = row.dims.len().max(1);
        let each = ((right - inner.left() - CROSS * (n - 1) as f32) / n as f32).max(10.0);
        let dims: Vec<egui::Rect> = (0..n)
            .map(|c| {
                egui::Rect::from_min_size(
                    egui::pos2(inner.left() + c as f32 * (each + CROSS), inner.top()),
                    egui::vec2(each, inner.height()),
                )
            })
            .collect();
        for d in dims.iter().skip(1) {
            let cross = egui::Rect::from_x_y_ranges(d.left() - CROSS..=d.left(), inner.y_range());
            text(ui, cross, egui::Align2::CENTER_CENTER, "x");
        }
        let mut event = None;
        for (c, (at, value)) in dims.iter().zip(row.dims.iter_mut()).enumerate() {
            if offered.is_some() {
                let (painter, v) = (ui.painter_at(*at), ui.visuals());
                let unit = painter.text(at.right_center(), egui::Align2::RIGHT_CENTER, texts.unit, font.clone(), v.weak_text_color());
                let end = egui::pos2(unit.left() - ui.spacing().icon_spacing, at.center().y);
                painter.text(end, egui::Align2::RIGHT_CENTER, value.as_str(), font.clone(), v.text_color());
                continue;
            }
            let next = if c + 1 < n { Some(c + 1) } else { (!alone).then_some(QUANTITY_CELL) };
            event = event.or(cell(ui, id, (k, c), *at, value, (texts.hints[c.min(1)], texts.unit), next, listed));
        }
        if let Some(value) = &mut row.quantity {
            event = event.or(cell(ui, id, (k, QUANTITY_CELL), quantity, value, (texts.hints[2], ""), None, true));
        }
        event
    });
    let mut event = shown.inner;
    if shown.clicked(ToolKind::Clear) {
        row.dims.iter_mut().for_each(|d| d.clear());
        if let Some(q) = &mut row.quantity {
            q.clear();
        }
        ui.memory_mut(|m| m.request_focus(cell_id(id, k, 0)));
    }
    match offered {
        None => {
            if shown.frame.clicked() {
                ui.memory_mut(|m| m.request_focus(cell_id(id, k, 0)));
            }
        }
        Some(offered) => {
            let response = shown.frame.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
            egui::Popup::menu(&response).id(menu_id).style(crate::kit::style::menu).show(|ui| {
                crate::kit::style::menu_under(ui, width);
                for (i, size) in offered.sizes.iter().enumerate() {
                    if MenuEntry::new(size.as_str()).handle(format!("{id}:pick:{i}")).show(ui) {
                        event = Some(SizeEvent::Pick(k, i));
                    }
                }
                if !offered.sizes.is_empty() {
                    ui.separator();
                }
                if MenuEntry::new(format!("{}…", offered.action)).icon(icons::ADD).handle(format!("{id}:action")).show(ui) {
                    event = Some(SizeEvent::Action);
                }
            });
        }
    }
    (event, shown.tool(ToolKind::Grip).cloned())
}

/// A typed cell (its row, its place) of a field, frameless, right-aligned; `next`, the cell `x` goes to, if
/// any; `listed`, in a list, `+` and `-` add and remove rows (else typed: `500+20`).
#[allow(clippy::too_many_arguments)]
pub(super) fn cell(
    ui: &mut egui::Ui,
    id: &str,
    (k, c): (usize, usize),
    at: egui::Rect,
    value: &mut String,
    (hint, unit): (&str, &str),
    next: Option<usize>,
    listed: bool,
) -> Option<SizeEvent> {
    let field = cell_id(id, k, c);
    let mut event = None;
    // Its keys, taken before the field sees them.
    if ui.memory(|m| m.has_focus(field)) {
        match take_key(ui, c == QUANTITY_CELL, listed) {
            Some(Key::Next) => {
                if let Some(next) = next {
                    ui.memory_mut(|m| m.request_focus(cell_id(id, k, next)));
                }
            }
            Some(Key::Add) => event = Some(SizeEvent::Add),
            Some(Key::Remove) => event = Some(SizeEvent::Remove(k)),
            None => {}
        }
    }
    let weak = ui.visuals().weak_text_color();
    let mut edit = egui::TextEdit::singleline(value)
        .id(field)
        .frame(egui::Frame::NONE)
        .desired_width(at.width())
        .min_size(at.size())
        .align(egui::Align2::RIGHT_CENTER)
        .hint_text(hint);
    if !unit.is_empty() {
        edit = edit.suffix(egui::RichText::new(unit).color(weak));
    }
    let builder = egui::UiBuilder::new().id_salt(field).max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center));
    // A child of its own: the cell leaves the row's cursor after the whole field.
    let r = ui.new_child(builder).add(edit);
    handles::publish(|| format!("{id}:{k}:{c}"), at);
    if r.gained_focus() {
        select_all(ui, &r, value);
    }
    event
}

/// A key of the list, typed in a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Next,
    Add,
    Remove,
}

/// The list's key that the text `typed` is; in a quantity, a comma is none's and goes nowhere.
fn key(typed: &str, quantity: bool, listed: bool) -> Option<Key> {
    match typed {
        "x" | "X" | ";" => Some(Key::Next),
        "," if quantity => Some(Key::Next),
        "+" if listed => Some(Key::Add),
        "-" if listed => Some(Key::Remove),
        _ => None,
    }
}

/// The first key of the list typed this frame, taken from the input.
fn take_key(ui: &egui::Ui, quantity: bool, listed: bool) -> Option<Key> {
    ui.input_mut(|i| {
        let (at, found) = i.events.iter().enumerate().find_map(|(at, e)| match e {
            egui::Event::Text(t) => key(t, quantity, listed).map(|k| (at, k)),
            _ => None,
        })?;
        i.events.remove(at);
        Some(found)
    })
}

/// `text` in `rect`, faint, cut to it.
pub(super) fn text(ui: &egui::Ui, rect: egui::Rect, align: egui::Align2, text: &str) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter_at(rect).text(align.pos_in_rect(&rect), align, text, font, ui.visuals().weak_text_color());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of a typed list of `rows`, with `events`.
    fn frame(ctx: &egui::Context, rows: &mut [[String; 3]], events: Vec<egui::Event>) -> Option<SizeEvent> {
        let texts = SizeTexts {
            unit: "mm",
            quantity: "Qty",
            hints: ["Length", "Width", "1"],
            none: "None",
            add: "Add",
            remove: "Remove",
            help: "",
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0))),
            events,
            ..Default::default()
        };
        let mut event = None;
        ctx.run_ui(input, |ui| {
            let mut shown: Vec<SizeRow> =
                rows.iter_mut().map(|[l, w, q]| SizeRow { dims: vec![l, w], quantity: Some(q), bad: (false, false) }).collect();
            event = event.or(size_list(ui, "test", &texts, None, true, &mut shown));
        })
        .textures_delta
        .clear();
        event
    }

    fn typed(t: &str) -> Vec<egui::Event> {
        vec![egui::Event::Text(t.to_owned())]
    }

    #[test]
    fn a_size_is_typed_in_one_go() {
        let ctx = egui::Context::default();
        let mut rows = vec![[String::new(), String::new(), String::new()]];
        frame(&ctx, &mut rows, Vec::new());
        ctx.memory_mut(|m| m.request_focus(cell_id("test", 0, 0)));
        frame(&ctx, &mut rows, Vec::new());
        for t in ["1850", "x", "900", "x", "2"] {
            assert_eq!(frame(&ctx, &mut rows, typed(t)), None);
            frame(&ctx, &mut rows, Vec::new());
        }
        assert_eq!(rows[0], ["1850", "900", "2"]);
        assert_eq!(frame(&ctx, &mut rows, typed("x")), None);
        assert_eq!(rows[0][2], "2", "nothing after the quantity");
    }

    #[test]
    fn plus_adds_a_row_that_takes_the_focus_and_minus_removes_it() {
        let ctx = egui::Context::default();
        let mut rows = vec![["1".to_owned(), "2".to_owned(), String::new()]];
        frame(&ctx, &mut rows, Vec::new());
        ctx.memory_mut(|m| m.request_focus(cell_id("test", 0, 2)));
        frame(&ctx, &mut rows, Vec::new());
        assert_eq!(frame(&ctx, &mut rows, typed("+")), Some(SizeEvent::Add));
        rows.push(Default::default());
        frame(&ctx, &mut rows, Vec::new());
        assert!(ctx.memory(|m| m.has_focus(cell_id("test", 1, 0))));
        assert_eq!(frame(&ctx, &mut rows, typed("-")), Some(SizeEvent::Remove(1)));
        rows.pop();
        frame(&ctx, &mut rows, Vec::new());
        assert!(ctx.memory(|m| m.has_focus(cell_id("test", 0, 0))));
        assert_eq!(rows[0], ["1", "2", ""], "the keys are not typed");
    }

    #[test]
    fn sums_are_typed_in_a_size_alone() {
        assert_eq!(key("+", false, false), None);
        assert_eq!(key("-", false, false), None);
        assert_eq!(key(",", false, false), None, "a decimal comma");
        assert_eq!(key("x", false, false), Some(Key::Next));
        assert_eq!(key("+", false, true), Some(Key::Add));
    }
}
