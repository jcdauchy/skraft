//! A part's tree of bodies (docs/model/bodies.md): grouped, flattened, ungrouped, nodes dissolved,
//! copied, and the part computed again from it.

use std::sync::Arc;

use glam::DAffine3;
use skraft_kernel::Solid;
use skraft_kernel::names::{FaceMap, InputNames, RecipeNames, TreeBody, TreeNode};

use std::collections::{BTreeMap, BTreeSet};

use crate::document::{Body, BodyDef, Document, EntityPath, Guide, Id, Part, Sign, is_identity};
use crate::{Error, FastMap, Refusal, Result};

use super::nodes::node_input;
use super::{InnerRefusals, Operation, Outcome, Relocated, Scope, Solver, note_refused};

impl Document {
    /// The part `target` places, `ids` (at least one) split into its guides and its bodies,
    /// every one in it; made its own first under the scope "only this one" when bodies change
    /// (they and the guides keep their ids, docs/model/data-model.md) — guides alone ignore the scope (docs/tools/tape-measure.md).
    pub(super) fn bodies_of(&mut self, target: &EntityPath, ids: &[Id], scope: Scope) -> Result<(Id, Vec<Id>, Vec<Id>)> {
        if ids.is_empty() {
            return Err(Error::Invalid(Refusal::NoBodies));
        }
        let (part, p, _) = self.resolve_part(target)?;
        let p = p.clone();
        let (guides, bodies) = self.split_guides(part, ids)?;
        if let Some(&missing) = bodies.iter().find(|id| p.body(**id).is_none()) {
            return Err(Error::NotFound(missing));
        }
        if scope == Scope::This && !bodies.is_empty() {
            self.separate(target)?;
            return Ok((self.resolve_part(target)?.0, guides, bodies));
        }
        Ok((part, guides, bodies))
    }

    /// `def` with fresh ids for a composition's children, its failures following them: a copy of a
    /// composition holds bodies of its own (body ids are unique in a part, compositions included).
    pub(crate) fn renamed_children(&mut self, def: BodyDef) -> BodyDef {
        self.renamed_children_map(def).0
    }

    /// [`Self::renamed_children`], with its children's ids, old → new.
    pub(crate) fn renamed_children_map(&mut self, mut def: BodyDef) -> (BodyDef, Vec<(Id, Id)>) {
        let mut renamed_ids = Vec::new();
        if let Some(g) = &mut def.composition {
            let mut map: Vec<(Id, Id)> = Vec::with_capacity(g.children.len());
            for c in &mut g.children {
                let id = self.fresh_id();
                map.push((c.id, id));
                c.id = id;
            }
            g.failed = g.failed.iter().filter_map(|f| map.iter().find(|(old, _)| old == f).map(|(_, new)| *new)).collect();
            // The names its node and its face map give start with a child's id: theirs too, and
            // those its own made faces are named by (docs/decisions/0042-body-nodes-operators.md).
            let moves: Vec<(Vec<Id>, Vec<Id>)> = map.iter().map(|&(old, new)| (vec![old], vec![new])).collect();
            relocate(g, &[], &moves);
            renamed_ids = map;
        }
        (def, renamed_ids)
    }

    /// The result of a composition of `children` (`defs` the part's): `(∪ positives) − (∪
    /// negatives)`, and the children whose boolean failed. A single positive child, unplaced,
    /// is the result: no kernel.
    /// With its face map, when every child's faces are named (a leaf, or a composition with its own).
    pub(crate) fn composition_result(
        defs: &[BodyDef],
        children: &[Body],
        solver: &mut dyn Solver,
    ) -> Result<(Arc<Solid>, BTreeSet<Id>, Option<FaceMap>)> {
        let def = |b: &Body| defs.iter().find(|d| d.id == b.def).ok_or(Error::NotFound(b.def));
        let solid = |b: &Body| def(b).map(|d| d.solid.clone());
        let names = |b: &Body| input_names(defs, b);
        if let [c] = children
            && c.sign == Sign::Positive
            && is_identity(&c.placement)
        {
            // Its result, and its faces' names from it.
            let d = def(c)?;
            let map = match names(c)? {
                Some(InputNames::Recipe(r)) => Some(skraft_kernel::names::leaf_map(d.solid.record(), r.as_ref(), c.id.0)),
                Some(InputNames::Map(m) | InputNames::Own(m)) => {
                    Some(m.iter().map(|tags| tags.iter().map(|t| skraft_kernel::names::under(&[c.id.0], t)).collect()).collect())
                }
                None => None,
            };
            return Ok((solid(c)?, BTreeSet::new(), map));
        }
        let of = |s: Sign| children.iter().filter(move |b| b.sign == s).collect::<Vec<&Body>>();
        let (pos, neg, lim) = (of(Sign::Positive), of(Sign::Negative), of(Sign::Intersect));
        let placed = |list: &[&Body]| list.iter().map(|b| Ok((solid(b)?, b.placement))).collect::<Result<Vec<_>>>();
        let names = recipe_names(defs, &pos, &neg, &lim)?;
        let (shape, failed, faces) = solver.named_recipe(None, &placed(&pos)?, &placed(&neg)?, &placed(&lim)?, names)?;
        let named: Vec<Id> = pos.iter().chain(&neg).chain(&lim).map(|b| b.id).collect();
        Ok((shape, failed.iter().filter_map(|k| named.get(*k).copied()).collect(), faces))
    }

