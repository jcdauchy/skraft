//! A part's or a module's box (docs/decisions/0069-resource-editors-in-modal-boxes.md),
//! OpenCutList's « Propriétés de la pièce »: its name, a part's material and finish picked in
//! their lists, where it comes from, its description and URL; its properties on a page of
//! their own. Edited on a draft of the document: « Valider » applies what was done there in one
//! step, « Annuler » nothing.

use skraft_i18n::t;
use skraft_model::{Component, ComponentKind, Document, Family, Id, Operation, Prepared, PropTarget, Source};

use crate::commands::Action;
use crate::docs::DocId;
use crate::kit::style::Tip;
use crate::kit::widgets::{Confirm, FieldLook, ModalBox, confirm_buttons, form, live_area, live_field, live_link};
use crate::workspaces::common::cards::{material_choice, props};

/// The description's height, in lines.
const DESCRIPTION_ROWS: usize = 3;
/// The room a form keeps after its fields, as the material's box.
const TOOLS_ROOM: f32 = 26.0;
/// The box's content width (points).
const WIDTH: f32 = 520.0;
/// The view's height (points).
const VIEW_HEIGHT: f32 = 240.0;
/// Its buttons' side, and their glyphs' (points).
const VIEW_BUTTON: f32 = 28.0;
const VIEW_GLYPH: f32 = 18.0;
/// The room before « Tout voir », under the views (points).
const VIEW_GAP: f32 = 8.0;
/// How far a drag of a point turns it, and a wheel's point zooms it.
/// How far a drag of a point turns it at speed 1, as the 3D view's camera
/// (`skraft_tools::camera`), and a zoom step's factor (15 %, as the view's wheel).
const TURN_PER_POINT: f64 = 0.006;
const ZOOM_STEP: f64 = 1.0 / 0.85;
/// The handles' prefix (docs/control-protocol.md).
const ID: &str = "component_box";

/// The box open on a component of a document.
pub struct Dialog {
    pub doc: DocId,
    pub component: Id,
    /// The document as the box has changed it.
    draft: Document,
    /// What was applied to the draft, in order.
    ops: Vec<Operation>,
    texts: Texts,
    page: Page,
    /// The name's field has been given the focus (once, as the box opens).
    focused: bool,
    /// Its view: where it looks from (radians, about Z from the X axis, and above the ground),
    /// its zoom (1: framed on it).
    yaw: f64,
    pitch: f64,
    zoom: f64,
    /// The direction its scale frames it from: a view's button, or where « Tout voir » found
    /// it; turned, it keeps its scale.
    framed: glam::DVec3,
    /// How far it is moved across the view, in its widths and heights (down positive).
    pan: glam::DVec2,
    /// What the view draws, made again when the draft changes (`edits`, the changes counted).
    content: Option<(u64, std::rc::Rc<crate::system::thumbnails::Content>)>,
    edits: u64,
}

/// The views of its buttons: where they look from (yaw, pitch), as the view bar's.
fn view_angles(view: View) -> (f64, f64) {
    use std::f64::consts::FRAC_PI_2;
    match view {
        View::Iso => (-std::f64::consts::FRAC_PI_4, (1.0f64 / 3.0f64.sqrt()).asin()),
        View::Top => (-FRAC_PI_2, FRAC_PI_2),
        View::Front => (-FRAC_PI_2, 0.0),
        View::Right => (0.0, 0.0),
    }
}

/// The direction it looks from at `yaw` and `pitch`.
fn eye_of(yaw: f64, pitch: f64) -> glam::DVec3 {
    glam::DVec3::new(pitch.cos() * yaw.cos(), pitch.cos() * yaw.sin(), pitch.sin())
}

/// A view of its buttons.
#[derive(Clone, Copy, PartialEq)]
enum View {
    Iso,
    Top,
    Front,
    Right,
}

/// What the user did in the box this frame.
pub enum Answer {
    Open,
    Cancel,
    /// Apply what was done.
    Validate,
}

/// A page of the box, OpenCutList's tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    General,
    Properties,
}

/// The texts of the box's fields, as typed.
#[derive(Default)]
struct Texts {
    name: String,
    description: String,
    url: String,
}

