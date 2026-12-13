//! The box of « Rainure et languette » (docs/tools/tongue-groove.md): the kind of joint and its
//! section, drawn across the thickness to scale as it is typed; presets. « Retirer » takes the
//! joint there away.

use egui::{Stroke, pos2, vec2};
use skraft_i18n::t;
use skraft_model::measure;
use skraft_model::{Document, Error, GrooveJoint, GrooveKind, GrooveSpec, Id, LooseContact, Refusal, Units};

use crate::docs::DocId;
use crate::kit::widgets::{ActionBox, BoxAnswer, BoxPart, FORM_WIDTH, FormField, FormValue, PresetMenu, form, warning_box};
use crate::presets::{Preset, PresetEvent, imperial};

/// The room for the drawing (points).
const FIGURE: egui::Vec2 = egui::vec2(170.0, 150.0);
const BESIDE: f32 = FIGURE.x + 20.0;

const KINDS: [GrooveKind; 4] = [GrooveKind::Tongue, GrooveKind::Spline, GrooveKind::Dovetail, GrooveKind::Teeth];

/// The fields that take a length, in the order of [`Dialog::texts`].
const THICKNESS: usize = 0;
const OFFSET: usize = 1;
const DEPTH: usize = 2;
const SHOULDER1: usize = 3;
const SHOULDER2: usize = 4;
const PITCH: usize = 5;
const TIP: usize = 6;
const CLEARANCE: usize = 7;
const GAP: usize = 8;
const LENGTHS: usize = 9;

const HANDLES: [&str; LENGTHS] = [
    "groove.thickness",
    "groove.offset",
    "groove.depth",
    "groove.shoulder1",
    "groove.shoulder2",
    "groove.pitch",
    "groove.tip",
    "groove.clearance",
    "groove.gap",
];

impl Preset for GrooveSpec {
    const DICTIONARY: &'static str = "groove";

    fn origin(units: &Units) -> Self {
        if !imperial(units) {
            return GrooveSpec::default();
        }
        let inch = 25.4;
        GrooveSpec {
            thickness: inch / 4.0,
            offset: inch / 4.0,
            depth: inch * 5.0 / 16.0,
            pitch: inch / 4.0,
            gap: inch / 32.0,
            ..GrooveSpec::default()
        }
    }
}

fn lengths(s: &GrooveSpec) -> [f64; LENGTHS] {
    [s.thickness, s.offset, s.depth, s.shoulder1, s.shoulder2, s.pitch, s.tip, s.clearance, s.gap]
}

/// The box open on a joint of a document.
pub struct Dialog {
    pub doc: DocId,
    pub groove: Vec<Id>,
    pub tongue: Vec<Id>,
    contact: LooseContact,
    existing: bool,
    lonely: bool,
    subject: String,
    kind: GrooveKind,
    third: bool,
    centred: bool,
    texts: [String; LENGTHS],
    angle: String,
    menu: PresetMenu,
}

/// What the user did in the box this frame.
pub enum Answer {
    Open,
    Cancel,
    Join(GrooveSpec),
    Remove,
    Preset(PresetEvent, GrooveSpec),
}

fn name(doc: &Document, path: &[Id]) -> String {
    let Some((last, above)) = path.split_last() else { return String::new() };
    let path = skraft_model::EntityPath { occurrences: above.to_vec(), ..skraft_model::EntityPath::root(*last) };
    doc.resolve(&path).ok().and_then(|o| doc.component(o.component).ok()).map(|c| c.name.clone()).unwrap_or_default()
}

impl Dialog {
    pub fn new(id: DocId, doc: &Document, joint: GrooveJoint, last: GrooveSpec) -> Dialog {
        let spec = joint.current.unwrap_or(last);
        let mut dialog = Dialog {
            doc: id,
            subject: t!("tenon_box.between", tenon = name(doc, &joint.tongue), mortise = name(doc, &joint.groove)),
            existing: joint.current.is_some(),
            lonely: joint.lonely,
            contact: joint.contact,
            groove: joint.groove,
            tongue: joint.tongue,
            kind: spec.kind,
            third: spec.third,
            centred: spec.centred,
            texts: Default::default(),
            angle: String::new(),
            menu: PresetMenu::default(),
        };
        dialog.fill(spec, &doc.settings().units);
        dialog
    }

    pub fn fill(&mut self, spec: GrooveSpec, units: &Units) {
        self.kind = spec.kind;
        self.third = spec.third;
        self.centred = spec.centred;
        self.texts = lengths(&spec).map(|x| units.format(x));
        self.angle = format!("{}", (spec.angle * 100.0).round() / 100.0);
    }

    fn shown(&self, k: usize) -> bool {
        let teeth = self.kind == GrooveKind::Teeth;
        match k {
            THICKNESS => !teeth && (!self.third || self.kind == GrooveKind::Dovetail),
            OFFSET => !teeth && !self.centred,
            PITCH | TIP => teeth,
            _ => true,
        }
    }

