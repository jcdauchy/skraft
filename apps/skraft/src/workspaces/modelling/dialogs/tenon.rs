//! The box of « Tenon et mortaise » (docs/tools/tenon-mortise.md): the joint's dimensions, the
//! face it stands on drawn to scale as they are typed, presets. Enter or the button joins (or
//! changes the joint there), « Retirer » takes it away, Esc or Cancel changes nothing.

use egui::{Rect, Stroke, pos2, vec2};
use skraft_i18n::t;
use skraft_model::measure;
use skraft_model::{
    Document, Error, Id, Refusal, TenonDirection, TenonFace, TenonFault, TenonJoint, TenonRole, TenonShape, TenonSpec, TenonTarget, Units,
};

use crate::docs::DocId;
use crate::kit::widgets::{ActionBox, BoxAnswer, BoxPart, FORM_WIDTH, FormField, FormValue, PresetMenu, form, warning_box};
use crate::presets::{Preset, PresetEvent, imperial};

/// The room for each drawing (points).
const FIGURE: egui::Vec2 = egui::vec2(170.0, 110.0);
/// What the drawings add to a form's width (points).
const BESIDE: f32 = FIGURE.x + 20.0;

/// The fields that take a length, in the order of [`Dialog::texts`].
const OFFSET: usize = 0;
const THICKNESS: usize = 1;
const LENGTH: usize = 2;
const SHOULDER1: usize = 3;
const SHOULDER2: usize = 4;
const HAUNCH1: usize = 5;
const HAUNCH2: usize = 6;
const SPACING: usize = 7;
const RUN: usize = 8;
const CLEARANCE: usize = 9;
const GAP: usize = 10;
const LENGTHS: usize = 11;

type Label = fn() -> String;

/// Each field's handle and label.
const FIELDS: [(&str, Label); LENGTHS] = [
    ("tenon.offset", || t!("tenon_box.offset")),
    ("tenon.thickness", || t!("tenon_box.thickness")),
    ("tenon.length", || t!("tenon_box.length")),
    ("tenon.shoulder1", || t!("tenon_box.shoulder1")),
    ("tenon.shoulder2", || t!("tenon_box.shoulder2")),
    ("tenon.haunch1", || t!("tenon_box.haunch1")),
    ("tenon.haunch2", || t!("tenon_box.haunch2")),
    ("tenon.spacing", || t!("tenon_box.spacing")),
    ("tenon.run", || t!("tenon_box.run")),
    ("tenon.clearance", || t!("tenon_box.clearance")),
    ("tenon.gap", || t!("tenon_box.gap")),
];

impl Preset for TenonSpec {
    const DICTIONARY: &'static str = "tenon";

    fn origin(units: &Units) -> Self {
        if !imperial(units) {
            return TenonSpec::default();
        }
        let inch = 25.4;
        TenonSpec {
            offset: 0.25 * inch,
            thickness: 0.25 * inch,
            length: inch,
            shoulder1: 0.375 * inch,
            shoulder2: 0.375 * inch,
            spacing: 0.75 * inch,
            run: 1.5 * inch,
            gap: inch / 16.0,
            ..TenonSpec::default()
        }
    }
}

/// The lengths of `spec`, in the fields' order.
fn lengths(spec: &TenonSpec) -> [f64; LENGTHS] {
    [
        spec.offset,
        spec.thickness,
        spec.length,
        spec.shoulder1,
        spec.shoulder2,
        spec.haunch1,
        spec.haunch2,
        spec.spacing,
        spec.run,
        spec.clearance,
        spec.gap,
    ]
}

/// The box open on a joint of a document.
pub struct Dialog {
    pub doc: DocId,
    pub target: TenonTarget,
    face: TenonFace,
    /// The end is a rectangle: a tenon square to it is possible.
    square: bool,
    /// The section along the part's sides.
    along: Option<TenonFace>,
    role: TenonRole,
    /// A joint is there already, to change or take away.
    existing: bool,
    lonely: bool,
    subject: String,
    shape: TenonShape,
    direction: TenonDirection,
    third: bool,
    texts: [String; LENGTHS],
    count: String,
    menu: PresetMenu,
}

