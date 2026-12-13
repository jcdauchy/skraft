//! The buttons of the interface (docs/ui/interface.md#widgets).

use crate::kit::icons;
use crate::kit::style::Tip;

/// A frameless button's corner radius.
pub const VEIL_RADIUS: f32 = 5.0;

/// A frameless button's background: a veil of the text's colour when hovered, darker when
/// pressed — seen on any ground, in either theme. None at rest.
pub fn veil(ui: &egui::Ui, resp: &egui::Response) -> Option<egui::Color32> {
    veil_of(ui.visuals().text_color(), resp)
}

/// A [`veil`] of `ink`.
fn veil_of(ink: egui::Color32, resp: &egui::Response) -> Option<egui::Color32> {
    let alpha = if resp.is_pointer_button_down_on() {
        0.22
    } else if resp.hovered() {
        0.12
    } else {
        return None;
    };
    Some(ink.gamma_multiply(alpha))
}

/// Which of a modal box's [`confirm_buttons`] was clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Confirm {
    Ok,
    Cancel,
}

/// The buttons closing a modal box, from the right edge of the row they end: `ok`, filled with
/// the selection's colour and clickable while `enabled`, then `cancel`. Tab reaches `cancel`
/// first, as it reads left to right. Published as `<handle>.ok` and `<handle>.cancel`. Enter
/// and Esc stay the box's to answer.
pub(crate) fn confirm_buttons(ui: &mut egui::Ui, handle: &str, ok: String, enabled: bool, cancel: String) -> Option<Confirm> {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let fill = ui.visuals().selection.bg_fill;
        let ok_button = || egui::Button::new(ok.as_str()).fill(fill);
        // Tab follows the order widgets are added in: `ok`'s place is kept, measured in an
        // invisible (so unfocusable) child, and `ok` put there after `cancel`.
        let size = ui.new_child(egui::UiBuilder::new().invisible()).add(ok_button()).rect.size();
        let (place, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let cancel = ui.button(cancel);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place));
        let ok = child.add_enabled_ui(enabled, |ui| ui.put(place, ok_button())).inner;
        crate::kit::handles::publish_enabled(|| format!("{handle}.ok"), ok.rect, enabled);
        crate::kit::handles::publish(|| format!("{handle}.cancel"), cancel.rect);
        if ok.clicked() {
            Some(Confirm::Ok)
        } else if cancel.clicked() {
            Some(Confirm::Cancel)
        } else {
            None
        }
    })
    .inner
}

/// A [`LabelButton`]'s side margins, its icon's width and the room between icon and label.
const LABEL_PAD: f32 = 18.0;
const LABEL_ICON: f32 = 16.0;
const LABEL_GAP: f32 = 8.0;
const LABEL_TEXT: f32 = 14.0;

/// A large button, an icon before its label (the start page's). The main one is filled and
/// outlined with the selection's colours, as [`confirm_buttons`]' ok; the others are framed as
/// a field. Hovered, pressed or focused, outlined in the accent, as every widget. Measured
/// first ([`LabelButton::width`]), then drawn where its caller lays it out.
pub(crate) struct LabelButton {
    icon: egui::ImageSource<'static>,
    label: std::sync::Arc<egui::Galley>,
    main: bool,
}

impl LabelButton {
    pub(crate) fn new(ui: &egui::Ui, icon: egui::ImageSource<'static>, label: String, main: bool) -> Self {
        let font = if main { crate::kit::style::semibold(LABEL_TEXT) } else { egui::FontId::proportional(LABEL_TEXT) };
        let label = ui.painter().layout_no_wrap(label, font, egui::Color32::PLACEHOLDER);
        LabelButton { icon, label, main }
    }

    /// Its width at rest: its margins, its icon and its label.
    pub(crate) fn width(&self) -> f32 {
        2.0 * LABEL_PAD + LABEL_ICON + LABEL_GAP + self.label.size().x
    }

