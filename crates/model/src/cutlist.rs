//! The cut list (docs/decisions/0064-material-standards-and-parts-list-groups.md,
//! docs/decisions/0066-cutting-plans-in-the-parts-list.md): the parts made and the components
//! bought placed in the model, one row per component and hand (its mirrored occurrences apart,
//! unless it is symmetric: OpenCutList's flipped parts), grouped by material and standard
//! dimension, each group its stock's measure at the cutting dimensions, its mass and its cost.
//! The parts list shows it, the cutting diagrams are built from it.

use std::sync::Arc;

use glam::DVec3;
use skraft_kernel::Solid;

use serde::{Deserialize, Serialize};

use crate::document::{ComponentKind, Document, EntityPath, Fit, Id, MaterialSpec, Spec, Std, StdDim};
use crate::{FastMap, Source, Units};

/// How the parts list sorts its groups and their rows, kept beside the document
/// (docs/decisions/0081-parts-list-sort-strategy.md): each an ordered list of keys, the first
/// deciding, the next ones between equals; equal on all, the model's order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartsSort {
    pub groups: Vec<SortKey<GroupKey>>,
    pub parts: Vec<SortKey<PartKey>>,
}

impl Default for PartsSort {
    /// OpenCutList's: the groups by type and name, the widest and thickest first; the parts the
    /// thickest, longest, widest and most numerous first, then by name.
    fn default() -> Self {
        let (up, down) = (true, false);
        PartsSort {
            groups: vec![
                SortKey::new(GroupKey::Type, up),
                SortKey::new(GroupKey::Name, up),
                SortKey::new(GroupKey::Width, down),
                SortKey::new(GroupKey::Thickness, down),
            ],
            parts: vec![
                SortKey::new(PartKey::Thickness, down),
                SortKey::new(PartKey::Length, down),
                SortKey::new(PartKey::Width, down),
                SortKey::new(PartKey::Quantity, down),
                SortKey::new(PartKey::Name, up),
            ],
        }
    }
}

impl PartsSort {
    /// Each list with every key once, in its order: a key it lacks (an older file's, or one a
    /// later version adds) appended ascending, a key repeated dropped.
    pub fn complete(mut self) -> Self {
        fn fill<K: Copy + PartialEq>(keys: &mut Vec<SortKey<K>>, all: &[K]) {
            let mut seen: Vec<K> = Vec::new();
            keys.retain(|k| {
                let new = !seen.contains(&k.key);
                seen.push(k.key);
                new
            });
            for k in all {
                if !seen.contains(k) {
                    keys.push(SortKey::new(*k, true));
                }
            }
        }
        fill(&mut self.groups, &GroupKey::ALL);
        fill(&mut self.parts, &PartKey::ALL);
        self
    }
}

/// A key of a sort and its direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortKey<K> {
    pub key: K,
    pub ascending: bool,
}

impl<K> SortKey<K> {
    pub fn new(key: K, ascending: bool) -> Self {
        SortKey { key, ascending }
    }
}

/// What the groups are sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupKey {
    /// The material's type (solid wood, sheet, profile, generic).
    Type,
    /// The material's name.
    Name,
    /// The standard width: a profile's section's.
    Width,
    /// The standard thickness: a sheet's, solid wood's, a profile's section's.
    Thickness,
}

impl GroupKey {
    pub const ALL: [GroupKey; 4] = [GroupKey::Type, GroupKey::Name, GroupKey::Width, GroupKey::Thickness];
}

/// What a group's rows are sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKey {
    Thickness,
    Length,
    Width,
    Quantity,
    Name,
}

impl PartKey {
    pub const ALL: [PartKey; 5] = [PartKey::Thickness, PartKey::Length, PartKey::Width, PartKey::Quantity, PartKey::Name];
}

