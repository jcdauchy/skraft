//! A material's box (docs/decisions/0069-resource-editors-in-modal-boxes.md), OpenCutList's
//! « Modifier la matière »: its name, look and category on the band, which command the rest;
//! then its type's values in tabs — « Formats » (its standards, its direction), « Attributs »
//! (densities and prices at its standards), « Options de débit » (its allowances),
//! « Propriétés » —, its presets in its title's band. Edited on a draft of the document:
//! « Valider » applies what was done there in one step, « Annuler » nothing. A new item is made
//! in it: its draft starts by adding it.

use skraft_i18n::t;
use skraft_model::{
    BlendMode, CoveringSpec, Density, Document, Family, Id, MassUnit, Material, MaterialKind, MaterialSpec, Operation, Per, Prepared,
    Price, PropTarget, Rated, Rates, Spec, Std, TypeSpec, Units, measure,
};

use crate::commands::Action;
use crate::docs::DocId;
use crate::kit::widgets::{
    AttrEvent, AttrRow, AttrTexts, Confirm, FieldLook, Form, FormField, FormValue, ModalBox, PresetMenu, SizeEvent, SizeRow, SizeTexts,
    StdKey, confirm_buttons, form, form_columns, live_area, live_field, live_link, move_row, size_input, size_list, std_attributes,
};
use crate::workspaces::common::cards::{
    color_field, family_label, grain_arrow, kind_icon, kind_label, props, sequence_list, texture_field,
};

/// The description's height, in lines.
const DESCRIPTION_ROWS: usize = 3;
/// The heights of the colour's and the texture's boxes on « Apparence » (points).
const COLOR_HEIGHT: f32 = 96.0;
const TEXTURE_HEIGHT: f32 = 200.0;
/// The room a form keeps after its fields for a list's « − » (points): what a block leaves.
const TOOLS_ROOM: f32 = 26.0;
/// The box's content width (points): the standards' lists and the values' rows at ease.
const WIDTH: f32 = 560.0;
/// The handles' prefix (docs/control-protocol.md).
const ID: &str = "material_box";

/// The box open on an item of a document.
pub struct Dialog {
    pub doc: DocId,
    /// The item, in the draft: a new one has the id the document will give it.
    pub material: Id,
    /// The family of a new item; none when editing one.
    new: Option<Family>,
    /// The document as the box has changed it.
    draft: Document,
    /// What was applied to the draft, in order.
    ops: Vec<Operation>,
    texts: Texts,
    /// The page shown.
    page: Page,
    /// The tab shown, among those shown last.
    tab: Tab,
    shown_tabs: Vec<Tab>,
    menu: PresetMenu,
    /// The name's field has been given the focus (once, as the box opens).
    focused: bool,
}

/// What the user did in the box this frame.
pub enum Answer {
    Open,
    Cancel,
    /// Apply what was done.
    Validate,
}

/// A page of the box, OpenCutList's « Générales » and « Texture ».
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    /// Its name, its category, its type's values in tabs.
    General,
    /// Its colour and its texture, at ease; a coat's blend and intensity.
    Look,
}

/// A tab of the box's values.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Formats,
    Attributes,
    Cutting,
    Properties,
}

impl Tab {
    fn label(self) -> String {
        match self {
            Tab::Formats => t!("material_box.tab.formats"),
            Tab::Attributes => t!("material_box.tab.attributes"),
            Tab::Cutting => t!("material_box.tab.cutting"),
            Tab::Properties => t!("material_box.tab.properties"),
        }
    }

    fn handle(self) -> &'static str {
        match self {
            Tab::Formats => "formats",
            Tab::Attributes => "attributes",
            Tab::Cutting => "cutting",
            Tab::Properties => "properties",
        }
    }
}

/// A value's standard key: its first part, maybe its second.
type RateKey = (Std, Option<Std>);

/// A row of values at standards, as typed: its key (none: the default), its amount, its unit.
#[derive(Clone)]
struct RateText<U> {
    key: Option<RateKey>,
    amount: String,
    unit: U,
}

/// The texts of the box's fields, as typed, and the item's values they were made from.
#[derive(Default)]
struct Texts {
    /// The item's type and look they show: made again when the draft's change otherwise (its
    /// type changed, a preset restored).
    from: Option<Spec>,
    name: String,
    /// Its description and URL, optional.
    description: String,
    url: String,
    /// Each standards' list of the type ([`std_lists`]), its rows' dimensions.
    lists: Vec<Vec<[String; 2]>>,
    /// A veneer's or an edge's one thickness.
    thickness: String,
    /// Its allowances ([`allowances`]).
    allowances: Vec<String>,
    prices: Vec<RateText<Per>>,
    densities: Vec<RateText<(MassUnit, Per)>>,
    /// The texture's size.
    texture: [String; 2],
    /// A coat's intensity, in %.
    intensity: String,
}

impl Dialog {
    /// The box on the item `material` of `document`; none if it has no such item.
    pub fn edit(doc: DocId, document: &Document, material: Id) -> Option<Dialog> {
        document.material(material).ok()?;
        Some(Dialog::on(doc, document.clone(), material, None))
    }

    /// The box on a new item of `family`: its first type, the next free name, a wood's colour.
    pub fn new_item(doc: DocId, document: &Document, family: Family) -> Option<Dialog> {
        let taken = |n: &str| document.materials().any(|(_, m)| m.name == n);
        let named = |k| match family {
            Family::Material => t!("default_name.material", number = k),
            Family::Covering => t!("default_name.covering", number = k),
            Family::Finish => t!("default_name.finish", number = k),
        };
        let name = (1..).map(named).find(|n| !taken(n)).unwrap_or_default();
        let kind = family.kinds().first().copied();
        let add = Operation::AddMaterial { name, color: Material::NEW_COLOR, kind, spec: None };
        let Ok(Prepared::Done(applied)) = document.prepare(&add) else { return None };
        let material = applied.outcome.material?;
        let mut d = Dialog::on(doc, applied.document, material, Some(family));
        d.ops.push(add);
        Some(d)
    }

    fn on(doc: DocId, draft: Document, material: Id, new: Option<Family>) -> Dialog {
        Dialog {
            doc,
            material,
            new,
            draft,
            ops: Vec::new(),
            texts: Texts::default(),
            page: Page::General,
            tab: Tab::Formats,
            shown_tabs: Vec::new(),
            menu: PresetMenu::default(),
            focused: false,
        }
    }

    /// Does its item take a texture (all but a finish), an image dropped on the window then
    /// its texture?
    pub fn takes_texture(&self) -> bool {
        self.draft.material(self.material).is_ok_and(|m| m.family() != Family::Finish)
    }

    /// The draft: the document as the box has changed it.
    pub fn draft(&self) -> &Document {
        &self.draft
    }