    /// Drawn in `rect` (wider than [`width`](Self::width): its content centred), published as
    /// `handle`.
    pub(crate) fn show_at(self, ui: &mut egui::Ui, rect: egui::Rect, handle: &str) -> egui::Response {
        let r = ui.interact(rect, ui.scope_id().with(("label_button", handle)), egui::Sense::click());
        crate::kit::handles::publish(|| handle.to_owned(), rect);
        let text = self.label.text().to_owned();
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
        let v = ui.visuals();
        let pressed = r.is_pointer_button_down_on();
        let (mut fill, mut stroke) =
            if self.main { (v.selection.bg_fill, v.selection.stroke) } else { (v.extreme_bg_color, v.widgets.noninteractive.bg_stroke) };
        if r.hovered() || pressed || r.has_focus() {
            stroke.color = v.widgets.hovered.bg_stroke.color;
        }
        if pressed {
            if self.main {
                stroke.width += 1.0;
            } else {
                fill = v.widgets.active.weak_bg_fill;
            }
        }
        let ink = v.text_color();
        ui.painter().rect(rect, v.window_corner_radius, fill, stroke, egui::StrokeKind::Inside);
        let size = self.label.size();
        let left = rect.center().x - (LABEL_ICON + LABEL_GAP + size.x) / 2.0;
        let icon = egui::Rect::from_center_size(egui::pos2(left + LABEL_ICON / 2.0, rect.center().y), egui::Vec2::splat(LABEL_ICON));
        egui::Image::new(self.icon).tint(ink).paint_at(ui, icon);
        ui.painter().galley(egui::pos2(left + LABEL_ICON + LABEL_GAP, rect.center().y - size.y / 2.0), self.label, ink);
        r
    }
}

/// A button whose frame is not drawn ([`backed`] draws its background) but keeps its margins.
pub(crate) fn unframed(button: egui::Button) -> egui::Button {
    button.fill(egui::Color32::TRANSPARENT).stroke(egui::Stroke::NONE)
}

/// Draws a frameless button with `add`, and behind it the tabs' + button's background: none
/// at rest, the [`veil`] when hovered or pressed, the selection's when `lit` (asked once
/// the button is drawn: a menu's button is lit while its menu is open).
pub(crate) fn backed(
    ui: &mut egui::Ui,
    lit: impl FnOnce(&egui::Response) -> bool,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let behind = ui.painter().add(egui::Shape::Noop);
    let r = add(ui);
    let fill = if lit(&r) { Some(ui.visuals().selection.bg_fill) } else { veil(ui, &r) };
    if let Some(fill) = fill {
        ui.painter().set(behind, egui::Shape::rect_filled(r.rect, VEIL_RADIUS, fill));
    }
    r
}

/// A [`TextButton`]'s icon's width; a small one's, its text's size (between the body's and the
/// small text's, too small to press), its height and its side margins (points).
const TEXT_ICON: f32 = 14.0;
const SMALL_ICON: f32 = 12.0;
const SMALL_TEXT: f32 = 11.0;
const SMALL_HEIGHT: f32 = 20.0;
const SMALL_PAD: f32 = 6.0;
/// How far above its box's middle a button's label is painted (points), a text button's or a
/// `choice_bar`'s segment's: its letters sit low in that box (room for the descenders), egui's
/// centring then sets them under the button's middle and its icon's.
pub(crate) const TEXT_RISE: f32 = 1.0;

/// The one text button: egui's framed button, its label, an icon before it when it has one
/// (the « + » of a list's « add »). Enabled or not, lit (a toggle on), small, at least or
/// exactly a size (its label then cut with « … »).
pub(crate) struct TextButton {
    label: String,
    icon: Option<egui::ImageSource<'static>>,
    menu: bool,
    enabled: bool,
    lit: bool,
    small: bool,
    plain: bool,
    min_size: egui::Vec2,
    size: Option<egui::Vec2>,
}