/// A row: a part made, or a component bought, and where it is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub component: Id,
    /// Its occurrences placed mirrored (OpenCutList's flipped part): a row of its own, its
    /// component's other hand.
    pub mirrored: bool,
    pub material: Option<Id>,
    pub name: String,
    /// The material's name; none: no material.
    pub material_name: Option<String>,
    /// A part or a module bought: no material of its own (« — »), in the bought items' group.
    pub article: bool,
    /// Length, width, thickness (along its axes); none while its shape is not known yet.
    pub dims: Option<[f64; 3]>,
    /// Its occurrences, from the root, in the model's order.
    pub paths: Vec<EntityPath>,
    /// Its thickness larger than its width: its axes to check (« Réorienter »).
    pub suspect: bool,
    /// Its place in its group (0 first), in the order the rows come: its letter on the diagrams,
    /// whatever the list's sort (docs/decisions/0066-cutting-plans-in-the-parts-list.md).
    pub number: usize,
}

impl Row {
    /// What tells it from the other rows: its component and its hand.
    pub fn key(&self) -> RowKey {
        RowKey { component: self.component, mirrored: self.mirrored }
    }

    pub fn quantity(&self) -> usize {
        self.paths.len()
    }

    /// Its letter on the diagrams: A, B… Z, AA, AB…
    pub fn letter(&self) -> String {
        letter(self.number)
    }
}

/// A row's identity: a component, and which hand of it (docs/ui/parts-list.md#rows).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RowKey {
    pub component: Id,
    pub mirrored: bool,
}

/// The `n`-th letter (0: A): A… Z, AA… AZ, BA…
pub fn letter(mut n: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// The rows of `doc`: one per part made and component bought it counts
/// ([`Document::listed`]), and per hand — its occurrences placed mirrored apart, unless it is
/// symmetric —, in the order they are first placed; hidden occurrences left out.
/// `bounds`: a shape's box in its part's axes.
pub fn rows(doc: &Document, bounds: impl Fn(&Arc<Solid>) -> Option<(DVec3, DVec3)>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let mut index: FastMap<RowKey, usize> = FastMap::default();
    for listed in doc.listed() {
        let Ok(c) = doc.component(listed.component) else { continue };
        let mirrored = listed.mirrored && !c.symmetric;
        let i = *index.entry(RowKey { component: c.id, mirrored }).or_insert_with(|| {
            // Bought, a part as a module: an article, counted apart from the materials.
            let (material, article, dims) = match &c.kind {
                ComponentKind::Part(p) if c.source == Source::Bought => (None, true, bounds(p.shape())),
                ComponentKind::Part(p) => (p.material, false, bounds(p.shape())),
                ComponentKind::Module(_) => (None, true, module_bounds(doc, c.id, &bounds)),
            };
            let material_name = material.and_then(|m| doc.material(m).ok()).map(|m| m.name.clone());
            let dims = dims.map(|(lo, hi)| (hi - lo).to_array());
            let suspect = !article && dims.is_some_and(|d| d[2] > d[1] + PRECISION);
            out.push(Row {
                component: c.id,
                mirrored,
                material,
                name: c.name.clone(),
                material_name,
                article,
                dims,
                paths: Vec::new(),
                suspect,
                number: 0,
            });
            out.len() - 1
        });
        out[i].paths.push(listed.path);
    }
    out
}

/// Below it, two sizes of a part are equal (mm): its thickness larger than its width only past it.
const PRECISION: f64 = 1e-6;

/// What a group gathers (docs/decisions/0064-material-standards-and-parts-list-groups.md).
#[derive(Clone, Debug, PartialEq)]
pub enum GroupKind {
    /// Parts of one material at one standard dimension (none for a generic one), and how they
    /// fit it.
    Material { material: Id, name: String, dim: StdDim, fit: Fit },
    /// The components bought.
    Bought,
    /// The parts without material.
    None,
}

/// What a group's parts are cut from, as its columns and its band tell
/// (docs/decisions/0064-material-standards-and-parts-list-groups.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Solid,
    Sheet,
    Profile,
    /// A generic material, or none: every dimension.
    Generic,
    Bought,
}

/// A group of rows, in the order shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub kind: GroupKind,
    pub category: Category,
    /// What is added along a part's length and width to cut it (mm): its material's
    /// allowances, none when it has none.
    pub cut: Option<[f64; 2]>,
    pub rows: Vec<Row>,
    /// What it takes, its stock's measure, at the cutting dimensions (the parts and their
    /// allowances, as OpenCutList's cutting totals): a sheet's area, solid wood's volume (at its
    /// rough thickness), a profile's length (mm², mm³, mm); none for what is counted by the piece.
    pub total: Option<Total>,
    /// Its mass (kg) and cost (the document's currency), from its material's densities and
    /// prices at its standard: none without them.
    pub mass: Option<f64>,
    pub cost: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Total {
    Area(f64),
    Volume(f64),
    Length(f64),
}

