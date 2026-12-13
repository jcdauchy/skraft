//! A sort's keys in their order (docs/ui/interface.md#widgets): OpenCutList's sort strategy.

use super::button::{IconButton, Look, OPTION_HEIGHT};
use super::size::{Framed, ListLook, RowOut, list_frame};
use crate::kit::style::Tip;
use crate::kit::{handles, icons};

/// A grip's width at a key's left end (points).
const GRIP: f32 = 22.0;
/// A direction button's side, and its room at a key's right end (points).
const DIRECTION: f32 = 20.0;
const DIRECTION_ROOM: f32 = 28.0;

/// A key of a [`sort_list`]: its name and its direction.
pub(crate) struct SortRow<'a> {
    pub(crate) label: &'a str,
    pub(crate) ascending: bool,
}

/// The texts of a [`sort_list`]: the direction buttons' tips.
pub(crate) struct SortTexts<'a> {
    pub(crate) ascending: &'a str,
    pub(crate) descending: &'a str,
}

/// What a [`sort_list`] was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortEvent {
    /// The key dragged goes to this place.
    Move(usize, usize),
    /// The key's direction turned.
    Flip(usize),
}

/// A sort's keys in their order, OpenCutList's sort strategy: each key one box across the list —
/// its grip, its name, its direction's button at its right end (ascending: the short lines
/// first; a click turns it) —, dragged anywhere but on its button to where the line shows (the
/// form lists' `list_frame`); none added nor taken out. Handles: `<id>:grip:<k>` (the box),
/// `<id>:direction:<k>`.
pub(crate) fn sort_list(ui: &mut egui::Ui, id: &str, texts: &SortTexts, rows: &[SortRow]) -> Option<SortEvent> {
    let look = ListLook { add: "", remove: "", none: None, fixed: 0, addable: false, removable: false, help: "" };
    let mut event = None;
    let framed = list_frame(ui, id, rows.len(), false, &look, |ui, k, width, movable| {
        let row = &rows[k];
        let sense = if movable { egui::Sense::DRAG } else { egui::Sense::hover() };
        let (rect, r) = ui.allocate_exact_size(egui::vec2(width, OPTION_HEIGHT), sense);
        let r = if movable { r.on_hover_cursor(egui::CursorIcon::Grab) } else { r };
        let v = ui.visuals();
        let lit = r.hovered() || r.dragged();
        let stroke = if lit { v.widgets.hovered.bg_stroke } else { v.widgets.noninteractive.bg_stroke };
        ui.painter().rect(rect, v.widgets.inactive.corner_radius, v.faint_bg_color, stroke, egui::StrokeKind::Inside);
        if movable {
            let grip = egui::Rect::from_min_size(rect.min, egui::vec2(GRIP, OPTION_HEIGHT));
            super::input::paint_grip(ui, grip, lit);
        }
        let name = rect.with_min_x(rect.left() + GRIP).with_max_x(rect.right() - DIRECTION_ROOM);
        let font = egui::TextStyle::Body.resolve(ui.style());
        ui.painter_at(name).text(name.left_center(), egui::Align2::LEFT_CENTER, row.label, font, ui.visuals().text_color());
        let (icon, tip) = if row.ascending { (icons::SORT_ASCENDING, texts.ascending) } else { (icons::SORT_DESCENDING, texts.descending) };
        let at =
            egui::Rect::from_center_size(egui::pos2(rect.right() - DIRECTION_ROOM / 2.0, rect.center().y), egui::Vec2::splat(DIRECTION));
        let b =
            IconButton::new(icon, DIRECTION, 14.0).look(Look::Veil).untabbed().show_at(ui, at, ui.scope_id().with((id, "direction", k)));
        let b = b.tip(tip);
        handles::publish(|| format!("{id}:direction:{k}"), b.rect);
        if b.clicked() {
            event = Some(SortEvent::Flip(k));
        }
        RowOut { add: false, grip: movable.then_some(r) }
    });
    match framed {
        Some(Framed::Move(from, to)) => Some(SortEvent::Move(from, to)),
        _ => event,
    }
}
