//! The parts ticked drawn together as they stand (docs/io/printing.md#parts-at-scale), seen
//! parallel from a direction, the hidden edges told apart: VMS_Up's print of the view, as lines,
//! so that it takes a scale and a mosaic as a part does.

use std::collections::BTreeMap;

use glam::{DAffine3, DMat4, DVec3};
use serde::{Deserialize, Serialize};
use skraft_i18n::t;
use skraft_model::{EntityPath, Id, PlacedPart, Seen};
use skraft_tools::Editor;
use skraft_tools::hidden_lines::Look;

use super::pages::Piece;
use crate::workspaces::common::selection_rows::leads_to;

/// Where the assembly is seen from: the 3D view's camera, or a standard view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Current,
    Front,
    Top,
    Right,
    Left,
    Back,
    Iso,
}

impl Direction {
    pub const ALL: [Direction; 7] = [
        Direction::Current,
        Direction::Front,
        Direction::Top,
        Direction::Right,
        Direction::Left,
        Direction::Back,
        Direction::Iso,
    ];

    pub fn label(self) -> String {
        match self {
            Direction::Current => t!("print_scale.current_view"),
            Direction::Front => t!("menu.view.front"),
            Direction::Top => t!("menu.view.top"),
            Direction::Right => t!("menu.view.right"),
            Direction::Left => t!("menu.view.left"),
            Direction::Back => t!("menu.view.back"),
            Direction::Iso => t!("menu.view.iso"),
        }
    }

    pub fn help(self) -> String {
        match self {
            Direction::Current => t!("print_scale.current_view_tip"),
            _ => String::new(),
        }
    }

    /// Its look on `editor`'s document.
    pub fn of(self, editor: &Editor) -> Look {
        let camera = &editor.camera;
        self.look([camera.right(), camera.up(), camera.forward()])
    }

    /// Looking along it, parallel; `camera`'s right, up and forward for the current view.
    fn look(self, camera: [DVec3; 3]) -> Look {
        let (right, up, forward) = match self {
            Direction::Current => (camera[0], camera[1], camera[2]),
            Direction::Front => (DVec3::X, DVec3::Z, DVec3::Y),
            Direction::Top => (DVec3::X, DVec3::Y, DVec3::NEG_Z),
            Direction::Right => (DVec3::Y, DVec3::Z, DVec3::NEG_X),
            Direction::Left => (DVec3::NEG_Y, DVec3::Z, DVec3::X),
            Direction::Back => (DVec3::NEG_X, DVec3::Z, DVec3::NEG_Y),
            // From the front right, above: the three faces alike.
            Direction::Iso => {
                let forward = DVec3::new(-1.0, 1.0, -1.0).normalize();
                let right = DVec3::new(1.0, 1.0, 0.0).normalize();
                (right, right.cross(forward), forward)
            }
        };
        Look { right, up, forward, lens: None }
    }
}

/// The parts seen together, as the renderer takes them: per definition, their placements.
pub type Parts = Vec<(Id, Vec<(DAffine3, Seen)>)>;

/// The parts at `paths` or under them, those shown.
fn placed(editor: &Editor, paths: &[EntityPath]) -> Vec<PlacedPart> {
    let mut all = editor.document().placed_parts();
    all.retain(|p| p.hidden_at.is_none() && paths.iter().any(|path| leads_to(path, &p.path)));
    all
}

/// The parts at `paths` for the renderer.
pub fn parts(editor: &Editor, paths: &[EntityPath]) -> Parts {
    let mut by_part: BTreeMap<Id, Vec<(DAffine3, Seen)>> = BTreeMap::new();
    for p in placed(editor, paths) {
        by_part.entry(p.part).or_default().push((p.transform, p.shown()));
    }
    by_part.into_iter().collect()
}

/// The drawing of the parts at `paths` or under them, together, to make; none while there is
/// nothing to draw.
pub fn job(editor: &Editor, paths: &[EntityPath], direction: Direction, name: String) -> Option<super::Job> {
    let look = direction.of(editor);
    let mut meshes = Vec::new();
    for p in placed(editor, paths) {
        let Some(mesh) = editor.scene().definition_mesh(p.part) else { continue };
        meshes.extend(mesh.parts.iter().map(|m| (m.mesh.clone(), p.transform)));
    }
    if meshes.is_empty() {
        return None;
    }
    Some(Box::new(move || {
        let lines = skraft_tools::hidden_lines::hidden_lines(&meshes, &look);
        // Across, what the lines span; in depth, the meshes'.
        let (lo, hi) = lines.bounds().unwrap_or_default();
        let (mut near, mut far) = (f64::MAX, f64::MIN);
        for (mesh, place) in &meshes {
            let t = *place * DAffine3::from_translation(mesh.origin);
            for p in &mesh.positions {
                let d = t.transform_point3(DVec3::from(p.map(f64::from))).dot(look.forward);
                (near, far) = (near.min(d), far.max(d));
            }
        }
        let mut piece = Piece::new(name, 1, false, 0.0, &lines);
        piece.scene_box = Some((lo.extend(near.min(far)), hi.extend(far)));
        piece
    }))
}

/// The camera seeing the box `(lo, hi)` (in `look`'s frame: right, up, forward) exactly across,
/// parallel, as a sheet's view does.
pub fn camera(look: &Look, (lo, hi): (DVec3, DVec3)) -> (DMat4, glam::Mat4) {
    let c = (lo + hi) / 2.0;
    let half = ((hi - lo) / 2.0).max(DVec3::splat(1e-3));
    let centre = look.right * c.x + look.up * c.y + look.forward * c.z;
    let back = half.z + half.x.max(half.y) + 1.0;
    let view = glam::dcamera::rh::view::look_to_mat4(centre - look.forward * back, look.forward, look.up);
    let (near, far) = ((back - half.z * 1.05 - 1.0).max(1e-3), back + half.z * 1.05 + 1.0);
    let (x, y) = (half.x as f32, half.y as f32);
    // Reversed depth: near → 1, far → 0.
    (view, glam::camera::rh::proj::directx::orthographic(-x, x, -y, y, far as f32, near as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_direction_is_a_right_handed_frame() {
        let camera = [DVec3::X, DVec3::Z, DVec3::Y];
        for d in Direction::ALL {
            let l = d.look(camera);
            assert!((l.forward.cross(l.up) - l.right).length() < 1e-9, "{d:?}");
        }
    }
}
