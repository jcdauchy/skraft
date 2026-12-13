//! The box of « Faux tenons » (docs/tools/loose-tenons.md): dowels, dominos or biscuits, their
//! size and their places, the contact of the two parts drawn to scale with them; presets.
//! « Retirer » takes the joint there away.

use egui::{Rect, Stroke, pos2, vec2};
use skraft_i18n::t;
use skraft_model::measure;
use skraft_model::{Biscuit, Document, Error, Id, LooseContact, LooseJoint, LooseKind, LooseSpec, Refusal, Units};

use crate::docs::DocId;
use crate::kit::widgets::{ActionBox, BoxAnswer, BoxPart, FORM_WIDTH, FormField, FormValue, PresetMenu, form, warning_box};
use crate::presets::{Preset, PresetEvent, imperial};

/// The room for the drawing (points).
const FIGURE: egui::Vec2 = egui::vec2(170.0, 130.0);
const BESIDE: f32 = FIGURE.x + 20.0;

const KINDS: [LooseKind; 3] = [LooseKind::Dowel, LooseKind::Domino, LooseKind::Biscuit];
const BISCUITS: [Biscuit; 3] = [Biscuit::No0, Biscuit::No10, Biscuit::No20];

/// The usual sizes: (name, diameter or thickness, width, length).
const DOWELS: [(&str, f64, f64, f64); 6] = [
    ("6 × 30", 6.0, 6.0, 30.0),
    ("6 × 40", 6.0, 6.0, 40.0),
    ("8 × 30", 8.0, 8.0, 30.0),
    ("8 × 40", 8.0, 8.0, 40.0),
    ("10 × 40", 10.0, 10.0, 40.0),
    ("10 × 70", 10.0, 10.0, 70.0),
];
const DOMINOS: [(&str, f64, f64, f64); 6] = [
    ("4 × 20", 4.0, 17.0, 20.0),
    ("5 × 30", 5.0, 19.0, 30.0),
    ("6 × 40", 6.0, 20.0, 40.0),
    ("8 × 40", 8.0, 22.0, 40.0),
    ("8 × 50", 8.0, 22.0, 50.0),
    ("10 × 50", 10.0, 24.0, 50.0),
];

/// The fields that take a length, in the order of [`Dialog::texts`].
const THICKNESS: usize = 0;
const WIDTH: usize = 1;
const LENGTH: usize = 2;
const MARGIN: usize = 3;
const SPACING: usize = 4;
const OFFSET: usize = 5;
const CLEARANCE: usize = 6;
const PLAY: usize = 7;
const GAP: usize = 8;
const LENGTHS: usize = 9;

impl Preset for LooseSpec {
    const DICTIONARY: &'static str = "loose";

    fn origin(units: &Units) -> Self {
        if !imperial(units) {
            return LooseSpec::default();
        }
        let inch = 25.4;
        LooseSpec {
            thickness: inch * 5.0 / 16.0,
            width: inch * 7.0 / 8.0,
            length: inch * 1.5,
            margin: inch * 1.25,
            offset: inch * 3.0 / 8.0,
            gap: inch / 32.0,
            ..LooseSpec::default()
        }
    }
}

fn lengths(s: &LooseSpec) -> [f64; LENGTHS] {
    [s.thickness, s.width, s.length, s.margin, s.spacing, s.offset, s.clearance, s.play, s.gap]
}

/// The box open on a joint of a document.
pub struct Dialog {
    pub doc: DocId,
    pub first: Vec<Id>,
    pub second: Vec<Id>,
    contact: LooseContact,
    existing: bool,
    lonely: bool,
    subject: String,
    kind: LooseKind,
    biscuit: Biscuit,
    centred: bool,
    share: f64,
    texts: [String; LENGTHS],
    count: String,
    menu: PresetMenu,
}

/// What the user did in the box this frame.
pub enum Answer {
    Open,
    Cancel,
    Join(LooseSpec),
    Remove,
    Preset(PresetEvent, LooseSpec),
}

fn name(doc: &Document, path: &[Id]) -> String {
    let Some((last, above)) = path.split_last() else { return String::new() };
    let path = skraft_model::EntityPath { occurrences: above.to_vec(), ..skraft_model::EntityPath::root(*last) };
    doc.resolve(&path).ok().and_then(|o| doc.component(o.component).ok()).map(|c| c.name.clone()).unwrap_or_default()
}