/// What the user did in the box this frame.
pub enum Answer {
    Open,
    Cancel,
    Join(TenonSpec),
    Remove,
    /// The presets' menu decided this, on the box's settings.
    Preset(PresetEvent, TenonSpec),
}

fn name(doc: &Document, path: &[Id]) -> String {
    let Some((last, above)) = path.split_last() else { return String::new() };
    let path = skraft_model::EntityPath { occurrences: above.to_vec(), ..skraft_model::EntityPath::root(*last) };
    doc.resolve(&path).ok().and_then(|o| doc.component(o.component).ok()).map(|c| c.name.clone()).unwrap_or_default()
}

/// What the box fills, and what it reads of its fields.
struct Shown {
    offset: bool,
    shoulder2: bool,
    haunches: bool,
    spacing: bool,
    run: bool,
    mortise: bool,
}

impl Dialog {
    /// The box for `joint`: on the settings of the joint there, else on `last`, the thickness
    /// taken at a third when those settings do not fit the wood.
    pub fn new(id: DocId, doc: &Document, joint: TenonJoint, last: TenonSpec) -> Dialog {
        let mut spec = joint.current.unwrap_or(last);
        if joint.current.is_none() {
            // An end aslant both ways takes a tenon along its sides alone.
            if !joint.square {
                spec.direction = TenonDirection::Along;
            }
            let thickness = joint.frame(spec.direction).map_or(joint.face.thickness, |f| f.thickness);
            if spec.offset + spec.thickness > thickness {
                spec.third = true;
            }
        }
        let subject = match &joint.target {
            TenonTarget::Both { tenon, mortise } => t!("tenon_box.between", tenon = name(doc, tenon), mortise = name(doc, mortise)),
            TenonTarget::Tenon { part, .. } | TenonTarget::Mortise { part, .. } => name(doc, part),
        };
        let mut dialog = Dialog {
            doc: id,
            subject,
            existing: joint.exists(),
            lonely: joint.lonely,
            face: joint.face,
            square: joint.square,
            along: joint.along,
            role: joint.role,
            target: joint.target,
            shape: spec.shape,
            direction: spec.direction,
            third: spec.third,
            texts: Default::default(),
            count: String::new(),
            menu: PresetMenu::default(),
        };
        dialog.fill(spec, &doc.settings().units);
        dialog
    }

    pub fn fill(&mut self, spec: TenonSpec, units: &Units) {
        self.shape = spec.shape;
        self.direction = spec.direction;
        self.third = spec.third;
        self.texts = lengths(&spec).map(|x| units.format(x));
        self.count = spec.count.to_string();
    }

    fn shown(&self) -> Shown {
        let tenon = self.role == TenonRole::Tenon;
        Shown {
            offset: !self.third,
            shoulder2: tenon,
            haunches: tenon && self.shape == TenonShape::Straight,
            spacing: self.count.trim().parse::<u32>().is_ok_and(|n| n > 1),
            run: !tenon,
            mortise: matches!(self.target, TenonTarget::Both { .. }),
        }
    }

    /// Is the end aslant, so that the tenon can go along its sides?
    fn aslant(&self) -> bool {
        self.along.is_some_and(|f| f.is_aslant())
    }

    /// Where the settings are measured, the way chosen.
    fn frame(&self) -> Result<TenonFace, TenonFault> {
        match self.direction {
            _ if self.role == TenonRole::Mortise => Ok(self.face),
            TenonDirection::Square if self.square => Ok(self.face),
            TenonDirection::Square => Err(TenonFault::EndNotRectangular),
            TenonDirection::Along => self.along.ok_or(TenonFault::Sides),
        }
    }

