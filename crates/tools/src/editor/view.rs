//! What the viewport draws this frame: the parts' placements, the highlights, the tools'
//! lines and the inferred point.

use glam::{DAffine3, DVec3};
use skraft_model::{EntityPath, Id, Section, Seen};

use super::Editor;
use crate::draw::{BoxStyle, Color, Drawer, Pen, Stipple, ThemeColor};
use crate::infer::InferKind;
use crate::scene::ContextIndex;
use crate::tools::{self, Marquee};

/// How a highlighted solid is marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Selected,
    Hover,
    /// Hovered (in the navigator) outside the context being edited: hovered, still faded.
    HoverFaded,
    /// Picked by a two-step tool as what it changes (the solid tools' targets): as selected
    /// (docs/tools/solid-tools.md).
    Picked,
    /// Another occurrence of a target picked, which changes with it: as selected, lighter.
    PickedRelated,
    /// The selection where the move tool would put it.
    Ghost,
    /// Another occurrence of the part a change is aimed at: it changes too (docs/model/data-model.md).
    Related,
    /// What the paint tool would paint, in the colour it would take: no tint, hovered edges
    /// (docs/render/look.md).
    Painted,
}

/// How a placement is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// A part's shape.
    #[default]
    Shape,
    /// An open part's blank, its machinings shown (docs/model/opening-a-part.md).
    Blank,
    /// One of its machinings' tools.
    Tool,
    /// A linked body's (docs/model/bodies.md#links): a machining's look, its edges dashed.
    LinkedTool,
    /// A generated body's (docs/decisions/0078-generators-parts-made-from-a-source.md): a
    /// blank's look, its edges dashed — it follows its source, as a linked body does.
    LinkedBlank,
    /// A tool that failed to cut.
    FailedTool,
    /// One of its intersections (∩ bodies, docs/decisions/0045-intersection-a-third-sign.md).
    Intersect,
}

/// One occurrence of a definition to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewPlacement {
    pub transform: DAffine3,
    /// Outside the context being edited (drawn faded).
    pub faded: bool,
    /// The material its faces take.
    pub material: Seen,
    pub look: Look,
    /// Drawn as a ghost — translucent faces, edges as they are —: an open part's blank, or
    /// what the eraser would take.
    pub ghost: bool,
    /// Its edges see-through too: what the eraser would take (the blank keeps its edges).
    pub faint_edges: bool,
}

/// One solid of one occurrence drawn again, marked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewHighlight {
    /// The definition whose mesh holds the solid.
    pub definition: Id,
    pub solid: Id,
    pub transform: DAffine3,
    pub mark: Mark,
    /// The material the part takes there.
    pub material: Seen,
    /// An open part's blank, drawn as a ghost: highlighted see-through (docs/model/bodies.md).
    pub ghost: bool,
    /// Only this face of the solid (its index in the record), in `material` over its own
    /// paint, without edges: the face the paint tool would paint.
    pub face: Option<u32>,
}

/// What the viewport draws this frame (meshes come from [`Editor::scene`]).
#[derive(Clone, Debug, Default)]
pub struct View {
    pub batches: Vec<(Id, Vec<ViewPlacement>)>,
    pub highlights: Vec<ViewHighlight>,
    /// What the tool and the editor draw through a [`crate::draw::Drawer`] (docs/render/drawer.md). The
    /// editor's, in the scene but where said:
    /// - the open part's profiled bodies' bottom caps, the cap the profile is drawn on, bold in
    ///   the edges' colour, so that a see-through body shows which way it stands (docs/model/bodies.md); its
    ///   turned bodies' axes along their half profiles, dashed (docs/tools/turned-bodies.md);
    /// - the bounding boxes of the selected occurrences (parts and modules), in their own
    ///   axes, dashed in the selection's colour; the same box for the part open or the module
    ///   being edited, grown by a few pixels, in the context box's (none at the model's level);
    /// - the guides (docs/tools/tape-measure.md): the active context's, selected (where they are or where a
    ///   move puts them), hovered (or taken by the selection rectangle) or not; those of the
    ///   other components and of the open part's other occurrences faded, blended;
    /// - the context's axes, as far as the view shows them, their negative halves fainter,
    ///   when shown;
    /// - the dashed lines from tracked points to the inference, over the scene.
    pub drawing: crate::draw::Drawing,
    /// The inferred point to mark, with its kind (the app draws the marker and the tooltip).
    pub inference: Option<(DVec3, InferKind)>,
    /// The selection rectangle being dragged (the app draws it).
    pub marquee: Option<Marquee>,
    /// The section to draw: a tool's preview, else the document's active one.
    pub section: Option<Section>,
    /// Its cut lines (docs/render/look.md): those of the placements drawn opaque, then those of the
    /// highlights drawn over them, marked.
    pub section_cuts: Vec<SectionCut>,
    /// What it leaves out of the editing state (« Capturer », docs/ui/capture.md): the app
    /// leaves out the grid with the axes.
    pub left_out: tools::LeftOut,
}

/// A segment of a section's cut line, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionCut {
    pub a: DVec3,
    pub b: DVec3,
    /// Its part is outside the context being edited (drawn faded).
    pub faded: bool,
    /// Its part is highlighted so: drawn in the mark's edge colour.
    pub mark: Option<Mark>,
}

/// How the selection is drawn where it is — its solids marked, its occurrences' boxes —, and
/// the set of its ids: the same from one frame to the next while the scene (its generation),
/// the context, the selection and the recipe shown stay, worked out again only then. A move's
/// ghost is the same, moved.
pub(crate) struct SelectionDrawing {
    key: DrawingKey,
    marks: Vec<ViewHighlight>,
    boxes: Vec<OrientedBox>,
    /// Whose marks and box each are: an entity selected, by its chain of ids from the root —
    /// what a rectangle under way would drop is left out of its preview.
    owners: Vec<SelectionOwner>,
    set: skraft_model::FastSet<Id>,
    /// The occurrence chains of the parts selected at any depth (docs/tools/selection.md).
    deep: skraft_model::FastSet<Vec<Id>>,
}

/// An entity selected and its part of [`SelectionDrawing`]'s marks and boxes.
struct SelectionOwner {
    chain: Vec<Id>,
    marks: std::ops::Range<usize>,
    boxes: std::ops::Range<usize>,
}

/// What the selection's drawing hangs on: the scene's generation, the context, the selection,
/// the recipe shown, x-ray, the parts selected at any depth.
type DrawingKey = (u64, Vec<Id>, Vec<Id>, bool, bool, Vec<EntityPath>);

/// Is the placement `path` (occurrences from the root, its part's included) under one of
/// `chains` (occurrence chains), below the first `depth` (the active context's)?
fn under_any(chains: &skraft_model::FastSet<Vec<Id>>, path: &[Id], depth: usize) -> bool {
    !chains.is_empty() && (depth + 1..=path.len()).any(|k| chains.contains(&path[..k]))
}

/// How far the box of the module being edited stands off its content, in pixels.
const CONTEXT_BOX_OFFSET_PX: f64 = 8.0;

/// A box in its own axes: `frame` (rigid) maps them to the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedBox {
    pub frame: DAffine3,
    pub lo: DVec3,
    pub hi: DVec3,
}

impl OrientedBox {
    /// Its corners in the world, corner `i` taking `hi` along the axes of the bits of `i`.
    pub fn corners(&self) -> [DVec3; 8] {
        std::array::from_fn(|i| {
            let pick = |bit: usize, k: usize| if i & bit == 0 { self.lo[k] } else { self.hi[k] };
            self.frame.transform_point3(DVec3::new(pick(1, 0), pick(2, 1), pick(4, 2)))
        })
    }

