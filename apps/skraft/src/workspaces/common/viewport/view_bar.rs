//! The view bar (docs/ui/view-bar.md): a column of buttons over the left edge of
//! the view, the camera's and the display's commands; the user pins those it shows, as the
//! ribbon's and the quick tools'.

use egui::{Popup, Rect, RectAlign, Sense, StrokeKind, vec2};
use skraft_i18n::t;

use crate::commands::{Action, CommandView};
use crate::kit::icons;
use crate::kit::style::Tip;
use crate::kit::widgets::{IconButton, Look, PinEvent, PinItem, PinMenu, PinTexts, pin_menu};
use crate::window::dock::Dock;

/// The standard views' button: not a command of the registry, it opens their menu.
pub const VIEWS: &str = "view.views";
/// The standard views, in its menu.
const STANDARD_VIEWS: [&str; 6] = ["view.top", "view.front", "view.right", "view.back", "view.left", "view.iso"];

/// The commands the bar can show, in its order.
pub const COMMANDS: &[&str] = &[
    VIEWS,
    "view.zoom_extents",
    "view.zoom_selection",
    "view.parallel",
    "view.xray",
    "view.hide_rest_of_model",
    "view.hide_rest_of_part",
    "view.section",
    "view.grid",
    "view.axes",
    "view.guides",
    "view.silhouettes",
    "view.show_hidden",
];

/// Pinned by default.
pub const DEFAULT: &[&str] = &[VIEWS, "view.zoom_extents", "view.parallel", "view.xray", "view.hide_rest_of_model", "view.section"];

/// A button's side and its icon's: the floating bars' (the option bar's, the quick tools' card's).
pub const BUTTON: f32 = crate::kit::style::BAR_BUTTON;
pub const ICON: f32 = crate::kit::style::BAR_ICON;
/// The ▾ button's height.
const MORE: f32 = 16.0;
/// The grip's height, at the bar's head.
const GRIP: f32 = 10.0;

pub fn pinned(pins: &Option<Vec<String>>) -> Vec<&'static str> {
    crate::workspaces::common::viewport::pins::pinned(COMMANDS, DEFAULT, pins)
}

pub fn toggle(pins: &mut Option<Vec<String>>, id: &'static str) {
    crate::workspaces::common::viewport::pins::toggle(COMMANDS, DEFAULT, pins, id);
}

pub fn move_to(pins: &mut Option<Vec<String>>, id: &'static str, before: Option<&'static str>) {
    crate::workspaces::common::viewport::pins::move_to(COMMANDS, DEFAULT, pins, id, before);
}

/// The bar's width, frame included, as [`bar`] draws it.
pub fn width(style: &egui::Style) -> f32 {
    BUTTON + frame(style).total_margin().sum().x
}

/// The bar's card; the quick tools' card is the same.
pub fn frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::window(style).inner_margin(3.0)
}

/// Where the bar goes: the side it is docked to, the left edge of each slot (left, right), as
/// the side panels' two columns: beside the column (`xs`), or at the view's edge (`edges`) when
/// the bar's top is below the column's cards (`clear`); and its height's place: centered on
/// `center`, within `heights`.
pub struct Place {
    pub side: Dock,
    pub xs: [f32; 2],
    pub edges: [f32; 2],
    pub clear: [f32; 2],
    pub heights: egui::Rangef,
    pub center: f32,
}

impl Place {
    /// The top left corner of the slot of `side` for a bar `height` tall.
    fn slot(&self, side: Dock, height: f32) -> egui::Pos2 {
        let top = (self.center - height / 2.0).min(self.heights.max - height).max(self.heights.min);
        let k = slot(side);
        egui::pos2(if top >= self.clear[k] { self.edges[k] } else { self.xs[k] }, top)
    }
}

fn slot(side: Dock) -> usize {
    match side {
        Dock::Left => 0,
        Dock::Right => 1,
    }
}