    /// `group` computed again (`defs` the part's): a plain composition's result, or a body node's —
    /// its children computed from their leaves, then its operation, its edges by their names
    /// or (`picks` given) nearest those points, named (docs/decisions/0042-body-nodes-operators.md).
    /// The composition returned with its failures, its node's edges and why the node was refused.
    pub(crate) fn computed_composition(
        defs: &[BodyDef],
        composition: crate::BodyComposition,
        picks: &[[f64; 3]],
        solver: &mut dyn Solver,
    ) -> Result<(Arc<Solid>, crate::BodyComposition, InnerRefusals)> {
        let Some(op) = composition.op.clone() else {
            let (solid, failed, faces) = Self::composition_result(defs, &composition.children, solver)?;
            let composition = crate::BodyComposition { failed, refused: None, ..composition }.with_faces(&solid, faces);
            return Ok((solid, composition, Vec::new()));
        };
        let mut leaves = Vec::new();
        let children = tree(defs, &composition.children, &mut leaves, &|s| solver.named_later(s))?;
        // From its children's result when it holds: their booleans not done again.
        let (task, task_leaves, cached) = node_input(&composition, &children, &leaves);
        let out = solver.node(&task_leaves, &task, &op, picks)?;
        let mut failed: BTreeSet<Id> = out.failed.iter().filter_map(|p| p.first()).map(|&i| Id(i)).collect();
        if cached {
            // Those before the cutters added failed as they did.
            failed.extend(composition.failed.iter().copied().filter(|f| composition.children.iter().any(|c| c.id == *f)));
        }
        // Its children's result kept: the one the kernel gives, or (it was given it as it is,
        // and gives none back) the one it had.
        let raw = match out.raw {
            Some((solid, faces)) => {
                crate::RawCell(Some(Arc::new(crate::RawCache { tree: children.clone(), leaves: leaves.clone(), solid, faces })))
            }
            None if cached && task.len() == 1 => composition.raw.clone(),
            None => crate::RawCell::default(),
        };
        // A node inside refused: its definition, down its path of bodies.
        let def_at = |path: &[u64]| {
            let mut def = None;
            let mut bodies: &[Body] = &composition.children;
            for id in path {
                let d = defs.iter().find(|d| bodies.iter().any(|b| b.id.0 == *id && b.def == d.id))?;
                def = Some(d.id);
                bodies = d.children();
            }
            def
        };
        let inner = out.inner.into_iter().filter_map(|(path, why)| Some((def_at(&path)?, why))).collect();
        let op = out.op;
        let node = crate::BodyComposition { failed, op: Some(op), refused: out.refusal, raw, ..composition }
            .with_faces(&out.solid, Some(out.faces));
        Ok((out.solid, node, inner))
    }

    /// [`Operation::GroupBodies`]: the bodies `ids` of `part` (each one of its own) replaced
    /// by one body of a new composition of them, where the first of them stood; returns its id.
    pub(super) fn group_bodies(&mut self, part: Id, ids: &[Id], solver: &mut dyn Solver) -> Result<Id> {
        let p = self.part(part)?;
        let mut children: Vec<Body> = p.bodies.iter().filter(|b| ids.contains(&b.id)).cloned().collect();
        // Several intersections alone: their union would limit, not each (docs/decisions/0045-intersection-a-third-sign.md).
        if children.len() > 1 && children.iter().all(|b| b.sign == Sign::Intersect) {
            return Err(Error::Invalid(Refusal::IntersectsRegrouped));
        }
        // Negatives alone: a compound machining, its children the shape it takes away; an intersection
        // alone, the shape it limits by.
        let sign = composition_sign(&mut children);
        // Negatives or intersections beside positives: they no longer act on the positives outside it.
        let mixed = children.iter().any(|b| b.sign != Sign::Positive);
        let (solid, failed, faces) = Self::composition_result(&p.defs, &children, solver)?;
        let mut def = BodyDef::composition(self.fresh_id(), solid, children, failed);
        def.composition = def.composition.take().map(|g| g.with_faces(&def.solid, faces));
        let body = Body::new(self.fresh_id(), def.id, sign, DAffine3::IDENTITY);
        let id = body.id;
        let p = self.part_mut(part)?;
        let at = p.bodies.iter().position(|b| ids.contains(&b.id)).unwrap_or(p.bodies.len());
        p.bodies.retain(|b| !ids.contains(&b.id));
        p.bodies.insert(at.min(p.bodies.len()), body);
        p.defs.push(def);
        p.failed.retain(|f| !ids.contains(f));
        // The same bodies of one sign: the part is the same, unless it is now its composition alone.
        // Mixed, the composition's negatives no longer cut the positives outside it.
        if mixed || self.part(part)?.is_plain() {
            self.recompute(part, None, solver)?;
        }
        Ok(id)
    }

