//! The box of « Cheviller » (docs/tools/peg.md): the peg's dimensions, presets. On a peg
//! there, « Modifier » puts it in again and « Retirer » takes it away with its holes.

use skraft_i18n::t;
use skraft_model::measure;
use skraft_model::{Error, Id, Operation, PegFault, PegShape, PegSpec, Refusal, Units};

use crate::docs::DocId;
use crate::kit::widgets::{ActionBox, BoxAnswer, BoxPart, FormField, FormValue, PresetMenu, form};
use crate::presets::{Preset, PresetEvent, imperial};

const SHAPES: [PegShape; 4] = [PegShape::Square, PegShape::Round, PegShape::Hexagon, PegShape::Octagon];

impl Preset for PegSpec {
    const DICTIONARY: &'static str = "peg";

    fn origin(units: &Units) -> Self {
        if !imperial(units) {
            return PegSpec::default();
        }
        PegSpec { diameter: 25.4 / 4.0, protrusion: 25.4 / 16.0, ..PegSpec::default() }
    }
}

/// The box open: on a new peg, or on one there.
pub struct Dialog {
    pub doc: DocId,
    at: glam::DVec3,
    into: glam::DVec3,
    /// The peg there, by its path.
    peg: Option<Vec<Id>>,
    shape: PegShape,
    diameter: String,
    protrusion: String,
    taper: String,
    menu: PresetMenu,
}

/// What the user did in the box this frame.
pub enum Answer {
    Open,
    Cancel,
    Apply(Operation, PegSpec),
    Remove(Operation),
    Preset(PresetEvent, PegSpec),
}

impl Dialog {
    pub fn new(id: DocId, units: &Units, at: glam::DVec3, into: glam::DVec3, peg: Option<Vec<Id>>, spec: PegSpec) -> Dialog {
        let mut dialog = Dialog {
            doc: id,
            at,
            into,
            peg,
            shape: spec.shape,
            diameter: String::new(),
            protrusion: String::new(),
            taper: String::new(),
            menu: PresetMenu::default(),
        };
        dialog.fill(spec, units);
        dialog
    }

    pub fn fill(&mut self, spec: PegSpec, units: &Units) {
        self.shape = spec.shape;
        self.diameter = units.format(spec.diameter);
        self.protrusion = units.format(spec.protrusion);
        self.taper = format!("{:.0}", spec.taper * 100.0);
    }

    fn read(&self, units: &Units) -> (Option<f64>, Option<f64>, Option<f64>) {
        let length = |s: &str| measure::length(s, units, 0.0).ok().filter(|v| v.is_finite());
        let taper = self.taper.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v / 100.0);
        (length(&self.diameter), length(&self.protrusion), taper)
    }

    /// Draws the box; `names`, the peg's named presets.
    pub fn show(&mut self, ctx: &egui::Context, units: &Units, names: &[String]) -> Answer {
        let (diameter, protrusion, taper) = self.read(units);
        let spec = diameter.zip(protrusion).zip(taper).map(|((diameter, protrusion), taper)| PegSpec {
            diameter,
            protrusion,
            shape: self.shape,
            taper,
        });
        let problem = match spec {
            None => Some(t!("tenon_box.bad_value")),
            Some(s) if !s.is_valid() => Some(Error::Invalid(Refusal::Peg(PegFault::Size)).to_string()),
            Some(_) => None,
        };
        let run = if self.peg.is_some() { t!("tenon_box.change") } else { t!("peg_box.peg") };
        let mut menu = std::mem::take(&mut self.menu);
        let mut boxed = ActionBox::new("peg", t!("peg_box.title"), run).guide("peg").run_enabled(problem.is_none()).message(problem);
        if self.peg.is_some() {
            boxed = boxed.side(t!("tenon_box.remove")).side_acts();
        }
        let (answer, event) = boxed.show(ctx, Some((&mut menu, names)), |ui, part| {
            if part == BoxPart::Tab(0) {
                form(ui, |f| {
                    let unit = units.length.symbol();
                    let number = |f: &mut crate::kit::widgets::Form, handle: &str, label: String, unit: &str, text: &mut String, bad| {
                        let id = egui::Id::unique(handle);
                        f.number(id, text, FormField { label: &label, unit, lit: false, bad, handle, help: "" });
                    };
                    let value = |label: String, help: String| FormValue { label, help, enabled: true };
                    let shapes = [
                        value(t!("peg_box.square"), t!("peg_box.square_tip")),
                        value(t!("peg_box.round"), t!("peg_box.round_tip")),
                        value(t!("peg_box.hexagon"), t!("peg_box.hexagon_tip")),
                        value(t!("peg_box.octagon"), t!("peg_box.octagon_tip")),
                    ];
                    let at = SHAPES.iter().position(|s| *s == self.shape).unwrap_or(0);
                    number(f, "peg.diameter", t!("peg_box.diameter"), unit, &mut self.diameter, diameter.is_none());
                    number(f, "peg.protrusion", t!("peg_box.protrusion"), unit, &mut self.protrusion, protrusion.is_none());
                    if let Some(i) = f.list(&t!("peg_box.shape"), &shapes, at, "peg:shape") {
                        self.shape = SHAPES[i];
                    }
                    number(f, "peg.taper", t!("peg_box.taper"), "%", &mut self.taper, taper.is_none());
                });
            }
        });
        self.menu = menu;
        if let Some(event) = event {
            return Answer::Preset(event, spec.unwrap_or_else(|| PegSpec::origin(units)));
        }
        match (answer, spec) {
            (BoxAnswer::Cancel, _) => Answer::Cancel,
            (BoxAnswer::Side, _) => self.peg.clone().map_or(Answer::Open, |peg| Answer::Remove(Operation::RemovePeg { peg })),
            (BoxAnswer::Run, Some(spec)) => {
                let put = Operation::Peg { at: self.at, into: self.into, spec };
                // A peg there is taken out and put in again, in one step.
                let op = match self.peg.clone() {
                    Some(peg) => Operation::Batch(vec![Operation::RemovePeg { peg }, put]),
                    None => put,
                };
                Answer::Apply(op, spec)
            }
            _ => Answer::Open,
        }
    }
}