    /// The settings typed; `Err` what cannot be read, field by field (the last: the count).
    fn read(&self, units: &Units) -> Result<TenonSpec, [bool; LENGTHS + 1]> {
        let values = self.texts.each_ref().map(|s| measure::length(s, units, 0.0).ok().filter(|v| v.is_finite()));
        let count = self.count.trim().parse::<u32>().ok();
        let base = lengths(&TenonSpec::origin(units));
        let shown = self.shown();
        // The fields not shown cannot stop the box.
        let is_shown = |k: usize| match k {
            OFFSET | THICKNESS => shown.offset,
            SHOULDER2 => shown.shoulder2,
            HAUNCH1 | HAUNCH2 => shown.haunches,
            SPACING => shown.spacing,
            RUN => shown.run,
            CLEARANCE | GAP => shown.mortise,
            _ => true,
        };
        let mut bad = [false; LENGTHS + 1];
        for k in 0..LENGTHS {
            bad[k] = is_shown(k) && values[k].is_none();
        }
        bad[LENGTHS] = count.is_none();
        if bad.contains(&true) {
            return Err(bad);
        }
        let get = |k: usize| values[k].unwrap_or(base[k]);
        Ok(TenonSpec {
            shape: self.shape,
            direction: self.direction,
            third: self.third,
            offset: get(OFFSET),
            thickness: get(THICKNESS),
            length: get(LENGTH),
            shoulder1: get(SHOULDER1),
            shoulder2: get(SHOULDER2),
            haunch1: if shown.haunches { get(HAUNCH1) } else { 0.0 },
            haunch2: if shown.haunches { get(HAUNCH2) } else { 0.0 },
            count: count.unwrap_or(1),
            spacing: get(SPACING),
            run: get(RUN),
            clearance: get(CLEARANCE),
            gap: get(GAP),
        })
    }

