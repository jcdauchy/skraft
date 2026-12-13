//! « Tenon et mortaise » (docs/tools/tenon-mortise.md): A the part whose end takes the tenon,
//! then B the part it goes into; the box then asks the dimensions. A tenon alone or a mortise
//! alone takes one click, on its face; « En rafale », one click on A makes the joint with the
//! last settings, its part B found. The selection is ignored: the tool always starts at A.

use glam::DVec3;
use skraft_i18n::t;
use skraft_model::{EntityPath, Sign, TenonTarget};

use super::imprint::occurrences;
use super::parts_picked::PartsPicked;
use super::{Command, Cursor, Cx, OptionChoice, OptionValue, Preview, Steps, Tool, ToolInput, ToolKind, ToolOption};

/// What the tool makes: both, a tenon alone, a mortise alone.
pub const MAKE: &str = "make";
/// Each joint made at a click, with the last settings.
pub const BURST: &str = "burst";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Make {
    Both,
    Tenon,
    Mortise,
}

fn make(cx: &Cx<'_>) -> Make {
    match cx.choice(MAKE) {
        Some("tenon") => Make::Tenon,
        Some("mortise") => Make::Mortise,
        _ => Make::Both,
    }
}

#[derive(Default)]
pub struct TenonTool {
    /// The part taking the tenon (A), once clicked, at the point clicked.
    tenon: Option<(EntityPath, DVec3)>,
    hover: Option<EntityPath>,
    /// What it makes, as of the last input: its hints follow.
    make: Option<Make>,
    burst: bool,
}

impl TenonTool {
    fn marks(&self) -> Preview {
        let mut a = PartsPicked::default();
        if let Some((path, point)) = &self.tenon {
            a.toggle(path.clone(), *point);
        }
        Preview {
            picked_solids: a.paths.clone(),
            picked_sign: Some(Sign::Positive),
            badges: a.badges(t!("steps.a")).collect(),
            ..Default::default()
        }
    }

    /// A part placed, not the one already picked.
    fn takes(&self, cx: &Cx<'_>, path: EntityPath) -> Option<EntityPath> {
        let o = cx.doc.resolve(&path).ok()?;
        cx.doc.part(o.component).ok()?;
        (self.tenon.as_ref().is_none_or(|(a, _)| *a != path)).then_some(path)
    }

    /// The joint asked for, told at once when there can be none.
    fn ask(&mut self, cx: &Cx<'_>, target: TenonTarget, burst: bool) -> Vec<Command> {
        if let Err(e) = cx.doc.tenon_joint(&target) {
            return vec![super::refuse(e.to_string())];
        }
        let shown = Box::new(self.marks());
        self.tenon = None;
        vec![Command::Tenon { target, burst, shown }]
    }
}

