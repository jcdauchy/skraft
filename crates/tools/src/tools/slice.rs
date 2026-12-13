//! Slice (« Trancher », docs/decisions/0078-generators-parts-made-from-a-source.md): parts cut
//! by parallel planes into parts that follow them, after OpenCutList's
//! `SmartReshapeSliceActionHandler` in its « slice » mode (its « cut » mode is « Rogner »,
//! [`super::trim`]). The pick, the reference and the plane are the cut plane's ([`CutPlane`]);
//! past them:
//!
//! - **Slice**: a click slices. Every part crossed becomes a module of its source and its slabs.
//! - **Distribute**: `5x` planes, `/5` pieces, spacings `600;` (the first pieces,
//!   `;300` the last), over the selection's extent from its end nearest the reference; Shift with
//!   `+` / `−` one plane more or fewer. A click or Enter slices.
//!
//! Every plane is fixed in the parts' axes, but a distribution over one part: its shares of the
//! part's extent follow the part (docs/decisions/0078).
//!
//! « Réutiliser les pièces » (on by default, OCL's « réutiliser la définition »): equal slabs
//! share a part, never mirrored (docs/tools/slice.md).

use glam::DVec3;
use skraft_i18n::t;
use skraft_kernel::Bound;
use skraft_model::{GeneratorKind, Operation, Slice, frame_across};

use super::cut_plane::{CutPlane, CutTool, Measure, Reference, Rest, Stage, THINNEST, opened, rest_planes, rest_reference};
use super::generator::TakenPart;
use super::handle::count_step;
use super::{Command, Cursor, Cx, Key, OptionValue, Preview, Steps, Tool, ToolInput, ToolKind, ToolOption, alt_key};

/// The option sharing a part between equal slabs (saved, on when never set).
const REUSE: &str = "reuse";
use crate::vcb::{Repeat, Vcb, VcbKind, VcbValue};

/// The pieces' boundaries (each `fraction` of the length plus `offset`, from the start) dividing
/// it in `pieces`, the `spacings` typed pinning the first pieces, then (after an empty slot) the
/// last ones; the others sharing what is left (OCL's `_set_distribution`).
fn shares(pieces: u32, spacings: &[Option<f64>]) -> Vec<(f64, f64)> {
    let n = pieces.max(1) as usize;
    let mut heads: Vec<f64> = spacings.iter().map_while(|s| *s).collect();
    let mut tails: Vec<f64> =
        if heads.len() == spacings.len() { Vec::new() } else { spacings.iter().rev().map_while(|s| *s).collect::<Vec<_>>() };
    heads.truncate(n);
    tails.truncate(n - heads.len());
    let middle = n - heads.len() - tails.len();
    let (h, tl): (f64, f64) = (heads.iter().sum(), tails.iter().sum());
    (1..n)
        .map(|i| {
            if i <= heads.len() {
                (0.0, heads[..i].iter().sum())
            } else if i >= heads.len() + middle {
                // The pieces after this boundary are tails, from the far end.
                let after = n - i;
                (1.0, -tails[..after].iter().sum::<f64>())
            } else {
                let j = (i - heads.len()) as f64 / middle as f64;
                (j, h * (1.0 - j) - tl * j)
            }
        })
        .collect()
}

/// The pieces' lengths `shares` gives over `length`.
fn lengths(shares: &[(f64, f64)], length: f64) -> Vec<f64> {
    let at = |(f, o): &(f64, f64)| f * length + o;
    let mut cuts: Vec<f64> = vec![0.0];
    cuts.extend(shares.iter().map(at));
    cuts.push(length);
    cuts.windows(2).map(|w| w[1] - w[0]).collect()
}

#[derive(Clone, Default)]
pub struct SliceTool {
    plane: CutPlane,
    /// The planes spread (none: one plane at the cursor) and the spacings typed.
    number: u32,
    spacings: Vec<Option<f64>>,
}

impl SliceTool {
    /// One plane following the cursor.
    fn placing(&self) -> bool {
        self.plane.stage == Stage::Plane && self.number == 0
    }

    /// The planes spread.
    fn distributing(&self) -> bool {
        self.plane.stage == Stage::Plane && self.number > 0
    }

