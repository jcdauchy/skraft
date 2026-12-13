//! A stretch reaching parts made stretches their sources (docs/model/generators.md#the-parts-made).

use super::*;

/// A generator's source a stretch reaches through the parts it made (docs/decisions/0078-generators-parts-made-from-a-source.md):
/// what a stretch's preview draws — the source stretched where it lies, the parts made hidden.
#[derive(Clone, Debug)]
pub struct SourceStretched {
    pub generator: Id,
    /// The source's axes to the world, at the first part made reached.
    pub to_world: DAffine3,
    /// The stretch in the source's axes, as the operation applies it.
    pub stretch: Stretch,
    /// The parts it made beside the parts the stretch reaches, those included, by their paths
    /// from the model: all follow their source.
    pub made: Vec<EntityPath>,
}

impl Document {
    /// The parts generators made under the occurrences `occs` (each placed in a stretch's frame),
    /// by their paths of occurrences from there, each with the stretch `s` in its source's axes
    /// (its own undone by its key's placement): a stretch reaching them stretches their sources
    /// ([`Document::stretch_sources`]). A module standing for a part made consumed by another
    /// generator (generators chained) counts as that part: its parts follow their source, which
    /// that part's generator makes, so only the outermost source is stretched — never a
    /// generated body, which its generator would make again as it was. The stretch each sees is
    /// the one [`Document::stretch_tree`] hands down: none within a module only moved, relative
    /// to its origin's move within one stretched — how far, along the stretch's axis, the
    /// modules on the way moved their origins given with it.
    pub(crate) fn parts_made_reached(&self, occs: &[(Occurrence, DAffine3)], s: &Stretch) -> Vec<(Vec<Id>, Stretch, f64)> {
        fn walk(
            d: &Document,
            occs: &[(Occurrence, DAffine3)],
            s: &Stretch,
            shift: f64,
            depth: usize,
            at: &mut Vec<Id>,
            out: &mut Vec<(Vec<Id>, Stretch, f64)>,
        ) {
            if depth > crate::MAX_DEPTH {
                return;
            }
            for (o, t) in occs {
                at.push(o.id);
                if d.standing_for(o.component).is_some() {
                    // In its source's axes: the part's own undone by its key's placement.
                    out.push((at.clone(), s.in_frame(&(*t * d.source_in_part(o))), shift));
                } else if let Ok(m) = d.module(o.component) {
                    // As `make_occurrences` does: a module moved whole carries its parts made,
                    // their sources unchanged; one stretched moves its origin with its anchor,
                    // what it holds stretched relative to it.
                    let local = s.in_frame(t);
                    if let Some((lo, hi)) = d.extent_along(o.component, &local, depth)
                        && d.whole_move(o.component, &local, lo, hi).is_none()
                    {
                        let local = crate::stretch::within(&local, lo, hi);
                        let anchor = crate::stretch::anchor_move(&local, lo, hi);
                        let inner = crate::stretch::relative(&local, anchor);
                        let occs: Vec<(Occurrence, DAffine3)> = m.occurrences().iter().map(|c| (c.clone(), c.transform)).collect();
                        walk(d, &occs, &inner, shift + anchor, depth + 1, at, out);
                    }
                }
                at.pop();
            }
        }
        let mut out = Vec::new();
        walk(self, occs, s, 0.0, 0, &mut Vec::new(), &mut out);
        out
    }

    /// The sources a stretch of the occurrences `occurrences` of the module `context` leads to
    /// (`frame` its axes there) reaches through parts made, each once, as
    /// [`Document::stretch_sources`] stretches them: what its preview draws.
    pub fn sources_stretched(
        &self,
        context: &[Id],
        occurrences: &[Id],
        frame: &DAffine3,
        axis: DVec3,
        cuts: &[f64],
        moves: &[f64],
    ) -> Result<Vec<SourceStretched>> {
        let stretch = Stretch::new(axis, cuts.to_vec(), moves.to_vec()).map_err(skraft_kernel::Error::from)?;
        let occs = self.stretched_occurrences(context, occurrences, frame)?;
        // The stretch's axis in the world: the modules on the way move their origins along it.
        let along = (self.transform_of(context)? * *frame).transform_vector3(axis.normalize());
        let mut out: Vec<SourceStretched> = Vec::new();
        for (path, local, shift) in self.parts_made_reached(&occs, &stretch) {
            let Some((&entity, inner)) = path.split_last() else { continue };
            let p = EntityPath::new(context.iter().chain(inner).copied().collect(), entity);
            let Ok(o) = self.resolve(&p) else { continue };
            let Some(generator) = self.standing_for(o.component).map(|(g, _)| g.id) else { continue };
            match out.iter_mut().find(|s| s.generator == generator) {
                Some(s) if !s.made.contains(&p) => s.made.push(p),
                Some(_) => {}
                None => {
                    let to_world = DAffine3::from_translation(along * shift)
                        * self.transform_of(&p.occurrences)?
                        * o.transform
                        * self.source_in_part(o);
                    // All its parts follow, not only those reached: each beside it.
                    let mut made: Vec<EntityPath> = self
                        .context_of(&p.occurrences)
                        .and_then(|c| self.module(c))
                        .map(|m| {
                            m.occurrences()
                                .iter()
                                .filter(|o| self.standing_for(o.component).is_some_and(|(g, _)| g.id == generator))
                                .map(|o| EntityPath::new(p.occurrences.clone(), o.id))
                                .collect()
                        })
                        .unwrap_or_default();
                    if !made.contains(&p) {
                        made.push(p);
                    }
                    out.push(SourceStretched { generator, to_world, stretch: local, made });
                }
            }
        }
        Ok(out)
    }