impl TextButton {
    pub(crate) fn new(label: impl Into<String>) -> Self {
        TextButton {
            label: label.into(),
            icon: None,
            menu: false,
            enabled: true,
            lit: false,
            small: false,
            plain: false,
            min_size: egui::Vec2::ZERO,
            size: None,
        }
    }

    /// An icon before its label, as wide as the text is high.
    pub(crate) fn icon(mut self, icon: egui::ImageSource<'static>) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// It opens a menu: the chevron after its label (« Préréglages »).
    pub(crate) fn menu(mut self) -> Self {
        self.menu = true;
        self
    }

    /// The selection's fill: a toggle on (a modifier key of a gesture, the keypad open).
    pub(crate) fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }

    /// The mini button, beside a title or under a list (« Purger », « Aide », « + Ajouter »):
    /// a smaller text and icon, a height and side margins of its own, the same wherever it is
    /// (a modal box's buttons are roomier).
    pub(crate) fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// No frame at rest, a [`veil`] when hovered or pressed (an [`IconButton`]'s [`Look::Plain`]
    /// with its label): a group's action in a band that holds others (the parts list's
    /// « Calepinage »).
    pub(crate) fn plain(mut self) -> Self {
        self.plain = true;
        self
    }

    pub(crate) fn min_size(mut self, size: egui::Vec2) -> Self {
        self.min_size = size;
        self
    }

    /// Exactly `size`, its label cut with « … » when it is longer: a value shown as a button in
    /// a row of fields.
    pub(crate) fn size(mut self, size: egui::Vec2) -> Self {
        self.size = Some(size);
        self
    }

    /// Laid out in `ui`.
    pub(crate) fn show(self, ui: &mut egui::Ui) -> egui::Response {
        let label = self.label.clone();
        let (mut text, mut icon_size) = (egui::RichText::new(self.label), TEXT_ICON);
        if self.small {
            (text, icon_size) = (text.size(SMALL_TEXT), SMALL_ICON);
        }
        // The label's colour, its state's (a button on a band has its own:
        // `style::buttons_on_band`); egui's would be the text's whatever the button's ground.
        let ink = ui.visuals().widgets.inactive.text_color();
        text = text.color(ink);
        // The icon's room and the label's in the button, painted there after, the label raised
        // to the button's middle; cut to a size, egui's label (it cuts it).
        let (icon_id, text_id) = (egui::IdSalt::new("text_button_icon"), egui::IdSalt::new("text_button_text"));
        let galley = self.size.is_none().then(|| {
            egui::WidgetText::from(text.clone()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button)
        });
        let mut button = match (&self.icon, &galley) {
            (Some(icon), None) => {
                let image = egui::Image::new(icon.clone()).fit_to_exact_size(egui::Vec2::splat(icon_size)).tint(ink);
                egui::Button::image_and_text(image, text)
            }
            (None, None) => egui::Button::new(text),
            (Some(_), Some(g)) => {
                egui::Button::new((egui::Atom::custom(icon_id, egui::Vec2::splat(icon_size)), egui::Atom::custom(text_id, g.size())))
            }
            (None, Some(g)) => egui::Button::new(egui::Atom::custom(text_id, g.size())),
        };
        if self.menu {
            button = button
                .right_text(egui::Image::new(crate::kit::icons::CHEVRON_DOWN).fit_to_exact_size(egui::Vec2::splat(icon_size)).tint(ink));
        }
        let (lit, plain) = (self.lit, self.plain);
        button = if plain { unframed(button) } else { button.selected(lit) };
        let padding = ui.spacing().button_padding;
        let mut min_size = self.min_size;
        if self.small {
            // egui's takes off the margins above and below alone.
            button = button.small();
            min_size.y = min_size.y.max(SMALL_HEIGHT);
            ui.spacing_mut().button_padding.x = SMALL_PAD;
        }
        button = button.min_size(min_size);
        let (icon, size, enabled) = (self.icon, self.size, self.enabled);
        let add = move |ui: &mut egui::Ui| match size {
            Some(size) => ui.add_enabled_ui(enabled, |ui| ui.add_sized(size, button.truncate())).inner,
            None => {
                ui.add_enabled_ui(enabled, |ui| {
                    let shown = button.atom_ui(ui);
                    if let (Some(icon), Some(rect)) = (icon, shown.rect(icon_id)) {
                        egui::Image::new(icon).tint(ink).paint_at(ui, rect);
                    }
                    if let (Some(galley), Some(rect)) = (galley, shown.rect(text_id)) {
                        ui.painter().galley(rect.min - egui::vec2(0.0, TEXT_RISE), galley, ink);
                    }
                    // Its name, the label painted being no text of egui's.
                    let enabled = ui.is_enabled();
                    shown.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &label));
                    shown.response
                })
                .inner
            }
        };
        // Plain, egui's stroke and expansion on hover are taken out of its margins: it would
        // move its icon and label (as the title bar's, `style::buttons_on_band`).
        let r = if plain {
            backed(
                ui,
                |_| lit,
                |ui| {
                    ui.scope(|ui| {
                        let w = &mut ui.visuals_mut().widgets;
                        for state in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                            state.bg_stroke = egui::Stroke::NONE;
                            state.expansion = 0.0;
                        }
                        add(ui)
                    })
                    .inner
                },
            )
        } else {
            add(ui)
        };
        ui.spacing_mut().button_padding = padding;
        r
    }
}