impl Dialog {
    /// The box on the component `component` of `document`; none for the model or an unknown one.
    pub fn edit(doc: DocId, document: &Document, component: Id) -> Option<Dialog> {
        let c = document.component(component).ok()?;
        if component == document.root() {
            return None;
        }
        let texts = Texts { name: c.name.clone(), description: c.description.clone(), url: c.url.clone() };
        let (yaw, pitch) = view_angles(View::Iso);
        Some(Dialog {
            doc,
            component,
            draft: document.clone(),
            ops: Vec::new(),
            texts,
            page: Page::General,
            focused: false,
            yaw,
            pitch,
            zoom: 1.0,
            framed: eye_of(yaw, pitch),
            pan: glam::DVec2::ZERO,
            content: None,
            edits: 0,
        })
    }

    /// Applies `op` to the draft and keeps it, unless refused. Changes in a row to the same
    /// values are one: the last replaces the one before.
    pub fn apply(&mut self, op: Operation) {
        // Its operations need no kernel.
        let Ok(Prepared::Done(applied)) = self.draft.prepare(&op) else { return };
        self.draft = applied.document;
        self.edits += 1;
        let same = |a: &Operation, b: &Operation| match (a, b) {
            (Operation::RenameComponent { .. }, Operation::RenameComponent { .. })
            | (Operation::SetComponentNotes { .. }, Operation::SetComponentNotes { .. })
            | (Operation::SetSource { .. }, Operation::SetSource { .. })
            | (Operation::SetSymmetric { .. }, Operation::SetSymmetric { .. }) => true,
            (Operation::PaintPart { layer: x, .. }, Operation::PaintPart { layer: y, .. }) => x == y,
            _ => false,
        };
        if self.ops.last().is_some_and(|last| same(last, &op)) {
            self.ops.pop();
        }
        self.ops.push(op);
    }

    /// What validating applies to the document, in one step: none when nothing was done.
    pub fn operation(&mut self) -> Option<Operation> {
        match self.ops.len() {
            0 => None,
            1 => self.ops.pop(),
            _ => Some(Operation::Batch(std::mem::take(&mut self.ops))),
        }
    }

    /// Its name, unless empty or another component's.
    fn bad_name(&self) -> bool {
        let name = self.texts.name.trim();
        name.is_empty() || self.draft.components().any(|c| c.id != self.component && c.name == name)
    }