    /// The planes now, by their distances from the reference along its normal; the pieces'
    /// boundaries as shares of the extent when spread.
    fn planes(&self, cx: &Cx<'_>) -> Result<Vec<f64>, String> {
        if self.plane.stage == Stage::Rest {
            return Ok(rest_planes(cx, &self.plane.parts(cx)));
        }
        let Some(r) = &self.plane.reference else { return Ok(Vec::new()) };
        if !self.distributing() {
            return Ok(vec![self.plane.distance]);
        }
        let (start, u, length) = self.spread_over(cx, r).ok_or_else(|| t!("tool.cut_plane.say.nothing"))?;
        let shares = shares(self.number + 1, &self.spacings);
        if lengths(&shares, length).iter().any(|l| *l <= THINNEST) {
            return Err(t!("tool.slice.say.overflow", count = self.number + 1));
        }
        let along = u.dot(r.normal);
        Ok(shares.iter().map(|(f, o)| (start + (f * length + o)) * along).collect())
    }

    /// What a distribution spreads over: the selection's extent along the normal — its start
    /// (its end nearest the reference, as a distance from it along `u`), the way `u` into it,
    /// its length.
    fn spread_over(&self, cx: &Cx<'_>, r: &Reference) -> Option<(f64, DVec3, f64)> {
        let parts = self.plane.parts(cx);
        let base = r.point.dot(r.normal);
        let (a, b) = super::cut_plane::span(&parts, r.normal);
        if a > b {
            return None;
        }
        let (a, b) = (a - base, b - base);
        Some(if a.abs() <= b.abs() { (a, r.normal, b - a) } else { (-b, -r.normal, b - a) })
    }

    /// Do equal slabs share a part: the generator open's choice, else the saved one.
    fn reuse(&self, cx: &Cx<'_>) -> bool {
        match opened(cx) {
            Some((_, s)) => s.reuse,
            None => !matches!(cx.options.get(REUSE), Some(OptionValue::Toggle(false))),
        }
    }

    /// The operation slicing the parts the planes cross.
    fn operation(&self, cx: &Cx<'_>) -> Result<Option<Operation>, String> {
        let Some(r) = &self.plane.reference else { return Ok(None) };
        let planes = self.planes(cx)?;
        let parts = self.plane.parts(cx);
        let crossed: Vec<&TakenPart> =
            parts.iter().filter(|p| planes.iter().any(|d| p.crossed(r.point + r.normal * *d, r.normal))).collect();
        if crossed.is_empty() {
            return Ok(None);
        }
        let mut targets = Vec::new();
        let reuse = self.reuse(cx);
        if self.distributing() {
            let (start, u, length) = self.spread_over(cx, r).ok_or_else(|| t!("tool.cut_plane.say.nothing"))?;
            let shares = shares(self.number + 1, &self.spacings);
            let frame = frame_across(r.point, u);
            for p in &crossed {
                // One part: its own extent, followed; several: the planes where they are.
                let cuts = if parts.len() == 1 {
                    shares.iter().map(|(f, o)| Bound::Extent { fraction: *f, offset: *o }).collect()
                } else {
                    shares.iter().map(|(f, o)| Bound::At(start + f * length + o)).collect()
                };
                targets.push((p.path.clone(), Slice { frame: p.to_world.inverse() * frame, cuts, dropped: Vec::new(), reuse }));
            }
        } else {
            let frame = frame_across(r.point, r.normal);
            for p in &crossed {
                let cuts = vec![Bound::At(self.plane.distance)];
                targets.push((p.path.clone(), Slice { frame: p.to_world.inverse() * frame, cuts, dropped: Vec::new(), reuse }));
            }
        }
        Ok(CutPlane::generate(cx, &parts, targets, Vec::new()))
    }

    /// Slices now: the tool starts again, the planes spread kept for the next (OCL's).
    fn commit(&mut self, cx: &Cx<'_>) -> Vec<Command> {
        match self.operation(cx) {
            Ok(Some(op)) => {
                // In the generator open: pending, applied once it is left validated; at rest.
                if let Operation::SetGenerator { kind, .. } = op {
                    self.plane.at_rest();
                    return vec![Command::PendGenerator(kind)];
                }
                let (number, spacings) = (self.number, self.spacings.clone());
                *self = SliceTool { number, spacings, ..SliceTool::default() };
                self.plane.picker.drop();
                vec![Command::Apply(op), Command::Select(Vec::new())]
            }
            Ok(None) => vec![super::refuse(t!("tool.cut_plane.say.nothing"))],
            Err(say) => vec![super::refuse(say)],
        }
    }