    /// [`Operation::FlattenBodies`]: the compositions among the bodies `ids` of `part` made free
    /// shapes of their results, their faces' names kept for the nodes above: the part's shape
    /// is the same, nothing to compute. A definition some copy not given still uses is left to
    /// it. Returns the bodies flattened.
    pub(super) fn flatten_bodies(&mut self, part: Id, ids: &[Id], solver: &mut dyn Solver) -> Result<Vec<Id>> {
        let p = self.part(part)?.clone();
        let compositions: Vec<&Body> = p.bodies.iter().filter(|b| ids.contains(&b.id) && p.def_of(b).is_composition()).collect();
        if compositions.iter().any(|b| !p.is_sound(b) || p.solid_of(b).is_empty()) {
            return Err(Error::Invalid(Refusal::FlattenFailed));
        }
        let mut made: BTreeMap<Id, BodyDef> = BTreeMap::new();
        for b in &compositions {
            if made.contains_key(&b.def) {
                continue;
            }
            let def = p.def_of(b);
            let group = def.composition.clone().expect("a group");
            let (solid, kept_faces, kept_faces_of) = match def.face_map() {
                Some(map) => (def.solid.clone(), map.clone(), group.faces_of),
                // No map yet (its solid came from elsewhere): computed, for the names.
                None => {
                    let (solid, group, _) = Self::computed_composition(&p.defs, group, &[], solver)?;
                    (solid, group.faces, group.faces_of)
                }
            };
            let alone = p.all_bodies().filter(|x| x.def == b.def).all(|x| ids.contains(&x.id));
            let id = if alone { b.def } else { self.fresh_id() };
            made.insert(b.def, BodyDef { id, solid, composition: None, profile: None, kept_faces, kept_faces_of, ..def.clone() });
        }
        let flat: Vec<Id> = compositions.iter().map(|b| b.id).collect();
        let q = self.part_mut(part)?;
        for b in q.bodies.iter_mut().filter(|b| flat.contains(&b.id)) {
            b.def = made[&b.def].id;
        }
        for def in made.into_values() {
            match q.defs.iter_mut().find(|d| d.id == def.id) {
                Some(d) => *d = def,
                None => q.defs.push(def),
            }
        }
        q.drop_unused_defs();
        Ok(flat)
    }

    /// [`Operation::UngroupBodies`]: the compositions among the bodies `ids` of `part` ungrouped in
    /// place — their children brought up, placements and signs composed (fresh ids when the
    /// composition is shared); returns the bodies brought up.
    pub(super) fn ungroup_bodies(&mut self, part: Id, ids: &[Id], solver: &mut dyn Solver) -> Result<(Vec<Id>, Relocated)> {
        let p = self.part(part)?.clone();
        let is_composition = |b: &Body| ids.contains(&b.id) && p.def_of(b).is_composition();
        if !p.bodies.iter().any(is_composition) {
            return Ok((Vec::new(), Vec::new()));
        }
        if let Some(r) = p.bodies.iter().filter(|b| is_composition(b)).find_map(|b| ungroup_refusal(&p, b)) {
            return Err(Error::Invalid(r));
        }
        let mut bodies = Vec::with_capacity(p.bodies.len());
        let mut created = Vec::new();
        let mut relocated = Vec::new();
        for b in &p.bodies {
            if !is_composition(b) {
                bodies.push(b.clone());
                continue;
            }
            let shared = p.copies_of(b.def) > 1;
            for c in p.def_of(b).children() {
                let id = if shared { self.fresh_id() } else { c.id };
                bodies.push(brought_up(b, c, id));
                created.push(id);
                relocated.push((vec![b.id, c.id], vec![id]));
            }
        }
        let p = self.part_mut(part)?;
        p.bodies = bodies;
        p.drop_unused_defs();
        self.recompute(part, None, solver)?;
        Ok((created, relocated))
    }

    /// Can the node `body` of the level `target` names be undone, every copy of it in the part?
    pub fn check_dissolve_node(&self, target: &EntityPath, body: Id) -> Result<()> {
        let def = self.resolve_container(target)?.1.body(body).ok_or(Error::NotFound(body))?.def;
        let (_, p, _) = self.resolve_part(target)?;
        if p.def(def).and_then(|d| d.op()).is_none() {
            return Err(Error::Invalid(Refusal::NotANode));
        }
        match p.all_bodies().filter(|b| b.def == def).find_map(|b| ungroup_refusal(p, b)) {
            Some(r) => Err(Error::Invalid(r)),
            None => Ok(()),
        }
    }

