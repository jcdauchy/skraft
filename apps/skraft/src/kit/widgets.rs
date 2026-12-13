//! The widgets the interface's screens share (docs/ui/interface.md#widgets): a screen draws
//! its buttons, fields and rows with these rather than its own.

use crate::kit::icons;

mod attributes;
mod block;
mod button;
mod card;
mod choice;
pub(crate) mod color;
mod field;
mod form;
mod input;
mod keypad;
mod menu;
mod modal;
mod preset;
mod segmented;
mod size;
mod sort;
mod tabs;
mod tile;
mod tree;

pub(crate) use attributes::{AttrEvent, AttrRow, AttrTexts, StdKey, std_attributes};
pub(crate) use block::{BlockLook, band_block, row_band};
pub(crate) use button::{
    Confirm, IconButton, LabelButton, Look, MenuFace, OPTION_HEIGHT, TextButton, VEIL_RADIUS, bar_menu, confirm_buttons, menu_open,
    option_button, veil, warning_flag,
};
pub(crate) use card::{Face, HEAD_PAD, card_slide, card_slides, card_title};
pub(crate) use choice::{ChoiceList, Choices, choice_field, choice_item};
pub(crate) use field::{
    Field, FieldLook, cut_label, field_stroke, focus_ring, framed_field, live_area, live_field, live_link, rename_field,
};
pub(crate) use form::{Form, FormField, FormValue, form, form_columns, warning_box};
pub(crate) use keypad::{KeypadAct, keypad};
pub(crate) use menu::{MenuEntry, PinEvent, PinItem, PinMenu, PinTexts, command_item, drop_up, is_toggle, pin_list, pin_menu, unpin_menu};
pub(crate) use modal::{FORM_WIDTH, ModalBox};
// Only the update dialog names it, on the desktop.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use modal::ModalParts;
pub(crate) use preset::{ActionBox, BoxAnswer, BoxPart, PresetMenu};
pub(crate) use segmented::{Segment, choice_bar, segmented, segmented_sized};
pub(crate) use size::{Offered, SizeEvent, SizeRow, SizeTexts, move_row, size_input, size_list};
pub(crate) use sort::{SortEvent, SortRow, SortTexts, sort_list};
pub(crate) use tabs::{Corners, TAB_ROW_HEIGHT, TabStrip, TabsAlign, TabsGround, open_tab};
pub(crate) use tile::{count_badge, tile_outline};
pub(crate) use tree::{
    Fold, RENAMING, Tick, TreeLine, band_color, hidden_color, paint_drag_ghost, path_rail, set_drag_ghost, start_rename, tick, tree_line,
    tree_row,
};

/// How [`keycaps`] draws its keys.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Keycaps {
    /// The field's fill, a thicker edge at its bottom.
    Plain,
    /// Outlined and written in the selection's ink: a shortcut being typed.
    Lit,
    /// Hollow and dimmed: a key that cannot be changed.
    Fixed,
}

/// A key cap's padding, the gap between two caps; a cap's height (the body text's, plus 4).
const KEY_PAD: f32 = 5.0;
const KEY_GAP: f32 = 3.0;
fn key_height(ui: &egui::Ui) -> f32 {
    (ui.text_style_height(&egui::TextStyle::Body) + 4.0).round()
}

/// One key cap: `key` laid out, as wide as it needs (at least square).
fn key_galley(ui: &egui::Ui, key: &str, ink: egui::Color32) -> (std::sync::Arc<egui::Galley>, egui::Vec2) {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let g = ui.painter().layout_no_wrap(key.to_owned(), font, ink);
    let height = key_height(ui);
    let width = (g.size().x + 2.0 * KEY_PAD).max(height);
    (g, egui::vec2(width, height))
}