    /// Draws the box; `names`, the tenon's named presets.
    pub fn show(&mut self, ctx: &egui::Context, units: &Units, names: &[String]) -> Answer {
        let read = self.read(units);
        let bad = read.err().unwrap_or_default();
        let spec = read.ok();
        let problem = match spec {
            None => Some(t!("tenon_box.bad_value")),
            Some(s) => {
                self.frame().and_then(|face| face.rectangles(&s, self.role)).err().map(|f| Error::Invalid(Refusal::Tenon(f)).to_string())
            }
        };
        let run = if self.existing { t!("tenon_box.change") } else { t!("tenon_box.join") };
        let mut menu = std::mem::take(&mut self.menu);
        let mut boxed = ActionBox::new("tenon", t!("tenon_box.title"), run)
            .subject(self.subject.clone())
            .width(FORM_WIDTH + BESIDE)
            .guide("tenon-mortise")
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
            return Answer::Preset(event, spec.unwrap_or_else(|| TenonSpec::origin(units)));
        }
        match (answer, spec) {
            (BoxAnswer::Cancel, _) => Answer::Cancel,
            (BoxAnswer::Side, _) => Answer::Remove,
            (BoxAnswer::Run, Some(spec)) => Answer::Join(spec),
            _ => Answer::Open,
        }
    }

    fn body(&mut self, ui: &mut egui::Ui, units: &Units, spec: Option<TenonSpec>, bad: [bool; LENGTHS + 1]) {
        let face = self.frame().unwrap_or(self.face);
        let (width, thickness) = (units.format(face.width), units.format(face.thickness));
        let wood = if self.role == TenonRole::Tenon {
            t!("tenon_box.wood", width = width, thickness = thickness)
        } else {
            t!("tenon_box.wood_face", width = width, thickness = thickness)
        };
        ui.label(egui::RichText::new(wood).color(ui.visuals().weak_text_color()));
        ui.add_space(6.0);
        let ids: [egui::Id; LENGTHS] = std::array::from_fn(|k| egui::Id::unique(FIELDS[k].0));
        let focus: [bool; LENGTHS] = std::array::from_fn(|k| ui.memory(|m| m.has_focus(ids[k])));
        let shown = self.shown();
        let aslant = self.aslant();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(FIGURE.x);
                let drawn = spec.filter(|s| self.frame().is_ok() && face.rectangles(s, self.role).is_ok());
                end_view(ui, &face, self.role, drawn, focus);
                if self.role == TenonRole::Tenon {
                    top_view(ui, &face, drawn, focus);
                }
                side_view(ui, &face, self.role, shown.mortise, drawn, focus);
                if let Some(s) = drawn.filter(|s| self.role == TenonRole::Tenon && s.count > 1) {
                    ui.label(t!("tenon_box.width", width = units.format(face.tenon_width(&s))));
                }
            });
            ui.add_space(20.0);
            form(ui, |f| {
                let unit = units.length.symbol();
                let value = |label: String, help: String| FormValue { label, help, enabled: true };
                let tenon = self.role == TenonRole::Tenon;
                let number = |f: &mut crate::kit::widgets::Form, texts: &mut [String; LENGTHS], k: usize| {
                    let (handle, label) = FIELDS[k];
                    let label = match k {
                        LENGTH if !tenon => t!("tenon_box.depth"),
                        _ => label(),
                    };
                    f.number(ids[k], &mut texts[k], FormField { label: &label, unit, lit: focus[k], bad: bad[k], handle, help: "" });
                };
                f.section(&if tenon { t!("tenon_box.tenon_section") } else { t!("tenon_box.mortise_section") });
                let shapes = [
                    value(t!("tenon_box.straight"), t!("tenon_box.straight_tip")),
                    value(t!("tenon_box.round"), t!("tenon_box.round_tip")),
                ];
                if let Some(i) = f.list(&t!("tenon_box.shape"), &shapes, usize::from(self.shape == TenonShape::Round), "tenon:shape") {
                    self.shape = if i == 1 { TenonShape::Round } else { TenonShape::Straight };
                }
                // Only an end cut aslant has two ways out of it.
                if tenon && (aslant || self.direction == TenonDirection::Along) {
                    let ways = [
                        value(t!("tenon_box.square"), t!("tenon_box.square_tip")),
                        value(t!("tenon_box.along"), t!("tenon_box.along_tip")),
                    ];
                    let at = usize::from(self.direction == TenonDirection::Along);
                    if let Some(i) = f.list(&t!("tenon_box.direction"), &ways, at, "tenon:direction") {
                        self.direction = if i == 1 { TenonDirection::Along } else { TenonDirection::Square };
                    }
                }
                let ways = [value(t!("tenon_box.free"), t!("tenon_box.free_tip")), value(t!("tenon_box.third"), t!("tenon_box.third_tip"))];
                if let Some(i) = f.list(&t!("tenon_box.thickness_from"), &ways, usize::from(self.third), "tenon:third") {
                    self.third = i == 1;
                }
                if shown.offset {
                    f.under(|f| {
                        number(f, &mut self.texts, OFFSET);
                        number(f, &mut self.texts, THICKNESS);
                    });
                }
                number(f, &mut self.texts, LENGTH);
                number(f, &mut self.texts, SHOULDER1);
                if shown.shoulder2 {
                    number(f, &mut self.texts, SHOULDER2);
                }
                if shown.haunches {
                    number(f, &mut self.texts, HAUNCH1);
                    number(f, &mut self.texts, HAUNCH2);
                }
                if shown.run {
                    number(f, &mut self.texts, RUN);
                }
                let count_id = egui::Id::unique("tenon.count");
                let count_label = t!("tenon_box.count");
                f.number(
                    count_id,
                    &mut self.count,
                    FormField { label: &count_label, unit: "", lit: false, bad: bad[LENGTHS], handle: "tenon.count", help: "" },
                );
                if shown.spacing {
                    f.under(|f| number(f, &mut self.texts, SPACING));
                }
                if shown.mortise {
                    f.section(&t!("tenon_box.mortise_section"));
                    number(f, &mut self.texts, CLEARANCE);
                    number(f, &mut self.texts, GAP);
                }
            });
        });
        if self.lonely {
            ui.add_space(10.0);
            warning_box(ui, &t!("tenon_box.lonely"));
        }
    }
}

/// The inks of the drawings: the wood, the tenon, what is being typed, the lines.
struct Inks {
    wood: egui::Color32,
    tenon: egui::Color32,
    empty: egui::Color32,
    lit: egui::Color32,
    line: Stroke,
}