    /// [`Operation::DissolveNode`]: every body of definition `def`, at every level of `part`,
    /// replaced by its children; the names of the nodes above follow them, the compositions that
    /// held it computed again from the inside out. Returns the moves by level (`None`: the
    /// part's own bodies, else the composition definition).
    pub(super) fn dissolve_node(&mut self, part: Id, def: Id, solver: &mut dyn Solver) -> Result<FastMap<Option<Id>, Relocated>> {
        let mut p = self.part(part)?.clone();
        let before = p.defs.clone();
        let children = p.children_of(def).to_vec();
        // One copy keeps its children's ids; several take fresh ones, ids being unique in a part.
        let shared = p.copies_of(def) > 1;
        let mut moves: FastMap<Option<Id>, Relocated> = FastMap::default();
        let (bodies, moved) = self.bodies_brought_up(&p.bodies, def, &children, shared);
        p.bodies = bodies;
        moves.insert(None, moved);
        for d in p.defs.iter_mut().filter(|d| d.id != def) {
            let Some(g) = d.composition.as_mut() else { continue };
            if g.children.iter().any(|b| b.def == def) {
                let (bodies, moved) = self.bodies_brought_up(&g.children, def, &children, shared);
                g.children = bodies;
                moves.insert(Some(d.id), moved);
            }
        }
        for d in p.defs.iter_mut().filter(|d| d.id != def) {
            if let Some(g) = d.composition.as_mut() {
                follow_moves(&before, d.id, &mut Vec::new(), &moves, g);
            }
        }
        p.drop_unused_defs();
        // The compositions that held it, each after those inside it.
        let mut order = Vec::new();
        for d in &before {
            held_first(&before, d.id, &mut order);
        }
        for id in order {
            let held = before.iter().find(|d| d.id == id).is_some_and(|d| crate::document::used_defs(&before, d.children()).contains(&def));
            if id == def || !held {
                continue;
            }
            let Some(group) = p.def(id).and_then(|d| d.composition.clone()) else { continue };
            let (solid, group, inner) = Self::computed_composition(&p.defs, group, &[], solver)?;
            note_refused(&mut p.defs, inner);
            if let Some(d) = p.defs.iter_mut().find(|d| d.id == id) {
                d.solid = solid;
                d.composition = Some(group);
            }
        }
        *self.part_mut(part)? = p;
        self.recompute(part, None, solver)?;
        Ok(moves)
    }

    /// `bodies`, those of definition `def` replaced by `children` brought up, with the moves.
    fn bodies_brought_up(&mut self, bodies: &[Body], def: Id, children: &[Body], shared: bool) -> (Vec<Body>, Relocated) {
        let mut out = Vec::with_capacity(bodies.len() + children.len());
        let mut moved = Vec::new();
        for b in bodies {
            if b.def != def {
                out.push(b.clone());
                continue;
            }
            for c in children {
                let id = if shared { self.fresh_id() } else { c.id };
                out.push(brought_up(b, c, id));
                moved.push((vec![b.id, c.id], vec![id]));
            }
        }
        (out, moved)
    }

    /// Adds to `part`, for each transform of `steps`, a copy of its bodies `ids` moved by it (in
    /// the part's axes), with fresh ids; returns them in order.
    pub(super) fn copy_bodies(&mut self, part: Id, ids: &[Id], steps: &[DAffine3]) -> Result<Vec<Id>> {
        let sources: Vec<Body> = self.part(part)?.bodies.iter().filter(|b| ids.contains(&b.id)).cloned().collect();
        let mut copies = Vec::with_capacity(sources.len() * steps.len());
        for t in steps {
            for b in &sources {
                copies.push(Body { id: self.fresh_id(), placement: *t * b.placement, ..b.clone() });
            }
        }
        let created = copies.iter().map(|b| b.id).collect();
        self.part_mut(part)?.bodies.extend(copies);
        Ok(created)
    }