/// Paints one key cap at `cap`, as `look` says; `hovered` takes the hovered widgets' edge.
fn paint_key(ui: &egui::Ui, cap: egui::Rect, g: std::sync::Arc<egui::Galley>, look: Keycaps, hovered: bool) {
    let visuals = ui.visuals();
    let (ink, mut edge, fill) = key_colors(visuals, look);
    if hovered {
        edge = visuals.widgets.hovered.bg_stroke.color;
    }
    let radius = egui::CornerRadius::same(4);
    // The edge, one point thicker at the bottom: a key, not a field (a fixed one flat).
    if look != Keycaps::Fixed {
        ui.painter().rect_filled(cap.translate(egui::vec2(0.0, 1.0)), radius, edge);
    }
    ui.painter().rect(cap, radius, fill, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    ui.painter().galley(cap.center() - g.size() / 2.0, g, ink);
}

/// A look's ink, edge and fill.
fn key_colors(visuals: &egui::Visuals, look: Keycaps) -> (egui::Color32, egui::Color32, egui::Color32) {
    match look {
        Keycaps::Plain => (visuals.text_color(), visuals.widgets.noninteractive.bg_stroke.color, visuals.widgets.inactive.weak_bg_fill),
        Keycaps::Lit => (visuals.selection.stroke.color, visuals.selection.stroke.color, visuals.selection.bg_fill),
        Keycaps::Fixed => (visuals.weak_text_color(), visuals.widgets.noninteractive.bg_stroke.color, egui::Color32::TRANSPARENT),
    }
}

/// A shortcut drawn as the keys to press (`⇧` `⌘` `S`), each a key cap, as `look` says. Laid
/// right to left from `right` (the right end of its middle line); the rect it covers.
pub fn keycaps(ui: &egui::Ui, keys: &[String], right: egui::Pos2, look: Keycaps) -> egui::Rect {
    let (ink, _, _) = key_colors(ui.visuals(), look);
    let mut x = right.x;
    let mut covered = egui::Rect::NOTHING;
    for key in keys.iter().rev() {
        let (g, size) = key_galley(ui, key, ink);
        let cap = egui::Rect::from_min_max(egui::pos2(x - size.x, right.y - size.y / 2.0), egui::pos2(x, right.y + size.y / 2.0));
        paint_key(ui, cap, g, look, false);
        covered = covered.union(cap);
        x -= size.x + KEY_GAP;
    }
    covered
}

/// A modifier key as a toggle (a gesture's ⇧ ⌃ ⌥ ⌘): one key cap, lit while `on`, plain when
/// off, its edge the hovered widgets' under the pointer; at least `min_width` wide. Clicked, it
/// flips `on`.
pub fn key_toggle(ui: &mut egui::Ui, key: &str, on: &mut bool, min_width: f32) -> egui::Response {
    let look = if *on { Keycaps::Lit } else { Keycaps::Plain };
    let (ink, _, _) = key_colors(ui.visuals(), look);
    let (g, size) = key_galley(ui, key, ink);
    // One point more below: the cap's thicker bottom edge.
    let (rect, mut r) = ui.allocate_exact_size(egui::vec2(size.x.max(min_width), size.y + 1.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let cap = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), size.y));
        paint_key(ui, cap, g, look, r.hovered() || r.has_focus());
    }
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), *on, key));
    r
}

/// The warning sign before an error to correct (a part in several pieces, a shortcut's
/// conflict), in the error colour, as high as the text.
pub fn warning(ui: &egui::Ui) -> egui::Image<'static> {
    let side = ui.text_style_height(&egui::TextStyle::Body);
    egui::Image::new(icons::WARNING).fit_to_exact_size(egui::vec2(side, side)).tint(ui.visuals().error_fg_color)
}

/// The ink of what a row tells about what it shows, apart from what is clicked on it
/// (OpenCutList's blue info icons): the parts list's marks, the navigator's.
pub fn info_ink(ui: &egui::Ui) -> egui::Color32 {
    if ui.visuals().dark_mode { egui::Color32::from_rgb(110, 160, 220) } else { egui::Color32::from_rgb(51, 110, 180) }
}