impl Dialog {
    pub fn new(id: DocId, doc: &Document, joint: LooseJoint, last: LooseSpec) -> Dialog {
        let spec = joint.current.unwrap_or_else(|| joint.contact.fitted(last));
        let mut dialog = Dialog {
            doc: id,
            subject: t!("tenon_box.between", tenon = name(doc, &joint.first), mortise = name(doc, &joint.second)),
            existing: joint.current.is_some(),
            lonely: joint.lonely,
            contact: joint.contact,
            first: joint.first,
            second: joint.second,
            kind: spec.kind,
            biscuit: spec.biscuit,
            centred: spec.centred,
            share: spec.share,
            texts: Default::default(),
            count: String::new(),
            menu: PresetMenu::default(),
        };
        dialog.fill(spec, &doc.settings().units);
        dialog
    }

    pub fn fill(&mut self, spec: LooseSpec, units: &Units) {
        self.kind = spec.kind;
        self.biscuit = spec.biscuit;
        self.centred = spec.centred;
        self.share = spec.share;
        self.texts = lengths(&spec).map(|x| units.format(x));
        self.count = spec.count.to_string();
    }

    fn shown(&self, k: usize) -> bool {
        match k {
            THICKNESS | LENGTH => self.kind != LooseKind::Biscuit,
            WIDTH | PLAY => self.kind == LooseKind::Domino,
            OFFSET => !self.centred,
            _ => true,
        }
    }

    fn read(&self, units: &Units) -> Result<LooseSpec, [bool; LENGTHS + 1]> {
        let values = self.texts.each_ref().map(|s| measure::length(s, units, 0.0).ok().filter(|v| v.is_finite()));
        let count = self.count.trim().parse::<u32>().ok();
        let base = lengths(&LooseSpec::origin(units));
        let mut bad = [false; LENGTHS + 1];
        for k in 0..LENGTHS {
            bad[k] = self.shown(k) && values[k].is_none();
        }
        bad[LENGTHS] = count.is_none();
        if bad.contains(&true) {
            return Err(bad);
        }
        let get = |k: usize| values[k].unwrap_or(base[k]);
        Ok(LooseSpec {
            kind: self.kind,
            thickness: get(THICKNESS),
            width: get(WIDTH),
            length: get(LENGTH),
            biscuit: self.biscuit,
            count: count.unwrap_or(1),
            margin: get(MARGIN),
            spacing: get(SPACING),
            centred: self.centred,
            offset: get(OFFSET),
            share: self.share,
            clearance: get(CLEARANCE),
            play: get(PLAY),
            gap: get(GAP),
        })
    }