    /// Computes `part`'s shape again from its bodies (docs/model/data-model.md, docs/model/bodies.md): `(∪ positives) − (∪
    /// negatives)`. When `added` is given (bodies just added) and all of one sign, the part as
    /// it is is kept: added negatives cut it, added positives are cut by every negative then
    /// joined to it (`(A ∪ B) − N = (A − N) ∪ (B − N)`); else everything is computed again. A
    /// plain part (a single positive body, unplaced) is its body, a part without bodies empty:
    /// no kernel. Without material (no positive, a machining swallowing it) the shape is empty
    /// (docs/model/bodies.md#empty-parts): the kernel says so.
    pub(crate) fn recompute(&mut self, part: Id, added: Option<&[Id]>, solver: &mut dyn Solver) -> Result<()> {
        let p = self.part(part)?;
        // Before the deferred case: no kernel here, and a part without bodies needs its shape.
        if p.is_plain() || p.bodies.is_empty() {
            let empty = p.bodies.is_empty();
            let p = self.part_mut(part)?;
            p.shape = empty.then(|| Arc::new(Solid::empty()));
            p.failed.clear();
            p.set_face_names(None);
            return Ok(());
        }
        if self.deferred == Some(part) {
            return Ok(());
        }
        let placed = |b: &Body| (p.solid_of(b).clone(), b.placement);
        let is_added = |b: &Body| added.is_some_and(|ids| ids.contains(&b.id));
        let new: Vec<&Body> = p.bodies.iter().filter(|b| is_added(b)).collect();
        let current = p.shape().clone();
        // The bodies each index of the task's failures names: its positives, its negatives, then
        // its intersections (docs/decisions/0045-intersection-a-third-sign.md).
        let all = |s: Sign| !new.is_empty() && new.iter().all(|b| b.sign == s);
        let on_current = all(Sign::Negative) || all(Sign::Intersect);
        type Lists<'a> = (Option<Arc<Solid>>, Vec<&'a Body>, Vec<&'a Body>, Vec<&'a Body>);
        let (base, positives, negatives, intersects): Lists = if all(Sign::Negative) {
            (None, Vec::new(), new, Vec::new())
        } else if all(Sign::Intersect) {
            (None, Vec::new(), Vec::new(), new)
        } else if all(Sign::Positive) {
            (Some(current.clone()), new, p.negatives().collect(), p.intersects().collect())
        } else {
            (None, p.positives().collect(), p.negatives().collect(), p.intersects().collect())
        };
        let incremental = base.is_some() || on_current;
        let mut named: Vec<Id> = positives.iter().chain(&negatives).chain(&intersects).map(|b| b.id).collect();
        let mut pos: Vec<(Arc<Solid>, DAffine3)> = positives.iter().map(|b| placed(b)).collect();
        if on_current {
            // Negatives or intersections added: they act on the part as it is (reported failed when it
            // is empty: no body of the part's).
            pos.push((current, DAffine3::IDENTITY));
            named.insert(0, Id(u64::MAX));
        }
        let neg: Vec<(Arc<Solid>, DAffine3)> = negatives.iter().map(|b| placed(b)).collect();
        let lim: Vec<(Arc<Solid>, DAffine3)> = intersects.iter().map(|b| placed(b)).collect();
        // Added positives are cut by every negative: only their failures are new.
        let fresh: Vec<Id> = if base.is_some() { positives.iter().map(|b| b.id).collect() } else { named.clone() };
        // Its faces named, when every input's are; the part as it is (its bodies but those
        // added) by its own map (docs/ui/drawing.md#dimensions).
        let current_names = || match p.bodies.iter().filter(|b| !is_added(b)).collect::<Vec<_>>()[..] {
            [b] if b.sign == Sign::Positive => p.body_names(b),
            _ => p.computed_names(),
        };
        let names = recipe_names(&p.defs, &positives, &negatives, &intersects)?.and_then(|mut n| {
            if incremental {
                let current = current_names()?;
                if on_current {
                    n.positives.insert(0, (u64::MAX, InputNames::Own(current)));
                } else {
                    n.base = Some(current);
                }
            }
            Some(n)
        });
        let (shape, failed, faces) = solver.named_recipe(base.as_ref(), &pos, &neg, &lim, names)?;
        let p = self.part_mut(part)?;
        if !incremental {
            p.failed.clear();
        }
        p.failed.extend(failed.iter().filter_map(|k| named.get(*k).copied()).filter(|id| fresh.contains(id) && *id != Id(u64::MAX)));
        p.shape = Some(shape);
        p.set_face_names(faces);
        Ok(())
    }

    /// `op`, an operation on the bodies of the part `path` places (no composition in it), applied
    /// inside its composition `group` (docs/model/bodies.md#compositions): the composition's definition is
    /// put in the part's place as a part of its own — its children the bodies, its result the
    /// shape —, `op` applied to it as to any part (in the composition's axes), then the definition
    /// takes the result: every copy of the composition shows it. The compositions above it, then the part,
    /// are computed again. A composition made to hold itself, at any depth, is refused.
    pub(super) fn apply_in_composition(
        &mut self,
        path: &EntityPath,
        composition: &[Id],
        scope: Scope,
        op: &Operation,
        solver: &mut dyn Solver,
    ) -> Result<Outcome> {
        self.resolve_part(path)?;
        if scope == Scope::This {
            self.separate(path)?;
        }
        let (part, p, _) = self.resolve_part(path)?;
        let original = p.clone();
        let (chain, placed) = original.composition_chain(composition)?;
        let last = original.def(*chain.last().expect("a composition path is not empty")).ok_or(Error::NotFound(path.entity))?;
        *self.part_mut(part)? = original.composition_as_part(last);
        // The part's guides, in the composition's axes while the operation runs (moved, copied with
        // bodies in them), then back in the part's: those it left alone as they were, exactly.
        let guides = self.component(part)?.guides.clone();
        let into = placed.inverse();
        let inside: Vec<Guide> = guides.iter().map(|g| g.moved(g.id, &into)).collect();
        self.component_mut(part)?.guides = inside.clone();
        // In a node, or a composition under one: the node computes the composition from its children
        // afterwards, the part standing for it is not computed meanwhile.
        let in_node = chain.iter().any(|id| original.def(*id).is_some_and(|d| d.op().is_some()));
        self.deferred = in_node.then_some(part);
        let done = self.apply_in_place(op, solver);
        self.deferred = None;
        let mut outcome = done?;
        let back: Vec<Guide> = self
            .component(part)?
            .guides
            .iter()
            .map(|g| match inside.iter().position(|i| i.id == g.id && i.shape == g.shape) {
                Some(k) => guides[k].clone(),
                None => g.moved(g.id, &placed),
            })
            .collect();
        self.component_mut(part)?.guides = back;
        let edited = self.part(part)?.clone();
        // The definitions: the composition's part's, then those it never saw used elsewhere.
        let mut defs = edited.defs.clone();
        for d in &original.defs {
            if !defs.iter().any(|e| e.id == d.id) {
                defs.push(d.clone());
            }
        }
        // Bodies moved in the tree under the composition: the names of the nodes on the way (the
        // composition and those above it) follow them, from each node down.
        let relocated = std::mem::take(&mut outcome.relocated);
        if !relocated.is_empty() {
            for (k, id) in chain.iter().enumerate() {
                if let Some(g) = defs.iter_mut().find(|d| d.id == *id).and_then(|d| d.composition.as_mut()) {
                    relocate(g, &composition[k + 1..], &relocated);
                }
            }
        }
        let last = *chain.last().expect("a composition path is not empty");
        let edited_shape = edited.shape().clone();
        let edited_faces = edited.face_names();
        let edited_composition = crate::BodyComposition {
            children: edited.bodies,
            failed: edited.failed,
            ..defs.iter().find(|d| d.id == last).and_then(|d| d.composition.clone()).unwrap_or_default()
        };
        // A node: its operation applied to its children's result (computed again from their
        // leaves, for the names).
        // Under a node too, a plain composition: computed again with its face map, for the node not to
        // compute it from its leaves (docs/decisions/0042-body-nodes-operators.md).
        let under_node = chain.iter().any(|id| defs.iter().any(|d| d.id == *id && d.op().is_some()));
        let (shape, edited_composition, inner) = match edited_composition.op {
            Some(_) => Self::computed_composition(&defs, edited_composition, &[], solver)?,
            None if under_node => Self::computed_composition(&defs, edited_composition, &[], solver)?,
            None => {
                let composition = edited_composition.with_faces(&edited_shape, edited_faces);
                (edited_shape, composition, Vec::new())
            }
        };
        note_refused(&mut defs, inner);
        if let Some(d) = defs.iter_mut().find(|d| d.id == last) {
            d.solid = shape;
            d.composition = Some(edited_composition);
        }
        for d in defs.iter().filter(|d| d.is_composition()) {
            if crate::document::used_defs(&defs, d.children()).contains(&d.id) {
                return Err(Error::Cycle);
            }
        }
        // The compositions above, innermost first.
        for id in chain.iter().rev().skip(1) {
            let Some(composition) = defs.iter().find(|d| d.id == *id).and_then(|d| d.composition.clone()) else { continue };
            let (solid, composition, inner) = Self::computed_composition(&defs, composition, &[], solver)?;
            note_refused(&mut defs, inner);
            if let Some(d) = defs.iter_mut().find(|d| d.id == *id) {
                d.solid = solid;
                d.composition = Some(composition);
            }
        }
        let mut next = original;
        next.defs = defs;
        next.drop_unused_defs();
        *self.part_mut(part)? = next;
        self.recompute(part, None, solver)?;
        Ok(outcome)
    }

    /// The part `q` as one positive body of another part, placed by `relative` in its axes,
    /// with the definitions it needs (fresh ids): its single positive body when it is plain
    /// (its profile kept), else a composition of copies of its bodies, the composition's result `q`'s shape.
    /// `named`: the name of `q`'s part, given by the user, for the body's definition unless it
    /// has one.
    pub(crate) fn tool_as_body(&mut self, q: &Part, relative: &DAffine3, named: Option<String>) -> (Vec<BodyDef>, Body) {
        if q.is_one_body() {
            let (mut defs, mut bodies) = self.copies_of_bodies(&q.defs, &q.bodies, relative);
            let body = bodies.remove(0);
            if let Some(d) = defs.iter_mut().find(|d| d.id == body.def)
                && !d.named
                && named.is_some()
            {
                d.set_name(named);
            }
            return (defs, body);
        }
        let (mut defs, children) = self.copies_of_bodies(&q.defs, &q.bodies, &DAffine3::IDENTITY);
        let failed = q.bodies.iter().zip(&children).filter(|(b, _)| q.failed.contains(&b.id)).map(|(_, c)| c.id).collect();
        // The part's faces' names, its bodies' ids following their copies' (as a copied
        // composition's, `renamed_children`).
        let moves: Vec<(Vec<Id>, Vec<Id>)> = q.bodies.iter().zip(&children).map(|(b, c)| (vec![b.id], vec![c.id])).collect();
        let mut composition = BodyDef::composition(self.fresh_id(), q.shape().clone(), children, failed);
        composition.composition = composition.composition.take().map(|g| {
            let mut g = g.with_faces(q.shape(), q.face_names());
            relocate(&mut g, &[], &moves);
            g
        });
        if named.is_some() {
            composition.set_name(named);
        }
        let body = Body::new(self.fresh_id(), composition.id, Sign::Positive, *relative);
        defs.push(composition);
        (defs, body)
    }

    /// Makes what `path` names its own (docs/model/data-model.md, scope "only this one"): top down, every
    /// component on the way shown by other occurrences too gets a copy of its own, the
    /// occurrence repointed to it — a part made's copy still made for the key its occurrence
    /// alone stands for, else detached ([`Document::made_unique`]). The copies keep their
    /// occurrences' ids (unique within a module, docs/model/data-model.md): `path` stays valid,
    /// and names the same thing.
    pub(crate) fn separate(&mut self, path: &EntityPath) -> Result<()> {
        let mut at = self.root;
        for &i in path.occurrences.iter().chain(std::iter::once(&path.entity)) {
            let o = self.module(at)?.occurrence(i).ok_or(Error::NotFound(i))?.component;
            let own = if self.occurrence_count(o) > 1 {
                let copy = self.copy_component(o)?;
                if let Some(occ) = self.module_mut(at)?.occurrence_mut(i) {
                    occ.component = copy;
                }
                self.made_unique(at, i, o, copy)?;
                copy
            } else {
                o
            };
            at = own;
        }
        Ok(())
    }
}

