//! « Cheviller » (docs/tools/peg.md): a click on the face the peg goes into; the box then asks
//! its dimensions. A click on a peg there opens the box to change it or take it away.

use glam::DVec3;
use skraft_i18n::t;
use skraft_model::EntityPath;

use super::imprint::occurrences;
use super::{Command, Cursor, Cx, Preview, Tool, ToolInput, ToolKind};

#[derive(Default)]
pub struct PegTool {
    hover: Option<EntityPath>,
}

/// What a click asked to peg: a new peg from a point of a face (`into` the way into the wood),
/// or a peg there.
#[derive(Clone, Debug, PartialEq)]
pub enum PegTarget {
    At { at: DVec3, into: DVec3 },
    Peg { path: Vec<skraft_model::Id> },
}

impl Tool for PegTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Peg
    }

    fn cursor(&self, _cx: &Cx<'_>) -> Option<Cursor> {
        Some(Cursor::Peg)
    }

    fn input(&mut self, input: &ToolInput, cx: &Cx<'_>) -> Vec<Command> {
        match input {
            ToolInput::Hover { px } => self.hover = cx.pick(*px).map(|h| h.path),
            ToolInput::Click { px, .. } => {
                let Some(hit) = cx.pick(*px) else { return vec![] };
                let path = occurrences(&hit.path);
                if cx.doc.peg_of(&path).is_some() {
                    return vec![Command::Peg(PegTarget::Peg { path })];
                }
                let (at, into) = (hit.point, -hit.normal);
                // Told at once when there is nothing to peg.
                if let Err(e) = cx.doc.peg_line(at, Some(into)) {
                    return vec![super::refuse(e.to_string())];
                }
                return vec![Command::Peg(PegTarget::At { at, into })];
            }
            _ => {}
        }
        vec![]
    }

    fn preview(&self, _cx: &Cx<'_>) -> Preview {
        Preview { hover_solid: self.hover.clone(), ..Default::default() }
    }

    fn status(&self) -> String {
        t!("tool.peg.hint.face")
    }

    fn busy(&self) -> bool {
        false
    }

    fn picking(&self) -> bool {
        true
    }

    fn reset(&mut self) {
        self.hover = None;
    }
}