impl Inks {
    fn of(ui: &egui::Ui) -> Inks {
        let v = ui.visuals();
        let (ink, ground) = (v.text_color(), v.extreme_bg_color);
        Inks {
            wood: ground.lerp_to_gamma(ink, 0.10),
            tenon: ground.lerp_to_gamma(ink, 0.30),
            empty: ground,
            lit: v.selection.bg_fill,
            line: Stroke::new(1.0, ink),
        }
    }
}

/// A drawing's place, titled: the painter maps lengths of `size` (mm, x right, y up) into it,
/// to scale.
fn drawing(ui: &mut egui::Ui, title: String, size: (f64, f64)) -> impl Fn(f64, f64) -> egui::Pos2 + use<> {
    let (rect, _) = ui.allocate_exact_size(FIGURE, egui::Sense::hover());
    let font = egui::TextStyle::Small.resolve(ui.style());
    ui.painter().text(rect.min, egui::Align2::LEFT_TOP, title, font, ui.visuals().weak_text_color());
    let room = FIGURE - vec2(4.0, 22.0);
    let k = (room.x / size.0.max(1e-3) as f32).min(room.y / size.1.max(1e-3) as f32);
    let low = pos2(rect.min.x + 2.0, rect.min.y + 18.0 + size.1 as f32 * k);
    move |x, y| low + vec2(x as f32 * k, -(y as f32) * k)
}

fn outline(ui: &egui::Ui, r: Rect, rounding: f32, fill: egui::Color32, line: Stroke) {
    ui.painter().rect(r, rounding, fill, line, egui::StrokeKind::Inside);
}

/// The face seen from outside, to scale: the offset from the bottom, the first shoulder from
/// the left. What the field being typed measures is tinted.
fn end_view(ui: &mut egui::Ui, face: &TenonFace, role: TenonRole, spec: Option<TenonSpec>, focus: [bool; LENGTHS]) {
    let inks = Inks::of(ui);
    let title = if role == TenonRole::Tenon { t!("tenon_box.end_view") } else { t!("tenon_box.face_view") };
    let at = drawing(ui, title, (face.width, face.thickness));
    let area = |a0: f64, b0: f64, a1: f64, b1: f64| Rect::from_two_pos(at(a0, b0), at(a1, b1));
    outline(ui, area(0.0, 0.0, face.width, face.thickness), 0.0, inks.wood, inks.line);
    let Some(spec) = spec else { return };
    let Ok(rects) = face.rectangles(&spec, role) else { return };
    let (offset, thickness) = face.section(&spec);
    let tint = |r: Rect| {
        ui.painter().rect_filled(r, 0.0, inks.lit);
    };
    if focus[OFFSET] {
        tint(area(0.0, 0.0, face.width, offset));
    }
    if focus[SHOULDER1] {
        tint(area(0.0, offset, spec.shoulder1, offset + thickness));
    }
    if focus[SHOULDER2] {
        tint(area(face.width - spec.shoulder2, offset, face.width, offset + thickness));
    }
    if focus[SPACING] {
        for pair in rects.windows(2) {
            tint(area(pair[0].1.x, offset, pair[1].0.x, offset + thickness));
        }
    }
    let fill = if focus[THICKNESS] || focus[RUN] {
        inks.lit
    } else if role == TenonRole::Tenon {
        inks.tenon
    } else {
        inks.empty
    };
    for (lo, hi) in &rects {
        let r = area(lo.x, lo.y, hi.x, hi.y);
        let rounding = if spec.shape == TenonShape::Round { r.height() / 2.0 } else { 0.0 };
        outline(ui, r, rounding, fill, inks.line);
    }
}