/// How the faces of `b` (a body of a part or a composition, `defs` the part's) are named, if they
/// are: a leaf by its recipe, a composition or a node by its map.
fn input_names(defs: &[BodyDef], b: &Body) -> Result<Option<InputNames>> {
    let d = defs.iter().find(|d| d.id == b.def).ok_or(Error::NotFound(b.def))?;
    Ok(match (d.face_map(), &d.composition) {
        (Some(m), _) => Some(InputNames::Map(m.clone())),
        (None, None) => Some(InputNames::Recipe(d.profile.as_ref().map(|p| p.primitive()))),
        (None, Some(_)) => None,
    })
}

/// A recipe's inputs named, when every one's faces are ([`input_names`]).
fn recipe_names(defs: &[BodyDef], positives: &[&Body], negatives: &[&Body], intersects: &[&Body]) -> Result<Option<RecipeNames>> {
    let list = |l: &[&Body]| l.iter().map(|b| Ok(input_names(defs, b)?.map(|n| (b.id.0, n)))).collect::<Result<Option<Vec<_>>>>();
    Ok(match (list(positives)?, list(negatives)?, list(intersects)?) {
        (Some(positives), Some(negatives), Some(intersects)) => Some(RecipeNames { positives, negatives, intersects, base: None }),
        _ => None,
    })
}