    /// Draws the box: what was answered, and what its rows asked (applied to the draft by the
    /// app).
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        thumbnails: &mut crate::system::thumbnails::Thumbnails,
        editor: &skraft_tools::Editor,
        nav: &crate::prefs::Navigation,
    ) -> (Answer, Vec<Action>) {
        let mut answer = Answer::Open;
        let mut actions = Vec::new();
        let Ok(c) = self.draft.component(self.component) else { return (Answer::Cancel, actions) };
        let kind = if c.is_part() { t!("panel.entity_info.type_part") } else { t!("panel.entity_info.type_module") };
        let title = t!("component_box.title", kind = kind, name = c.name);
        let target = PropTarget::Component(self.component);
        let pages: Vec<Page> = if props::any(&self.draft, &target) { vec![Page::General, Page::Properties] } else { vec![Page::General] };
        if !pages.contains(&self.page) {
            self.page = Page::General;
        }
        let bad = self.bad_name();
        let mut picked = None;
        let modal = ModalBox::form(egui::Id::unique(ID), WIDTH, title).show(ctx, |parts| {
            if pages.len() > 1 {
                let labels = [t!("component_box.page.general"), t!("component_box.page.properties")];
                let shown = usize::from(self.page == Page::Properties);
                let handles = ["general", "properties"];
                picked = parts.tabs(&labels, shown, &[bad, false], |k| format!("{ID}:page:{}", handles[k]));
            }
            match self.page {
                Page::General => parts.body(|ui| {
                    self.view(ui, thumbnails, editor, nav);
                    ui.add_space(12.0);
                    self.general(ui, &mut actions);
                }),
                Page::Properties => parts.body(|ui| props::section(ui, &self.draft, &target, String::new(), &mut actions)),
            }
            parts.message(bad.then(|| t!("component_box.bad_name")).as_deref());
            parts.foot(|ui| match confirm_buttons(ui, ID, t!("material_box.ok"), !bad, t!("material_box.cancel")) {
                Some(Confirm::Ok) => answer = Answer::Validate,
                Some(Confirm::Cancel) => answer = Answer::Cancel,
                None => {}
            });
        });
        if let Some(k) = picked {
            self.page = pages[k];
        }
        if matches!(answer, Answer::Open) && !bad && modal.entered() {
            answer = Answer::Validate;
        }
        if matches!(answer, Answer::Open) && modal.cancelled() {
            answer = Answer::Cancel;
        }
        self.read();
        (answer, actions)
    }

    /// Its view, OpenCutList's: the draft's look of it, turned, moved and zoomed as the 3D
    /// view ([`Self::navigate`]),
    /// framed again by a double click; its views' buttons down its left side.
    fn view(
        &mut self,
        ui: &mut egui::Ui,
        thumbnails: &mut crate::system::thumbnails::Thumbnails,
        editor: &skraft_tools::Editor,
        nav: &crate::prefs::Navigation,
    ) {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), VIEW_HEIGHT), egui::Sense::click_and_drag());
        crate::kit::handles::publish(|| format!("{ID}:view"), rect);
        self.navigate(ui, &response, rect, nav);
        if response.double_clicked() {
            self.fit();
        }
        let content = match &self.content {
            Some((at, c)) if *at == self.edits => c.clone(),
            _ => {
                let c = std::rc::Rc::new(crate::system::thumbnails::Content::of(&self.draft, self.component));
                self.content = Some((self.edits, c.clone()));
                c
            }
        };
        let eye = eye_of(self.yaw, self.pitch);
        let ppp = ui.ctx().pixels_per_point();
        let size = [(rect.width() * ppp).round() as u32, (rect.height() * ppp).round() as u32].map(|x| x.clamp(16, 4096));
        // On the box's own ground, unframed, as OpenCutList's.
        let ground = egui::Rgba::from(ui.visuals().window_fill);
        let ground = [ground.r(), ground.g(), ground.b()];
        if let Some(texture) = thumbnails.preview(editor, content, (eye, self.framed), (self.zoom, self.pan), size, ground) {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(texture, rect, uv, egui::Color32::WHITE);
        }
        // Its views down its left side, then « Tout voir », centred on its height.
        let height = 5.0 * VIEW_BUTTON + 4.0 * ui.spacing().item_spacing.y + VIEW_GAP;
        let column = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.center().y - height / 2.0), egui::vec2(VIEW_BUTTON, height));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(column).layout(egui::Layout::top_down(egui::Align::Min)));
        let buttons = [
            (View::Iso, crate::kit::icons::VIEW_ISO, t!("component_box.view.iso"), "iso"),
            (View::Top, crate::kit::icons::VIEW_TOP, t!("component_box.view.top"), "top"),
            (View::Front, crate::kit::icons::VIEW_FRONT, t!("component_box.view.front"), "front"),
            (View::Right, crate::kit::icons::VIEW_RIGHT, t!("component_box.view.right"), "right"),
        ];
        for (view, icon, tip, handle) in buttons {
            let (yaw, pitch) = view_angles(view);
            let on = (self.yaw - yaw).abs() < 1e-9 && (self.pitch - pitch).abs() < 1e-9;
            let r = crate::kit::widgets::IconButton::new(icon, VIEW_BUTTON, VIEW_GLYPH).lit(on).show(&mut ui).tip(tip);
            crate::kit::handles::publish(|| format!("{ID}:view:{handle}"), r.rect);
            if r.clicked() {
                (self.yaw, self.pitch) = (yaw, pitch);
                self.fit();
            }
        }
        ui.add_space(VIEW_GAP);
        let r = crate::kit::widgets::IconButton::new(crate::kit::icons::EXTENTS, VIEW_BUTTON, VIEW_GLYPH)
            .show(&mut ui)
            .tip(t!("component_box.view.fit"));
        crate::kit::handles::publish(|| format!("{ID}:view:fit"), r.rect);
        if r.clicked() {
            self.fit();
        }
    }

    /// Its view moved as the 3D view's, by the navigation preferences
    /// (docs/ui/navigation-styles.md): the left button turns it (no tool here), Shift moves it;
    /// the other buttons do what the style binds them to, with the modifiers held; a trackpad's
    /// scroll the style's (orbit or pan, Shift the other); the wheel and a pinch zoom. The
    /// speeds and directions are the preferences'.
    fn navigate(&mut self, ui: &mut egui::Ui, response: &egui::Response, rect: egui::Rect, nav: &crate::prefs::Navigation) {
        use skraft_tools::navigation::{Mods, NavAction, Trigger};
        let sign = |invert: bool| if invert { -1.0 } else { 1.0 };
        let mouse = glam::DVec2::new(sign(nav.mouse_invert_x), sign(nav.mouse_invert_y)) * nav.orbit_rate();
        let trackpad = glam::DVec2::new(sign(nav.trackpad_invert_x), sign(nav.trackpad_invert_y)) * nav.orbit_rate();
        let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
        let (mods, events, pinch) = ui.input(|i| (i.modifiers, i.events.clone(), i.zoom_delta()));
        let nav_mods = Mods { shift: mods.shift, ctrl: mods.ctrl, alt: mods.alt, cmd: mac && mods.mac_cmd };
        let drag = |this: &mut Self, action: NavAction, d: egui::Vec2, rate: glam::DVec2| match action {
            NavAction::Orbit => this.turn(glam::DVec2::new(f64::from(d.x), f64::from(d.y)) * rate),
            NavAction::Pan => this.pan += glam::DVec2::new(f64::from(d.x / rect.width()), f64::from(d.y / rect.height())),
            NavAction::ZoomDrag => this.zoom_by(-f64::from(d.y) / 20.0 * nav.zoom_rate()),
            _ => {}
        };
        if response.dragged_by(egui::PointerButton::Primary) {
            let action = if mods.shift { NavAction::Pan } else { NavAction::Orbit };
            drag(self, action, response.drag_delta(), mouse);
        }
        for (b, eb) in crate::workspaces::common::viewport::BUTTONS {
            if response.dragged_by(eb)
                && let Some(action) = nav.style.resolve(Trigger::Drag(b), nav_mods)
            {
                drag(self, action, response.drag_delta(), mouse);
            }
        }
        if !response.hovered() {
            return;
        }
        // The wheel the view's, not the box's.
        ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        for e in &events {
            let egui::Event::MouseWheel { unit, delta, modifiers, .. } = e else { continue };
            if modifiers.command || modifiers.ctrl {
                continue; // egui turns these into the pinch's zoom
            }
            match unit {
                egui::MouseWheelUnit::Point => {
                    let action = if modifiers.shift { nav.style.trackpad.shift_scroll } else { nav.style.trackpad.scroll };
                    // As the 3D view's: a pan follows the fingers, an orbit goes against them.
                    match action {
                        NavAction::Pan => drag(self, NavAction::Pan, *delta, trackpad),
                        _ => drag(self, NavAction::Orbit, -*delta, trackpad),
                    }
                }
                egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => {
                    self.zoom_by(f64::from(delta.y) * nav.zoom_rate() * sign(nav.style.wheel_reversed));
                }
            }
        }
        if (pinch - 1.0).abs() > 1e-4 {
            self.zoom_by(f64::from(pinch).ln() / ZOOM_STEP.ln() * nav.zoom_rate());
        }
    }

    /// Turned by `d` points of a drag (right: about Z, down: from higher).
    fn turn(&mut self, d: glam::DVec2) {
        self.yaw -= d.x * TURN_PER_POINT;
        let half = std::f64::consts::FRAC_PI_2;
        self.pitch = (self.pitch + d.y * TURN_PER_POINT).clamp(-half, half);
    }

    /// Zoomed by `steps` of 15 % (positive: closer).
    fn zoom_by(&mut self, steps: f64) {
        self.zoom = (self.zoom * ZOOM_STEP.powf(steps)).clamp(0.2, 20.0);
    }

    /// Framed again, as seen from where it looks now.
    fn fit(&mut self) {
        self.zoom = 1.0;
        self.pan = glam::DVec2::ZERO;
        self.framed = eye_of(self.yaw, self.pitch);
    }

    /// « Générales »: its name (focused, as the box opens), a part's material and finish, where
    /// it comes from, its description and URL.
    fn general(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let Ok(c) = self.draft.component(self.component) else { return };
        let bad_name = self.bad_name();
        let doc = &self.draft;
        let texts = &mut self.texts;
        let focused = &mut self.focused;
        let id = self.component;
        form(ui, |f| {
            f.row(&t!("panel.entity_info.name"), false, |ui| {
                let look = field_look(ui.available_width(), bad_name, "name", egui::Align2::LEFT_CENTER, None);
                let r = live_field(ui, egui::Id::unique("component_box.name"), &mut texts.name, look);
                if !*focused {
                    r.request_focus();
                    *focused = true;
                }
            });
            if let ComponentKind::Part(p) = &c.kind {
                f.row(&t!("panel.entity_info.material"), false, |ui| {
                    let on_part = |m: &skraft_model::Material| m.family() == Family::Material;
                    let none = t!("panel.materials.none_material");
                    if let Some(m) =
                        material_choice(ui, doc, ("component_box_material", id), p.material, ui.available_width(), on_part, none)
                    {
                        actions.push(Action::Apply(Operation::PaintPart { part: id, layer: Family::Material, material: m }));
                    }
                });
                f.row(&t!("panel.entity_info.finish"), false, |ui| {
                    let seen = |m: &skraft_model::Material| m.family() == Family::Finish;
                    let none = t!("panel.materials.none");
                    if let Some(m) = material_choice(ui, doc, ("component_box_finish", id), p.finish, ui.available_width(), seen, none) {
                        actions.push(Action::Apply(Operation::PaintPart { part: id, layer: Family::Finish, material: m }));
                    }
                });
            }
            source_row(f, c, actions);
            symmetric_row(f, c, actions);
            // Optional both: what it is, in the user's words; where it comes from.
            f.block(&t!("material_box.description"), |ui| {
                let look = field_look(ui.available_width() - TOOLS_ROOM, false, "description", egui::Align2::LEFT_TOP, None);
                live_area(ui, egui::Id::unique("component_box.description"), &mut texts.description, look, DESCRIPTION_ROWS);
            });
            f.row(&t!("material_box.url"), false, |ui| {
                let look = field_look(ui.available_width(), false, "url", egui::Align2::LEFT_CENTER, Some("https://"));
                live_link(ui, egui::Id::unique("component_box.url"), &mut texts.url, look);
            });
        });
    }

    /// What the texts read as, applied to the draft where they change it: its name, its
    /// description and URL. An empty name or another's is left (the box says so).
    fn read(&mut self) {
        let Ok(c) = self.draft.component(self.component) else { return };
        let mut ops = Vec::new();
        let name = self.texts.name.trim();
        if !self.bad_name() && name != c.name {
            ops.push(Operation::RenameComponent { component: self.component, name: name.to_owned() });
        }
        let (description, url) = (self.texts.description.trim(), self.texts.url.trim());
        if description != c.description || url != c.url {
            let (description, url) = (description.to_owned(), url.to_owned());
            ops.push(Operation::SetComponentNotes { component: self.component, description, url });
        }
        for op in ops {
            self.apply(op);
        }
    }
}