impl Group {
    pub fn quantity(&self) -> usize {
        self.rows.iter().map(Row::quantity).sum()
    }
}

/// `rows` grouped by material and standard dimension, in the order their first rows come (the
/// parts list sorts them by name for its display, see [`dim_key`]). A dimension is
/// matched `tolerance` near (mm: the document's precision); a row whose size is not known yet
/// goes by its material alone.
pub fn groups(doc: &Document, rows: Vec<Row>, tolerance: f64) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for row in rows {
        let spec = row.material.and_then(|m| doc.material(m).ok()).map(|m| (m, &m.spec));
        let kind = match (row.article, spec) {
            (true, _) => GroupKind::Bought,
            (false, Some((m, Spec::Material { kind, .. }))) => {
                let (dim, fit) = row.dims.map_or((StdDim::None, Fit::Standard), |d| kind.standard(d, tolerance));
                GroupKind::Material { material: row.material.unwrap_or(Id(0)), name: m.name.clone(), dim, fit }
            }
            _ => GroupKind::None,
        };
        // An off-standard dimension at the precision shown: 17.02 and 16.98 one group.
        let same = |a: &GroupKind| match (a, &kind) {
            (GroupKind::Material { material: m, dim: d, fit: f, .. }, GroupKind::Material { material: n, dim: e, fit: g, .. }) => {
                m == n && f == g && same_dim(*d, *e, tolerance)
            }
            (a, b) => a == b,
        };
        let (category, cut) = category_of(spec.map(|(_, s)| s), row.article);
        let share = share_of(spec.map(|(_, s)| s), &kind, cut, &row, tolerance);
        match out.iter_mut().find(|g| same(&g.kind)) {
            Some(g) => {
                g.total = add(g.total, share.total);
                g.mass = sum(g.mass, share.mass);
                g.cost = sum(g.cost, share.cost);
                g.rows.push(row);
            }
            None => out.push(Group { kind, category, cut, rows: vec![row], total: share.total, mass: share.mass, cost: share.cost }),
        }
    }
    for g in &mut out {
        for (k, r) in g.rows.iter_mut().enumerate() {
            r.number = k;
        }
    }
    out
}

/// A group's category and allowances (length, width), from its material's type.
fn category_of(spec: Option<&Spec>, article: bool) -> (Category, Option<[f64; 2]>) {
    let given = |l: f64, w: f64| (l != 0.0 || w != 0.0).then_some([l, w]);
    match spec {
        _ if article => (Category::Bought, None),
        Some(Spec::Material { kind: MaterialSpec::Solid { allowances: a, .. }, .. }) => (Category::Solid, given(a.length, a.width)),
        Some(Spec::Material { kind: MaterialSpec::Sheet { allowances: a, .. }, .. }) => (Category::Sheet, given(a.length, a.width)),
        Some(Spec::Material { kind: MaterialSpec::Profile { allowance, .. }, .. }) => (Category::Profile, given(*allowance, 0.0)),
        _ => (Category::Generic, None),
    }
}

fn same_dim(a: StdDim, b: StdDim, tolerance: f64) -> bool {
    match (a, b) {
        (StdDim::None, StdDim::None) => true,
        (StdDim::Thickness(x), StdDim::Thickness(y)) => (x - y).abs() <= tolerance,
        (StdDim::Section([a, b]), StdDim::Section([c, d])) => (a - c).abs() <= tolerance && (b - d).abs() <= tolerance,
        _ => false,
    }
}

pub fn dim_key(d: StdDim) -> [f64; 2] {
    match d {
        StdDim::None => [0.0, 0.0],
        StdDim::Thickness(t) => [t, 0.0],
        StdDim::Section(s) => s,
    }
}

/// What a row adds to its group: its stock measure, mass and cost.
struct Share {
    total: Option<Total>,
    mass: Option<f64>,
    cost: Option<f64>,
}