    /// Does `ray` pass through the box (slab test in its axes)?
    pub fn hit_by(&self, ray: &crate::camera::Ray) -> bool {
        let inv = self.frame.inverse();
        let (o, d) = (inv.transform_point3(ray.origin), inv.transform_vector3(ray.dir));
        let (mut t0, mut t1) = (ray.t_min, f64::INFINITY);
        for k in 0..3 {
            if d[k].abs() < 1e-12 {
                if o[k] < self.lo[k] || o[k] > self.hi[k] {
                    return false;
                }
                continue;
            }
            let (a, b) = ((self.lo[k] - o[k]) / d[k], (self.hi[k] - o[k]) / d[k]);
            t0 = t0.max(a.min(b));
            t1 = t1.min(a.max(b));
            if t0 > t1 {
                return false;
            }
        }
        true
    }
}

impl Editor {
    // ---- drawing -------------------------------------------------------------------------------

    /// The box bounding what the occurrence `id` of the context `ctx_path` holds, in its own
    /// axes, moved by `extra` and grown by `offset_px` pixels on every side: its frame (to
    /// world) and its bounds in it (a part's recipe shown: its blank's).
    pub(super) fn content_bounds(&self, ctx: &ContextIndex<'_>, id: Id, extra: DAffine3, offset_px: f64) -> Option<OrientedBox> {
        let o = ctx.occurrence(id)?;
        self.content_box(extra * ctx.transform() * o.transform, extra, &ctx.solids_under(id), offset_px)
    }

    /// The box bounding the body `id` of the open part (its recipe shown), in the body's axes,
    /// grown by `offset_px` pixels on every side.
    pub(super) fn body_bounds(&self, id: Id, offset_px: f64) -> Option<OrientedBox> {
        let r = self.scene.recipe()?;
        let body = r.body(id)?;
        let (_, _, at) = self.document().resolve_container(&self.open_part_path()?).ok()?;
        let frame = at * body.placement;
        let dm = self.scene.definition_mesh(body.key)?;
        let (mut lo, mut hi) = dm.parts.iter().filter_map(|p| p.bounds).reduce(|(l, h), (lo, hi)| (l.min(lo), h.max(hi)))?;
        if offset_px > 0.0 {
            let d = self.camera.world_per_pixel(self.size, frame.transform_point3((lo + hi) * 0.5)) * offset_px;
            (lo, hi) = (lo - DVec3::splat(d), hi + DVec3::splat(d));
        }
        Some(OrientedBox { frame, lo, hi })
    }

    /// [`Editor::content_bounds`] for the parts `under` the occurrence (placed by
    /// [`ContextIndex::solids_under`]), its axes to world being `frame` (`extra` included).
    fn content_box(&self, frame: DAffine3, extra: DAffine3, under: &[crate::scene::Under], offset_px: f64) -> Option<OrientedBox> {
        let to_local = frame.inverse();
        let mut bounds: Option<(DVec3, DVec3)> = None;
        for u in under {
            // A part's recipe shown: its positive bodies hold the tools' cuts.
            let keys = match self.scene.recipe().filter(|r| r.part == u.part) {
                Some(r) => r.blanks.iter().map(|b| (b.key, r.within * b.placement)).collect(),
                None => vec![(u.part, DAffine3::IDENTITY)],
            };
            for (key, placement) in keys {
                let Some(dm) = self.scene.definition_mesh(key) else { continue };
                let rel = to_local * extra * u.transform * placement;
                for (lo, hi) in dm.parts.iter().filter_map(|p| crate::scene::placed_bounds(&rel, p)) {
                    bounds = Some(bounds.map_or((lo, hi), |(l, h)| (l.min(lo), h.max(hi))));
                }
            }
        }
        let (mut lo, mut hi) = bounds?;
        if offset_px > 0.0 {
            // Pixels measured at the box's centre (the frame is rigid: no scale).
            let d = self.camera.world_per_pixel(self.size, frame.transform_point3((lo + hi) * 0.5)) * offset_px;
            (lo, hi) = (lo - DVec3::splat(d), hi + DVec3::splat(d));
        }
        Some(OrientedBox { frame, lo, hi })
    }

    /// The grey box drawn around the body open (its profile edited), else the part open, else
    /// the module being edited (`None` at the model's level).
    pub(super) fn context_bounds(&self) -> Option<OrientedBox> {
        // The generator open: its source's, standing in the stead of the part made
        // (docs/decisions/0078).
        if let Some(e) = &self.generator_edit {
            let chain: Vec<Id> = e.source.occurrences.iter().copied().chain([e.source.entity]).collect();
            if self.scene.stand_in_at(&chain).is_some() {
                let u = crate::scene::Under { part: crate::scene::SOURCE_KEY, transform: e.source_world, material: Default::default() };
                return self.content_box(e.source_world, DAffine3::IDENTITY, &[u], CONTEXT_BOX_OFFSET_PX);
            }
            let index = ContextIndex::new(self.document(), &e.source.occurrences)?;
            return self.content_bounds(&index, e.source.entity, DAffine3::IDENTITY, CONTEXT_BOX_OFFSET_PX);
        }
        if let Some(b) = self.profile_body().and_then(|id| self.body_bounds(id, CONTEXT_BOX_OFFSET_PX)) {
            return Some(b);
        }
        match (self.open_part, self.context.split_last()) {
            (Some(id), _) => {
                self.content_bounds(&ContextIndex::new(self.document(), &self.context)?, id, DAffine3::IDENTITY, CONTEXT_BOX_OFFSET_PX)
            }
            (None, Some((&id, parent))) => {
                self.content_bounds(&ContextIndex::new(self.document(), parent)?, id, DAffine3::IDENTITY, CONTEXT_BOX_OFFSET_PX)
            }
            (None, None) => None,
        }
    }