    /// Applies `op` to the draft and keeps it, unless refused. Changes in a row to the same
    /// values of the item are one: the last replaces the one before.
    pub fn apply(&mut self, op: Operation) {
        // The catalog's operations need no kernel.
        let Ok(Prepared::Done(applied)) = self.draft.prepare(&op) else { return };
        self.draft = applied.document;
        let same = |a: &Operation, b: &Operation| {
            matches!(
                (a, b),
                (Operation::EditMaterial { .. }, Operation::EditMaterial { .. })
                    | (Operation::SetMaterialSpec { .. }, Operation::SetMaterialSpec { .. })
                    | (Operation::SetMaterialRates { .. }, Operation::SetMaterialRates { .. })
                    | (Operation::SetCoat { .. }, Operation::SetCoat { .. })
                    | (Operation::SetMaterialNotes { .. }, Operation::SetMaterialNotes { .. })
            )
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

    /// The texts made again from the draft when its values changed otherwise than by them.
    fn sync(&mut self) {
        let Ok(m) = self.draft.material(self.material) else { return };
        if self.texts.from.as_ref() == Some(&m.spec) {
            return;
        }
        let units = &self.draft.settings().units;
        let spec = m.spec.type_spec();
        let n = |x: f64| if x > 0.0 { units.exact_number(x) } else { String::new() };
        // What only the box changes, as typed but when it opens.
        let first = self.texts.from.is_none();
        let name = if first { m.name.clone() } else { std::mem::take(&mut self.texts.name) };
        let description = if first { m.description.clone() } else { std::mem::take(&mut self.texts.description) };
        let url = if first { m.url.clone() } else { std::mem::take(&mut self.texts.url) };
        let lists = std_lists(&spec).iter().map(|l| (l.get)(&spec).iter().map(|[a, b]| [n(*a), n(*b)]).collect()).collect();
        let rates = m.spec.rates().cloned().unwrap_or_default();
        let keys: Vec<RateKey> = rate_keys(&spec, units).into_iter().map(|(k, _)| k).collect();
        fn rows<V, U>(r: &Rated<V>, keys: &[RateKey], split: impl Fn(&V) -> (f64, U), fallback: U) -> Vec<RateText<U>> {
            let amount = |a: f64| skraft_i18n::number(&format!("{a}"));
            let default = match &r.default {
                Some(v) => {
                    let (a, u) = split(v);
                    RateText { key: None, amount: amount(a), unit: u }
                }
                None => RateText { key: None, amount: String::new(), unit: fallback },
            };
            let at = r.by_std.iter().filter(|e| keys.contains(&(e.key, e.then))).map(|e| {
                let (a, u) = split(&e.value);
                RateText { key: Some((e.key, e.then)), amount: amount(a), unit: u }
            });
            std::iter::once(default).chain(at).collect()
        }
        let imperial = imperial(units);
        self.texts = Texts {
            from: Some(m.spec.clone()),
            name,
            description,
            url,
            lists,
            thickness: thickness(&spec).map(n).unwrap_or_default(),
            allowances: allowances(&spec).iter().map(|a| units.exact_number((a.get)(&spec))).collect(),
            prices: rows(&rates.prices, &keys, |p: &Price| (p.amount, p.per), price_per(&spec, imperial)),
            densities: rows(
                &rates.densities,
                &keys,
                |d: &Density| (d.value, (d.mass, d.per)),
                if imperial { (MassUnit::Lb, Per::Ft3) } else { (MassUnit::Kg, Per::M3) },
            ),
            texture: m.texture().map(|t| t.size.map(|x| units.exact_number(x))).unwrap_or_default(),
            intensity: m.coat().map(|(_, i)| skraft_i18n::number(&format!("{}", (i * 100.0).round()))).unwrap_or_default(),
        };
    }

    /// The tabs the item's type has.
    fn tabs(&self) -> Vec<Tab> {
        let Ok(m) = self.draft.material(self.material) else { return Vec::new() };
        let spec = m.spec.type_spec();
        let mut tabs = Vec::new();
        if !std_lists(&spec).is_empty() || thickness(&spec).is_some() {
            tabs.push(Tab::Formats);
        }
        if m.spec.rates().is_some() {
            tabs.push(Tab::Attributes);
        }
        if !allowances(&spec).is_empty() {
            tabs.push(Tab::Cutting);
        }
        if props::any(&self.draft, &PropTarget::Material(self.material)) {
            tabs.push(Tab::Properties);
        }
        tabs
    }

    /// Draws the box: what was answered, and what its rows asked (applied to the draft by the
    /// app: some need the preferences, a texture a file picked).
    pub fn show(&mut self, ctx: &egui::Context, presets: &crate::presets::Presets) -> (Answer, Vec<Action>) {
        self.sync();
        let mut answer = Answer::Open;
        let mut actions = Vec::new();
        let Ok(m) = self.draft.material(self.material) else { return (Answer::Cancel, actions) };
        let spec = m.spec.type_spec();
        let title = match self.new {
            Some(Family::Material) => t!("panel.materials.new"),
            Some(Family::Covering) => t!("panel.materials.new_covering"),
            Some(Family::Finish) => t!("panel.materials.new_finish"),
            None => t!("material_box.title", family = family_label(m.family()), name = m.name),
        };
        let ok = if self.new.is_some() { t!("material_box.create") } else { t!("material_box.ok") };
        let tabs = self.tabs();
        // A category changed: its first tab, as OpenCutList's.
        if (self.shown_tabs != tabs || !tabs.contains(&self.tab))
            && let Some(first) = tabs.first()
        {
            self.tab = *first;
        }
        self.shown_tabs = tabs.clone();
        let wrong: Vec<bool> = tabs.iter().map(|t| self.wrong(*t)).collect();
        // A sequence has no colour of its own: its coats are on its general page.
        let pages: Vec<Page> = if m.is_sequence() { vec![Page::General] } else { vec![Page::General, Page::Look] };
        if !pages.contains(&self.page) {
            self.page = Page::General;
        }
        // Images carried over the window: the page of the texture's frame, where one dropped
        // goes.
        if self.takes_texture() && crate::system::file::hovered_images(ctx) {
            self.page = Page::Look;
        }
        let wrong_pages = [self.wrong_general() || wrong.iter().any(|w| *w), self.wrong_look()];
        let bad = wrong_pages.iter().any(|w| *w);
        let names = presets.names_in(&crate::prefs::material_dictionary(spec.kind()));
        let has_presets = family_has_presets(&spec);
        let mut menu = std::mem::take(&mut self.menu);
        let mut picked_tab = None;
        let mut picked_page = None;
        let modal = ModalBox::form(egui::Id::unique(ID), WIDTH, title).show(ctx, |parts| {
            if pages.len() > 1 {
                let labels = [t!("material_box.page.general"), t!("material_box.page.look")];
                let shown = usize::from(self.page == Page::Look);
                let handles = ["general", "look"];
                picked_page = parts.tabs(&labels, shown, &wrong_pages, |k| format!("{ID}:page:{}", handles[k]));
            }
            if self.page == Page::Look {
                parts.body(|ui| self.look_page(ui, &mut actions));
            } else {
                parts.intro(|ui| self.top(ui, &mut actions));
            }
            // The presets over what the tabs hold: at the end of their row, as OpenCutList's.
            if self.page == Page::General && !tabs.is_empty() {
                let labels: Vec<String> = tabs.iter().map(|t| t.label()).collect();
                let shown = tabs.iter().position(|t| *t == self.tab).unwrap_or(0);
                let mut event = None;
                picked_tab = parts.tabs_with(
                    &labels,
                    shown,
                    &wrong,
                    |k| format!("{ID}:tab:{}", tabs[k].handle()),
                    |ui| {
                        if has_presets {
                            event = menu.show(ui, ID, &names);
                        }
                    },
                );
                if let Some(event) = event {
                    actions.push(Action::MaterialPreset(self.material, event));
                }
                parts.body(|ui| self.tab_body(ui, &mut actions));
            }
            parts.message(bad.then(|| t!("material_box.bad_value")).as_deref());
            parts.foot(|ui| match confirm_buttons(ui, ID, ok, !bad, t!("material_box.cancel")) {
                Some(Confirm::Ok) => answer = Answer::Validate,
                Some(Confirm::Cancel) => answer = Answer::Cancel,
                None => {}
            });
        });
        self.menu = menu;
        if let Some(k) = picked_tab {
            self.tab = tabs[k];
        }
        if let Some(k) = picked_page {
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

    /// The general page's top: its name (focused, selected, as the box opens), its description
    /// and URL, its category, a sequence's coats.
    fn top(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let Ok(m) = self.draft.material(self.material) else { return };
        let doc = &self.draft;
        let id = self.material;
        let texts = &mut self.texts;
        let focused = &mut self.focused;
        form(ui, |f| {
            let name_id = egui::Id::unique("material_box.name");
            let bad_name = texts.name.trim().is_empty();
            f.row(&t!("panel.entity_info.name"), false, |ui| {
                let look = FieldLook {
                    hint: None,
                    tip: None,
                    width: ui.available_width(),
                    align: egui::Align2::LEFT_CENTER,
                    lit: false,
                    bad: bad_name,
                    addon: None,
                    unit: "",
                    handle: Some(format!("{ID}:name")),
                    reset: None,
                };
                let r = live_field(ui, name_id, &mut texts.name, look);
                if !*focused {
                    r.request_focus();
                    *focused = true;
                }
            });
            // Optional both: what it is, in the user's words; where it comes from.
            f.block(&t!("material_box.description"), |ui| {
                let look = FieldLook {
                    hint: None,
                    tip: None,
                    width: ui.available_width() - TOOLS_ROOM,
                    align: egui::Align2::LEFT_TOP,
                    lit: false,
                    bad: false,
                    addon: None,
                    unit: "",
                    handle: Some(format!("{ID}:description")),
                    reset: None,
                };
                live_area(ui, egui::Id::unique("material_box.description"), &mut texts.description, look, DESCRIPTION_ROWS);
            });
            f.row(&t!("material_box.url"), false, |ui| {
                let look = FieldLook {
                    hint: Some("https://"),
                    tip: None,
                    width: ui.available_width(),
                    align: egui::Align2::LEFT_CENTER,
                    lit: false,
                    bad: false,
                    addon: None,
                    unit: "",
                    handle: Some(format!("{ID}:url")),
                    reset: None,
                };
                live_link(ui, egui::Id::unique("material_box.url"), &mut texts.url, look);
            });
            // The category last: what is under depends on it.
            let kinds = m.family().kinds();
            if kinds.len() > 1 {
                let values: Vec<FormValue> =
                    kinds.iter().map(|k| FormValue { label: kind_label(*k), help: String::new(), enabled: true }).collect();
                let at = kinds.iter().position(|k| *k == m.kind()).unwrap_or(0);
                // Each type its icon, the parts list's and the material menus' (a finish's have none).
                let icons: Vec<egui::ImageSource<'static>> = kinds.iter().filter_map(|k| kind_icon(*k)).collect();
                let icons = if icons.len() == kinds.len() { icons } else { Vec::new() };
                if let Some(k) = f.list_icons(&t!("panel.materials.kind_label"), &values, &icons, at, &format!("{ID}:kind")) {
                    actions.push(Action::SetMaterialKind(id, kinds[k]));
                }
            }
            // A sequence's coats, under its category: what they are depends on it.
            if m.is_sequence() {
                f.block(&t!("panel.materials.coats"), |ui| sequence_list(ui, doc, id, m, ui.available_width() - 26.0, actions));
            }
        });
    }

    /// « Apparence »: its colour, and but for a finish its texture, each across the fields, the
    /// grain's way under the image when it has one, the texture's real size under it; a coat's blend and
    /// intensity.
    fn look_page(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let Ok(m) = self.draft.material(self.material) else { return };
        let doc = &self.draft;
        let id = self.material;
        let texts = &mut self.texts;
        // Images carried over the window: one dropped is the texture's.
        let drop = crate::system::file::hovered_images(ui.ctx());
        form(ui, |f| {
            let size = |ui: &egui::Ui, height: f32| egui::vec2(ui.available_width() - TOOLS_ROOM, height);
            let color = if m.texture().is_some() { t!("panel.materials.color_mean") } else { t!("panel.materials.color") };
            f.block(&color, |ui| color_field(ui, id, m, size(ui, COLOR_HEIGHT), actions));
            // A finish has its colour alone (docs/decisions/0057-materials-on-the-definition-typed-sources.md).
            if m.family() != Family::Finish {
                f.block(&t!("panel.materials.texture"), |ui| {
                    ui.vertical(|ui| {
                        let size = size(ui, TEXTURE_HEIGHT);
                        texture_field(ui, doc, id, m, size, drop, actions);
                        // Only on what has a grain: its parts' way, « Sens du fil ».
                        if m.texture().is_some() && directed(&m.spec.type_spec()) == Some(true) {
                            grain_arrow(ui, size.x);
                        }
                    })
                });
                if m.texture().is_some() {
                    let units = &doc.settings().units;
                    let unit = units.length.symbol().to_owned();
                    let (w, h) = (t!("panel.materials.texture_width"), t!("panel.materials.texture_height"));
                    let [tw, th] = &mut texts.texture;
                    let bad = length(tw, units).is_none_or(|x| x <= 0.0) || length(th, units).is_none_or(|x| x <= 0.0);
                    f.row(&t!("material_box.texture_size"), false, |ui| {
                        size_input(ui, &format!("{ID}:texture_size"), &unit, [&w, &h], vec![tw, th], bad)
                    });
                }
            }
            if m.kind() == MaterialKind::Coat
                && let Some((blend, intensity)) = m.coat()
            {
                let blends = [BlendMode::Cover, BlendMode::Tint];
                let values = [t!("panel.materials.blend_cover"), t!("panel.materials.blend_tint")].map(|label| FormValue {
                    label,
                    help: String::new(),
                    enabled: true,
                });
                let at = usize::from(blend == BlendMode::Tint);
                if let Some(k) = f.list(&t!("panel.materials.blend"), &values, at, &format!("{ID}:blend")) {
                    actions.push(Action::Apply(Operation::SetCoat { material: id, blend: blends[k], intensity }));
                }
                let bad = percent(&texts.intensity).is_none();
                let fid = egui::Id::unique("material_box.intensity");
                let intensity_tip = t!("panel.materials.intensity_tip");
                let handle = format!("{ID}:intensity");
                f.number(
                    fid,
                    &mut texts.intensity,
                    FormField {
                        label: &t!("panel.materials.intensity"),
                        unit: "%",
                        lit: false,
                        bad,
                        handle: &handle,
                        help: &intensity_tip,
                    },
                );
            }
        });
    }

    /// The shown tab's fields.
    fn tab_body(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let Ok(m) = self.draft.material(self.material) else { return };
        let units = self.draft.settings().units.clone();
        let spec = m.spec.type_spec();
        let unit = units.length.symbol().to_owned();
        match self.tab {
            Tab::Formats => {
                let texts = &mut self.texts;
                form(ui, |f| {
                    if let Some(d) = directed(&spec) {
                        let values = [t!("material_box.directed_no"), t!("material_box.directed_yes")].map(|label| FormValue {
                            label,
                            help: t!("panel.materials.directed_tip"),
                            enabled: true,
                        });
                        if let Some(k) = f.list(&t!("panel.materials.directed"), &values, usize::from(d), &format!("{ID}:directed")) {
                            let mut s = spec.clone();
                            set_directed(&mut s, k == 1);
                            actions.push(Action::Apply(Operation::SetMaterialSpec { material: self.material, spec: s }));
                        }
                    }
                    if thickness(&spec).is_some() {
                        let bad = !texts.thickness.trim().is_empty() && length(&texts.thickness, &units).is_none();
                        let fid = egui::Id::unique("material_box.thickness");
                        let thickness_tip = t!("panel.materials.thickness_tip");
                        let handle = format!("{ID}:thickness");
                        f.number(
                            fid,
                            &mut texts.thickness,
                            FormField {
                                label: &t!("panel.materials.thickness"),
                                unit: &unit,
                                lit: false,
                                bad,
                                handle: &handle,
                                help: &thickness_tip,
                            },
                        );
                    }
                    for (l, rows) in std_lists(&spec).iter().zip(texts.lists.iter_mut()) {
                        std_list(f, l, rows, &units, &unit);
                    }
                });
            }
            Tab::Attributes => {
                let (key_list, labels): (Vec<RateKey>, Vec<StdKey>) = rate_keys(&spec, &units).into_iter().unzip();
                let currency = self.draft.settings().currency.symbol().to_owned();
                let texts = &mut self.texts;
                // Their standards chosen across the labels' column: 6 columns of 12, as OpenCutList's.
                form_columns(ui, 6.0, |f| {
                    let (densities, prices) = (t!("panel.materials.densities"), t!("panel.materials.prices"));
                    let help = (t!("material_box.help.densities"), t!("material_box.help.prices"));
                    f.wide(|ui, columns| {
                        let units = |whole| density_units(&spec, whole);
                        rate_list(ui, "densities", (&densities, &help.0, columns), &spec, &key_list, &labels, &mut texts.densities, &units)
                    });
                    f.wide(|ui, columns| {
                        let units = |whole| price_units(&spec, whole, &currency);
                        rate_list(ui, "prices", (&prices, &help.1, columns), &spec, &key_list, &labels, &mut texts.prices, &units)
                    });
                });
            }
            Tab::Cutting => {
                let texts = &mut self.texts;
                form(ui, |f| {
                    for (a, text) in allowances(&spec).iter().zip(texts.allowances.iter_mut()) {
                        let bad = length(text, &units).is_none_or(|x| x < 0.0);
                        let fid = egui::Id::unique("material_box.allowance").with(a.key);
                        let handle = format!("{ID}:{}", a.key);
                        f.number(fid, text, FormField { label: &a.label, unit: &unit, lit: false, bad, handle: &handle, help: &a.tip });
                    }
                });
            }
            Tab::Properties => {
                props::section(ui, &self.draft, &PropTarget::Material(self.material), String::new(), actions);
            }
        }
    }

    /// Whether the general page's top holds what cannot be read: an empty name.
    fn wrong_general(&self) -> bool {
        self.texts.name.trim().is_empty()
    }

    /// Whether « Apparence » holds what cannot be read: the texture's size, a coat's intensity.
    fn wrong_look(&self) -> bool {
        let Ok(m) = self.draft.material(self.material) else { return false };
        let units = &self.draft.settings().units;
        let t = &self.texts;
        let texture = m.texture().is_some() && t.texture.iter().any(|x| length(x, units).is_none_or(|x| x <= 0.0));
        let coat = m.kind() == MaterialKind::Coat && percent(&t.intensity).is_none();
        texture || coat
    }

    /// Whether a tab holds what cannot be read.
    fn wrong(&self, tab: Tab) -> bool {
        let units = &self.draft.settings().units;
        let t = &self.texts;
        let lengths_bad =
            |rows: &[[String; 2]]| rows.iter().flatten().any(|x| !x.trim().is_empty() && length(x, units).is_none_or(|x| x <= 0.0));
        let bad_amount = |a: &String| !a.trim().is_empty() && amount(a).is_none();
        match tab {
            Tab::Formats => {
                t.lists.iter().any(|l| lengths_bad(l)) || !t.thickness.trim().is_empty() && length(&t.thickness, units).is_none()
            }
            Tab::Attributes => t.prices.iter().any(|r| bad_amount(&r.amount)) || t.densities.iter().any(|r| bad_amount(&r.amount)),
            Tab::Cutting => t.allowances.iter().any(|a| length(a, units).is_none_or(|x| x < 0.0)),
            Tab::Properties => false,
        }
    }

    /// What the texts read as, applied to the draft where it changes it: its name, its type's
    /// values, its prices and densities, its texture's size, a coat's intensity. What cannot be
    /// read is left (the box says so).
    fn read(&mut self) {
        let Ok(m) = self.draft.material(self.material) else { return };
        let mut ops = Vec::new();
        let units = self.draft.settings().units.clone();
        let id = self.material;
        let t = &self.texts;
        let name = t.name.trim();
        if !name.is_empty() && name != m.name {
            ops.push(Operation::EditMaterial { material: id, name: name.to_owned(), color: m.color });
        }
        let (description, url) = (t.description.trim(), t.url.trim());
        if description != m.description || url != m.url {
            ops.push(Operation::SetMaterialNotes { material: id, description: description.to_owned(), url: url.to_owned() });
        }
        // Its type's values.
        let spec = m.spec.type_spec();
        let mut edited = spec.clone();
        let mut ok = true;
        for (l, rows) in std_lists(&spec).iter().zip(&t.lists) {
            let mut values = Vec::new();
            for row in rows {
                let dims: Vec<Option<f64>> = row[..l.dims].iter().map(|x| length(x, &units).filter(|x| *x > 0.0)).collect();
                if row[..l.dims].iter().all(|x| x.trim().is_empty()) {
                    continue;
                }
                match dims.as_slice() {
                    [Some(a)] => values.push([*a, 0.0]),
                    [Some(a), Some(b)] => values.push([*a, *b]),
                    _ => ok = false,
                }
            }
            (l.set)(&mut edited, values);
        }
        if thickness(&spec).is_some() {
            match t.thickness.trim() {
                "" => set_thickness(&mut edited, 0.0),
                x => match length(x, &units) {
                    Some(v) => set_thickness(&mut edited, v),
                    None => ok = false,
                },
            }
        }
        for (a, text) in allowances(&spec).iter().zip(&t.allowances) {
            match length(text, &units).filter(|x| *x >= 0.0) {
                Some(v) => (a.set)(&mut edited, v),
                None => ok = false,
            }
        }
        if ok && edited != spec {
            ops.push(Operation::SetMaterialSpec { material: id, spec: edited });
        }
        // Its prices and densities.
        if let Some(rates) = m.spec.rates() {
            let prices = rated(&t.prices, |a, per| Price { amount: a, per });
            let densities = rated(&t.densities, |value, (mass, per)| Density { value, mass, per });
            if let (Some(prices), Some(densities)) = (prices, densities) {
                let new = Rates { prices, densities };
                if new != *rates {
                    ops.push(Operation::SetMaterialRates { material: id, rates: new });
                }
            }
        }
        // Its texture's size, a coat's intensity.
        if let Some(texture) = m.texture()
            && let [Some(w), Some(h)] = t.texture.each_ref().map(|x| length(x, &units).filter(|x| *x > 0.0))
            && [w, h] != texture.size
        {
            let texture = Some(skraft_model::Texture { size: [w, h], ..texture.clone() });
            ops.push(Operation::SetTexture { material: id, texture, image: None, color: None });
        }
        if let Some((blend, intensity)) = m.coat()
            && let Some(p) = percent(&t.intensity)
            && (p - intensity).abs() > 1e-6
        {
            ops.push(Operation::SetCoat { material: id, blend, intensity: p });
        }
        if ops.is_empty() {
            return;
        }
        for op in ops {
            self.apply(op);
        }
        // The texts show what they made: kept as typed.
        if let Ok(m) = self.draft.material(self.material) {
            self.texts.from = Some(m.spec.clone());
        }
    }
}

/// A standards' list, a [`size_list`] of one or two dimensions, without quantities.
fn std_list(f: &mut Form, l: &StdList, rows: &mut Vec<[String; 2]>, units: &Units, unit: &str) {
    let hints = l.hints.clone();
    let (add, remove, none) = (t!("material_box.size_add"), t!("material_box.size_remove"), t!("material_box.none"));
    let help = std_help(l.key, l.label == t!("panel.materials.thicknesses_rough"));
    let texts = SizeTexts { unit, quantity: "", hints: [&hints[0], &hints[1], ""], none: &none, add: &add, remove: &remove, help: &help };
    let event = f.rows(&l.label, |ui| {
        let mut shown: Vec<SizeRow> = rows
            .iter_mut()
            .map(|row| {
                let bad = row[..l.dims].iter().any(|x| !x.trim().is_empty() && length(x, units).is_none_or(|x| x <= 0.0));
                let dims: Vec<&mut String> = row.iter_mut().take(l.dims).collect();
                SizeRow { dims, quantity: None, bad: (bad, false) }
            })
            .collect();
        size_list(ui, &format!("{ID}:{}", l.key), &texts, None, false, &mut shown)
    });
    match event {
        Some(SizeEvent::Add) => rows.push(Default::default()),
        Some(SizeEvent::Remove(k)) if k < rows.len() => {
            rows.remove(k);
        }
        _ => {}
    }
}

/// A list of values at standards (OpenCutList's editor of standard attributes): the default,
/// then a value per standard of `keys` (`labels`), each in a unit `offered` at it.
#[allow(clippy::too_many_arguments)]
fn rate_list<U: Copy + PartialEq>(
    ui: &mut egui::Ui,
    salt: &str,
    // The attribute's name, its help, the form's labels' column.
    (label, help, columns): (&str, &str, f32),
    spec: &TypeSpec,
    keys: &[RateKey],
    labels: &[StdKey],
    rows: &mut Vec<RateText<U>>,
    offered: &dyn Fn(bool) -> Offered<U>,
) {
    // Its rows' standards no longer offered dropped (a standard taken out of the lists).
    rows.retain(|r| r.key.is_none_or(|k| keys.contains(&k)));
    let offers: Vec<Offered<U>> = rows.iter().map(|r| offered(whole(spec, r.key))).collect();
    let unit_labels: Vec<Vec<String>> = offers.iter().map(|(o, _)| o.iter().map(|(_, l)| l.clone()).collect()).collect();
    let (add, remove) = (t!("material_box.value_add"), t!("panel.materials.rate_remove_tip"));
    let texts = AttrTexts { label, add: &add, remove: &remove, help };
    let event = {
        let mut shown: Vec<AttrRow> = rows
            .iter_mut()
            .zip(offers.iter().zip(&unit_labels))
            .map(|(r, ((o, imperial_from), units))| {
                let unit = o.iter().position(|(u, _)| *u == r.unit).unwrap_or(0);
                let bad = !r.amount.trim().is_empty() && amount(&r.amount).is_none();
                let key = r.key.and_then(|k| keys.iter().position(|x| *x == k));
                AttrRow { key, amount: &mut r.amount, unit, units, imperial_from: *imperial_from, bad }
            })
            .collect();
        std_attributes(ui, &format!("{ID}:{salt}"), &texts, columns, labels, &mut shown)
    };
    match event {
        Some(AttrEvent::Add) => {
            if let Some(free) = keys.iter().find(|k| !rows.iter().any(|r| r.key == Some(**k))) {
                let (o, _) = offered(whole(spec, Some(*free)));
                let unit = rows.first().map(|r| r.unit).filter(|u| o.iter().any(|(x, _)| x == u)).or(o.first().map(|(u, _)| *u));
                if let Some(unit) = unit {
                    rows.push(RateText { key: Some(*free), amount: String::new(), unit });
                }
            }
        }
        Some(AttrEvent::Remove(k)) if k > 0 && k < rows.len() => {
            rows.remove(k);
        }
        Some(AttrEvent::Move(from, to)) if from > 0 && to > 0 => move_row(rows, from, to),
        Some(AttrEvent::Key(k, i)) => {
            if let (Some(r), Some(key)) = (rows.get_mut(k), keys.get(i)) {
                r.key = Some(*key);
                let (o, _) = offered(whole(spec, r.key));
                if !o.iter().any(|(u, _)| *u == r.unit)
                    && let Some((u, _)) = o.first()
                {
                    r.unit = *u;
                }
            }
        }
        Some(AttrEvent::Unit(k, i)) => {
            if let (Some(r), Some((o, _))) = (rows.get_mut(k), offers.get(k))
                && let Some((u, _)) = o.get(i)
            {
                r.unit = *u;
            }
        }
        _ => {}
    }
}

/// The values the rows read as: the default from the first, the others' at their standards,
/// those without amount left out; none while one cannot be read.
fn rated<U: Copy, V>(rows: &[RateText<U>], make: impl Fn(f64, U) -> V) -> Option<Rated<V>> {
    let mut out = Rated::default();
    for r in rows {
        let value = match r.amount.trim() {
            "" => None,
            a => Some(make(amount(a)?, r.unit)),
        };
        match r.key {
            None => out.default = value,
            Some((key, then)) => {
                if value.is_some() {
                    out.set(key, then, value);
                }
            }
        }
    }
    Some(out)
}

/// A length typed in the document's units.
fn length(text: &str, units: &Units) -> Option<f64> {
    measure::length(text.trim(), units, 0.0).ok()
}

/// An amount typed (a price, a density): a number not negative, a comma as its decimal point.
fn amount(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|a| a.is_finite() && *a >= 0.0)
}

/// An intensity typed in %, from 0 to 1.
fn percent(text: &str) -> Option<f32> {
    let v = text.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f32>().ok()?;
    (0.0..=100.0).contains(&v).then_some(v / 100.0)
}

fn imperial(units: &Units) -> bool {
    matches!(units.length, skraft_model::LengthUnit::Inch | skraft_model::LengthUnit::Foot)
}

/// Whether a type has presets of its values: those with standards
/// (docs/decisions/0067-presets-and-action-boxes.md).
fn family_has_presets(spec: &TypeSpec) -> bool {
    !matches!(spec, TypeSpec::Finish(_) | TypeSpec::Material(MaterialSpec::Generic) | TypeSpec::Covering(CoveringSpec::Generic))
}

/// A standards' list of a type: its key, label, hints, dimensions, and how it is read and set.
struct StdList {
    key: &'static str,
    label: String,
    hints: [String; 2],
    dims: usize,
    get: fn(&TypeSpec) -> Vec<[f64; 2]>,
    set: fn(&mut TypeSpec, Vec<[f64; 2]>),
}

/// The standards' lists of a type, as OpenCutList's formats tab lists them.
fn std_lists(spec: &TypeSpec) -> Vec<StdList> {
    let (length, width, thickness) = (t!("material_box.hint.length"), t!("material_box.hint.width"), t!("material_box.hint.thickness"));
    let list = |key, label: String, hints: [String; 2], dims, get, set| StdList { key, label, hints, dims, get, set };
    match spec {
        TypeSpec::Material(MaterialSpec::Solid { .. }) => vec![list(
            "thicknesses",
            t!("panel.materials.thicknesses_rough"),
            [thickness.clone(), String::new()],
            1,
            |s| match s {
                TypeSpec::Material(MaterialSpec::Solid { thicknesses, .. }) => thicknesses.iter().map(|x| [*x, 0.0]).collect(),
                _ => Vec::new(),
            },
            |s, v| {
                if let TypeSpec::Material(MaterialSpec::Solid { thicknesses, .. }) = s {
                    *thicknesses = v.into_iter().map(|[a, _]| a).collect();
                }
            },
        )],
        TypeSpec::Material(MaterialSpec::Sheet { .. }) => vec![
            list(
                "thicknesses",
                t!("panel.materials.thicknesses"),
                [thickness.clone(), String::new()],
                1,
                |s| match s {
                    TypeSpec::Material(MaterialSpec::Sheet { thicknesses, .. }) => thicknesses.iter().map(|x| [*x, 0.0]).collect(),
                    _ => Vec::new(),
                },
                |s, v| {
                    if let TypeSpec::Material(MaterialSpec::Sheet { thicknesses, .. }) = s {
                        *thicknesses = v.into_iter().map(|[a, _]| a).collect();
                    }
                },
            ),
            list(
                "formats",
                t!("panel.materials.formats"),
                [length.clone(), width.clone()],
                2,
                |s| match s {
                    TypeSpec::Material(MaterialSpec::Sheet { formats, .. }) => formats.clone(),
                    _ => Vec::new(),
                },
                |s, v| {
                    if let TypeSpec::Material(MaterialSpec::Sheet { formats, .. }) = s {
                        *formats = v;
                    }
                },
            ),
        ],
        TypeSpec::Material(MaterialSpec::Profile { .. }) => vec![
            list(
                "sections",
                t!("panel.materials.sections"),
                [width.clone(), thickness.clone()],
                2,
                |s| match s {
                    TypeSpec::Material(MaterialSpec::Profile { sections, .. }) => sections.clone(),
                    _ => Vec::new(),
                },
                |s, v| {
                    if let TypeSpec::Material(MaterialSpec::Profile { sections, .. }) = s {
                        *sections = v;
                    }
                },
            ),
            list(
                "lengths",
                t!("panel.materials.lengths"),
                [length.clone(), String::new()],
                1,
                |s| match s {
                    TypeSpec::Material(MaterialSpec::Profile { lengths, .. }) => lengths.iter().map(|x| [*x, 0.0]).collect(),
                    _ => Vec::new(),
                },
                |s, v| {
                    if let TypeSpec::Material(MaterialSpec::Profile { lengths, .. }) = s {
                        *lengths = v.into_iter().map(|[a, _]| a).collect();
                    }
                },
            ),
        ],
        TypeSpec::Covering(CoveringSpec::Veneer { .. }) => vec![list(
            "formats",
            t!("panel.materials.formats"),
            [length.clone(), width.clone()],
            2,
            |s| match s {
                TypeSpec::Covering(CoveringSpec::Veneer { formats, .. }) => formats.clone(),
                _ => Vec::new(),
            },
            |s, v| {
                if let TypeSpec::Covering(CoveringSpec::Veneer { formats, .. }) = s {
                    *formats = v;
                }
            },
        )],
        TypeSpec::Covering(CoveringSpec::Edge { .. }) => vec![
            list(
                "widths",
                t!("panel.materials.widths"),
                [width.clone(), String::new()],
                1,
                |s| match s {
                    TypeSpec::Covering(CoveringSpec::Edge { widths, .. }) => widths.iter().map(|x| [*x, 0.0]).collect(),
                    _ => Vec::new(),
                },
                |s, v| {
                    if let TypeSpec::Covering(CoveringSpec::Edge { widths, .. }) = s {
                        *widths = v.into_iter().map(|[a, _]| a).collect();
                    }
                },
            ),
            list(
                "lengths",
                t!("panel.materials.lengths"),
                [length.clone(), String::new()],
                1,
                |s| match s {
                    TypeSpec::Covering(CoveringSpec::Edge { lengths, .. }) => lengths.iter().map(|x| [*x, 0.0]).collect(),
                    _ => Vec::new(),
                },
                |s, v| {
                    if let TypeSpec::Covering(CoveringSpec::Edge { lengths, .. }) = s {
                        *lengths = v.into_iter().map(|[a, _]| a).collect();
                    }
                },
            ),
        ],
        _ => Vec::new(),
    }
}

/// What a standards' list is for, under its « ? ».
fn std_help(key: &str, rough: bool) -> String {
    match key {
        "thicknesses" if rough => t!("material_box.help.thicknesses_rough"),
        "thicknesses" => t!("material_box.help.thicknesses"),
        "formats" => t!("material_box.help.formats"),
        "sections" => t!("material_box.help.sections"),
        "lengths" => t!("material_box.help.lengths"),
        "widths" => t!("material_box.help.widths"),
        _ => String::new(),
    }
}

/// A veneer's or an edge's one thickness.
fn thickness(spec: &TypeSpec) -> Option<f64> {
    match spec {
        TypeSpec::Covering(CoveringSpec::Veneer { thickness, .. } | CoveringSpec::Edge { thickness, .. }) => Some(*thickness),
        _ => None,
    }
}

fn set_thickness(spec: &mut TypeSpec, value: f64) {
    if let TypeSpec::Covering(CoveringSpec::Veneer { thickness, .. } | CoveringSpec::Edge { thickness, .. }) = spec {
        *thickness = value;
    }
}

/// Whether its parts have a direction, for the types that tell.
fn directed(spec: &TypeSpec) -> Option<bool> {
    match spec {
        TypeSpec::Material(MaterialSpec::Solid { directed, .. } | MaterialSpec::Sheet { directed, .. })
        | TypeSpec::Covering(CoveringSpec::Veneer { directed, .. }) => Some(*directed),
        _ => None,
    }
}

fn set_directed(spec: &mut TypeSpec, on: bool) {
    if let TypeSpec::Material(MaterialSpec::Solid { directed, .. } | MaterialSpec::Sheet { directed, .. })
    | TypeSpec::Covering(CoveringSpec::Veneer { directed, .. }) = spec
    {
        *directed = on;
    }
}

/// An allowance of a type: its key, label, note, and how it is read and set.
struct Allowance {
    key: &'static str,
    label: String,
    tip: String,
    get: fn(&TypeSpec) -> f64,
    set: fn(&mut TypeSpec, f64),
}

/// The allowances of a type, OpenCutList's « Options de débit ».
fn allowances(spec: &TypeSpec) -> Vec<Allowance> {
    let length = || Allowance {
        key: "allowance_length",
        label: t!("panel.materials.allowance_length"),
        tip: t!("panel.materials.allowance_tip"),
        get: |s| match s {
            TypeSpec::Material(MaterialSpec::Solid { allowances, .. }) => allowances.length,
            TypeSpec::Material(MaterialSpec::Sheet { allowances, .. })
            | TypeSpec::Covering(CoveringSpec::Veneer { allowances, .. } | CoveringSpec::Edge { allowances, .. }) => allowances.length,
            TypeSpec::Material(MaterialSpec::Profile { allowance, .. }) => *allowance,
            _ => 0.0,
        },
        set: |s, v| match s {
            TypeSpec::Material(MaterialSpec::Solid { allowances, .. }) => allowances.length = v,
            TypeSpec::Material(MaterialSpec::Sheet { allowances, .. })
            | TypeSpec::Covering(CoveringSpec::Veneer { allowances, .. } | CoveringSpec::Edge { allowances, .. }) => allowances.length = v,
            TypeSpec::Material(MaterialSpec::Profile { allowance, .. }) => *allowance = v,
            _ => {}
        },
    };
    let width = || Allowance {
        key: "allowance_width",
        label: t!("panel.materials.allowance_width"),
        tip: t!("panel.materials.allowance_tip"),
        get: |s| match s {
            TypeSpec::Material(MaterialSpec::Solid { allowances, .. }) => allowances.width,
            TypeSpec::Material(MaterialSpec::Sheet { allowances, .. })
            | TypeSpec::Covering(CoveringSpec::Veneer { allowances, .. } | CoveringSpec::Edge { allowances, .. }) => allowances.width,
            _ => 0.0,
        },
        set: |s, v| match s {
            TypeSpec::Material(MaterialSpec::Solid { allowances, .. }) => allowances.width = v,
            TypeSpec::Material(MaterialSpec::Sheet { allowances, .. })
            | TypeSpec::Covering(CoveringSpec::Veneer { allowances, .. } | CoveringSpec::Edge { allowances, .. }) => allowances.width = v,
            _ => {}
        },
    };
    let thickness = || Allowance {
        key: "allowance_thickness",
        label: t!("panel.materials.allowance_thickness"),
        tip: t!("panel.materials.allowance_thickness_tip"),
        get: |s| match s {
            TypeSpec::Material(MaterialSpec::Solid { allowances, .. }) => allowances.thickness,
            _ => 0.0,
        },
        set: |s, v| {
            if let TypeSpec::Material(MaterialSpec::Solid { allowances, .. }) = s {
                allowances.thickness = v;
            }
        },
    };
    match spec {
        TypeSpec::Material(MaterialSpec::Solid { .. }) => vec![length(), width(), thickness()],
        TypeSpec::Material(MaterialSpec::Sheet { .. }) | TypeSpec::Covering(CoveringSpec::Veneer { .. } | CoveringSpec::Edge { .. }) => {
            vec![length(), width()]
        }
        TypeSpec::Material(MaterialSpec::Profile { .. }) => vec![length()],
        _ => Vec::new(),
    }
}

/// A standard key a value may be given at — a first part, maybe a second — and its label: a
/// sheet's thicknesses and each thickness with each format, solid wood's thicknesses, a
/// profile's sections and each with each length, an edge's widths and each with each length, a
/// veneer's formats (OpenCutList's `dim`, shown `19 mm | 2800 mm x 2070 mm`); none for a
/// generic.
fn rate_keys(spec: &TypeSpec, units: &Units) -> Vec<(RateKey, StdKey)> {
    let one = |x: f64| format!("{} {}", units.number(x), units.length.symbol());
    let pair = |[a, b]: [f64; 2]| format!("{} x {}", one(a), one(b));
    let mut out: Vec<(RateKey, StdKey)> = Vec::new();
    let mut with = |firsts: Vec<(Std, String)>, thens: Vec<(Std, String)>| {
        for (f, fl) in &firsts {
            out.push(((*f, None), StdKey { first: fl.clone(), then: None }));
            for (t, tl) in &thens {
                out.push(((*f, Some(*t)), StdKey { first: fl.clone(), then: Some(tl.clone()) }));
            }
        }
    };
    match spec {
        TypeSpec::Material(MaterialSpec::Solid { thicknesses, .. }) => {
            with(thicknesses.iter().map(|t| (Std::Thickness(*t), one(*t))).collect(), Vec::new())
        }
        TypeSpec::Material(MaterialSpec::Sheet { thicknesses, formats, .. }) => with(
            thicknesses.iter().map(|t| (Std::Thickness(*t), one(*t))).collect(),
            formats.iter().map(|f| (Std::Format(*f), pair(*f))).collect(),
        ),
        TypeSpec::Material(MaterialSpec::Profile { sections, lengths, .. }) => with(
            sections.iter().map(|s| (Std::Section(*s), pair(*s))).collect(),
            lengths.iter().map(|l| (Std::Length(*l), one(*l))).collect(),
        ),
        TypeSpec::Covering(CoveringSpec::Edge { widths, lengths, .. }) => {
            with(widths.iter().map(|w| (Std::Width(*w), one(*w))).collect(), lengths.iter().map(|l| (Std::Length(*l), one(*l))).collect())
        }
        TypeSpec::Covering(CoveringSpec::Veneer { formats, .. }) => {
            with(formats.iter().map(|f| (Std::Format(*f), pair(*f))).collect(), Vec::new())
        }
        _ => {}
    }
    out
}

/// The units a value of `spec` may be given per, at a key `whole` or not (its stock known to
/// the piece: a sheet's or a profile's with its format or length, a veneer's format), as
/// OpenCutList limits its rows': per piece or per length only where the stock tells what they
/// are; a generic item by volume or by the piece.
fn per_offered(spec: &TypeSpec, whole: bool) -> Vec<Per> {
    let mut allowed: Vec<Per> = vec![Per::M3, Per::Ft3, Per::BoardFoot];
    match spec {
        TypeSpec::Material(MaterialSpec::Solid { .. }) => allowed.extend([Per::M2, Per::Ft2]),
        TypeSpec::Material(MaterialSpec::Sheet { .. }) => {
            allowed.extend([Per::M2, Per::Ft2]);
            if whole {
                allowed.extend([Per::M, Per::Ft, Per::Piece]);
            }
        }
        TypeSpec::Covering(CoveringSpec::Veneer { .. }) => allowed.extend([Per::M2, Per::Ft2, Per::M, Per::Ft, Per::Piece]),
        TypeSpec::Material(MaterialSpec::Profile { .. }) | TypeSpec::Covering(CoveringSpec::Edge { .. }) => {
            allowed.extend([Per::M, Per::Ft]);
            if whole {
                allowed.push(Per::Piece);
            }
        }
        _ => allowed.push(Per::Piece),
    }
    // The metric units first, the piece with them, the imperial ones last.
    PER_ORDER.into_iter().filter(|p| allowed.contains(p)).collect()
}

/// The units in the order offered: metric, the piece, then imperial.
const PER_ORDER: [Per; 8] = [Per::M3, Per::M2, Per::M, Per::Piece, Per::Ft3, Per::BoardFoot, Per::Ft2, Per::Ft];

/// Whether a unit is imperial (a density's mass then in pounds, never kilograms).
fn imperial_per(per: Per) -> bool {
    matches!(per, Per::Ft3 | Per::BoardFoot | Per::Ft2 | Per::Ft)
}

/// Whether a key tells its stock to the piece.
fn whole(spec: &TypeSpec, key: Option<RateKey>) -> bool {
    match key {
        None => false,
        Some((_, Some(_))) => true,
        Some((_, None)) => matches!(spec, TypeSpec::Covering(CoveringSpec::Veneer { .. })),
    }
}

/// The unit a new price of a type is given per: a sheet's or a veneer's area, solid wood's
/// volume, a bar's length, a generic item the piece; in the document's system.
fn price_per(spec: &TypeSpec, imperial: bool) -> Per {
    match (spec, imperial) {
        (TypeSpec::Material(MaterialSpec::Sheet { .. }) | TypeSpec::Covering(CoveringSpec::Veneer { .. }), false) => Per::M2,
        (TypeSpec::Material(MaterialSpec::Sheet { .. }) | TypeSpec::Covering(CoveringSpec::Veneer { .. }), true) => Per::Ft2,
        (TypeSpec::Material(MaterialSpec::Solid { .. }), false) => Per::M3,
        (TypeSpec::Material(MaterialSpec::Solid { .. }), true) => Per::BoardFoot,
        (TypeSpec::Material(MaterialSpec::Profile { .. }) | TypeSpec::Covering(CoveringSpec::Edge { .. }), false) => Per::M,
        (TypeSpec::Material(MaterialSpec::Profile { .. }) | TypeSpec::Covering(CoveringSpec::Edge { .. }), true) => Per::Ft,
        _ => Per::Piece,
    }
}

/// A unit's name after « / »: « m³ », « pièce »…
fn per_label(per: Per) -> String {
    match per {
        Per::M3 => "m³".to_owned(),
        Per::Ft3 => "ft³".to_owned(),
        Per::BoardFoot => t!("panel.materials.per.board_foot"),
        Per::M2 => "m²".to_owned(),
        Per::Ft2 => "ft²".to_owned(),
        Per::M => "m".to_owned(),
        Per::Ft => "ft".to_owned(),
        Per::Piece => t!("panel.materials.per.piece"),
    }
}

/// The units a value may be given in at a key, each with its label, and where the imperial
/// ones start.
type Offered<U> = (Vec<(U, String)>, usize);

/// A price's units at a key, labelled with the currency, and where the imperial ones start.
fn price_units(spec: &TypeSpec, whole: bool, currency: &str) -> Offered<Per> {
    let pers = per_offered(spec, whole);
    let from = pers.iter().position(|p| imperial_per(*p)).unwrap_or(pers.len());
    (pers.into_iter().map(|p| (p, format!("{currency}/{}", per_label(p)))).collect(), from)
}

/// A density's units at a key: a mass in the system of its unit, never mixed (no kg/ft), kg
/// over the metric ones and the piece, then lb over the imperial ones and the piece.
fn density_units(spec: &TypeSpec, whole: bool) -> Offered<(MassUnit, Per)> {
    let offered = per_offered(spec, whole);
    let kg = offered.iter().filter(|p| !imperial_per(**p)).map(|p| (MassUnit::Kg, *p));
    let lb = offered.iter().filter(|p| imperial_per(**p) || **p == Per::Piece).map(|p| (MassUnit::Lb, *p));
    let from = kg.clone().count();
    let all = kg.chain(lb).map(|(mass, p)| ((mass, p), format!("{}/{}", if mass == MassUnit::Kg { "kg" } else { "lb" }, per_label(p))));
    (all.collect(), from)
}