    /// Draws the box; `names`, the named presets.
    pub fn show(&mut self, ctx: &egui::Context, units: &Units, names: &[String]) -> Answer {
        let read = self.read(units);
        let bad = read.err().unwrap_or_default();
        let spec = read.ok();
        let problem = match spec {
            None => Some(t!("tenon_box.bad_value")),
            Some(s) => self.contact.places(&s).err().map(|f| Error::Invalid(Refusal::Loose(f)).to_string()),
        };
        let run = if self.existing { t!("tenon_box.change") } else { t!("tenon_box.join") };
        let mut menu = std::mem::take(&mut self.menu);
        let mut boxed = ActionBox::new("loose", t!("loose_box.title"), run)
            .subject(self.subject.clone())
            .width(FORM_WIDTH + BESIDE)
            .guide("loose-tenons")
            .run_enabled(problem.is_none())
            .message(problem);
        if self.existing {
            boxed = boxed.side(t!("tenon_box.remove")).side_acts();
        }
        let (answer, event) = boxed.show(ctx, Some((&mut menu, names)), |ui, part| {
            if part == BoxPart::Tab(0) {
                self.body(ui, units, spec, bad);
            }
        });
        self.menu = menu;
        if let Some(event) = event {
            return Answer::Preset(event, spec.unwrap_or_else(|| LooseSpec::origin(units)));
        }
        match (answer, spec) {
            (BoxAnswer::Cancel, _) => Answer::Cancel,
            (BoxAnswer::Side, _) => Answer::Remove,
            (BoxAnswer::Run, Some(spec)) => Answer::Join(spec),
            _ => Answer::Open,
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, units: &Units, spec: Option<LooseSpec>, bad: [bool; LENGTHS + 1]) {
        let contact = t!("loose_box.contact", length = units.format(self.contact.length), width = units.format(self.contact.width));
        ui.label(egui::RichText::new(contact).color(ui.visuals().weak_text_color()));
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(FIGURE.x);
                contact_view(ui, &self.contact, spec.filter(|s| self.contact.places(s).is_ok()));
            });
            ui.add_space(20.0);
            form(ui, |f| {
                let unit = units.length.symbol();
                let value = |label: String, help: String| FormValue { label, help, enabled: true };
                let labels = [
                    if self.kind == LooseKind::Dowel { t!("loose_box.diameter") } else { t!("tenon_box.thickness") },
                    t!("loose_box.width"),
                    t!("tenon_box.length"),
                    t!("loose_box.margin"),
                    t!("loose_box.spacing"),
                    t!("loose_box.offset"),
                    t!("loose_box.clearance"),
                    t!("loose_box.play"),
                    t!("tenon_box.gap"),
                ];
                const HANDLES: [&str; LENGTHS] = [
                    "loose.thickness",
                    "loose.width",
                    "loose.length",
                    "loose.margin",
                    "loose.spacing",
                    "loose.offset",
                    "loose.clearance",
                    "loose.play",
                    "loose.gap",
                ];
                let number = |f: &mut crate::kit::widgets::Form, texts: &mut [String; LENGTHS], k: usize| {
                    let field = FormField { label: &labels[k], unit, lit: false, bad: bad[k], handle: HANDLES[k], help: "" };
                    f.number(egui::Id::unique(HANDLES[k]), &mut texts[k], field);
                };
                let kinds = [
                    value(t!("loose_box.dowel"), t!("loose_box.dowel_tip")),
                    value(t!("loose_box.domino"), t!("loose_box.domino_tip")),
                    value(t!("loose_box.biscuit"), t!("loose_box.biscuit_tip")),
                ];
                let at = KINDS.iter().position(|k| *k == self.kind).unwrap_or(0);
                if let Some(i) = f.list(&t!("loose_box.kind"), &kinds, at, "loose:kind") {
                    self.kind = KINDS[i];
                }
                if self.kind == LooseKind::Biscuit {
                    let sizes = BISCUITS.map(|b| {
                        let (l, w) = b.size();
                        let number = match b {
                            Biscuit::No0 => 0,
                            Biscuit::No10 => 10,
                            Biscuit::No20 => 20,
                        };
                        value(format!("{number} · {l} × {w}"), t!("loose_box.biscuit_tip"))
                    });
                    let at = BISCUITS.iter().position(|b| *b == self.biscuit).unwrap_or(2);
                    if let Some(i) = f.list(&t!("loose_box.size"), &sizes, at, "loose:biscuit") {
                        self.biscuit = BISCUITS[i];
                    }
                } else {
                    let table = if self.kind == LooseKind::Dowel { &DOWELS } else { &DOMINOS };
                    let typed = |k: usize| measure::length(&self.texts[k], units, 0.0).ok();
                    let matches = |(_, t, w, l): &(&str, f64, f64, f64)| {
                        typed(THICKNESS).is_some_and(|x| (x - t).abs() < 1e-3)
                            && typed(LENGTH).is_some_and(|x| (x - l).abs() < 1e-3)
                            && (self.kind == LooseKind::Dowel || typed(WIDTH).is_some_and(|x| (x - w).abs() < 1e-3))
                    };
                    let chosen = table.iter().position(matches);
                    let mut sizes: Vec<FormValue> = table.iter().map(|s| value(s.0.to_owned(), String::new())).collect();
                    sizes.push(value(t!("loose_box.custom"), String::new()));
                    if let Some(i) = f.list(&t!("loose_box.size"), &sizes, chosen.unwrap_or(table.len()), "loose:size")
                        && let Some((_, t, w, l)) = table.get(i)
                    {
                        self.texts[THICKNESS] = units.format(*t);
                        self.texts[WIDTH] = units.format(*w);
                        self.texts[LENGTH] = units.format(*l);
                    }
                    f.under(|f| {
                        number(f, &mut self.texts, THICKNESS);
                        if self.kind == LooseKind::Domino {
                            number(f, &mut self.texts, WIDTH);
                        }
                        number(f, &mut self.texts, LENGTH);
                    });
                    let shares = [
                        value(t!("loose_box.half"), String::new()),
                        value(t!("loose_box.third_first"), String::new()),
                        value(t!("loose_box.third_second"), String::new()),
                    ];
                    const SHARES: [f64; 3] = [0.5, 1.0 / 3.0, 2.0 / 3.0];
                    let at = SHARES.iter().position(|s| (s - self.share).abs() < 1e-6).unwrap_or(0);
                    if let Some(i) = f.list(&t!("loose_box.share"), &shares, at, "loose:share") {
                        self.share = SHARES[i];
                    }
                }
                f.section(&t!("loose_box.places"));
                let count_label = t!("loose_box.count");
                f.number(
                    egui::Id::unique("loose.count"),
                    &mut self.count,
                    FormField { label: &count_label, unit: "", lit: false, bad: bad[LENGTHS], handle: "loose.count", help: "" },
                );
                number(f, &mut self.texts, MARGIN);
                number(f, &mut self.texts, SPACING);
                let across = [value(t!("loose_box.centred"), String::new()), value(t!("loose_box.from_side"), String::new())];
                if let Some(i) = f.list(&t!("loose_box.across"), &across, usize::from(!self.centred), "loose:across") {
                    self.centred = i == 0;
                }
                if !self.centred {
                    f.under(|f| number(f, &mut self.texts, OFFSET));
                }
                f.section(&t!("loose_box.housings"));
                number(f, &mut self.texts, CLEARANCE);
                if self.kind == LooseKind::Domino {
                    number(f, &mut self.texts, PLAY);
                }
                number(f, &mut self.texts, GAP);
            });
        });
        if self.lonely {
            ui.add_space(10.0);
            warning_box(ui, &t!("tenon_box.lonely"));
        }
    }
}