    fn read(&self, units: &Units) -> Result<GrooveSpec, [bool; LENGTHS + 1]> {
        let values = self.texts.each_ref().map(|s| measure::length(s, units, 0.0).ok().filter(|v| v.is_finite()));
        let angle = self.angle.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite());
        let base = lengths(&GrooveSpec::origin(units));
        let mut bad = [false; LENGTHS + 1];
        for k in 0..LENGTHS {
            bad[k] = self.shown(k) && values[k].is_none();
        }
        bad[LENGTHS] = self.kind == GrooveKind::Dovetail && angle.is_none();
        if bad.contains(&true) {
            return Err(bad);
        }
        let get = |k: usize| values[k].unwrap_or(base[k]);
        Ok(GrooveSpec {
            kind: self.kind,
            third: self.third,
            thickness: get(THICKNESS),
            centred: self.centred,
            offset: get(OFFSET),
            depth: get(DEPTH),
            shoulder1: get(SHOULDER1),
            shoulder2: get(SHOULDER2),
            angle: angle.unwrap_or(10.0),
            pitch: get(PITCH),
            tip: get(TIP),
            clearance: get(CLEARANCE),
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
            Some(s) => {
                let refused = s.check(self.contact.length, self.contact.width).err();
                refused.map(|f| Error::Invalid(Refusal::Groove(f)).to_string())
            }
        };
        let run = if self.existing { t!("tenon_box.change") } else { t!("tenon_box.join") };
        let mut menu = std::mem::take(&mut self.menu);
        let mut boxed = ActionBox::new("groove", t!("groove_box.title"), run)
            .subject(self.subject.clone())
            .width(FORM_WIDTH + BESIDE)
            .guide("tongue-groove")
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
            return Answer::Preset(event, spec.unwrap_or_else(|| GrooveSpec::origin(units)));
        }
        match (answer, spec) {
            (BoxAnswer::Cancel, _) => Answer::Cancel,
            (BoxAnswer::Side, _) => Answer::Remove,
            (BoxAnswer::Run, Some(spec)) => Answer::Join(spec),
            _ => Answer::Open,
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, units: &Units, spec: Option<GrooveSpec>, bad: [bool; LENGTHS + 1]) {
        let contact = t!("loose_box.contact", length = units.format(self.contact.length), width = units.format(self.contact.width));
        ui.label(egui::RichText::new(contact).color(ui.visuals().weak_text_color()));
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(FIGURE.x);
                let fits = spec.filter(|s| s.check(self.contact.length, self.contact.width).is_ok());
                section_view(ui, self.contact.width, fits);
            });
            ui.add_space(20.0);
            form(ui, |f| {
                let unit = units.length.symbol();
                let value = |label: String, help: String| FormValue { label, help, enabled: true };
                let labels = [
                    if self.kind == GrooveKind::Dovetail { t!("groove_box.widest") } else { t!("tenon_box.thickness") },
                    t!("loose_box.offset"),
                    t!("tenon_box.depth"),
                    t!("tenon_box.shoulder1"),
                    t!("tenon_box.shoulder2"),
                    t!("groove_box.pitch"),
                    t!("groove_box.tip"),
                    t!("loose_box.clearance"),
                    t!("tenon_box.gap"),
                ];
                let number = |f: &mut crate::kit::widgets::Form, texts: &mut [String; LENGTHS], k: usize| {
                    let field = FormField { label: &labels[k], unit, lit: false, bad: bad[k], handle: HANDLES[k], help: "" };
                    f.number(egui::Id::unique(HANDLES[k]), &mut texts[k], field);
                };
                let kinds = [
                    value(t!("groove_box.tongue"), t!("groove_box.tongue_tip")),
                    value(t!("groove_box.spline"), t!("groove_box.spline_tip")),
                    value(t!("groove_box.dovetail"), t!("groove_box.dovetail_tip")),
                    value(t!("groove_box.teeth"), t!("groove_box.teeth_tip")),
                ];
                let at = KINDS.iter().position(|k| *k == self.kind).unwrap_or(0);
                if let Some(i) = f.list(&t!("loose_box.kind"), &kinds, at, "groove:kind") {
                    self.kind = KINDS[i];
                }
                if matches!(self.kind, GrooveKind::Tongue | GrooveKind::Spline) {
                    let ways =
                        [value(t!("tenon_box.free"), t!("tenon_box.free_tip")), value(t!("tenon_box.third"), t!("tenon_box.third_tip"))];
                    if let Some(i) = f.list(&t!("tenon_box.thickness_from"), &ways, usize::from(self.third), "groove:third") {
                        self.third = i == 1;
                    }
                }
                if self.shown(THICKNESS) {
                    number(f, &mut self.texts, THICKNESS);
                }
                if self.kind == GrooveKind::Teeth {
                    number(f, &mut self.texts, PITCH);
                    number(f, &mut self.texts, TIP);
                } else {
                    let across = [value(t!("loose_box.centred"), String::new()), value(t!("loose_box.from_side"), String::new())];
                    if let Some(i) = f.list(&t!("loose_box.across"), &across, usize::from(!self.centred), "groove:across") {
                        self.centred = i == 0;
                    }
                    if !self.centred {
                        f.under(|f| number(f, &mut self.texts, OFFSET));
                    }
                }
                number(f, &mut self.texts, DEPTH);
                if self.kind == GrooveKind::Dovetail {
                    let label = t!("groove_box.angle");
                    f.number(
                        egui::Id::unique("groove.angle"),
                        &mut self.angle,
                        FormField { label: &label, unit: "°", lit: false, bad: bad[LENGTHS], handle: "groove.angle", help: "" },
                    );
                }
                f.section(&t!("groove_box.stopped"));
                number(f, &mut self.texts, SHOULDER1);
                number(f, &mut self.texts, SHOULDER2);
                f.section(&t!("loose_box.housings"));
                number(f, &mut self.texts, CLEARANCE);
                number(f, &mut self.texts, GAP);
            });
        });
        if self.lonely {
            ui.add_space(10.0);
            warning_box(ui, &t!("tenon_box.lonely"));
        }
    }
}