    /// What the generator open slices now, read into the tool's values: its distance, or its
    /// pieces and spacings spread; its reference.
    fn read_open(&mut self, cx: &Cx<'_>) -> Option<Reference> {
        let (_, s) = opened(cx)?;
        match &s.cuts[..] {
            [Bound::At(d)] => {
                self.plane.distance = *d;
                (self.number, self.spacings) = (0, Vec::new());
            }
            cuts => {
                let shares: Option<Vec<(f64, f64)>> = cuts
                    .iter()
                    .map(|c| match *c {
                        Bound::Extent { fraction, offset } => Some((fraction, offset)),
                        _ => None,
                    })
                    .collect();
                self.number = cuts.len() as u32;
                self.spacings = shares.map(|s| spacings_of(&s)).unwrap_or_default();
            }
        }
        rest_reference(cx)
    }

    /// The spacings typed: as many planes spread as they pin, at least.
    fn take_spacings(&mut self, spacings: &[Option<f64>]) {
        let typed = spacings.iter().filter(|s| s.is_some_and(|v| v > 0.0)).count() as u32;
        self.spacings = spacings.to_vec();
        self.number = self.number.max(typed).max(1);
    }

    /// The pieces typed (`5x`, `/5`): the planes spread, none for `0x`; a divisor under 2
    /// refused.
    fn count(&mut self, c: &[Option<Repeat>]) -> Vec<Command> {
        match c.first().copied().flatten() {
            Some(Repeat::Times(n)) => self.number = n,
            Some(Repeat::Divide(n)) if n >= 2 => self.number = n - 1,
            Some(Repeat::Divide(n)) => return vec![super::refuse(t!("tool.slice.say.divisor", value = n))],
            None => {}
        }
        vec![]
    }
}

/// The spacings `shares` were made from ([`shares`] turned back): the first pieces pinned
/// (boundaries at no share of the length), then the last ones (at all of it); empty when none.
fn spacings_of(shares: &[(f64, f64)]) -> Vec<Option<f64>> {
    let heads: Vec<f64> = shares.iter().take_while(|(f, _)| *f == 0.0).map(|(_, o)| *o).collect();
    let tails: Vec<f64> = shares.iter().rev().take_while(|(f, _)| *f == 1.0).map(|(_, o)| -o).collect();
    if heads.is_empty() && tails.is_empty() || heads.len() + tails.len() > shares.len() {
        return Vec::new();
    }
    // Boundaries to pieces: the heads from the start, the tails (from the end) back in order.
    let mut out: Vec<Option<f64>> = heads.iter().scan(0.0, |at, h| Some(Some(h - std::mem::replace(at, *h)))).collect();
    out.push(None);
    let mut last: Vec<Option<f64>> = tails.iter().scan(0.0, |at, t| Some(Some(t - std::mem::replace(at, *t)))).collect();
    last.reverse();
    out.extend(last);
    out
}

impl CutTool for SliceTool {
    fn plane(&mut self) -> &mut CutPlane {
        &mut self.plane
    }

    /// An input at rest in the generator open: a value typed applied at once; a click on its
    /// plane takes it again, on its source a new reference, elsewhere leaves it.
    fn input_rest(&mut self, input: &ToolInput, cx: &Cx<'_>) -> Vec<Command> {
        let Some(r) = self.read_open(cx) else { return vec![] };
        let apply = |tool: &mut Self| {
            tool.plane.reference = Some(r.clone());
            tool.plane.stage = Stage::Plane;
            tool.commit(cx)
        };
        if let Some(by) = count_step(input) {
            self.number = (self.number as i64 + by).max(1) as u32;
            return apply(self);
        }
        match self.plane.input_rest(input, cx, r.clone(), self.number == 0) {
            Rest::Done(out) => out,
            Rest::Reference(out) => {
                self.number = 0;
                out
            }
            Rest::Axis(a) => {
                self.number = 0;
                self.plane.referenced(a);
                vec![]
            }
            Rest::Length(d) => {
                self.plane.distance = d;
                self.number = 0;
                apply(self)
            }
            Rest::Other => match input {
                ToolInput::Value(VcbValue::Counts(c)) => {
                    // `0x`: the generator keeps its planes.
                    if matches!(c.first().copied().flatten(), None | Some(Repeat::Times(0))) {
                        return vec![];
                    }
                    let refused = self.count(c);
                    if !refused.is_empty() {
                        return refused;
                    }
                    apply(self)
                }
                ToolInput::Value(VcbValue::Spacings(sp)) => {
                    self.take_spacings(sp);
                    apply(self)
                }
                _ => vec![],
            },
        }
    }
}

impl Tool for SliceTool {
    fn kind(&self) -> ToolKind {
        ToolKind::Slice
    }