/// A mark that only tells, `icon` in the [`info_ink`], its tip `tip` under the pointer: what a
/// row is (mirrored, made by a generator, shaping others, bought), never clicked.
pub fn info_mark(ui: &mut egui::Ui, icon: egui::ImageSource<'static>, tip: String) -> egui::Response {
    let (rect, mark) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    egui::Image::new(icon).tint(info_ink(ui)).paint_at(ui, rect);
    crate::kit::style::Tip::tip(mark, tip)
}

/// A short vertical line between a row's [`info_mark`]s and its buttons (OpenCutList's), only
/// when it has some.
pub fn info_separator(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(1.0, 12.0), egui::Sense::hover());
    ui.painter().vline(rect.center().x, rect.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
}

/// The mark of the two ends of a link: a part shaping others, a body shaped by one; in `ink`,
/// its row's (the selection's on a selected row).
pub fn linked_mark(ui: &egui::Ui, ink: egui::Color32) -> egui::Image<'static> {
    let side = ui.text_style_height(&egui::TextStyle::Body) - 2.0;
    egui::Image::new(icons::LINKED).fit_to_exact_size(egui::vec2(side, side)).tint(ink)
}

/// The same chain, small, on the bottom right corner of an icon at `on`: a body shaped by a link,
/// on its sign. A disc of `ground`, its row's background, cuts the icon under it.
pub fn linked_badge(ui: &egui::Ui, on: egui::Rect, ink: egui::Color32, ground: egui::Color32) {
    const SIDE: f32 = 9.0;
    let center = on.right_bottom() - egui::vec2(SIDE / 2.0 - 2.0, SIDE / 2.0 - 2.0);
    badge(ui, egui::Rect::from_center_size(center, egui::Vec2::splat(SIDE + 2.0)), icons::LINKED, SIDE, ink, ground);
}

/// A badge: `icon`, `glyph` points wide, in `ink`, on a disc of `ground` filling `disc`, which
/// cuts what is under it (a linked body's sign, a locked colour).
pub fn badge(ui: &egui::Ui, disc: egui::Rect, icon: egui::ImageSource<'static>, glyph: f32, ink: egui::Color32, ground: egui::Color32) {
    ui.painter().circle_filled(disc.center(), disc.width() / 2.0, ground);
    egui::Image::new(icon).tint(ink).paint_at(ui, egui::Rect::from_center_size(disc.center(), egui::Vec2::splat(glyph)));
}

/// The side of a badge over a picture: a colour box's, a texture's (points).
pub const BADGE: f32 = 18.0;

/// A [`BADGE`] square in `on`'s corner `corner`, a little inside it.
pub fn badge_rect(on: egui::Rect, corner: egui::Align2) -> egui::Rect {
    corner.align_size_within_rect(egui::Vec2::splat(BADGE), on.shrink(3.0))
}

/// A badge's ground over a picture: the panel's, a little see-through, readable over any colour
/// or image.
pub fn picture_ground(ui: &egui::Ui) -> egui::Color32 {
    ui.visuals().panel_fill.gamma_multiply(0.85)
}

/// A badge in `on`'s corner `corner` showing `icon` (a lock).
pub fn picture_badge(ui: &egui::Ui, on: egui::Rect, corner: egui::Align2, icon: egui::ImageSource<'static>, glyph: f32) {
    badge(ui, badge_rect(on, corner), icon, glyph, ui.visuals().text_color(), picture_ground(ui));
}

/// A button as a badge in `on`'s corner `corner`, on its disc (a texture's ✕ and ↻), under the
/// key `id`.
pub fn badge_button(
    ui: &mut egui::Ui,
    on: egui::Rect,
    corner: egui::Align2,
    icon: egui::ImageSource<'static>,
    glyph: f32,
    id: egui::Id,
) -> egui::Response {
    let rect = badge_rect(on, corner);
    ui.painter().circle_filled(rect.center(), BADGE / 2.0, picture_ground(ui));
    IconButton::new(icon, BADGE, glyph).untabbed().show_at(ui, rect, id)
}