    /// The selection drawn where it is ([`SelectionDrawing`]), for `key`.
    fn selection_drawing_of(&self, key: DrawingKey) -> SelectionDrawing {
        let doc = self.document();
        let mut marks = Vec::new();
        let mut boxes = Vec::new();
        let mut owners = Vec::new();
        // The recipe as the view shows it (`key.3`).
        let recipe = self.scene.recipe().filter(|_| key.3);
        if let Some(r) = recipe {
            // The open part's machinings: their tools, where the part is.
            let at = self.open_part_path().and_then(|o| doc.resolve_container(&o).ok()).map(|(_, _, t)| t);
            for id in &self.selection {
                if let (Some(t), Some(tool)) = (at, r.body(*id)) {
                    let chain = self.context.iter().copied().chain([*id]).collect();
                    owners.push(SelectionOwner { chain, marks: marks.len()..marks.len() + 1, boxes: 0..0 });
                    marks.push(ViewHighlight {
                        definition: tool.key,
                        solid: tool.key,
                        transform: t * tool.placement,
                        mark: Mark::Selected,
                        material: Seen::NONE,
                        ghost: key.4 || r.is_ghost(*id),
                        face: None,
                    });
                }
            }
            // The other copies of the bodies selected (one definition, one mesh): a change to
            // the shape shows there too.
            let keys: Vec<Id> = self.selection.iter().filter_map(|id| r.body(*id)).map(|b| b.key).collect();
            for b in r.bodies().filter(|b| keys.contains(&b.key) && !self.selection.contains(&b.body)) {
                if let Some(t) = at {
                    marks.push(ViewHighlight {
                        definition: b.key,
                        solid: b.key,
                        transform: t * b.placement,
                        mark: Mark::Related,
                        material: Seen::NONE,
                        ghost: key.4 || r.is_ghost(b.body),
                        face: None,
                    });
                }
            }
        }
        // Each occurrence's parts, found once for its marks and its box. The box, in the
        // occurrence's axes, is its component's: worked out once per component.
        let mut component_bounds: skraft_model::FastMap<Id, Option<(DVec3, DVec3)>> = Default::default();
        if let Some(index) = (!self.selection.is_empty()).then(|| ContextIndex::new(doc, &self.context)).flatten() {
            let mut under = Vec::new();
            // Neighbours often share their component: the last one's bounds first.
            let mut last: Option<(Id, Option<(DVec3, DVec3)>)> = None;
            for id in &self.selection {
                let Some(o) = index.occurrence(*id) else { continue };
                let (from_mark, from_box) = (marks.len(), boxes.len());
                under.clear();
                index.solids_under_into(*id, &mut under);
                let frame = index.transform() * o.transform;
                let bounds = match last {
                    Some((c, b)) if c == o.component => b,
                    _ => *component_bounds
                        .entry(o.component)
                        .or_insert_with(|| self.content_box(frame, DAffine3::IDENTITY, &under, 0.0).map(|b| (b.lo, b.hi))),
                };
                last = Some((o.component, bounds));
                boxes.extend(bounds.map(|(lo, hi)| OrientedBox { frame, lo, hi }));
                if recipe.is_none() {
                    marks.extend(under.iter().map(|u| ViewHighlight {
                        definition: u.part,
                        solid: u.part,
                        transform: u.transform,
                        mark: Mark::Selected,
                        material: u.material,
                        ghost: key.4,
                        face: None,
                    }));
                }
                let chain = self.context.iter().copied().chain([*id]).collect();
                owners.push(SelectionOwner { chain, marks: from_mark..marks.len(), boxes: from_box..boxes.len() });
            }
        }
        // The parts selected at any depth (« Parts », docs/tools/selection.md): each from its own module.
        for p in &self.deep {
            let Some(index) = ContextIndex::new(doc, &p.occurrences) else { continue };
            let Some(o) = index.occurrence(p.entity) else { continue };
            let (from_mark, from_box) = (marks.len(), boxes.len());
            let under = index.solids_under(p.entity);
            let frame = index.transform() * o.transform;
            let bounds = *component_bounds
                .entry(o.component)
                .or_insert_with(|| self.content_box(frame, DAffine3::IDENTITY, &under, 0.0).map(|b| (b.lo, b.hi)));
            boxes.extend(bounds.map(|(lo, hi)| OrientedBox { frame, lo, hi }));
            marks.extend(under.iter().map(|u| ViewHighlight {
                definition: u.part,
                solid: u.part,
                transform: u.transform,
                mark: Mark::Selected,
                material: u.material,
                ghost: key.4,
                face: None,
            }));
            let chain = p.occurrences.iter().copied().chain([p.entity]).collect();
            owners.push(SelectionOwner { chain, marks: from_mark..marks.len(), boxes: from_box..boxes.len() });
        }
        let set = self.selection.iter().copied().collect();
        let deep = self.deep.iter().map(|p| p.occurrences.iter().copied().chain([p.entity]).collect()).collect();
        SelectionDrawing { key, marks, boxes, owners, set, deep }
    }

    /// What to draw now.
    /// When a body node lies on the way to the composition open (docs/tools/rounds.md): the bodies of
    /// each level above it but those on the way — their meshes (the recipe's), placed in the
    /// world, and signs —, drawn faded instead of the part's shape.
    fn around_open_node(&self) -> Option<Vec<(Id, DAffine3, skraft_model::Sign)>> {
        let open = self.open_part_path()?;
        let doc = self.document();
        let mut out = Vec::new();
        let mut node = false;
        for (level, &next) in open.composition.iter().enumerate() {
            let path = open.part_path().in_composition(open.composition[..level].to_vec());
            let (_, p, t) = doc.resolve_container(&path).ok()?;
            node |= p.body(next).is_some_and(|b| p.def_of(b).op().is_some());
            out.extend(p.bodies.iter().filter(|b| b.id != next).map(|b| (crate::scene::recipe_key(b.def), t * b.placement, b.sign)));
        }
        node.then_some(out)
    }