/// The joint seen along it, across the thickness, to scale: part A below the contact with its
/// groove, part B above with its tongue, or the spline between their grooves.
fn section_view(ui: &mut egui::Ui, thick: f64, spec: Option<GrooveSpec>) {
    let (rect, _) = ui.allocate_exact_size(FIGURE, egui::Sense::hover());
    let v = ui.visuals();
    let (ink, ground, weak) = (v.text_color(), v.extreme_bg_color, v.weak_text_color());
    let font = egui::TextStyle::Small.resolve(ui.style());
    ui.painter().text(rect.min, egui::Align2::LEFT_TOP, t!("groove_box.view"), font.clone(), weak);
    let depth = spec.map_or(8.0, |s| s.depth + s.gap);
    let stub = depth.max(thick * 0.5) * 1.3;
    let room = FIGURE - vec2(4.0, 24.0);
    let k = (room.x / thick as f32).min(room.y / (2.0 * stub) as f32);
    let zero = pos2(rect.min.x + 2.0, rect.min.y + 20.0 + stub as f32 * k);
    // (across the thickness, up from the contact towards part B).
    let at = |x: f64, y: f64| zero + vec2(x as f32 * k, -(y as f32) * k);
    let (a_fill, b_fill) = (ground.lerp_to_gamma(ink, 0.10), ground.lerp_to_gamma(ink, 0.28));
    let line = Stroke::new(1.0, ink);
    let block = |x0: f64, y0: f64, x1: f64, y1: f64, fill: egui::Color32| {
        let r = egui::Rect::from_two_pos(at(x0, y0), at(x1, y1));
        ui.painter().rect(r, 0.0, fill, line, egui::StrokeKind::Inside);
    };
    block(0.0, -stub, thick, 0.0, a_fill);
    block(0.0, 0.0, thick, stub, b_fill);
    for (name, y) in [(t!("steps.a"), -stub * 0.8), (t!("steps.b"), stub * 0.8)] {
        ui.painter().text(at(thick * 0.5, y), egui::Align2::CENTER_CENTER, name, font.clone(), weak);
    }
    let Some(spec) = spec else { return };
    let shape = |points: Vec<egui::Pos2>, fill: egui::Color32| {
        ui.painter().add(egui::Shape::convex_polygon(points, fill, line));
    };
    if spec.kind == GrooveKind::Spline {
        let (a, b, d) = (spec.start(thick), spec.start(thick) + spec.section(thick), spec.depth);
        block(a - spec.clearance, -d - spec.gap, b + spec.clearance, d + spec.gap, ground);
        block(a, -d, b, d, ground.lerp_to_gamma(ink, 0.45));
        return;
    }
    // The groove is what the tongue's outline sweeps into A, the gap below it.
    for outline in spec.outlines(thick) {
        if spec.gap > 0.0 {
            let lows: Vec<f64> = outline.iter().filter(|p| p.y > 1e-9).map(|p| p.x).collect();
            let (x0, x1) = (lows.iter().copied().fold(f64::INFINITY, f64::min), lows.iter().copied().fold(f64::NEG_INFINITY, f64::max));
            if x1 > x0 {
                block(x0, -spec.depth - spec.gap, x1, -spec.depth, ground);
            }
        }
        shape(outline.iter().map(|p| at(p.x, -p.y)).collect(), b_fill);
    }
}