impl Tool for TenonTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Tenon
    }

    fn cursor(&self, _cx: &Cx<'_>) -> Option<Cursor> {
        Some(Cursor::Tenon)
    }

    fn input(&mut self, input: &ToolInput, cx: &Cx<'_>) -> Vec<Command> {
        let make = make(cx);
        self.make = Some(make);
        self.burst = make == Make::Both && cx.toggle(BURST);
        if make != Make::Both || self.burst {
            self.tenon = None;
        }
        match input {
            ToolInput::Hover { px } => self.hover = cx.pick(*px).and_then(|h| self.takes(cx, h.path)),
            ToolInput::Click { px, .. } => {
                let Some((path, point)) = cx.pick(*px).and_then(|h| Some((self.takes(cx, h.path)?, h.point))) else { return vec![] };
                let part = occurrences(&path);
                return match make {
                    Make::Tenon => self.ask(cx, TenonTarget::Tenon { part, at: point }, false),
                    Make::Mortise => self.ask(cx, TenonTarget::Mortise { part, at: point }, false),
                    Make::Both if self.burst => match cx.doc.tenon_partner(&part, point) {
                        Some(mortise) => self.ask(cx, TenonTarget::Both { tenon: part, mortise }, true),
                        None => vec![super::refuse(t!("tool.tenon.say.alone"))],
                    },
                    Make::Both => match &self.tenon {
                        None => {
                            self.tenon = Some((path, point));
                            vec![]
                        }
                        Some((tenon, _)) => {
                            let target = TenonTarget::Both { tenon: occurrences(tenon), mortise: part };
                            self.ask(cx, target, false)
                        }
                    },
                };
            }
            _ => {}
        }
        vec![]
    }

    fn preview(&self, _cx: &Cx<'_>) -> Preview {
        Preview { hover_solid: self.hover.clone(), ..self.marks() }
    }

    fn status(&self) -> String {
        match self.make {
            Some(Make::Tenon) => t!("tool.tenon.hint.end"),
            Some(Make::Mortise) => t!("tool.tenon.hint.face"),
            _ if self.burst => t!("tool.tenon.hint.burst"),
            _ if self.tenon.is_none() => t!("tool.tenon.hint.tenon"),
            _ => t!("tool.tenon.hint.mortise"),
        }
    }

    /// Two steps for both; one click for the rest.
    fn steps(&self) -> Option<Steps> {
        if self.burst || matches!(self.make, Some(Make::Tenon | Make::Mortise)) {
            return None;
        }
        let text = if self.tenon.is_none() { t!("tool.tenon.step.tenon") } else { t!("tool.tenon.step.mortise") };
        let names = vec![t!("steps.a"), t!("steps.b")];
        Some(Steps { count: 2, index: usize::from(self.tenon.is_some()), text, names })
    }

    fn options(&self, cx: &Cx<'_>) -> Vec<ToolOption> {
        let chosen = match make(cx) {
            Make::Both => "both",
            Make::Tenon => "tenon",
            Make::Mortise => "mortise",
        };
        let choice = |value, label: String, tip: String| OptionChoice { value, label, tip, icon: None };
        let mut out = vec![ToolOption {
            key: MAKE,
            label: t!("tool.tenon.option.make"),
            tip: t!("tool.tenon.option.make_tip"),
            value: OptionValue::Choice(chosen.into()),
            choices: vec![
                choice("both", t!("tool.tenon.option.both"), t!("tool.tenon.option.both_tip")),
                choice("tenon", t!("tool.tenon.option.tenon"), t!("tool.tenon.option.tenon_tip")),
                choice("mortise", t!("tool.tenon.option.mortise"), t!("tool.tenon.option.mortise_tip")),
            ],
            saved: true,
            icon: None,
            swatch: None,
        }];
        if make(cx) == Make::Both {
            out.push(ToolOption {
                key: BURST,
                label: t!("tool.tenon.option.burst"),
                tip: t!("tool.tenon.option.burst_tip"),
                value: OptionValue::Toggle(cx.toggle(BURST)),
                choices: Vec::new(),
                saved: true,
                icon: None,
                swatch: None,
            });
        }
        out
    }

    fn option_changed(&mut self, key: &str, value: &OptionValue, _cx: &Cx<'_>) -> Vec<Command> {
        match (key, value) {
            (MAKE, OptionValue::Choice(v)) => {
                self.make = Some(match v.as_str() {
                    "tenon" => Make::Tenon,
                    "mortise" => Make::Mortise,
                    _ => Make::Both,
                });
                self.burst = false;
                self.tenon = None;
            }
            (BURST, OptionValue::Toggle(on)) => {
                self.burst = *on;
                self.tenon = None;
            }
            _ => {}
        }
        vec![]
    }

    fn busy(&self) -> bool {
        self.tenon.is_some()
    }

    fn picking(&self) -> bool {
        true
    }

    /// Esc: back to A.
    fn back(&mut self) {
        self.tenon = None;
    }

    fn reset(&mut self) {
        self.tenon = None;
        self.hover = None;
    }
}