    pub fn view(&self) -> View {
        let mut v = View::default();
        let doc = self.document();
        let preview = self.preview();
        let left_out = preview.left_out;
        // Moved or turned without copying, the selection is only drawn where it goes: the
        // original stays in place only when a copy is left behind.
        let hide_original = (preview.ghost.is_some() || preview.away) && !self.tool_copying();
        let depth = self.context.len();
        let open = self.open_part_path();
        // A body node on the way to the composition open (docs/tools/rounds.md): the part's shape is its
        // result, not drawn over its children shown raw; the bodies around the way, faded.
        let around_node = self.around_open_node();
        // A generator's source open through a part made: that part's shape, all the source
        // made there, not drawn over the source's bodies (docs/model/generators.md#in-the-editor).
        let source_open = open.as_ref().is_some_and(|o| !o.composition.is_empty() && doc.source_through(o).is_some());
        // What a tool previews stretched (docs/tools/stretch.md): each occurrence it changes drawn from its
        // preview mesh, or where it moves (`stretch_swaps`).
        let swaps =
            if preview.stretch.is_some() || preview.blend.is_some() || preview.slab.is_some() { Some(&self.stretch_swaps) } else { None };
        let swap = |p: &crate::scene::Placement| swaps.and_then(|s| s.get(&p.entity_path())).copied();
        // An open part showing its machinings is drawn as its recipe instead — but stretched,
        // as its shape.
        let recipe = self
            .scene
            .recipe()
            .filter(|_| self.showing_machinings())
            .filter(|_| open.as_ref().is_none_or(|o| swaps.is_none_or(|s| !s.contains_key(o))));
        // The selection's marks, boxes and set (looked up for every placement: a selection can
        // hold tens of thousands), kept from the last frame when nothing they hang on changed.
        // X-ray (`key.4`): the marks drawn see-through.
        let key = (self.scene.generation(), self.context.clone(), self.selection.clone(), recipe.is_some(), self.xray(), self.deep.clone());
        if self.selection_drawing.borrow().as_ref().is_none_or(|d| d.key != key) {
            let drawing = self.selection_drawing_of(key);
            *self.selection_drawing.borrow_mut() = Some(drawing);
        }
        let drawing = self.selection_drawing.borrow();
        let drawing = drawing.as_ref().expect("worked out above");
        let selected = &drawing.set;
        // A rectangle under way shows the selection it would leave (docs/tools/selection.md):
        // Shift held (as at its start: the gesture keeps its modifiers), the selection with what
        // it takes toggled; else what it takes alone. What it drops, left out of the drawing.
        let toggle = self.shift;
        let selecting = preview.marquee.as_ref().filter(|m| m.selects);
        let dropped: Vec<&SelectionOwner> = match selecting {
            Some(m) => {
                let hits = m.hits.iter().map(|h| self.context.iter().copied().chain([*h]).collect());
                let taken: skraft_model::FastSet<Vec<Id>> =
                    hits.chain(m.paths.iter().map(|p| p.occurrences.iter().copied().chain([p.entity]).collect())).collect();
                drawing.owners.iter().filter(|o| taken.contains(&o.chain) == toggle).collect()
            }
            None => Vec::new(),
        };
        let kept = |len: usize, range: fn(&SelectionOwner) -> std::ops::Range<usize>| {
            let mut keep = vec![true; len];
            dropped.iter().for_each(|o| keep[range(o)].fill(false));
            keep
        };
        // Outside the context being edited: faded, or hidden with the rest of the model.
        let hide_rest_of_model = doc.settings().display.hide_rest_of_model;
        // Inside the part, outside the level open in it — a composition, a body —: faded, or
        // hidden with the rest of the part (docs/model/bodies.md#edit-levels).
        let hide_rest_of_part = doc.settings().display.hide_rest_of_part;
        let opened_source = self.generator_edit.as_ref().map(|e| e.source.clone());
        let outside = |p: &crate::scene::Placement| match (&opened_source, &open) {
            // The generator open: all but its source (docs/decisions/0078).
            (Some(s), _) => p.entity_path() != *s,
            (None, Some(o)) => p.entity_path() != *o,
            (None, None) => !p.path.starts_with(&self.context),
        };
        // The part's shape around a composition open: the rest of the part, not of the model.
        let rest_of_part = |p: &crate::scene::Placement| {
            opened_source.is_none() && open.as_ref().is_some_and(|o| !o.composition.is_empty() && p.entity_path() == o.part_path())
        };
        // Hidden by the user: not drawn, or faded and see-through with the hidden shown
        // (docs/tools/interaction.md#hiding).
        let show_hidden = doc.settings().display.show_hidden;
        // A tool may show some hidden and hide some shown (a generator edited, its source).
        let shown_now = |p: &crate::scene::Placement| !preview.shows.is_empty() && preview.shows.contains(&p.entity_path());
        // Hidden by the tool at any depth: the parts made a stretch reaches, following their source.
        let hidden_deep: skraft_model::FastSet<Vec<Id>> =
            preview.hides_deep.iter().map(|p| p.occurrences.iter().copied().chain([p.entity]).collect()).collect();
        let hidden_now = |p: &crate::scene::Placement| {
            if p.stand_in { preview.hide_stand_in } else { !preview.hides.is_empty() && preview.hides.contains(&p.entity_path()) }
        };
        let hidden = |p: &&crate::scene::Placement| {
            (hide_rest_of_model && outside(p) && !rest_of_part(p))
                || (hide_rest_of_part && rest_of_part(p))
                || (p.hidden && !show_hidden && !shown_now(p))
                || hidden_now(p)
                || under_any(&hidden_deep, &p.path, 0)
                || (hide_original && p.path.starts_with(&self.context) && p.path.get(depth).is_some_and(|id| selected.contains(id)))
                || (hide_original && under_any(&drawing.deep, &p.path, depth))
                || (recipe.is_some() && open.as_ref().is_some_and(|o| p.entity_path() == *o))
                || ((around_node.is_some() || source_open) && open.as_ref().is_some_and(|o| p.entity_path() == o.part_path()))
        };
        // What the eraser would take: the context's occurrences (and the solids under them)
        // or the open part's machinings, drawn as ghosts, in batches of their own.
        let erasing: skraft_model::FastSet<Id> = preview.erasing.iter().copied().collect();
        let erasing_deep: skraft_model::FastSet<Vec<Id>> =
            preview.erasing_paths.iter().map(|p| p.occurrences.iter().copied().chain([p.entity]).collect()).collect();
        let erased = |p: &crate::scene::Placement| {
            (!erasing.is_empty()
                && open.is_none()
                && p.path.starts_with(&self.context)
                && p.path.get(depth).is_some_and(|id| erasing.contains(id)))
                || under_any(&erasing_deep, &p.path, depth)
        };
        let mut ghosts: Batches = Vec::new();
        // The parts picked that make a change (the solid tools' tools): see-through, as the
        // bodies they become (docs/tools/solid-tools.md).
        let acting: skraft_model::FastSet<Vec<Id>> =
            preview.picked_tools.iter().map(|p| p.occurrences.iter().copied().chain([p.entity]).collect()).collect();
        let acting_look = match preview.picked_sign {
            Some(skraft_model::Sign::Negative) => Look::Tool,
            Some(skraft_model::Sign::Intersect) => Look::Intersect,
            _ => Look::Blank,
        };
        let mut acting_ghosts: Batches = Vec::new();
        let mut swapped: Vec<(Id, Vec<ViewPlacement>)> = Vec::new();
        // The highlights to move with them: from the part where it was to where it is drawn.
        let mut moved: Vec<(Id, DAffine3, Id, DAffine3)> = Vec::new();
        for (def, places) in self.scene.placements() {
            let mut ps = Vec::with_capacity(places.len());
            for p in places.iter().filter(|p| !hidden(p)) {
                let veiled = p.hidden && !shown_now(p);
                let vp = ViewPlacement {
                    transform: p.transform,
                    faded: outside(p) || veiled,
                    material: p.material,
                    look: Look::Shape,
                    ghost: self.xray() || veiled,
                    faint_edges: false,
                };
                if erased(p) && preview.erasing_shows {
                    // To be shown again (Shift+eraser on the hidden): drawn as it will be.
                    ps.push(ViewPlacement { faded: outside(p), ghost: self.xray(), ..vp });
                    continue;
                }
                if erased(p) {
                    push_to(&mut ghosts, def, ViewPlacement { ghost: true, faint_edges: true, ..vp });
                    continue;
                }
                if under_any(&acting, &p.path, 0) {
                    push_to(&mut acting_ghosts, def, ViewPlacement { ghost: true, look: acting_look, ..vp });
                    continue;
                }
                match swap(p) {
                    Some((key, t)) => {
                        moved.push((def, p.transform, key, t));
                        push_to(&mut swapped, key, ViewPlacement { transform: t, ..vp });
                    }
                    None => ps.push(vp),
                }
            }
            v.batches.push((def, ps));
        }
        v.batches.extend(swapped);
        v.batches.extend(ghosts);
        v.batches.extend(acting_ghosts);
        if let (Some(r), Some(o)) = (recipe, &open)
            && let Ok((_, part, t)) = doc.resolve_container(o)
        {
            let material = self
                .scene
                .placements()
                .find(|(p, _)| *p == r.part)
                .and_then(|(_, places)| places.iter().find(|p| p.entity_path() == *o).map(|p| p.material))
                .unwrap_or_default();
            // A body stretched is drawn as previewed (docs/model/bodies.md).
            let body_swaps = if preview.stretch.is_some() || preview.blend.is_some() { Some(&self.body_swaps) } else { None };
            let drawn = |b: &crate::scene::RecipeTool| body_swaps.and_then(|s| s.get(&b.body)).copied().unwrap_or((b.key, b.placement));
            // A body open (its profile edited): the others faded, as what lies outside any
            // context (docs/model/bodies.md#edit-levels).
            let open_body = self.profile_body();
            let faded = |id: Id| open_body.is_some_and(|o| o != id);
            // With the rest of the part hidden: none around a body open, its outline alone.
            let shown = |_: Id| !(hide_rest_of_part && open_body.is_some());
            // A positive body moved without a copy is drawn only where it goes, as a tool.
            for b in r.blanks.iter().filter(|b| !(hide_original && selected.contains(&b.body)) && shown(b.body)) {
                let (key, placement) = drawn(b);
                let p = ViewPlacement {
                    transform: t * placement,
                    faded: faded(b.body),
                    material,
                    look: if b.linked { Look::LinkedBlank } else { Look::Blank },
                    ghost: true,
                    faint_edges: erasing.contains(&b.body),
                };
                v.batches.push((key, vec![p]));
            }
            let (mut tools, mut tool_ghosts, mut tool_faint): (Batches, Batches, Batches) = (Vec::new(), Vec::new(), Vec::new());
            // A tool moved without a copy is drawn only where it goes.
            for tool in r.tools.iter().filter(|tool| !(hide_original && selected.contains(&tool.body)) && shown(tool.body)) {
                // A ghost, a little more opaque than a blank; one that failed opaque (docs/model/bodies.md).
                let look = match (tool.failed, tool.intersect, tool.linked) {
                    (true, ..) => Look::FailedTool,
                    (false, true, _) => Look::Intersect,
                    (false, false, true) => Look::LinkedTool,
                    (false, false, false) => Look::Tool,
                };
                let faint = erasing.contains(&tool.body);
                let ghost = faint || !tool.failed || self.xray();
                let (key, placement) = drawn(tool);
                let p = ViewPlacement {
                    transform: t * placement,
                    faded: faded(tool.body),
                    material: Seen::NONE,
                    look,
                    ghost,
                    faint_edges: faint,
                };
                // Batches of one kind: a batch's edges are faint, or not, as a whole.
                let out = match (ghost, faint) {
                    (_, true) => &mut tool_faint,
                    (true, false) => &mut tool_ghosts,
                    (false, false) => &mut tools,
                };
                push_to(out, key, p);
            }
            // The machinings inside compositions: faint ghosts, with their composition (docs/model/bodies.md#compositions).
            for tool in r.nested.iter().filter(|n| {
                !(hide_original && selected.contains(&n.body)) && !body_swaps.is_some_and(|s| s.contains_key(&n.body)) && shown(n.body)
            }) {
                let look = match (tool.failed, tool.intersect) {
                    (true, _) => Look::FailedTool,
                    (false, true) => Look::Intersect,
                    (false, false) => Look::Tool,
                };
                let p = ViewPlacement {
                    transform: t * tool.placement,
                    faded: faded(tool.body),
                    material: Seen::NONE,
                    look,
                    ghost: true,
                    faint_edges: true,
                };
                push_to(&mut tool_faint, tool.key, p);
            }
            v.batches.extend(tools);
            v.batches.extend(tool_ghosts);
            v.batches.extend(tool_faint);
            // Around a node open: the bodies of the levels above, faded, each where it is —
            // hidden with the rest of the part.
            for (key, transform, sign) in around_node.iter().flatten().filter(|_| !hide_rest_of_part) {
                let look = match sign {
                    skraft_model::Sign::Positive => Look::Blank,
                    skraft_model::Sign::Negative => Look::Tool,
                    skraft_model::Sign::Intersect => Look::Intersect,
                };
                let p = ViewPlacement { transform: *transform, faded: true, material, look, ghost: true, faint_edges: false };
                v.batches.push((*key, vec![p]));
            }
            // Each profiled body's bottom cap, where it is drawn: not one stretched (its
            // preview mesh no longer matches its profile), nor one moved (drawn elsewhere), nor
            // one faded.
            let stretched = |id: Id| body_swaps.is_some_and(|s| s.contains_key(&id));
            for rb in r.bodies().filter(|b| !stretched(b.body) && !(hide_original && selected.contains(&b.body)) && !faded(b.body)) {
                let Some(profile) = part.body(rb.body).and_then(|b| part.profile_of(b)) else { continue };
                let edge = Pen::new(Color::Theme(ThemeColor::Edge));
                let d = &mut Drawer::new(&self.camera, self.size, &doc.settings().units, &mut v.drawing);
                draw_profile(d, profile, &(t * rb.placement), edge.bold(), edge.stipple(Stipple::LongDashes));
            }
        }
        // The body a drawing tool makes in the open part: a ghost in its sign's hue, as it will
        // show (docs/model/bodies.md#the-interface-of-bodies) — once meshed for it.
        if let (Some(g), Some(o)) = (&preview.body, &open)
            && self.body_meshed.as_ref() == Some(g)
            && self.scene.definition_mesh(crate::scene::BODY_GHOST_KEY).is_some()
        {
            let look = match self.body_sign {
                skraft_model::Sign::Positive => Look::Blank,
                skraft_model::Sign::Negative => Look::Tool,
                skraft_model::Sign::Intersect => Look::Intersect,
            };
            // A blank in the part's material, as its other blanks.
            let material = match look {
                Look::Blank => self
                    .scene
                    .placements()
                    .filter(|(def, _)| self.scene.recipe().is_some_and(|r| r.part == *def))
                    .flat_map(|(_, places)| places)
                    .find(|p| p.entity_path() == o.part_path())
                    .map(|p| p.material)
                    .unwrap_or_default(),
                _ => Seen::NONE,
            };
            let p = ViewPlacement { transform: g.placement, faded: false, material, look, ghost: true, faint_edges: false };
            v.batches.push((crate::scene::BODY_GHOST_KEY, vec![p]));
        }
        // The body hovered in the navigator, its part closed: its faces see-through over
        // everything in the colour of what it is (a blank in its part's material), its edges in
        // the hover's ink, plain where seen and dashed where hidden — as the shape a drawing tool
        // draws —, over the edges they lie on as the model's axes are; once meshed for the solid
        // it has now. Its profile hovered: that profile's lines alone. Neither when its part is
        // hidden, unless the hidden are shown (docs/render/look.md#a-body-hovered-in-the-navigator).
        let hovered = self.navigator_body_now().filter(|h| {
            let active = self.context.iter().copied().chain(self.open_part).collect::<Vec<Id>>();
            show_hidden || !crate::scene::is_chain_hidden(doc, &h.chain, &active)
        });
        let hover_pen = Pen::new(Color::Theme(ThemeColor::Hover)).x_ray();
        if let Some(h) = &hovered
            && let Some(profile) = &h.profile
        {
            let d = &mut Drawer::new(&self.camera, self.size, &doc.settings().units, &mut v.drawing);
            draw_profile(d, profile, &h.transform, hover_pen, hover_pen.stipple(Stipple::LongDashes));
        } else if let Some(h) = hovered
            && self.scene.hovered_body().is_some_and(|s| std::sync::Arc::ptr_eq(s, &h.solid))
        {
            let material = match h.look {
                Look::Blank | Look::LinkedBlank => self
                    .scene
                    .placements()
                    .flat_map(|(_, places)| places)
                    .find(|p| p.path == h.chain && !p.stand_in)
                    .map_or(Seen::NONE, |p| p.material),
                _ => Seen::NONE,
            };
            let faces = ViewPlacement { transform: h.transform, faded: false, material, look: h.look, ghost: true, faint_edges: false };
            v.batches.push((crate::scene::HOVERED_BODY_KEY, vec![faces]));
            if let Some(mesh) = self.scene.definition_mesh(crate::scene::HOVERED_BODY_KEY).and_then(|m| m.parts.first()) {
                let d = &mut Drawer::new(&self.camera, self.size, &doc.settings().units, &mut v.drawing);
                d.pen(hover_pen);
                draw_edges(d, &mesh.snaps.edges, &h.transform);
            }
        }
        // While an open part's machinings show, the selection and hover are its machinings.
        let tool_at = |id: Id| {
            let r = recipe?;
            let t = doc.resolve_container(open.as_ref()?).ok()?.2;
            r.body(id).map(|tool| (tool.key, t * tool.placement, self.xray() || r.is_ghost(id)))
        };
        // The occurrences of the context, indexed once, when something is marked.
        let index_cell = std::cell::OnceCell::new();
        let index = || index_cell.get_or_init(|| ContextIndex::new(doc, &self.context)).as_ref();
        let mark = |out: &mut Vec<ViewHighlight>, ctx: &[Id], id: Id, m: Mark, extra: DAffine3| {
            if recipe.is_some() {
                if let Some((key, t, ghost)) = tool_at(id) {
                    out.push(ViewHighlight {
                        definition: key,
                        solid: key,
                        transform: extra * t,
                        mark: m,
                        material: Seen::NONE,
                        ghost,
                        face: None,
                    });
                }
                return;
            }
            let under = if ctx == self.context.as_slice() {
                index().map(|i| i.solids_under(id))
            } else {
                ContextIndex::new(doc, ctx).map(|i| i.solids_under(id))
            };
            for u in under.into_iter().flatten() {
                out.push(ViewHighlight {
                    definition: u.part,
                    solid: u.part,
                    transform: extra * u.transform,
                    mark: m,
                    material: u.material,
                    ghost: self.xray(),
                    face: None,
                });
            }
        };
        if !hide_original && !preview.hide_selection {
            if dropped.is_empty() {
                v.highlights.extend_from_slice(&drawing.marks);
            } else {
                let keep = kept(drawing.marks.len(), |o| o.marks.clone());
                v.highlights.extend(drawing.marks.iter().zip(keep).filter(|(_, k)| *k).map(|(h, _)| *h));
            }
        }
        // The selected occurrences' boxes (parts and modules), where the selection is drawn (moved with the ghost
        // when the original is hidden). None with the stretch and copy tools: they take the selection as
        // what it stretches and draws its own box (grips, cutters), which this one would only
        // clutter — and leave behind, unstretched, while it previews. None with « Panneauter »
        // either: the part it panels is drawn in wireframe, under its panels.
        let box_at = if matches!(
            self.tool_kind(),
            tools::ToolKind::Stretch
                | tools::ToolKind::CopyLine
                | tools::ToolKind::CopyGrid
                | tools::ToolKind::Distribute
                | tools::ToolKind::Flip
                | tools::ToolKind::Paneling
        ) || preview.away
            || left_out.selection
        {
            None
        } else if hide_original {
            preview.ghost
        } else {
            Some(DAffine3::IDENTITY)
        };
        let units = &doc.settings().units;
        let d = &mut Drawer::new(&self.camera, self.size, units, &mut v.drawing);
        // Wholly in the scene: they wrap what they mark (a large selection's would cover the
        // view).
        let in_scene = BoxStyle { corners: None, shell_on_top: false };
        d.pen(Pen::new(Color::Theme(ThemeColor::Selected)).dashed());
        if let Some(g) = box_at {
            if dropped.is_empty() {
                d.oriented_boxes(drawing.boxes.iter(), g, in_scene);
            } else {
                let keep = kept(drawing.boxes.len(), |o| o.boxes.clone());
                let boxes: Vec<&OrientedBox> = drawing.boxes.iter().zip(keep).filter(|(_, k)| *k).map(|(b, _)| b).collect();
                d.oriented_boxes(boxes.into_iter(), g, in_scene);
            }
        }
        // The part open, else the module being edited: its content's box, a little larger.
        if let Some(b) = self.context_bounds().filter(|_| !left_out.selection) {
            d.pen(Pen::new(Color::Theme(ThemeColor::ContextBox)).dashed()).oriented_box(&b, in_scene);
        }
        // The guides: the active context's (the open part's occurrence, else the context) —
        // selected, hovered or not —, and the others faded.
        // Under « Parts », those at any depth under the context too, half faded
        // (docs/tools/selection.md).
        let active: Vec<Id> = self.context.iter().copied().chain(self.open_part).collect();
        let parts = self.picks_parts_now();
        let marquee_hits: skraft_model::FastSet<Id> = preview.marquee.iter().flat_map(|m| m.hits.iter().copied()).collect();
        let at = |g: &crate::scene::SceneGuide| skraft_model::GuidePath::new(g.path.clone(), g.id);
        let in_marquee = |g: &crate::scene::SceneGuide| preview.marquee.as_ref().is_some_and(|m| m.guides.contains(&at(g)));
        let guide = |c: ThemeColor| Pen::guide(Color::Theme(c));
        let faded = guide(ThemeColor::FadedGuide).blended();
        for g in self.scene.guides().iter().filter(|_| !left_out.guides) {
            let here = g.path == active;
            let reached = parts && g.path.starts_with(&self.context);
            if !here && !reached {
                d.pen(faded).guide(&g.shape);
                continue;
            }
            let was_selected = (here && selected.contains(&g.id)) || self.deep_guides.contains(&at(g));
            let taken = (here && marquee_hits.contains(&g.id)) || in_marquee(g);
            // A rectangle under way: the guides selected it would drop, no longer; those it adds, hovered.
            let is_selected = match selecting {
                Some(_) if toggle => was_selected && !taken,
                Some(_) => was_selected && taken,
                None => was_selected,
            };
            let hovered = (here && preview.hover == Some(g.id))
                || preview.hover_guide.as_ref() == Some(&at(g))
                || (taken && !(selecting.is_some() && toggle && was_selected));
            let erased = (here && erasing.contains(&g.id)) || preview.erasing_guides.contains(&at(g));
            let rest = if here { guide(ThemeColor::Guide) } else { guide(ThemeColor::HalfFadedGuide).blended() };
            if is_selected && let Some(t) = preview.ghost {
                d.pen(guide(ThemeColor::Selected)).guide(&g.shape.transformed(&t));
                if !hide_original {
                    d.pen(rest).guide(&g.shape);
                }
                continue;
            }
            // Copied by a copy tool: drawn at each copy too.
            if is_selected {
                for t in &preview.copies {
                    d.pen(guide(ThemeColor::Selected)).guide(&g.shape.transformed(t));
                }
            }
            let pen = if erased {
                faded
            } else if is_selected {
                guide(ThemeColor::Selected)
            } else if hovered {
                guide(ThemeColor::Hover)
            } else {
                rest
            };
            d.pen(pen).guide(&g.shape);
        }
        let listed = self.listed_hover.filter(|_| recipe.is_some());
        // Selected too: its faces tinted, its edges the selection's.
        if let Some(h) = listed.or(preview.hover) {
            mark(&mut v.highlights, &self.context, h, Mark::Hover, DAffine3::IDENTITY);
        }
        // The occurrence hovered in the navigator, in any context, as if hovered in the view —
        // unless open (already marked so) —, still faded outside the active path.
        if let Some(p) = &self.navigator_hover
            && open.as_ref() != Some(p)
            && let hovered = p.occurrences.iter().copied().chain([p.entity]).collect::<Vec<Id>>()
            // Hidden (it or a module above it, out of the active path): not marked, unless
            // the hidden are shown. What is hidden below it, `solids_under` leaves out.
            && (show_hidden || !crate::scene::is_chain_hidden(doc, &hovered, &active))
            && let Some(index) = ContextIndex::new(doc, &p.occurrences)
        {
            // A module holding the active path: only the solids under it are not faded.
            let inside = match active.split_last() {
                Some((last, above)) if !hovered.starts_with(&active) && active.starts_with(&hovered) => {
                    ContextIndex::new(doc, above).map(|i| i.solids_under(*last))
                }
                _ => None,
            };
            let all_inside = hovered.starts_with(&active);
            for u in index.solids_under(p.entity) {
                let faded = !all_inside
                    && inside.as_ref().is_none_or(|i| !i.iter().any(|w| w.part == u.part && w.transform.abs_diff_eq(u.transform, 1e-9)));
                v.highlights.push(ViewHighlight {
                    definition: u.part,
                    solid: u.part,
                    transform: u.transform,
                    mark: if faded { Mark::HoverFaded } else { Mark::Hover },
                    material: u.material,
                    ghost: self.xray(),
                    face: None,
                });
            }
        }
        // What a rectangle would take: as if selected when it selects (docs/tools/selection.md),
        // else hovered (the paint tool's, its paint drawn over).
        let taking = if selecting.is_some() { Mark::Selected } else { Mark::Hover };
        for h in preview.marquee.iter().flat_map(|m| &m.hits).filter(|h| !selected.contains(h)) {
            mark(&mut v.highlights, &self.context, *h, taking, DAffine3::IDENTITY);
        }
        // The row of the parts list hovered: its occurrences (docs/ui/parts-list.md).
        for p in &self.parts_hover {
            mark(&mut v.highlights, &p.occurrences, p.entity, Mark::Hover, DAffine3::IDENTITY);
        }
        // The object whose menu is open (docs/tools/interaction.md#object-menu).
        match self.object_menu.as_ref().map(|m| &m.target) {
            Some(super::MenuTarget::Occurrence(p)) => mark(&mut v.highlights, &p.occurrences, p.entity, Mark::Hover, DAffine3::IDENTITY),
            Some(super::MenuTarget::Body(_, b)) => mark(&mut v.highlights, &self.context, *b, Mark::Hover, DAffine3::IDENTITY),
            None => {}
        }
        // The row hovered in the tree drop-up (docs/tools/selection.md).
        if let Some(p) = self.tree_hovered() {
            mark(&mut v.highlights, &p.occurrences, p.entity, Mark::Hover, DAffine3::IDENTITY);
        }
        // The parts at any depth it would take (« Parts », docs/tools/selection.md).
        for p in preview.marquee.iter().flat_map(|m| &m.paths).filter(|p| !self.deep.contains(p)) {
            mark(&mut v.highlights, &p.occurrences, p.entity, taking, DAffine3::IDENTITY);
        }
        let picked = preview.picked_solids.iter().map(|p| (p, Mark::Picked));
        for (p, m) in preview.hover_solid.iter().map(|p| (p, Mark::Hover)).chain(picked) {
            let from = v.highlights.len();
            mark(&mut v.highlights, &p.occurrences, p.entity, m, DAffine3::IDENTITY);
            // A part picked as a tool stays see-through under the cursor.
            if preview.picked_tools.contains(p) {
                v.highlights[from..].iter_mut().for_each(|h| h.ghost = true);
            }
        }
        // The other occurrences a change reaches, the one aimed at excepted: those of the open
        // part (docs/model/opening-a-part.md), else of the part a tool aims at.
        let open_reaches_all = open.as_ref().filter(|_| self.part_scope == skraft_model::Scope::All && !left_out.selection);
        if let Some(aimed) = open_reaches_all.or(preview.propagate.as_ref())
            && let Ok((part, _, _)) = doc.resolve_part(aimed)
            && let Some((_, places)) = self.scene.placements().find(|(p, _)| *p == part)
        {
            // Those not shown (the rest of the model hidden, or hidden by the user) are not marked either.
            let aimed = aimed.part_path();
            // A two-step tool's target: its copies as it is, lighter.
            let related = if preview.picked_sign.is_some() { Mark::PickedRelated } else { Mark::Related };
            for p in places.iter().filter(|p| p.entity_path() != aimed && self.scene.is_shown(p)) {
                v.highlights.push(ViewHighlight {
                    definition: part,
                    solid: part,
                    transform: p.transform,
                    mark: related,
                    material: p.material,
                    ghost: self.xray(),
                    face: None,
                });
            }
        }
        // What the paint tool would paint, in the colour it would take, over its marks (not in an
        // open part: its bodies are not painted).
        if let Some(paint) = preview.paint.as_ref().filter(|_| recipe.is_none()) {
            self.paint_marks(paint, &mut v.highlights);
        }
        // The selection alone moves: not the other copies of its bodies' definitions (`Related`).
        for g in preview.ghost.iter().chain(&preview.copies) {
            let selection = drawing.marks.iter().filter(|h| h.mark == Mark::Selected);
            v.highlights.extend(selection.map(|h| ViewHighlight { transform: *g * h.transform, mark: Mark::Ghost, ..*h }));
        }
        // What the eraser would take is not marked (selected): a mark draws it opaque.
        if !erasing.is_empty() || !preview.erasing_paths.is_empty() {
            let mut gone = Vec::new();
            for id in &erasing {
                mark(&mut gone, &self.context, *id, Mark::Hover, DAffine3::IDENTITY);
            }
            for p in &preview.erasing_paths {
                mark(&mut gone, &p.occurrences, p.entity, Mark::Hover, DAffine3::IDENTITY);
            }
            v.highlights.retain(|h| !gone.iter().any(|g| g.definition == h.definition && g.transform.abs_diff_eq(h.transform, 1e-9)));
        }
        // Hidden by the tool (the parts made a stretch reaches, following their source): not
        // marked either — a mark draws its part, as it was until the kernel makes it again.
        if !hidden_deep.is_empty() {
            let gone: Vec<(Id, DAffine3)> = self
                .scene
                .placements()
                .flat_map(|(def, places)| places.iter().filter(|p| under_any(&hidden_deep, &p.path, 0)).map(move |p| (def, p.transform)))
                .collect();
            v.highlights.retain(|h| !gone.iter().any(|(def, t)| *def == h.definition && t.abs_diff_eq(h.transform, 1e-9)));
        }
        // The hidden, shown see-through: their marks too (hovered, selected), not drawn full.
        if show_hidden {
            let hidden: Vec<(Id, DAffine3)> = self
                .scene
                .placements()
                .flat_map(|(def, places)| places.iter().filter(|p| p.hidden).map(move |p| (def, p.transform)))
                .collect();
            if !hidden.is_empty() {
                for h in v.highlights.iter_mut() {
                    if hidden.iter().any(|(def, t)| *def == h.definition && t.abs_diff_eq(h.transform, 1e-9)) {
                        h.ghost = true;
                    }
                }
            }
        }
        // What is drawn stretched or moved is marked so (the selection's mark would draw it as
        // it was).
        for h in v.highlights.iter_mut() {
            if let Some((_, _, key, t)) = moved.iter().find(|(def, at, _, _)| *def == h.definition && at.abs_diff_eq(h.transform, 1e-9)) {
                (h.definition, h.solid, h.transform) = (*key, *key, *t);
            }
        }
        v.drawing.append(preview.drawing);
        // The axes, across the view, when shown (an open part always shows its axes, docs/model/opening-a-part.md):
        // their negative halves fainter.
        if (doc.settings().display.axes || self.open_part.is_some()) && !left_out.axes {
            let frame = self.axes_transform();
            let d = &mut Drawer::new(&self.camera, self.size, &doc.settings().units, &mut v.drawing);
            for (k, [r, g, b, _]) in [tools::RED, tools::GREEN, tools::BLUE].into_iter().enumerate() {
                let dir = frame.matrix3.col(k);
                for (range, alpha) in [((0.0, f64::INFINITY), 1.0), ((f64::NEG_INFINITY, 0.0), AXIS_NEGATIVE_ALPHA)] {
                    if let Some((p, q)) = crate::guides::visible_line(&self.camera, self.size, frame.translation, dir, range) {
                        d.pen(Pen::new([r, g, b, alpha]).lifted().blended()).line(p, q);
                    }
                }
            }
        }
        // Guides from tracked points, dashed over the scene (the tools draw those from their
        // start point).
        if let Some(i) = &preview.inference {
            let units = &doc.settings().units;
            let d = &mut Drawer::new(&self.camera, self.size, units, &mut v.drawing);
            d.pen(Pen::new(tools::guide_color(i.kind)).over().dashed());
            for (origin, _) in [i.line, i.line2].into_iter().flatten() {
                if self.tracked.contains(&origin) {
                    d.line(origin, i.point);
                }
            }
        }
        v.inference = preview.inference.map(|i| (i.point, i.kind));
        v.marquee = preview.marquee;
        v.left_out = left_out;
        v.section = preview.section.or_else(|| doc.settings().display.active_section());
        if let Some(s) = v.section {
            v.section_cuts = self.section_cuts_of(&v, &s);
        }
        v
    }