/// Why the composition body `b` of `p` cannot be ungrouped, if so.
fn ungroup_refusal(p: &Part, b: &Body) -> Option<Refusal> {
    let children = p.def_of(b).children();
    // `parent − (P − N)`: no body of the parent's takes away P but leaves N.
    if b.sign == Sign::Negative && children.iter().any(|c| c.sign == Sign::Negative) {
        return Some(Refusal::UngroupNegative);
    }
    // An intersection of several bodies: each would limit, not their union.
    if b.sign == Sign::Intersect && !matches!(children, [c] if c.sign == Sign::Positive) {
        return Some(Refusal::IntersectsRegrouped);
    }
    None
}

/// The child `c` of the composition body `b` brought up to `b`'s level under the id `id`: placement
/// composed; a negative composition's or an intersection's children each what the composition was.
fn brought_up(b: &Body, c: &Body, id: Id) -> Body {
    let sign = if b.sign == Sign::Positive { c.sign } else { b.sign };
    Body { id, name: c.name.clone(), def: c.def, sign, placement: b.placement * c.placement, props: c.props.clone() }
}

/// [`relocate`] of `group` for the moves of every level under it, reached through the tree as
/// it was (`defs`): `prefix` is the way from `group` to the level `at`.
fn follow_moves(
    defs: &[BodyDef],
    at: Id,
    prefix: &mut Vec<Id>,
    moves: &FastMap<Option<Id>, Relocated>,
    composition: &mut crate::BodyComposition,
) {
    if let Some(m) = moves.get(&Some(at)) {
        relocate(composition, prefix, m);
    }
    let Some(d) = defs.iter().find(|d| d.id == at) else { return };
    for c in d.children() {
        if defs.iter().any(|x| x.id == c.def && x.is_composition()) {
            prefix.push(c.id);
            follow_moves(defs, c.def, prefix, moves, composition);
            prefix.pop();
        }
    }
}

/// Pushes `id` onto `order` after the composition definitions it holds, each once.
fn held_first(defs: &[BodyDef], id: Id, order: &mut Vec<Id>) {
    if order.contains(&id) {
        return;
    }
    if let Some(d) = defs.iter().find(|d| d.id == id) {
        for c in d.children() {
            held_first(defs, c.def, order);
        }
        if d.is_composition() {
            order.push(id);
        }
    }
}