/// What a bar's menu button shows: its label, with side margins of its own, or an image.
pub(crate) enum MenuFace {
    Text { label: String, padding: f32 },
    Image(egui::Image<'static>),
}

/// A bar's menu button (the title bar's « Fichier », its remote control mark), `height` high
/// (an image's a square): frameless, lit while its menu is open, its menu in the app's style
/// filled by `content`. Its response.
pub(crate) fn bar_menu(ui: &mut egui::Ui, face: MenuFace, height: f32, content: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let (button, padding) = match face {
        MenuFace::Text { label, padding } => (egui::Button::new(label).min_size(egui::vec2(0.0, height)), Some(padding)),
        MenuFace::Image(image) => (egui::Button::image(image).min_size(egui::Vec2::splat(height)), None),
    };
    ui.scope(|ui| {
        if let Some(p) = padding {
            ui.spacing_mut().button_padding.x = p;
        }
        backed(ui, menu_open, |ui| {
            egui::containers::menu::MenuButton::from_button(unframed(button))
                .config(egui::containers::menu::MenuConfig::new().style(crate::kit::style::menu))
                .ui(ui, content)
                .0
        })
    })
    .inner
}

/// Is the menu of the button `r` open?
pub(crate) fn menu_open(r: &egui::Response) -> bool {
    egui::Popup::is_id_open(&r.ctx, egui::Popup::default_response_id(r))
}

/// How much fainter than the faint text a [`Look::Mini`]'s icon is at rest.
const MINI_FAINT: f32 = 0.55;

/// How an [`IconButton`] shows itself.
#[derive(Clone, Copy)]
pub(crate) enum Look {
    /// No frame at rest (a navigator row's): a [`veil`] of its ink when hovered or pressed;
    /// disabled, its icon dimmed, its tip still shown.
    Plain,
    /// A table row's mini-tool: no frame, its icon fainter than the text, darker hovered — or
    /// while its row is (`hot`: the tool a click on the row runs), as OpenCutList's.
    Mini { hot: bool },
    /// egui's button frame (the entity info's).
    Framed,
    /// A [`veil`] when hovered or pressed, the selection's fill when lit (the title bar, the tabs).
    Veil,
    /// A floating bar's: the widgets' frame when hovered, the selection's fill when lit. It
    /// senses drags even when it cannot run (a drag moves it), so it is dimmed, not disabled.
    Bar,
}

/// The one icon button of the interface: `side` points square, its icon `glyph` wide.
pub(crate) struct IconButton {
    icon: egui::ImageSource<'static>,
    side: f32,
    glyph: f32,
    look: Look,
    ink: Option<egui::Color32>,
    natural: bool,
    lit: bool,
    enabled: bool,
    inert: bool,
    /// Tab stops on it.
    tab: bool,
}

impl IconButton {
    pub(crate) fn new(icon: egui::ImageSource<'static>, side: f32, glyph: f32) -> Self {
        let (ink, natural, lit, enabled, inert, tab) = (None, false, false, true, false, true);
        IconButton { icon, side, glyph, look: Look::Plain, ink, natural, lit, enabled, inert, tab }
    }