/// The end seen from above: the width across, the tenons out of it, with their haunches.
fn top_view(ui: &mut egui::Ui, face: &TenonFace, spec: Option<TenonSpec>, focus: [bool; LENGTHS]) {
    let inks = Inks::of(ui);
    let length = spec.map_or(30.0, |s| s.length);
    let stub = length * 0.6;
    let at = drawing(ui, t!("tenon_box.top_view"), (face.width, stub + length));
    let at = move |a: f64, out: f64| at(a, stub + out);
    outline(ui, Rect::from_two_pos(at(0.0, -stub), at(face.width, 0.0)), 0.0, inks.wood, inks.line);
    let Some(spec) = spec else { return };
    let Ok(rects) = face.rectangles(&spec, TenonRole::Tenon) else { return };
    let lit = focus[LENGTH] || focus[HAUNCH1] || focus[HAUNCH2];
    let fill = if lit { inks.lit } else { inks.tenon };
    let convex = |points: &[(f64, f64)]| {
        let points = points.iter().map(|(a, out)| at(*a, *out)).collect();
        ui.painter().add(egui::Shape::convex_polygon(points, fill, Stroke::NONE));
    };
    for (k, rect) in rects.iter().enumerate() {
        let (a0, a1, l) = (rect.0.x, rect.1.x, spec.length);
        convex(&[(a0, 0.0), (a0, l), (a1, l), (a1, 0.0)]);
        if k == 0 && spec.haunch1 > 0.0 {
            convex(&[(0.0, 0.0), (0.0, spec.haunch1), (a0, spec.haunch1), (a0, 0.0)]);
        }
        if k + 1 == rects.len() && spec.haunch2 > 0.0 {
            convex(&[(a1, 0.0), (a1, spec.haunch2), (face.width, spec.haunch2), (face.width, 0.0)]);
        }
        let line: Vec<egui::Pos2> = face.tenon_outline(&spec, k, *rect).iter().map(|p| at(p.x, p.y)).collect();
        ui.painter().line(line, inks.line);
    }
}

/// The joint seen from the side, across the thickness: a tenon out of its end, in its mortise
/// when both are made, or a mortise alone and its depth.
fn side_view(ui: &mut egui::Ui, face: &TenonFace, role: TenonRole, both: bool, spec: Option<TenonSpec>, focus: [bool; LENGTHS]) {
    let inks = Inks::of(ui);
    let Some(spec) = spec else {
        ui.allocate_exact_size(FIGURE, egui::Sense::hover());
        return;
    };
    let (offset, thickness) = face.section(&spec);
    let deep = spec.length + if both { spec.gap.max(0.0) } else { 0.0 };
    // A stub of wood behind the face, what goes past it.
    let stub = if role == TenonRole::Tenon { face.thickness } else { 0.0 };
    let reach = deep + face.thickness * 0.5;
    let beyond = face.thickness * 0.15;
    let at = drawing(ui, t!("tenon_box.side_view"), (stub + reach, face.thickness + 2.0 * beyond));
    // (out of the end, up the thickness) to the drawing.
    let at = move |n: f64, b: f64| at(stub + n, beyond + b);
    let area = |n0: f64, b0: f64, n1: f64, b1: f64| Rect::from_two_pos(at(n0, b0), at(n1, b1));
    let lit = focus[CLEARANCE] || focus[GAP];
    if role == TenonRole::Mortise {
        outline(ui, area(0.0, -beyond, reach, face.thickness + beyond), 0.0, inks.wood, inks.line);
        let fill = if focus[LENGTH] { inks.lit } else { inks.empty };
        outline(ui, area(0.0, offset, spec.length, offset + thickness), 0.0, fill, inks.line);
        return;
    }
    if both {
        outline(ui, area(0.0, -beyond, reach, face.thickness + beyond), 0.0, inks.wood, inks.line);
        let around = spec.clearance;
        let mortise = area(0.0, offset - around, spec.length + spec.gap, offset + thickness + around);
        outline(ui, mortise, 0.0, if lit { inks.lit } else { inks.empty }, inks.line);
    }
    outline(ui, area(-stub, 0.0, 0.0, face.thickness), 0.0, inks.tenon, inks.line);
    let tenon = area(0.0, offset, spec.length, offset + thickness);
    outline(ui, tenon, 0.0, if focus[LENGTH] { inks.lit } else { inks.tenon }, inks.line);
}
