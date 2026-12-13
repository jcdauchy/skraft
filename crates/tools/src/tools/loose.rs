//! « Faux tenons » (docs/tools/loose-tenons.md): A one part, B another it touches; the box then
//! asks what goes between them: dowels, dominos or biscuits. It picks as « Soustraire », one
//! part a step. The selection is ignored.

use glam::DVec3;
use skraft_i18n::t;
use skraft_model::{EntityPath, Sign};

use super::imprint::occurrences;
use super::parts_picked::PartsPicked;
use super::{Command, Cursor, Cx, Preview, Steps, Tool, ToolInput, ToolKind};

#[derive(Default)]
pub struct LooseTool {
    /// The first part (A), once clicked, at the point clicked.
    first: Option<(EntityPath, DVec3)>,
    hover: Option<EntityPath>,
}

impl LooseTool {
    fn marks(&self) -> Preview {
        let mut a = PartsPicked::default();
        if let Some((path, point)) = &self.first {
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
        (self.first.as_ref().is_none_or(|(a, _)| *a != path)).then_some(path)
    }
}

impl Tool for LooseTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Loose
    }

    fn cursor(&self, _cx: &Cx<'_>) -> Option<Cursor> {
        Some(Cursor::Loose)
    }

    fn input(&mut self, input: &ToolInput, cx: &Cx<'_>) -> Vec<Command> {
        match input {
            ToolInput::Hover { px } => self.hover = cx.pick(*px).and_then(|h| self.takes(cx, h.path)),
            ToolInput::Click { px, .. } => {
                let Some((path, point)) = cx.pick(*px).and_then(|h| Some((self.takes(cx, h.path)?, h.point))) else { return vec![] };
                let Some((first, _)) = &self.first else {
                    self.first = Some((path, point));
                    return vec![];
                };
                let (first, second) = (occurrences(first), occurrences(&path));
                // Told at once, the first part kept.
                if let Err(e) = cx.doc.loose_joint(&first, &second) {
                    return vec![super::refuse(e.to_string())];
                }
                let shown = Box::new(self.marks());
                self.first = None;
                return vec![Command::Loose { first, second, shown }];
            }
            _ => {}
        }
        vec![]
    }

    fn preview(&self, _cx: &Cx<'_>) -> Preview {
        Preview { hover_solid: self.hover.clone(), ..self.marks() }
    }

    fn status(&self) -> String {
        if self.first.is_none() { t!("tool.loose.hint.first") } else { t!("tool.loose.hint.second") }
    }

    fn steps(&self) -> Option<Steps> {
        let text = if self.first.is_none() { t!("tool.loose.step.first") } else { t!("tool.loose.step.second") };
        let names = vec![t!("steps.a"), t!("steps.b")];
        Some(Steps { count: 2, index: usize::from(self.first.is_some()), text, names })
    }

    fn busy(&self) -> bool {
        self.first.is_some()
    }

    fn picking(&self) -> bool {
        true
    }

    /// Esc: back to A.
    fn back(&mut self) {
        self.first = None;
    }

    fn reset(&mut self) {
        self.first = None;
        self.hover = None;
    }
}