    /// Tab passes it by, going from a field to the next (a form's list's « − » and « + »,
    /// docs/ui/interface.md#forms; a picture's badges). Not a [`Look::Plain`] nor a [`Look::Bar`].
    pub(crate) fn untabbed(mut self) -> Self {
        self.tab = false;
        self
    }

    /// What it senses: clicks while enabled, focusable unless [`untabbed`](Self::untabbed).
    fn sense(&self) -> egui::Sense {
        match (self.enabled, self.tab) {
            (false, _) => egui::Sense::hover(),
            (true, true) => egui::Sense::click(),
            (true, false) => egui::Sense::CLICK,
        }
    }

    /// Not clickable but not dimmed either: a mark that only tells (a linked body's sign); its
    /// tip still shows. A [`Look::Plain`] only.
    pub(crate) fn inert(mut self, inert: bool) -> Self {
        self.inert = inert;
        self
    }

    pub(crate) fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    /// Its icon's colour; by default the text's.
    pub(crate) fn ink(mut self, ink: egui::Color32) -> Self {
        self.ink = Some(ink);
        self
    }

    /// Its icon in its own colours, neither tinted nor dimmed when disabled (the app's mark);
    /// a [`Look::Veil`] only.
    pub(crate) fn natural(mut self) -> Self {
        self.natural = true;
        self
    }

    pub(crate) fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }

    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Laid out in `ui`.
    pub(crate) fn show(self, ui: &mut egui::Ui) -> egui::Response {
        match self.look {
            Look::Plain => self.plain(ui),
            Look::Mini { hot } => self.mini(ui, hot),
            Look::Framed => self.framed(ui),
            Look::Veil => self.veiled(ui),
            Look::Bar => self.bar(ui),
        }
    }