/// A row's share of its group's totals, its occurrences' (docs/decisions/0064-material-standards-and-parts-list-groups.md):
/// the stock they take at their cutting dimensions (`cut`: the allowances along their length
/// and width) — a sheet's area at its thickness, solid wood's volume at its rough thickness, a
/// profile's length at its section, a generic part's own volume —, its mass and cost from the
/// material's densities and prices at the group's standard, the stock's dimensions bringing
/// each to a value per mm³ (a sheet's first format, a profile's first length, a generic part
/// its own box: a price per piece is a price per part).
fn share_of(spec: Option<&Spec>, kind: &GroupKind, cut: Option<[f64; 2]>, row: &Row, tolerance: f64) -> Share {
    let none = Share { total: None, mass: None, cost: None };
    let (Some([l, w, t]), Some(Spec::Material { kind: material, rates, .. })) = (row.dims, spec) else { return none };
    let n = row.quantity() as f64;
    let [cl, cw] = cut.map_or([l, w], |[a, b]| [l + a, w + b]);
    let std = match kind {
        GroupKind::Material { dim, .. } => *dim,
        _ => StdDim::None,
    };
    // The stock's measure, its key, its dimensions (thickness, width, length), the volume taken.
    let (total, key, stock, volume) = match (material, std) {
        (MaterialSpec::Sheet { formats, .. }, StdDim::Thickness(th)) => {
            let format = formats.first().copied();
            (Some(Total::Area(n * cl * cw)), Std::Thickness(th), [Some(th), format.map(|f| f[1]), format.map(|f| f[0])], n * cl * cw * th)
        }
        (MaterialSpec::Solid { .. }, StdDim::Thickness(rough)) => {
            (Some(Total::Volume(n * cl * cw * rough)), Std::Thickness(rough), [Some(rough), None, None], n * cl * cw * rough)
        }
        (MaterialSpec::Profile { lengths, .. }, StdDim::Section([sw, st])) => {
            (Some(Total::Length(n * cl)), Std::Section([sw, st]), [Some(st), Some(sw), lengths.first().copied()], n * cl * sw * st)
        }
        // A generic material: the part itself, its default value alone.
        _ => (None, Std::Thickness(t), [Some(t), Some(w), Some(l)], n * l * w * t),
    };
    Share {
        total,
        mass: rates.kg_per_mm3(key, None, tolerance, stock).map(|k| k * volume),
        cost: rates.price_per_mm3(key, None, tolerance, stock).map(|p| p * volume),
    }
}

fn sum(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x + y),
        (x, None) => x,
        (None, y) => y,
    }
}

fn add(a: Option<Total>, b: Option<Total>) -> Option<Total> {
    match (a, b) {
        (Some(Total::Area(x)), Some(Total::Area(y))) => Some(Total::Area(x + y)),
        (Some(Total::Volume(x)), Some(Total::Volume(y))) => Some(Total::Volume(x + y)),
        (Some(Total::Length(x)), Some(Total::Length(y))) => Some(Total::Length(x + y)),
        (a, None) => a,
        (None, b) => b,
        (a, _) => a,
    }
}

/// The document's precision, as a tolerance (mm): half its last decimal shown.
pub fn tolerance(units: &Units) -> f64 {
    0.5 * units.length.mm() / 10f64.powi(units.decimals.min(9) as i32)
}