/// The names of `group`'s node and its face map following bodies moved in the tree under it
/// (docs/decisions/0042-body-nodes-operators.md): `moves`, old path → new path, from the bodies
/// `prefix` leads to (`group`'s descendants), in their order — a tag whose path starts with
/// `prefix` + old starts with `prefix` + new.
pub(crate) fn relocate(composition: &mut crate::BodyComposition, prefix: &[Id], moves: &[(Vec<Id>, Vec<Id>)]) {
    let prefix: Vec<u64> = prefix.iter().map(|i| i.0).collect();
    let moves: Vec<(Vec<u64>, Vec<u64>)> =
        moves.iter().map(|(old, new)| (old.iter().map(|i| i.0).collect(), new.iter().map(|i| i.0).collect())).collect();
    let mut follow = |t: &mut skraft_kernel::names::FaceTag| relocate_tag(t, &prefix, &moves);
    if let Some(op) = &mut composition.op {
        op.tags_mut().into_iter().for_each(&mut follow);
    }
    composition.faces.iter_mut().flatten().for_each(&mut follow);
}

/// [`relocate`] for one tag: its path, and for a face a node on the way made (a round's, a
/// corner's), the tags it is named by — relative to that node, `prefix` from it down.
fn relocate_tag(t: &mut skraft_kernel::names::FaceTag, prefix: &[u64], moves: &[(Vec<u64>, Vec<u64>)]) {
    if let Some(below) = prefix.strip_prefix(t.path.as_slice()) {
        match &mut t.face {
            skraft_kernel::names::FaceName::Made(between) => between.iter_mut().for_each(|b| relocate_tag(b, below, moves)),
            skraft_kernel::names::FaceName::Corner(around) => around.iter_mut().for_each(|b| relocate_tag(b, below, moves)),
            _ => {}
        }
    }
    for (old, new) in moves {
        let n = prefix.len() + old.len();
        if t.path.len() >= n && t.path.starts_with(prefix) && t.path[prefix.len()..n] == old[..] {
            t.path.splice(prefix.len()..n, new.iter().copied());
        }
    }
}

/// The sign of a composition (or node) made of `children`, them made what it holds: negatives alone a
/// compound machining, intersections alone a compound intersection — their children then positive, the
/// shape it takes away or limits by —; else positive, as they are.
pub(super) fn composition_sign(children: &mut [Body]) -> Sign {
    let alone = |s: Sign| children.iter().all(|b| b.sign == s);
    let sign = if alone(Sign::Negative) {
        Sign::Negative
    } else if alone(Sign::Intersect) {
        Sign::Intersect
    } else {
        Sign::Positive
    };
    if sign != Sign::Positive {
        children.iter_mut().for_each(|c| c.sign = Sign::Positive);
    }
    sign
}

/// The bodies `children` as a node's task takes them, their solids pushed on `leaves`: each
/// composition computed already as it is, by its face map, and one the same job computes
/// (`later`: [`Solver::named_later`]) from that task's result.
pub(super) fn tree(
    defs: &[BodyDef],
    children: &[Body],
    leaves: &mut Vec<Arc<Solid>>,
    later: &dyn Fn(&Arc<Solid>) -> bool,
) -> Result<Vec<TreeBody>> {
    children
        .iter()
        .map(|b| {
            let d = defs.iter().find(|d| d.id == b.def).ok_or(Error::NotFound(b.def))?;
            let node = match &d.composition {
                // Computed already, its faces named (a flattened composition's too): as it is, not from
                // its leaves.
                _ if d.face_map().is_some() => {
                    leaves.push(d.solid.clone());
                    TreeNode::Mapped { solid: (leaves.len() - 1) as u32, faces: d.face_map().cloned().unwrap_or_default() }
                }
                // A node this operation computes before (one edited inside this one): from its
                // result, as the kernel names it — computed again from its leaves, it would lose
                // the edges its task finds by the picks.
                Some(_) if later(&d.solid) => {
                    leaves.push(d.solid.clone());
                    TreeNode::Earlier { solid: (leaves.len() - 1) as u32 }
                }
                // A leaf this operation names before (a generated body made again,
                // docs/decisions/0078): by the names its task gives.
                None if later(&d.solid) => {
                    leaves.push(d.solid.clone());
                    TreeNode::Earlier { solid: (leaves.len() - 1) as u32 }
                }
                Some(g) => TreeNode::Group { children: tree(defs, &g.children, leaves, later)?, op: g.op.clone() },
                None => {
                    leaves.push(d.solid.clone());
                    TreeNode::Leaf { solid: (leaves.len() - 1) as u32, recipe: d.profile.as_ref().map(|p| p.primitive()) }
                }
            };
            let (negative, intersect) = (b.sign == Sign::Negative, b.sign == Sign::Intersect);
            Ok(TreeBody { id: b.id.0, negative, intersect, placement: b.placement, node })
        })
        .collect()
}