    /// At `rect`, under the key `id`, with a [`veil`] of its ink: a button of a strip laid out by
    /// hand (the tabs'), which keeps its key as the others move.
    pub(crate) fn show_at(self, ui: &mut egui::Ui, rect: egui::Rect, id: egui::Id) -> egui::Response {
        let sense = if self.tab { egui::Sense::click() } else { egui::Sense::CLICK };
        let response = ui.interact(rect, id, sense);
        let ink = self.ink.unwrap_or_else(|| ui.visuals().text_color());
        if let Some(fill) = veil_of(ink, &response) {
            ui.painter().rect_filled(rect, VEIL_RADIUS, fill);
        }
        egui::Image::new(self.icon).tint(ink).paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(self.glyph)));
        response
    }

    /// A [`Look::Plain`]: its icon alone, as large as egui's button around it (its margins
    /// kept); a [`veil`] of its ink when hovered or pressed; disabled, dimmed but still sensing
    /// the pointer, so that its tip says why; inert, neither.
    fn plain(self, ui: &mut egui::Ui) -> egui::Response {
        let pad = ui.spacing().button_padding;
        let size = egui::vec2(self.side.max(self.glyph + 2.0 * pad.x), self.side.max(self.glyph + 2.0 * pad.y));
        let live = self.enabled && !self.inert;
        let (rect, response) = ui.allocate_exact_size(size, if live { self.sense() } else { egui::Sense::hover() });
        let enabled = self.enabled;
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, ""));
        let mut ink = self.ink.unwrap_or_else(|| ui.visuals().text_color());
        if live && let Some(fill) = veil_of(ink, &response) {
            ui.painter().rect_filled(rect, VEIL_RADIUS, fill);
        }
        if !self.enabled {
            ink = ink.gamma_multiply(0.35);
        }
        egui::Image::new(self.icon).tint(ink).paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(self.glyph)));
        response
    }

    /// A [`Look::Mini`]: its icon alone, in the faint text's colour, the strong text's when it
    /// or its row (`hot`) is hovered.
    fn mini(self, ui: &mut egui::Ui, hot: bool) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(self.side), self.sense());
        let response = if self.enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response };
        let visuals = ui.visuals();
        let rest = visuals.weak_text_color().gamma_multiply(MINI_FAINT);
        let mut ink = if self.enabled && (hot || response.hovered()) { visuals.strong_text_color() } else { rest };
        if !self.enabled {
            ink = ink.gamma_multiply(0.35);
        }
        egui::Image::new(self.icon).tint(ink).paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(self.glyph)));
        response
    }

    /// Drawn here, not as egui's button, which puts its image at the top left of a button larger
    /// than it and its margins (the compact title bar's): the icon always in the middle.
    fn veiled(self, ui: &mut egui::Ui) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(self.side), self.sense());
        let fill = if self.lit { Some(ui.visuals().selection.bg_fill) } else { veil(ui, &response).filter(|_| self.enabled) };
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, VEIL_RADIUS, fill);
        }
        let mut ink = self.ink.unwrap_or_else(|| ui.visuals().text_color());
        if !self.enabled {
            ink = ink.gamma_multiply(0.35);
        }
        let image = if self.natural { egui::Image::new(self.icon) } else { egui::Image::new(self.icon).tint(ink) };
        image.paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(self.glyph)));
        response
    }

    /// egui's button frame, drawn here: egui's button aligns its image on the layout's (at the
    /// top of a row laid out top-down), the icon here always in the middle. Lit, it looks as a
    /// segmented control's segment chosen (a toggle on: the grid / list one's): the selection's
    /// frame, its icon in the accent.
    fn framed(self, ui: &mut egui::Ui) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(self.side), self.sense());
        let visuals = match (self.enabled, self.lit) {
            (false, _) => ui.visuals().widgets.inactive,
            (true, false) => *ui.style().interact(&response),
            (true, true) => ui.style().interact_selectable(&response, true),
        };
        ui.painter().rect(rect, visuals.corner_radius, visuals.weak_bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
        let accent = self.lit.then(|| ui.visuals().selection.stroke.color);
        let mut ink = self.ink.or(accent).unwrap_or_else(|| ui.visuals().text_color());
        if !self.enabled {
            ink = ink.gamma_multiply(0.35);
        }
        egui::Image::new(self.icon).tint(ink).paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(self.glyph)));
        response
    }

    fn bar(self, ui: &mut egui::Ui) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(self.side), egui::Sense::click_and_drag());
        let visuals = ui.style().interact(&response);
        if self.lit {
            ui.painter().rect_filled(rect, visuals.corner_radius, ui.visuals().selection.bg_fill);
        } else if self.enabled && response.hovered() {
            ui.painter().rect(rect, visuals.corner_radius, visuals.weak_bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
        }
        let mut ink = self.ink.unwrap_or_else(|| if self.lit { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() });
        if !self.enabled {
            ink = ink.gamma_multiply(0.35);
        }
        egui::Image::new(self.icon).tint(ink).paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(self.glyph)));
        response
    }
}

/// The height of the option bar's buttons; an icon's button is a square of it.
pub(crate) const OPTION_HEIGHT: f32 = crate::kit::style::BAR_BUTTON;
pub(crate) const OPTION_ICON: f32 = crate::kit::style::BAR_ICON;
/// The side margins of a text button.
const OPTION_PAD: f32 = 8.0;