/// The bar in its slot, kept inside `view`; its grip dragged, it follows the pointer, the slot
/// it would go to lit, and is put in the one on the pointer's side when let go. Gives its slot
/// (where it is drawn but while dragged).
pub fn bar(
    ctx: &egui::Context,
    view: Rect,
    place: &Place,
    pins: &Option<Vec<String>>,
    views: &[CommandView],
    actions: &mut Vec<Action>,
) -> Rect {
    let pinned = pinned(pins);
    // While its grip is dragged: the pointer from the bar's corner.
    let grab_id = egui::Id::unique("view_bar_grab");
    let grab = ctx.data(|d| d.get_temp::<egui::Vec2>(grab_id));
    let pointer = ctx.pointer_latest_pos();
    // Its size as last drawn: centered before this frame's is known (a frame whose height
    // changed is discarded below).
    let size_id = grab_id.with("size");
    let size = ctx.data(|d| d.get_temp::<egui::Vec2>(size_id));
    let home = place.slot(place.side, size.map_or(0.0, |s| s.y));
    let at = match (grab, pointer) {
        (Some(g), Some(p)) => p - g,
        _ => home,
    };
    let target = pointer.map_or(place.side, |p| if p.x < view.center().x { Dock::Left } else { Dock::Right });
    if grab.is_some() {
        // The slot it goes to, as a docked card's empty column.
        let size = size.unwrap_or(vec2(BUTTON, BUTTON));
        let r = Rect::from_min_size(place.slot(target, size.y), size);
        let accent = ctx.global_style().visuals.selection.bg_fill;
        let painter = ctx.layer_painter(egui::LayerId::new(crate::kit::depth::MARKS, grab_id.with("drop")));
        painter.rect(r, 6.0, accent.gamma_multiply(0.25), egui::Stroke::new(1.5, accent), StrokeKind::Inside);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    let side = place.side;
    // Hovered on the last frame (or a menu of it open): the bar is drawn before egui knows
    // this frame's.
    let hovered_id = egui::Id::unique("view_bar_hovered");
    let hovered = ctx.data(|d| d.get_temp::<bool>(hovered_id)).unwrap_or(false);
    let mut menu_open = false;
    let response = egui::Area::new(egui::Id::unique("view_bar")).fixed_pos(at).constrain_to(view).show(ctx, |ui| {
        crate::kit::style::translucent(frame(ui.style()), hovered).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.vertical(|ui| {
                let g = grip(ui);
                if g.drag_started()
                    && let Some(p) = pointer
                {
                    ctx.data_mut(|d| d.insert_temp(grab_id, p - at));
                }
                if g.drag_stopped() && grab.is_some() {
                    ctx.data_mut(|d| d.remove::<egui::Vec2>(grab_id));
                    if target != side {
                        actions.push(Action::ViewBarSide(target));
                    }
                }
                let mut items = Vec::new();
                for &id in &pinned {
                    if id == VIEWS {
                        let (item, open) = views_button(ui, side, views, actions);
                        menu_open |= open;
                        items.push(item);
                    } else if let Some(c) = views.iter().find(|v| v.id == id) {
                        items.extend(button(ui, c, actions));
                    }
                }
                // A button dragged along the column moves it.
                if let Some((id, before)) =
                    crate::workspaces::common::viewport::pins::reorder(ui, egui::Id::unique("view_bar_drag"), true, &items)
                {
                    actions.push(Action::ViewMove(id, before));
                }
                menu_open |= more(ui, side, &pinned, views, actions);
            });
        });
    });
    let drawn = response.response.rect.size();
    if size != Some(drawn) {
        ctx.data_mut(|d| d.insert_temp(size_id, drawn));
        // Placed for another height: drawn again (past egui's passes, at the next frame).
        ctx.request_discard("view bar resized");
        ctx.request_repaint();
    }
    let now = response.response.contains_pointer() || menu_open;
    if now != hovered {
        ctx.data_mut(|d| d.insert_temp(hovered_id, now));
        ctx.request_repaint();
    }
    Rect::from_min_size(home, drawn)
}

/// A button's rect and response, its background when hovered or `lit`, its icon.
fn icon_button(ui: &mut egui::Ui, handle: &str, icon: egui::ImageSource<'static>, lit: bool, enabled: bool) -> egui::Response {
    let response = IconButton::new(icon, BUTTON, ICON).look(Look::Bar).lit(lit).enabled(enabled).show(ui);
    crate::kit::handles::publish_enabled(|| format!("view_bar:{handle}"), response.rect, enabled);
    response
}

/// A command's button: lit while on (perspective: while not parallel), its name in the tip;
/// right click unpins it, a drag moves it.
fn button(ui: &mut egui::Ui, c: &CommandView, actions: &mut Vec<Action>) -> Option<crate::workspaces::common::viewport::pins::Item> {
    let icon = icons::command(c.id)?;
    let tip = if c.id == "view.parallel" { t!("toolbar.perspective") } else { c.tip() };
    let response = icon_button(ui, c.id, icon.clone(), lit(c), c.enabled).tip(tip);
    if response.clicked() && c.enabled {
        actions.push(Action::Command(c.id));
    }
    unpin_menu(&response, c.id, actions);
    Some(crate::workspaces::common::viewport::pins::Item { id: c.id, rect: response.rect, response, icon })
}

/// A toggle's button is lit while it is on; perspective / parallel's while in perspective
/// (the command toggles parallel).
fn lit(c: &CommandView) -> bool {
    if c.id == "view.parallel" { c.checked == Some(false) } else { c.checked == Some(true) }
}

/// The pin's texts, in the ▾ menu and a button's right click.
const PIN_TEXTS: PinTexts =
    PinTexts { tip: |on| if on { t!("view_bar.unpin") } else { t!("view_bar.pin") }, note: || t!("view_bar.menu_note") };

/// Right click on a button: Unpin.
fn unpin_menu(response: &egui::Response, id: &'static str, actions: &mut Vec<Action>) {
    if crate::kit::widgets::unpin_menu(response, &PIN_TEXTS, None) {
        actions.push(Action::ViewPin(id));
    }
}