/// The contact of the two parts seen square on, to scale, the elements' sections in their
/// places.
fn contact_view(ui: &mut egui::Ui, c: &LooseContact, spec: Option<LooseSpec>) {
    let (rect, _) = ui.allocate_exact_size(FIGURE, egui::Sense::hover());
    let v = ui.visuals();
    let (ink, ground, weak) = (v.text_color(), v.extreme_bg_color, v.weak_text_color());
    let font = egui::TextStyle::Small.resolve(ui.style());
    ui.painter().text(rect.min, egui::Align2::LEFT_TOP, t!("loose_box.contact_view"), font, weak);
    let room = FIGURE - vec2(4.0, 22.0);
    let k = (room.x / c.length as f32).min(room.y / c.width as f32);
    let low = pos2(rect.min.x + 2.0, rect.min.y + 18.0 + c.width as f32 * k);
    let at = |a: f64, b: f64| low + vec2(a as f32 * k, -(b as f32) * k);
    let line = Stroke::new(1.0, ink);
    let wood = Rect::from_two_pos(at(0.0, 0.0), at(c.length, c.width));
    ui.painter().rect(wood, 0.0, ground.lerp_to_gamma(ink, 0.10), line, egui::StrokeKind::Inside);
    let Some(spec) = spec else { return };
    let Ok(places) = c.places(&spec) else { return };
    let (along, across) = match spec.kind {
        LooseKind::Dowel => (spec.thickness, spec.thickness),
        LooseKind::Domino => (spec.width, spec.thickness),
        LooseKind::Biscuit => (spec.biscuit.size().0, 4.0),
    };
    for p in places {
        let r = Rect::from_two_pos(at(p.x - along / 2.0, p.y - across / 2.0), at(p.x + along / 2.0, p.y + across / 2.0));
        let rounding = if spec.kind == LooseKind::Biscuit { 0.0 } else { r.height() / 2.0 };
        ui.painter().rect(r, rounding, ground.lerp_to_gamma(ink, 0.30), line, egui::StrokeKind::Inside);
    }
}