    /// Under « Celle-ci », the generators of the parts made `made` reaches (paths from the
    /// module `context` leads into, after [`Document::stretch_tree`] made the modules on the way
    /// their own) whose parts are placed elsewhere too: each copied (`copy_generator`), the
    /// occurrences reached placing the copy's parts — a module on the way still shared copied
    /// onto them (`copy_module_onto`) —, so that stretching its source changes only these
    /// (docs/model/generators.md#the-parts-made).
    pub(crate) fn own_generators(&mut self, context: &[Id], made: &[(Vec<Id>, Stretch, f64)]) -> Result<()> {
        let counts = self.counts_in_model();
        // Each generator reached, with the paths of the parts made reaching it.
        let mut reached: BTreeMap<Id, Vec<Vec<Id>>> = BTreeMap::new();
        for (path, _, _) in made {
            let Some((&entity, inner)) = path.split_last() else { continue };
            let at: Vec<Id> = context.iter().chain(inner).copied().collect();
            let Ok(o) = self.resolve(&EntityPath::new(at, entity)) else { continue };
            let Some((g, _)) = self.standing_for(o.component) else { continue };
            reached.entry(g.id).or_default().push(path.clone());
        }
        for (generator, paths) in reached {
            let g = self.generator(generator).ok_or(Error::NotFound(generator))?;
            let parts: BTreeSet<Id> = g.outputs.iter().map(|o| o.part).filter(|p| self.part(*p).is_ok()).collect();
            let placed: u64 = parts.iter().map(|p| counts.get(p).copied().unwrap_or(0)).sum();
            let here = paths
                .iter()
                .filter(|p| {
                    let (&entity, inner) = p.split_last().expect("a path is not empty");
                    let at: Vec<Id> = context.iter().chain(inner).copied().collect();
                    self.resolve(&EntityPath::new(at, entity)).is_ok_and(|o| parts.contains(&o.component))
                })
                .count() as u64;
            if placed <= here {
                continue;
            }
            let (_, copies) = self.copy_generator(generator)?;
            for path in &paths {
                self.place_copies(context, path, &copies)?;
            }
        }
        Ok(())
    }

    /// The occurrence `path` leads to from the module `context` leads into placing the copy
    /// of its part (`copies`), or the first module on the way still placed elsewhere too
    /// copied onto them.
    fn place_copies(&mut self, context: &[Id], path: &[Id], copies: &BTreeMap<Id, Id>) -> Result<()> {
        let mut at = self.context_of(context)?;
        for (k, &occurrence) in path.iter().enumerate() {
            let component = self.module(at)?.occurrence(occurrence).ok_or(Error::NotFound(occurrence))?.component;
            let last = k + 1 == path.len();
            let to = if let Some(to) = copies.get(&component) {
                Some(*to)
            } else if self.module(component).is_ok() && (last || self.occurrence_count(component) > 1) {
                // A module standing for a part made (chained), or one placed elsewhere too.
                self.holds_any(component, copies).then(|| self.copy_module_onto(component, copies)).transpose()?
            } else {
                None
            };
            if let Some(to) = to {
                if let Some(o) = self.module_mut(at)?.occurrence_mut(occurrence) {
                    o.component = to;
                }
                return Ok(());
            }
            at = component;
        }
        Ok(())
    }

    /// The sources of the generators of the parts made `made` (paths from the module `context`
    /// leads into, as after the stretch: its modules maybe made unique) stretched, each once, by
    /// the stretch the first of its parts saw; its parts then follow it.
    pub(crate) fn stretch_sources(&mut self, context: &[Id], made: &[(Vec<Id>, Stretch, f64)], solver: &mut dyn Solver) -> Result<()> {
        let mut done: BTreeSet<Id> = BTreeSet::new();
        for (path, local, _) in made {
            let Some((&entity, inner)) = path.split_last() else { continue };
            let at: Vec<Id> = context.iter().chain(inner).copied().collect();
            let Ok(o) = self.resolve(&EntityPath::new(at, entity)) else { continue };
            let Some(generator) = self.standing_for(o.component).map(|(g, _)| g.id) else { continue };
            if !done.insert(generator) {
                continue;
            }
            self.on_source(generator, |d, id| d.stretch_part(id, local, solver))?;
        }
        Ok(())
    }
}