    /// The cut lines of `section` through what `v` draws opaque (docs/render/look.md): the placements',
    /// then the highlights' (their own solid only), marked.
    fn section_cuts_of(&self, v: &View, section: &Section) -> Vec<SectionCut> {
        let cuts = &self.section_cuts;
        cuts.next_frame();
        let mut out = Vec::new();
        let mut push = |t: &DAffine3, segments: &[[DVec3; 2]], faded: bool, mark: Option<Mark>| {
            out.extend(segments.iter().map(|[a, b]| SectionCut { a: t.transform_point3(*a), b: t.transform_point3(*b), faded, mark }));
        };
        for (def, places) in &v.batches {
            for p in places.iter().filter(|p| !p.ghost) {
                for (_, segments) in cuts.cut(&self.scene, *def, &p.transform, section).iter().flat_map(|c| c.iter()) {
                    push(&p.transform, segments, p.faded, None);
                }
            }
        }
        // A single face's (the paint tool's) leaves the part's cut as it is.
        for h in v.highlights.iter().filter(|h| !h.ghost && h.face.is_none()) {
            let Some(cut) = cuts.cut(&self.scene, h.definition, &h.transform, section) else { continue };
            for (_, segments) in cut.iter().filter(|(solid, _)| *solid == h.solid) {
                push(&h.transform, segments, false, Some(h.mark));
            }
        }
        out
    }