/// What a button of the option bar shows: its icon (its label then in the tip), else its label.
pub(super) enum Face {
    Icon(egui::ImageSource<'static>),
    Text(std::sync::Arc<egui::Galley>),
}

impl Face {
    pub(super) fn new(ui: &egui::Ui, label: &str, icon: Option<egui::ImageSource<'static>>) -> Self {
        match icon {
            Some(icon) => Face::Icon(icon),
            None => Face::Text(ui.painter().layout_no_wrap(
                label.to_owned(),
                egui::TextStyle::Button.resolve(ui.style()),
                egui::Color32::PLACEHOLDER,
            )),
        }
    }

    /// Its button's width at `height`: a square for an icon.
    pub(super) fn width(&self, height: f32) -> f32 {
        match self {
            Face::Icon(_) => height,
            Face::Text(g) => g.size().x + 2.0 * OPTION_PAD,
        }
    }

    /// Painted in `rect`, an icon `icon` points wide.
    pub(super) fn paint(&self, ui: &egui::Ui, rect: egui::Rect, icon: f32, ink: egui::Color32) {
        match self {
            Face::Icon(image) => {
                egui::Image::new(image.clone()).tint(ink).paint_at(ui, egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(icon)))
            }
            Face::Text(g) => ui.painter().galley(rect.center() - g.size() / 2.0, g.clone(), ink),
        }
    }
}

/// The tip of a button, and what it adds smaller under it: an icon's is its label, then its tip.
pub(super) fn face_tip<'a>(face: &Face, label: &'a str, tip: &'a str) -> (&'a str, &'a str) {
    match face {
        Face::Icon(_) => (label, tip),
        Face::Text(_) => (tip, ""),
    }
}

/// A toggle of the option bar, drawn like a ribbon button: no frame until hovered, the
/// selection's fill and outline when on — faded with its card while it is translucent
/// (`style::fill_alpha`, docs/ui/interface.md#look), its ink not. True when clicked.
pub(crate) fn option_button(
    ui: &mut egui::Ui,
    handle: &str,
    selected: bool,
    label: &str,
    tip: &str,
    icon: Option<&str>,
    swatch: Option<[u8; 3]>,
) -> bool {
    let face = Face::new(ui, label, icon.and_then(icons::option));
    let (rect, response) = ui.allocate_exact_size(egui::vec2(face.width(OPTION_HEIGHT), OPTION_HEIGHT), egui::Sense::click());
    crate::kit::handles::publish(|| handle.to_owned(), rect);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    let visuals = ui.style().interact_selectable(&response, selected);
    let alpha = crate::kit::style::fill_alpha(ui);
    let stroke = faded(visuals.bg_stroke, alpha);
    // On, filled with its colour (« Pipette »'s material, docs/tools/draw-options.md), as OCL's
    // button: the toggle's value, not faded.
    let swatch = swatch.filter(|_| selected).map(|[r, g, b]| egui::Color32::from_rgb(r, g, b));
    if let Some(fill) = swatch {
        ui.painter().rect(rect, visuals.corner_radius, fill, stroke, egui::StrokeKind::Inside);
    } else if selected || response.hovered() {
        ui.painter().rect(rect, visuals.corner_radius, visuals.weak_bg_fill.gamma_multiply(alpha), stroke, egui::StrokeKind::Inside);
    }
    let ink = match swatch {
        Some(fill) => ink_on(fill),
        None if selected => visuals.text_color(),
        None => ui.visuals().text_color(),
    };
    face.paint(ui, rect, OPTION_ICON, ink);
    let (text, more) = face_tip(&face, label, tip);
    response.tip_more(text, more).clicked()
}

/// `stroke` faded by `alpha`.
pub(super) fn faded(mut stroke: egui::Stroke, alpha: f32) -> egui::Stroke {
    stroke.color = stroke.color.gamma_multiply(alpha);
    stroke
}