/// The box of `module`'s parts in its axes, each part's box placed (its corners); none while
/// one's shape is not known yet. Empty: a point.
fn module_bounds(doc: &Document, module: Id, bounds: impl Fn(&Arc<Solid>) -> Option<(DVec3, DVec3)>) -> Option<(DVec3, DVec3)> {
    let (mut lo, mut hi) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
    for pp in doc.parts_below(module) {
        let (a, b) = bounds(&pp.shape)?;
        for k in 0..8 {
            let corner =
                DVec3::new(if k & 1 == 0 { a.x } else { b.x }, if k & 2 == 0 { a.y } else { b.y }, if k & 4 == 0 { a.z } else { b.z });
            let p = pp.transform.transform_point3(corner);
            (lo, hi) = (lo.min(p), hi.max(p));
        }
    }
    Some(if lo.x.is_finite() { (lo, hi) } else { (DVec3::ZERO, DVec3::ZERO) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sort_strategy_holds_each_key_once() {
        let s = PartsSort {
            groups: vec![SortKey::new(GroupKey::Width, false), SortKey::new(GroupKey::Width, true)],
            parts: vec![SortKey::new(PartKey::Name, false)],
        }
        .complete();
        // The first of a key repeated kept, the keys lacking added ascending after the others.
        assert_eq!(s.groups[0], SortKey::new(GroupKey::Width, false));
        assert_eq!(
            s.groups.iter().map(|k| k.key).collect::<Vec<_>>(),
            [GroupKey::Width, GroupKey::Type, GroupKey::Name, GroupKey::Thickness]
        );
        assert_eq!(s.parts.len(), PartKey::ALL.len());
        assert!(s.parts[1..].iter().all(|k| k.ascending));
        assert_eq!(PartsSort::default().complete(), PartsSort::default());
    }
    use crate::{Allowance2, History, MaterialKind, Operation, Primitive, Scope, TypeSpec};

    fn part_row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
        rows.iter().find(|r| r.name == name).unwrap_or_else(|| panic!("no row {name}: {rows:?}"))
    }

    #[test]
    fn one_row_per_part_and_material_its_occurrences_counted() {
        let mut h = History::new(Document::new());
        let root = h.document().root();
        let add = |h: &mut History, p: Primitive| {
            let applied = h
                .apply(Operation::AddPrimitive { context: root, primitive: p, placement: glam::DAffine3::IDENTITY, material: None })
                .unwrap();
            applied.created[0]
        };
        let a = add(&mut h, Primitive::Box { origin: DVec3::ZERO, size: DVec3::new(18.0, 600.0, 400.0) });
        let _b = add(&mut h, Primitive::Box { origin: DVec3::new(0.0, 0.0, 500.0), size: DVec3::new(50.0, 50.0, 700.0) });
        h.apply(Operation::Duplicate { context: root, entities: vec![a], transform: glam::DAffine3::from_translation(DVec3::X * 100.0) })
            .unwrap();
        let doc = h.document();
        let rows = rows(doc, |s| s.vertex_bounds());
        assert_eq!(rows.len(), 2, "{rows:?}");
        let shelf = &rows[0];
        assert_eq!(shelf.quantity(), 2, "the copy shares its part");
        assert_eq!(shelf.dims, Some([18.0, 600.0, 400.0]), "along its axes");
        assert_eq!(rows[1].quantity(), 1);
        assert_eq!(rows[1].dims, Some([50.0, 50.0, 700.0]));
        let _ = part_row(&rows, &shelf.name);
    }

    #[test]
    fn mirrored_occurrences_are_a_row_of_their_own_unless_symmetric() {
        let mut h = History::new(Document::new());
        let root = h.document().root();
        let primitive = Primitive::Box { origin: DVec3::ZERO, size: DVec3::new(18.0, 600.0, 400.0) };
        let op = Operation::AddPrimitive { context: root, primitive, placement: glam::DAffine3::IDENTITY, material: None };
        let a = h.apply(op).unwrap().created[0];
        let side = h.document().module(root).unwrap().occurrence(a).unwrap().component;
        let mirror = glam::DAffine3::from_translation(DVec3::X * 500.0) * glam::DAffine3::from_scale(DVec3::new(-1.0, 1.0, 1.0));
        let copies = |placements: Vec<glam::DAffine3>| Operation::Copies {
            context: root,
            entities: vec![a],
            moved: glam::DAffine3::IDENTITY,
            placements,
        };
        h.apply(copies(vec![mirror, glam::DAffine3::from_translation(DVec3::Y * 1000.0)])).unwrap();
        let hands = |h: &History| {
            rows(h.document(), |s| s.vertex_bounds()).iter().map(|r| (r.component, r.mirrored, r.quantity())).collect::<Vec<_>>()
        };
        assert_eq!(hands(&h), [(side, false, 2), (side, true, 1)], "the mirrored copy apart");
        // A module mirrored mirrors its parts; mirrored twice, they are not.
        let module = h.apply(Operation::Group { context: root, entities: vec![a], name: None }).unwrap().created[0];
        let flip = |h: &mut History| {
            let op = Operation::Transform { context: root, entities: vec![module], transform: mirror };
            h.apply(op).unwrap();
        };
        flip(&mut h);
        assert_eq!(hands(&h), [(side, true, 2), (side, false, 1)]);
        flip(&mut h);
        assert_eq!(hands(&h), [(side, false, 2), (side, true, 1)]);
        // Symmetric: one row.
        h.apply(Operation::SetSymmetric { component: side, symmetric: true }).unwrap();
        assert_eq!(hands(&h), [(side, false, 3)]);
    }

    #[test]
    fn hidden_occurrences_are_left_out_with_what_they_hold() {
        let mut h = History::new(Document::new());
        let root = h.document().root();
        let add = |h: &mut History, at: DVec3| {
            let primitive = Primitive::Box { origin: at, size: DVec3::new(18.0, 600.0, 400.0) };
            let op = Operation::AddPrimitive { context: root, primitive, placement: glam::DAffine3::IDENTITY, material: None };
            h.apply(op).unwrap().created[0]
        };
        let a = add(&mut h, DVec3::ZERO);
        let b = add(&mut h, DVec3::X * 100.0);
        let shelf = h.document().module(root).unwrap().occurrence(a).unwrap().component;
        let copy = h
            .apply(Operation::Duplicate {
                context: root,
                entities: vec![a],
                transform: glam::DAffine3::from_translation(DVec3::Y * 1000.0),
            })
            .unwrap()
            .created[0];
        let count = |h: &History| rows(h.document(), |s| s.vertex_bounds()).iter().map(|r| r.quantity()).sum::<usize>();
        assert_eq!(count(&h), 3);
        h.apply(Operation::SetHidden { context: root, entities: vec![copy], hidden: true }).unwrap();
        let rows_now = rows(h.document(), |s| s.vertex_bounds());
        assert_eq!(rows_now.iter().find(|r| r.component == shelf).unwrap().quantity(), 1, "the hidden copy left out");
        // A module hidden: its parts with it.
        let group = h.apply(Operation::Group { context: root, entities: vec![a, b], name: None }).unwrap().created[0];
        h.apply(Operation::SetHidden { context: root, entities: vec![group], hidden: true }).unwrap();
        assert_eq!(count(&h), 0, "{:?}", rows(h.document(), |s| s.vertex_bounds()));
        h.apply(Operation::ShowAll).unwrap();
        assert_eq!(count(&h), 3);
    }

    #[test]
    fn a_component_bought_is_one_row_an_existing_one_none() {
        let mut h = History::new(Document::new());
        let root = h.document().root();
        let add = |h: &mut History, at: DVec3, size: DVec3| {
            let primitive = Primitive::Box { origin: at, size };
            let op = Operation::AddPrimitive { context: root, primitive, placement: glam::DAffine3::IDENTITY, material: None };
            h.apply(op).unwrap().created[0]
        };
        let shelf = add(&mut h, DVec3::ZERO, DVec3::new(18.0, 600.0, 400.0));
        let rail = add(&mut h, DVec3::new(100.0, 0.0, 0.0), DVec3::new(10.0, 400.0, 40.0));
        let runner = add(&mut h, DVec3::new(110.0, 0.0, 0.0), DVec3::new(5.0, 350.0, 30.0));
        let wall = add(&mut h, DVec3::new(-100.0, 0.0, 0.0), DVec3::new(50.0, 2000.0, 2500.0));
        let slide = h.apply(Operation::Group { context: root, entities: vec![rail, runner], name: None }).unwrap().created[0];
        h.apply(Operation::Duplicate {
            context: root,
            entities: vec![slide],
            transform: glam::DAffine3::from_translation(DVec3::Z * 100.0),
        })
        .unwrap();
        let component = |h: &History, o: Id| h.document().module(root).unwrap().occurrence(o).unwrap().component;
        let (slide_c, wall_c, shelf_c) = (component(&h, slide), component(&h, wall), component(&h, shelf));
        assert_eq!(rows(h.document(), |s| s.vertex_bounds()).len(), 4, "made: every part");
        h.apply(Operation::SetSource { component: slide_c, source: Source::Bought }).unwrap();
        h.apply(Operation::SetSource { component: wall_c, source: Source::Existing }).unwrap();
        let rows = rows(h.document(), |s| s.vertex_bounds());
        assert_eq!(rows.iter().map(|r| r.component).collect::<Vec<_>>(), [shelf_c, slide_c], "{rows:?}");
        let slide_row = &rows[1];
        assert!(slide_row.article && slide_row.material.is_none());
        assert_eq!(slide_row.quantity(), 2);
        assert_eq!(slide_row.dims, Some([15.0, 400.0, 40.0]), "its parts' box");
        // A part bought too: an article, out of its material's group.
        h.apply(Operation::SetSource { component: shelf_c, source: Source::Bought }).unwrap();
        let rows = super::rows(h.document(), |s| s.vertex_bounds());
        assert!(rows[0].article && rows[0].material.is_none(), "{rows:?}");
        let groups = groups(h.document(), rows, 0.1);
        assert!(groups.iter().all(|g| g.kind == GroupKind::Bought), "{groups:?}");
        let refused = h.apply(Operation::SetSource { component: root, source: Source::Bought });
        assert!(matches!(refused, Err(crate::Error::Invalid(crate::Refusal::RootSource))));
    }

    #[test]
    fn rows_grouped_by_material_and_standard() {
        let mut h = History::new(Document::new());
        let root = h.document().root();
        let add = |h: &mut History, at: f64, size: DVec3| {
            let primitive = Primitive::Box { origin: DVec3::new(at, 0.0, 0.0), size };
            let op = Operation::AddPrimitive { context: root, primitive, placement: glam::DAffine3::IDENTITY, material: None };
            h.apply(op).unwrap().created[0]
        };
        let shelf = add(&mut h, 0.0, DVec3::new(800.0, 300.0, 18.0));
        let side = add(&mut h, 1000.0, DVec3::new(700.0, 300.0, 17.98));
        let back = add(&mut h, 2000.0, DVec3::new(800.0, 700.0, 10.0));
        let post = add(&mut h, 3000.0, DVec3::new(900.0, 40.0, 45.0));
        let _loose = add(&mut h, 4000.0, DVec3::new(10.0, 10.0, 10.0));
        let birch = h
            .apply(Operation::AddMaterial {
                name: "CP Bouleau".into(),
                color: [1, 2, 3],
                kind: None,
                spec: Some(TypeSpec::Material(MaterialSpec::Sheet {
                    thicknesses: vec![15.0, 18.0],
                    formats: vec![],
                    allowances: Allowance2::default(),
                    directed: false,
                })),
            })
            .unwrap()
            .material
            .unwrap();
        let pine = h
            .apply(Operation::AddMaterial { name: "Tasseau".into(), color: [1, 2, 3], kind: Some(MaterialKind::Profile), spec: None })
            .unwrap()
            .material
            .unwrap();
        let paint = |h: &mut History, o: Id, m: Id| {
            let targets = vec![EntityPath::new(Vec::new(), o)];
            h.apply(Operation::PaintParts { targets, layer: crate::Family::Material, material: Some(m), scope: Scope::All }).unwrap();
        };
        for o in [shelf, side, back] {
            paint(&mut h, o, birch);
        }
        paint(&mut h, post, pine);
        let doc = h.document();
        let groups = groups(doc, rows(doc, |s| s.vertex_bounds()), 0.5);
        let shown: Vec<(GroupKind, usize, Option<Total>)> = groups.iter().map(|g| (g.kind.clone(), g.quantity(), g.total)).collect();
        let birch_at = |dim, fit| GroupKind::Material { material: birch, name: "CP Bouleau".into(), dim, fit };
        assert_eq!(
            shown,
            [
                (birch_at(StdDim::Thickness(18.0), Fit::Standard), 2, Some(Total::Area(800.0 * 300.0 + 700.0 * 300.0))),
                (birch_at(StdDim::Thickness(10.0), Fit::Off), 1, Some(Total::Area(800.0 * 700.0))),
                (
                    GroupKind::Material {
                        material: pine,
                        name: "Tasseau".into(),
                        dim: StdDim::Section([40.0, 45.0]),
                        fit: Fit::Undeclared
                    },
                    1,
                    Some(Total::Length(900.0))
                ),
                (GroupKind::None, 1, None),
            ],
            "in the order of their first rows; 17.98 within the precision of 18; 10 off; a profile without standards by its section"
        );
        assert!(groups[2].rows[0].suspect, "its thickness, 45, past its width, 40");
    }
}