/// The grip at the bar's head: dragged, it moves the bar to the other side.
fn grip(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, GRIP), Sense::drag());
    crate::kit::handles::publish(|| "view_bar:grip".into(), rect);
    let ink = if response.hovered() || response.dragged() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    // Two rows of three dots.
    for row in [-1.5, 1.5] {
        for col in [-4.0, 0.0, 4.0] {
            ui.painter().circle_filled(rect.center() + vec2(col, row), 1.0, ink);
        }
    }
    response.on_hover_cursor(egui::CursorIcon::Grab).tip(t!("view_bar.grip"))
}

/// Its menus open towards the view, their top at their button's: on the right of a bar on
/// the left, and the other way (egui flips them up when there is no room below).
fn inward(side: Dock) -> RectAlign {
    match side {
        Dock::Left => RectAlign::RIGHT_START,
        Dock::Right => RectAlign::LEFT_START,
    }
}

/// The standard views' button and its menu, opening towards the view; whether it is open.
fn views_button(
    ui: &mut egui::Ui,
    side: Dock,
    views: &[CommandView],
    actions: &mut Vec<Action>,
) -> (crate::workspaces::common::viewport::pins::Item, bool) {
    let open = Popup::is_id_open(ui.ctx(), egui::Id::unique("view_bar_views_menu"));
    let response = icon_button(ui, VIEWS, icons::VIEWS, open, true);
    let response = if open { response } else { response.tip(t!("view_bar.views")) };
    Popup::menu(&response).id(egui::Id::unique("view_bar_views_menu")).align(inward(side)).style(crate::kit::style::menu).show(|ui| {
        // Each view with its icon, as the ▾ menu's rows.
        for v in views.iter().filter(|v| STANDARD_VIEWS.contains(&v.id)) {
            let mut entry = crate::kit::widgets::MenuEntry::new(v.label.as_str()).enabled(v.enabled).handle(format!("menu:{}", v.id));
            if let Some(icon) = icons::command(v.id) {
                entry = entry.icon(icon);
            }
            if let Some(s) = &v.shortcut {
                entry = entry.shortcut(s.as_str());
            }
            if entry.show(ui) {
                actions.push(Action::Command(v.id));
            }
        }
    });
    unpin_menu(&response, VIEWS, actions);
    (crate::workspaces::common::viewport::pins::Item { id: VIEWS, rect: response.rect, response, icon: icons::VIEWS }, open)
}

/// The ▾ button: every command the bar can show, each with its pin. True while it is open.
fn more(ui: &mut egui::Ui, side: Dock, pinned: &[&'static str], views: &[CommandView], actions: &mut Vec<Action>) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, MORE), Sense::click());
    crate::kit::handles::publish(|| "view_bar:more".into(), rect);
    let visuals = ui.style().interact(&response);
    if response.hovered() {
        ui.painter().rect(rect, visuals.corner_radius, visuals.weak_bg_fill, visuals.bg_stroke, StrokeKind::Inside);
    }
    crate::window::ribbon::chevron(ui, rect.center(), ui.visuals().text_color());
    let id = egui::Id::unique("view_bar_more_menu");
    let open = Popup::is_id_open(ui.ctx(), id);
    let response = if open { response } else { response.tip(t!("view_bar.choose")) };
    // Its toggles in a column of check boxes, as in the View menu.
    let menu = PinMenu { id, align: Some(inward(side)), checks: true, texts: PIN_TEXTS };
    let views_label = t!("view_bar.views");
    let items = || {
        COMMANDS
            .iter()
            .filter_map(|&id| {
                if id == VIEWS {
                    // Its menu is the button's: the row does not run.
                    return Some(PinItem {
                        id,
                        icon: Some(icons::VIEWS),
                        label: &views_label,
                        shortcut: None,
                        enabled: true,
                        checked: None,
                        pinned: pinned.contains(&id),
                        runs: false,
                        separated: false,
                    });
                }
                views.iter().find(|v| v.id == id).map(|c| PinItem::command(c, pinned.contains(&id)))
            })
            .collect()
    };
    match pin_menu(&response, &menu, items) {
        Some(PinEvent::Run(id)) => actions.push(Action::Command(id)),
        Some(PinEvent::Pin(id)) => actions.push(Action::ViewPin(id)),
        None => {}
    }
    open
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands;

    #[test]
    fn the_view_bar_s_commands_are_commands_with_an_icon() {
        for id in COMMANDS.iter().filter(|id| **id != VIEWS) {
            assert!(commands::find(id).is_some(), "{id}");
            assert!(icons::command(id).is_some(), "{id}");
        }
        for id in STANDARD_VIEWS {
            assert!(commands::find(id).is_some(), "{id}");
        }
        assert!(DEFAULT.iter().all(|d| COMMANDS.contains(d)));
    }

    #[test]
    fn pins_go_at_the_end_and_back_to_the_defaults() {
        let mut pins = None;
        assert_eq!(pinned(&pins), DEFAULT);
        toggle(&mut pins, "view.grid");
        assert_eq!(pinned(&pins).last(), Some(&"view.grid"));
        move_to(&mut pins, "view.grid", Some(VIEWS));
        assert_eq!(pinned(&pins).first(), Some(&"view.grid"));
        toggle(&mut pins, "view.grid");
        assert_eq!(pins, None, "the defaults again: nothing kept");
    }
}