/// The ink readable on `fill`: black on a light colour, white on a dark one (OCL's
/// `ColorUtils.color_is_dark?`).
fn ink_on(fill: egui::Color32) -> egui::Color32 {
    let l = egui::Rgba::from(fill);
    let luminance = 0.2126 * l.r() + 0.7152 * l.g() + 0.0722 * l.b();
    if luminance > 0.18 { egui::Color32::BLACK } else { egui::Color32::WHITE }
}

/// How far apart a [`warning_flag`]'s icon and text are, and how wide its action's part is
/// (points).
const FLAG_GAP: f32 = 4.0;
const FLAG_ACTION: f32 = 24.0;

/// A warning and the action that clears it, one rounded zone (OpenCutList's « Épaisseur non
/// standard | + »): the warning's icon and `text` in the warning's colour on a faint ground of
/// it, a mini button high; then, after a thin line, `action`'s icon, a [`veil`] of that colour
/// when hovered, its tip under the pointer. The action's response, when it has one.
pub(crate) fn warning_flag(ui: &mut egui::Ui, text: &str, action: Option<(egui::ImageSource<'static>, String)>) -> Option<egui::Response> {
    let warn = ui.visuals().warn_fg_color;
    let galley = egui::WidgetText::from(egui::RichText::new(text).size(SMALL_TEXT).color(warn)).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Button,
    );
    let warning = SMALL_PAD + SMALL_ICON + FLAG_GAP + galley.size().x + SMALL_PAD;
    let width = warning + if action.is_some() { FLAG_ACTION } else { 0.0 };
    let (rect, zone) = ui.allocate_exact_size(egui::vec2(width, SMALL_HEIGHT), egui::Sense::hover());
    let radius = ui.visuals().widgets.inactive.corner_radius;
    let painter = ui.painter().clone();
    painter.rect_filled(rect, radius, warn.gamma_multiply(0.14));
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.left() + SMALL_PAD + SMALL_ICON / 2.0, rect.center().y),
        egui::Vec2::splat(SMALL_ICON),
    );
    egui::Image::new(icons::WARNING).tint(warn).paint_at(ui, icon);
    let at = egui::pos2(icon.right() + FLAG_GAP, rect.center().y - galley.size().y / 2.0 - TEXT_RISE);
    painter.galley(at, galley, warn);
    let (glyph, tip) = action?;
    let part = egui::Rect::from_min_max(egui::pos2(rect.left() + warning, rect.top()), rect.max);
    let r = ui.interact(part, zone.id.with("action"), egui::Sense::click());
    if let Some(fill) = veil_of(warn, &r) {
        let right = egui::CornerRadius { nw: 0, sw: 0, ..radius };
        painter.rect_filled(part, right, fill);
    }
    painter.vline(part.left(), part.y_range().shrink(4.0), egui::Stroke::new(1.0, warn.gamma_multiply(0.5)));
    egui::Image::new(glyph).tint(warn).paint_at(ui, egui::Rect::from_center_size(part.center(), egui::Vec2::splat(SMALL_ICON)));
    Some(r.tip(tip))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_reaches_cancel_before_ok() {
        let ctx = egui::Context::default();
        let field = egui::Id::unique("field");
        let mut text = String::new();
        let mut frame = || {
            let tab = egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            for events in [vec![tab], Vec::new()] {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0))),
                    events,
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut text).id(field));
                    ui.horizontal(|ui| confirm_buttons(ui, "box", "Créer".into(), true, "Annuler".into()));
                })
                .textures_delta
                .clear();
            }
            let focused = ctx.memory(|m| m.focused()).expect("a widget has the focus");
            ctx.read_response(focused).expect("the focused widget is drawn").rect
        };
        frame();
        ctx.memory_mut(|m| m.request_focus(field));
        let first = frame();
        let second = frame();
        assert!(first.right() < second.left(), "Tab goes left to right: {first:?} then {second:?}");
        assert!(second.right() > 350.0, "ok stays against the right edge: {second:?}");
    }
}