    /// The highlights of what the paint tool would paint, in the colour it would take
    /// (docs/render/look.md): the parts under the targets, in the material (a painted face its
    /// paint) — every copy of them shown under « all occurrences »; a face alone, on every
    /// occurrence of its part shown.
    fn paint_marks(&self, paint: &tools::PaintPreview, out: &mut Vec<ViewHighlight>) {
        let doc = self.document();
        let xray = self.xray();
        let mut mark = |part: Id, transform: DAffine3, material: Seen| {
            out.push(ViewHighlight { definition: part, solid: part, transform, mark: Mark::Painted, material, ghost: xray, face: None });
        };
        match &paint.target {
            tools::PaintTarget::Parts { paths, layer, scope } => {
                let mut parts = std::collections::HashMap::new();
                for p in paths {
                    let index = ContextIndex::new(doc, &p.occurrences);
                    for u in index.map(|i| i.solids_under_painted(p.entity, *layer, paint.material)).into_iter().flatten() {
                        match scope {
                            skraft_model::Scope::All => {
                                parts.insert(u.part, u.material);
                            }
                            skraft_model::Scope::This => mark(u.part, u.transform, u.material),
                        }
                    }
                }
                for (part, places) in self.scene.placements() {
                    let Some(material) = parts.get(&part) else { continue };
                    for p in places.iter().filter(|p| self.scene.is_shown(p)) {
                        mark(part, p.transform, *material);
                    }
                }
            }
            tools::PaintTarget::Face { path, face, layer } => {
                let Ok((part, q, _)) = doc.resolve_part(path) else { return };
                // What the face would show, its layer of `layer` painted.
                let mut shown = q.faces_shown().get(face).copied().unwrap_or(q.shown());
                match layer {
                    skraft_model::Family::Covering => shown.under = paint.material.or(q.material),
                    _ => shown.over = paint.material.or(q.finish),
                }
                let Some((_, places)) = self.scene.placements().find(|(p, _)| *p == part) else { return };
                for p in places.iter().filter(|p| self.scene.is_shown(p)) {
                    out.push(ViewHighlight {
                        definition: part,
                        solid: part,
                        transform: p.transform,
                        mark: Mark::Painted,
                        material: shown,
                        ghost: xray,
                        face: Some(*face),
                    });
                }
            }
        }
    }
}