    fn cursor(&self, cx: &Cx<'_>) -> Option<Cursor> {
        self.plane.cursor(cx, Cursor::Slice)
    }

    fn input(&mut self, input: &ToolInput, cx: &Cx<'_>) -> Vec<Command> {
        if let Some(out) = self.input_start(input, cx) {
            return out;
        }
        // Shift with + / −: one plane more or fewer.
        if let Some(by) = count_step(input)
            && self.plane.stage == Stage::Plane
        {
            self.number = (self.number as i64 + by).max(0) as u32;
            return vec![];
        }
        if let Some(out) = self.plane.input_arrows(input, cx) {
            return out;
        }
        match input {
            _ if self.plane.stage == Stage::Reference => return self.plane.input_reference(input, cx),
            ToolInput::Hover { px } if self.placing() => self.plane.aim_distance(cx, *px),
            ToolInput::Click { px, .. } if self.placing() => {
                self.plane.aim_distance(cx, *px);
                return self.commit(cx);
            }
            ToolInput::Value(VcbValue::Lengths(l)) if self.placing() => {
                self.plane.distance = l[0];
                return self.commit(cx);
            }
            ToolInput::Value(VcbValue::Counts(c)) if self.plane.stage == Stage::Plane => return self.count(c),
            ToolInput::Value(VcbValue::Spacings(s)) if self.plane.stage == Stage::Plane => self.take_spacings(s),
            ToolInput::Click { .. } | ToolInput::Key { key: Key::Enter, .. } if self.distributing() => return self.commit(cx),
            _ => {}
        }
        vec![]
    }

    fn preview(&self, cx: &Cx<'_>) -> Preview {
        let mut p = Preview::default();
        let Some(parts) = self.plane.preview_start(cx, &mut p) else { return p };
        let rest = self.plane.stage == Stage::Rest;
        let draw = &mut cx.drawer(&mut p.drawing);
        // The reference: under the cursor, or chosen; none at rest.
        let shown = match self.plane.stage {
            Stage::Reference if self.plane.by_points => None,
            Stage::Reference => self.plane.hover.as_ref(),
            Stage::Plane => self.plane.reference.as_ref(),
            Stage::Rest => None,
        };
        self.plane.draw_reference(cx, draw, &parts, shown);
        if self.plane.stage == Stage::Reference {
            p.inference = self.plane.draw_points(cx, draw);
            return p;
        }
        if self.placing() {
            p.inference = self.plane.snap.clone();
        }
        let rest_ref = if rest { rest_reference(cx) } else { None };
        let Some(r) = rest_ref.as_ref().or(self.plane.reference.as_ref()) else { return p };
        let Ok(planes) = self.planes(cx) else { return p };
        let measure = if rest || self.distributing() { Measure::Fixed } else { Measure::Live(Some(0)) };
        CutPlane::draw_planes(cx, draw, &parts, r, &planes, measure, None);
        p
    }

    fn status(&self) -> String {
        if let Some(s) = self.plane.status(t!("tool.slice.hint.pick"), t!("tool.slice.hint.reference")) {
            return s;
        }
        if self.plane.stage == Stage::Rest {
            t!("tool.slice.hint.rest")
        } else if self.number > 0 {
            t!("tool.slice.hint.distribute", count = self.number + 1)
        } else {
            t!("tool.slice.hint.slice", alt_key = alt_key(), list = super::list_separator())
        }
    }

    fn vcb(&self) -> Option<Vcb> {
        let distance = || Vcb::new(t!("tool.cut_plane.vcb.distance"), VcbKind::Lengths(vec![self.plane.distance])).counts(1).spacings();
        let spacings = || Vcb::new(t!("tool.slice.vcb.spacings"), VcbKind::Count).counts(1).spacings();
        match self.plane.stage {
            _ if self.placing() => Some(distance()),
            _ if self.distributing() => Some(spacings()),
            Stage::Rest if self.number == 0 => Some(distance()),
            Stage::Rest => Some(spacings()),
            _ => None,
        }
    }

    fn busy(&self) -> bool {
        self.plane.busy()
    }

    fn picks_first(&self) -> bool {
        true
    }

    fn picking(&self) -> bool {
        false
    }

    fn picks_parts(&self) -> bool {
        true
    }

    fn takes_arrows(&self) -> bool {
        true
    }

    fn takes_counts(&self) -> bool {
        matches!(self.plane.stage, Stage::Plane | Stage::Rest)
    }