/// A field's look in the box, published as `component_box:<handle>`.
fn field_look(width: f32, bad: bool, handle: &str, align: egui::Align2, hint: Option<&'static str>) -> FieldLook<'static> {
    FieldLook { hint, tip: None, width, align, lit: false, bad, addon: None, unit: "", handle: Some(format!("{ID}:{handle}")), reset: None }
}

/// Whether it is its own mirror image: the parts list then counts its mirrored occurrences
/// with the others (OpenCutList's « symmetrical », docs/ui/parts-list.md#rows).
fn symmetric_row(f: &mut crate::kit::widgets::Form, c: &Component, actions: &mut Vec<Action>) {
    // The handle on the box ticked, not the row's label.
    let (clicked, _) = f.row(&t!("panel.entity_info.symmetric"), false, |ui| {
        let tick = if c.symmetric { crate::kit::widgets::Tick::Yes } else { crate::kit::widgets::Tick::No };
        let r = crate::kit::widgets::tick(ui, tick).tip(t!("panel.entity_info.symmetric_tip"));
        crate::kit::handles::publish(|| format!("{ID}:symmetric"), r.rect);
        r.clicked()
    });
    if clicked {
        actions.push(Action::Apply(Operation::SetSymmetric { component: c.id, symmetric: !c.symmetric }));
    }
}

/// Where it comes from: made, bought or there already (docs/ui/parts-list.md#rows).
fn source_row(f: &mut crate::kit::widgets::Form, c: &Component, actions: &mut Vec<Action>) {
    let label = |s: Source| match s {
        Source::Made => t!("panel.entity_info.source_made"),
        Source::Bought => t!("panel.entity_info.source_bought"),
        Source::Existing => t!("panel.entity_info.source_existing"),
    };
    let values: Vec<crate::kit::widgets::FormValue> =
        Source::ALL.iter().map(|s| crate::kit::widgets::FormValue { label: label(*s), help: String::new(), enabled: true }).collect();
    let at = Source::ALL.iter().position(|s| *s == c.source).unwrap_or(0);
    if let Some(k) = f.list(&t!("panel.entity_info.source"), &values, at, &format!("{ID}:source"))
        && Source::ALL[k] != c.source
    {
        actions.push(Action::Apply(Operation::SetSource { component: c.id, source: Source::ALL[k] }));
    }
}