/// The opacity of the axes' negative halves.
const AXIS_NEGATIVE_ALPHA: f32 = 0.35;

/// How far an arc of a body's bottom cap turns between two points (radians).
const BASE_STEP: f64 = 0.06;

/// Placements by the mesh they draw.
type Batches = Vec<(Id, Vec<ViewPlacement>)>;

/// Adds `p` to the batch of `key` in `batches`, or to a new one.
fn push_to(batches: &mut Batches, key: Id, p: ViewPlacement) {
    match batches.iter_mut().find(|(k, _)| *k == key) {
        Some((_, ps)) => ps.push(p),
        None => batches.push((key, vec![p])),
    }
}

/// The edges `edges` (in their solid's axes) placed by `t`, with the drawer's pen.
fn draw_edges(d: &mut Drawer<'_>, edges: &[skraft_model::kernel::SnapEdge], t: &DAffine3) {
    use skraft_model::kernel::SnapCurve;
    for e in edges {
        match &e.curve {
            SnapCurve::Segment { a, b } => {
                d.line(t.transform_point3(*a), t.transform_point3(*b));
            }
            SnapCurve::Arc { center, x, y, radius, sweep } => {
                let (x, y) = (t.transform_vector3(*x), t.transform_vector3(*y));
                d.arc(t.transform_point3(*center), x.cross(y), x * *radius, *sweep, std::f64::consts::TAU / 96.0);
            }
            SnapCurve::Polyline { points, .. } => {
                d.curve(&points.iter().map(|p| t.transform_point3(*p)).collect::<Vec<_>>(), false);
            }
        }
    }
}

/// The profile of a profiled body placed by `place` (the body's axes to the world's), with
/// `outline`: an extrusion's bottom cap, the cap the profile is drawn on; a turned body's half
/// profile in its XZ plane, then its axis along it with `axis` (docs/model/bodies.md).
fn draw_profile(d: &mut Drawer<'_>, profile: &skraft_model::BodyProfile, place: &DAffine3, outline: Pen, axis: Pen) {
    let shape = profile.outline();
    let pts = skraft_model::kernel::profile::sample(&shape, BASE_STEP);
    let at = |q: glam::DVec2| match profile.extrusion() {
        Some((z0, _)) => place.transform_point3(q.extend(z0)),
        None => place.transform_point3(DVec3::new(q.x, 0.0, q.y)),
    };
    d.pen(outline).curve(&pts.iter().map(|q| at(*q)).collect::<Vec<_>>(), true);
    if profile.is_turned()
        && let Some((lo, hi)) = skraft_model::kernel::profile::bounds(&shape)
    {
        let over = (hi.y - lo.y) * 0.1;
        let (a, b) = (place.transform_point3(DVec3::Z * (lo.y - over)), place.transform_point3(DVec3::Z * (hi.y + over)));
        d.pen(axis).line(a, b);
    }
}