    fn steps(&self) -> Option<Steps> {
        // OCL's: the parts, the reference, the plane. In the
        // generator open: no pick, the source is what it slices; at rest, at the plane
        // (docs/decisions/0078-generators-parts-made-from-a-source.md).
        let before = self.plane.steps_before();
        let (index, text) = match self.plane.step(t!("tool.slice.step.pick")) {
            Some(step) => step,
            None => (before, t!("tool.cut_plane.step.plane")),
        };
        Some(Steps { count: before + 1, index, text, names: Vec::new() })
    }

    fn options(&self, cx: &Cx<'_>) -> Vec<ToolOption> {
        let scope_tips =
            [t!("tool.slice.option.scope_tip", alt_key = alt_key()), t!("tool.slice.option.this_tip"), t!("tool.slice.option.all_tip")];
        let mut options = CutPlane::options(cx, scope_tips);
        options.push(ToolOption {
            key: REUSE,
            label: t!("tool.slice.option.reuse"),
            tip: t!("tool.slice.option.reuse_tip"),
            value: OptionValue::Toggle(self.reuse(cx)),
            choices: Vec::new(),
            saved: cx.generator_edit.is_none(),
            icon: Some("reuse_parts"),
            swatch: None,
        });
        options
    }

    fn set_option(&mut self, key: &str, value: &OptionValue) {
        // Another way to the reference: taken again.
        self.plane.set_option(key, value);
    }

    /// « Réutiliser les pièces » switched in the generator open: its change pending at once.
    fn option_changed(&mut self, key: &str, value: &OptionValue, cx: &Cx<'_>) -> Vec<Command> {
        match (key, value, opened(cx)) {
            (REUSE, OptionValue::Toggle(reuse), Some((_, s))) => {
                vec![Command::PendGenerator(GeneratorKind::Slice(Slice { reuse: *reuse, ..s }))]
            }
            _ => Vec::new(),
        }
    }

    /// The options and the selection read at once: the steps bar shows the right step.
    fn started(&mut self, cx: &Cx<'_>) {
        self.plane.started(cx);
        if self.plane.editing {
            self.read_open(cx);
        }
    }

    fn leave(&mut self) {
        self.plane.leave();
    }

    fn back(&mut self) {
        if self.plane.picker.back() {
            return;
        }
        // From the planes spread to the spacings let go, then to one plane (in the generator
        // open, back to rest).
        if self.distributing() && !self.plane.editing {
            if self.spacings.is_empty() {
                self.number = 0;
            } else {
                self.spacings.clear();
            }
        } else {
            self.plane.back();
        }
    }

    fn reset(&mut self) {
        let (number, spacings, editing) = (self.number, self.spacings.clone(), self.plane.editing);
        *self = SliceTool { number, spacings, ..SliceTool::default() };
        (self.plane.editing, self.plane.aimed) = (editing, editing);
        if editing {
            self.plane.at_rest();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    #[test]
    fn equal_pieces_share_the_length() {
        let s = shares(4, &[]);
        assert!(near(&lengths(&s, 1000.0), &[250.0; 4]));
        assert!(near(&lengths(&s, 2000.0), &[500.0; 4]), "the shares follow the length");
    }

    #[test]
    fn spacings_pin_the_first_or_the_last_pieces() {
        // `600;`: the first 600, the rest shared.
        let s = shares(3, &[Some(600.0), None]);
        assert!(near(&lengths(&s, 1000.0), &[600.0, 200.0, 200.0]));
        // `;300`: the last 300.
        let s = shares(3, &[None, Some(300.0)]);
        assert!(near(&lengths(&s, 1000.0), &[350.0, 350.0, 300.0]));
        assert!(near(&lengths(&s, 1300.0), &[500.0, 500.0, 300.0]));
        // Both, nothing left to share: the first from the start, the last from the end.
        let s = shares(2, &[Some(100.0), None, Some(200.0)]);
        assert!(near(&lengths(&s, 1000.0), &[100.0, 900.0]));
    }

    #[test]
    fn spacings_come_back_from_their_shares() {
        for spacings in [vec![Some(600.0), None], vec![None, Some(300.0)], vec![Some(100.0), Some(50.0), None, Some(200.0)]] {
            let back = spacings_of(&shares(5, &spacings));
            assert!(near(&lengths(&shares(5, &back), 1000.0), &lengths(&shares(5, &spacings), 1000.0)), "{spacings:?} → {back:?}");
        }
        assert!(spacings_of(&shares(4, &[])).is_empty());
    }
}
