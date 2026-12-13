//! « Panneauter » (docs/tools/paneling.md, docs/decisions/0078-generators-parts-made-from-a-source.md):
//! panels lining faces of a part, equal ones sharing a part, each placed by its key; they follow
//! their source — its faces, its size — and part when they no longer are equal.

use glam::{DAffine3, DVec3};
use skraft_i18n::t;
use skraft_kernel::Solid;
use skraft_kernel::names::FaceTag;
use skraft_kernel::paneling::Joint;

use crate::*;

const THICKNESS: f64 = 18.0;

/// A carcass's volume, 600 wide (X), 400 deep (Y), 300 high (Z), drawn at the origin: its
/// occurrence.
fn carcass(h: &mut History) -> Id {
    let root = h.document().root();
    let primitive = Primitive::Box { origin: DVec3::ZERO, size: DVec3::new(600.0, 400.0, 300.0) };
    h.apply(Operation::AddPrimitive { context: root, primitive, placement: DAffine3::IDENTITY, material: None }).unwrap().created[0]
}

/// The faces of the part `part` by their names, each with its outward normal: as the paneling
/// names a source of one body (`slab_names`, a leaf named under its body's id).
fn faces(h: &History, part: Id) -> Vec<(FaceTag, DVec3)> {
    let p = h.document().part(part).unwrap();
    let tags = source_face_tags(p);
    let (mesh, records) = p.shape().panel_mesh().unwrap();
    (0..mesh.faces.len())
        .map(|f| {
            let ring = &mesh.faces[f];
            let n = (0..ring.len()).map(|i| mesh.points[ring[i]].cross(mesh.points[ring[(i + 1) % ring.len()]])).sum::<DVec3>().normalize();
            (tags[records[f] as usize][0].clone(), n)
        })
        .collect()
}

/// The name of the face of `part` whose outward normal is `n`.
fn face(all: &[(FaceTag, DVec3)], n: DVec3) -> FaceTag {
    all.iter().find(|(_, m)| m.distance(n) < 1e-9).map(|(t, _)| t.clone()).expect("a face")
}

/// A carcass with no front: its sides first (they run through), its bottom and top between,
/// its back last.
fn open_carcass(h: &History, part: Id) -> Paneling {
    let all = faces(h, part);
    let faces = [DVec3::NEG_X, DVec3::X, DVec3::NEG_Z, DVec3::Z, DVec3::Y].map(|n| face(&all, n)).to_vec();
    Paneling { faces, thickness: THICKNESS, outward: false, joint: Joint::Flat, joints: Vec::new(), reuse: true, mirrored: true }
}

fn panel(h: &mut History, occurrence: Id, p: Paneling) -> Result<Outcome> {
    h.apply(Operation::Generate {
        kept: Vec::new(),
        removed: Vec::new(),
        targets: vec![(EntityPath::root(occurrence), GeneratorKind::Paneling(p))],
        scope: Scope::This,
    })
}

/// The box of `solid`'s corners placed by `t`.
fn placed_box(solid: &Solid, t: &DAffine3) -> (DVec3, DVec3) {
    let r = solid.record();
    r.vertices
        .iter()
        .map(|v| t.transform_point3(DVec3::from_array(v.point)))
        .fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(lo, hi), p| (lo.min(p), hi.max(p)))
}

/// Each occurrence of the module the model's occurrence `occurrence` places: its part and its
/// box in the world.
fn panels(h: &History, occurrence: Id) -> Vec<(Id, (DVec3, DVec3))> {
    let d = h.document();
    let module = d.resolve(&EntityPath::root(occurrence)).unwrap();
    d.module(module.component)
        .unwrap()
        .occurrences()
        .iter()
        .map(|o| (o.component, placed_box(d.part(o.component).unwrap().shape(), &(module.transform * o.transform))))
        .collect()
}

fn near(a: (DVec3, DVec3), lo: [f64; 3], hi: [f64; 3]) -> bool {
    a.0.distance(DVec3::from_array(lo)) < 1e-6 && a.1.distance(DVec3::from_array(hi)) < 1e-6
}

/// The panel whose world box is `lo`–`hi`, by its part.
fn at(all: &[(Id, (DVec3, DVec3))], lo: [f64; 3], hi: [f64; 3]) -> Id {
    all.iter().find(|(_, b)| near(*b, lo, hi)).map(|(p, _)| *p).unwrap_or_else(|| panic!("no panel at {lo:?} {hi:?}: {all:?}"))
}

#[test]
fn a_carcass_is_lined_by_its_panels_equal_ones_sharing_a_part() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let p = open_carcass(&h, part);
    panel(&mut h, o, p).unwrap();
    let d = h.document();
    let module = d.resolve(&EntityPath::root(o)).unwrap().component;
    assert!(d.component(module).unwrap().name.starts_with(&t!("generator.paneling_name")));
    let all = panels(&h, o);
    assert_eq!(all.len(), 5);
    // The sides run through, the bottom and top between them, the back between all four.
    let left = at(&all, [0.0, 0.0, 0.0], [18.0, 400.0, 300.0]);
    let right = at(&all, [582.0, 0.0, 0.0], [600.0, 400.0, 300.0]);
    let bottom = at(&all, [18.0, 0.0, 0.0], [582.0, 400.0, 18.0]);
    let top = at(&all, [18.0, 0.0, 282.0], [582.0, 400.0, 300.0]);
    let back = at(&all, [18.0, 382.0, 18.0], [582.0, 400.0, 282.0]);
    // Equal panels share a part: the sides, mirrored; the bottom and top.
    assert_eq!(left, right);
    assert_eq!(bottom, top);
    assert!(back != left && back != bottom && left != bottom);
    let g = d.generator_of(left).unwrap().0;
    assert_eq!(g.outputs.len(), 5);
    // Each part made in its own axes: its thickness along blue.
    for part in [left, bottom, back] {
        let (lo, hi) = placed_box(d.part(part).unwrap().shape(), &DAffine3::IDENTITY);
        assert!(((hi - lo).z - THICKNESS).abs() < 1e-6, "{lo} {hi}");
    }
}

/// The panels a preview made, remembered: the operation takes them as they are, built no
/// more — asking the kernel only which candidate each is equal to
/// (docs/decisions/0078-generators-parts-made-from-a-source.md).
#[test]
fn panels_previewed_are_taken_as_they_are() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let shape = h.document().part(part).unwrap().shape().clone();
    let p = open_carcass(&h, part);
    // Each panel computed and named as a preview would (no candidates), remembered.
    let given = slab_names(h.document().part(part).unwrap(), false);
    let kernel::SlabNames::Leaf { body, recipe } = &given else { panic!("a carcass, one body: {given:?}") };
    let names = kernel::names::InputNames::Map(kernel::names::leaf_map(shape.record(), recipe.as_ref(), *body));
    let mut remembered = Vec::new();
    for key in &p.faces {
        let task = p.task(key.clone(), Vec::new());
        let (panel, faces, made) = shape.panel_named(&names, &task).unwrap();
        let panel = std::sync::Arc::new(panel);
        let display = panel.display().map_err(|e| e.to_string());
        remember_panel(&shape, &given, &task, panel.clone(), display, faces, made.frame);
        remembered.push(panel);
    }
    let op = Operation::Generate {
        kept: Vec::new(),
        removed: Vec::new(),
        targets: vec![(EntityPath::root(o), GeneratorKind::Paneling(p.clone()))],
        scope: Scope::This,
    };
    let Ok(Prepared::Kernel(job, _)) = h.document().prepare(&op) else { panic!("which panels are equal, asked of the kernel") };
    assert!(job.tasks.iter().all(|t| matches!(t, kernel::Task::PanelMade { .. })), "a panel built again: {:?}", job.tasks);
    // Made: the parts the preview's solids, equal ones sharing a part as ever.
    panel(&mut h, o, p.clone()).unwrap();
    let all = panels(&h, o);
    let left = at(&all, [0.0, 0.0, 0.0], [18.0, 400.0, 300.0]);
    let right = at(&all, [582.0, 0.0, 0.0], [600.0, 400.0, 300.0]);
    let bottom = at(&all, [18.0, 0.0, 0.0], [582.0, 400.0, 18.0]);
    let top = at(&all, [18.0, 0.0, 282.0], [582.0, 400.0, 300.0]);
    assert_eq!(left, right);
    assert_eq!(bottom, top);
    let d = h.document();
    for part in [left, bottom] {
        let made = d.part(part).unwrap().shape();
        assert!(remembered.iter().any(|r| std::sync::Arc::ptr_eq(r, made)), "a part's solid built again");
    }
    // Reuse off, no candidates: nothing asked of the kernel at all.
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let op = Operation::Generate {
        kept: Vec::new(),
        removed: Vec::new(),
        targets: vec![(EntityPath::root(o), GeneratorKind::Paneling(Paneling { reuse: false, ..p }))],
        scope: Scope::This,
    };
    assert!(matches!(h.document().prepare(&op), Ok(Prepared::Done(_))), "the kernel asked again");
}

/// The panels a preview made, forgotten between the operation's two passes (another document's
/// previews): the second pass takes what the first did.
#[test]
fn panels_previewed_and_forgotten_between_the_passes_are_still_taken() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let shape = h.document().part(part).unwrap().shape().clone();
    let p = open_carcass(&h, part);
    let given = slab_names(h.document().part(part).unwrap(), false);
    let kernel::SlabNames::Leaf { body, recipe } = &given else { panic!("a carcass, one body: {given:?}") };
    let names = kernel::names::InputNames::Map(kernel::names::leaf_map(shape.record(), recipe.as_ref(), *body));
    let mut remembered = Vec::new();
    for key in &p.faces {
        let task = p.task(key.clone(), Vec::new());
        let (panel, faces, made) = shape.panel_named(&names, &task).unwrap();
        let panel = std::sync::Arc::new(panel);
        let display = panel.display().map_err(|e| e.to_string());
        remember_panel(&shape, &given, &task, panel.clone(), display, faces, made.frame);
        remembered.push(panel);
    }
    let op = Operation::Generate {
        kept: Vec::new(),
        removed: Vec::new(),
        targets: vec![(EntityPath::root(o), GeneratorKind::Paneling(p.clone()))],
        scope: Scope::This,
    };
    let Ok(Prepared::Kernel(job, previewed)) = h.document().prepare(&op) else { panic!("which panels are equal, asked of the kernel") };
    let outputs = kernel::run(&job).unwrap();
    for k in 0..80 {
        let task = kernel::paneling::PanelTask { thickness: 1.0 + f64::from(k), ..p.task(p.faces[0].clone(), Vec::new()) };
        let empty = std::sync::Arc::new(kernel::Solid::empty());
        remember_panel(&shape, &given, &task, empty, Err(String::new()), None, DAffine3::IDENTITY);
    }
    let applied = h.document().commit(&op, outputs, previewed).expect("the second pass as the first");
    let made: Vec<_> =
        applied.document.generators()[0].outputs.iter().map(|o| applied.document.part(o.part).unwrap().shape().clone()).collect();
    assert!(made.iter().all(|m| remembered.iter().any(|r| std::sync::Arc::ptr_eq(r, m))), "a panel built again");
}

/// The path into the source of the generator of the module the model's occurrence `occurrence`
/// places: through its first occurrence's part, by its generated body (its root).
fn into_source(h: &History, occurrence: Id) -> EntityPath {
    let d = h.document();
    let module = d.resolve(&EntityPath::root(occurrence)).unwrap().component;
    let first = &d.module(module).unwrap().occurrences()[0];
    let p = d.part(first.component).unwrap();
    EntityPath::new(vec![occurrence], first.id).in_composition(vec![p.bodies[0].id])
}

#[test]
fn a_carcass_widened_moves_its_panels_with_it() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let p = open_carcass(&h, part);
    panel(&mut h, o, p).unwrap();
    // Stretched 100 wider across its middle: its source stretched, its faces kept.
    h.apply(Operation::Stretch {
        context: Vec::new(),
        occurrences: vec![o],
        frame: DAffine3::IDENTITY,
        axis: DVec3::X,
        cuts: vec![300.0],
        moves: vec![0.0, 100.0],
        scope: Scope::All,
        cutters: None,
    })
    .unwrap();
    let all = panels(&h, o);
    let left = at(&all, [0.0, 0.0, 0.0], [18.0, 400.0, 300.0]);
    let right = at(&all, [682.0, 0.0, 0.0], [700.0, 400.0, 300.0]);
    let bottom = at(&all, [18.0, 0.0, 0.0], [682.0, 400.0, 18.0]);
    let top = at(&all, [18.0, 0.0, 282.0], [682.0, 400.0, 300.0]);
    at(&all, [18.0, 382.0, 18.0], [682.0, 400.0, 282.0]);
    assert_eq!(left, right);
    assert_eq!(bottom, top);
}

#[test]
fn the_parts_of_a_paneling_are_numbered_in_order() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let base = crate::name_base(&h.document().component(part).unwrap().name).to_owned();
    let p = open_carcass(&h, part);
    panel(&mut h, o, p).unwrap();
    let d = h.document();
    let names: Vec<String> = d.generators()[0].outputs.iter().map(|x| d.component(x.part).unwrap().name.clone()).collect();
    // The sides share one part, the bottom and the top another: no number left out.
    let n = |k: u32| format!("{base}#{k}");
    assert_eq!(names, [n(1), n(1), n(2), n(2), n(3)]);
}

#[test]
fn a_panel_no_longer_equal_gets_a_part_of_its_own() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let p = open_carcass(&h, part);
    panel(&mut h, o, p).unwrap();
    let before = h.document().components.len();
    // The left side 100 higher: a block on the source's top, at its left.
    let target = into_source(&h, o);
    let primitive = Primitive::Box { origin: DVec3::new(0.0, 0.0, 300.0), size: DVec3::new(100.0, 400.0, 100.0) };
    h.apply(Operation::AddBody { target, primitive, placement: DAffine3::IDENTITY, sign: Sign::Positive, scope: Scope::All }).unwrap();
    let all = panels(&h, o);
    let left = at(&all, [0.0, 0.0, 0.0], [18.0, 400.0, 400.0]);
    let right = at(&all, [582.0, 0.0, 0.0], [600.0, 400.0, 300.0]);
    assert_ne!(left, right, "the sides differ: each its own part");
    // The top, shorter by the block, no longer the bottom's equal either.
    let bottom = at(&all, [18.0, 0.0, 0.0], [582.0, 400.0, 18.0]);
    let top = at(&all, [100.0, 0.0, 282.0], [582.0, 400.0, 300.0]);
    assert_ne!(bottom, top);
    assert_eq!(h.document().components.len(), before + 2);
    // Undone in one step: shared again.
    assert!(h.undo());
    let all = panels(&h, o);
    assert_eq!(at(&all, [0.0, 0.0, 0.0], [18.0, 400.0, 300.0]), at(&all, [582.0, 0.0, 0.0], [600.0, 400.0, 300.0]));
}

#[test]
fn equal_panels_apart_when_reuse_is_off() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let p = Paneling { reuse: false, ..open_carcass(&h, part) };
    panel(&mut h, o, p).unwrap();
    let all = panels(&h, o);
    let parts: std::collections::BTreeSet<Id> = all.iter().map(|(p, _)| *p).collect();
    assert_eq!(parts.len(), 5);
}

/// One face lined: the part itself becomes its panel, placed where it lies, in its own axes.
#[test]
fn one_face_lined_makes_the_part_its_panel() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let all = faces(&h, part);
    let p = Paneling { faces: vec![face(&all, DVec3::NEG_Z)], ..open_carcass(&h, part) };
    panel(&mut h, o, p).unwrap();
    let d = h.document();
    let placed = d.resolve(&EntityPath::root(o)).unwrap();
    assert_eq!(placed.component, part);
    let b = placed_box(d.part(part).unwrap().shape(), &placed.transform);
    assert!(near(b, [0.0, 0.0, 0.0], [600.0, 400.0, 18.0]), "{b:?}");
}

#[test]
fn a_paneling_with_no_face_is_refused() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let p = Paneling { faces: Vec::new(), ..open_carcass(&h, part) };
    assert!(matches!(panel(&mut h, o, p), Err(Error::Invalid(Refusal::BadGenerator))));
}

/// A paneling changed (« Modifier le panneautage »): a face added gets its panel, sharing the
/// part of the one it is equal to; a face taken out takes out its panel only, not the part it
/// shared.
#[test]
fn a_paneling_changed_adds_and_takes_out_its_panels() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let p = open_carcass(&h, part);
    let all_faces = faces(&h, part);
    panel(&mut h, o, p.clone()).unwrap();
    let generator = {
        let all = panels(&h, o);
        h.document().generator_of(all[0].0).unwrap().0.id
    };
    // The front added, last: between all four, the back's equal.
    let mut with_front = p.clone();
    with_front.faces.push(face(&all_faces, DVec3::NEG_Y));
    h.apply(Operation::SetGenerator { generator, kind: GeneratorKind::Paneling(with_front.clone()) }).unwrap();
    let all = panels(&h, o);
    assert_eq!(all.len(), 6);
    let back = at(&all, [18.0, 382.0, 18.0], [582.0, 400.0, 282.0]);
    let front = at(&all, [18.0, 0.0, 18.0], [582.0, 18.0, 282.0]);
    assert_eq!(front, back);
    // The top taken out: its occurrence goes, the bottom keeps the part they shared.
    let mut without_top = with_front.clone();
    without_top.faces.retain(|f| *f != face(&all_faces, DVec3::Z));
    h.apply(Operation::SetGenerator { generator, kind: GeneratorKind::Paneling(without_top) }).unwrap();
    let all = panels(&h, o);
    assert_eq!(all.len(), 5);
    let bottom = at(&all, [18.0, 0.0, 0.0], [582.0, 400.0, 18.0]);
    assert!(h.document().part(bottom).is_ok());
    assert!(all.iter().all(|(_, b)| !near(*b, [18.0, 0.0, 282.0], [582.0, 400.0, 300.0])));
}

/// A paneling saved and read back: its keys, its placements, the occurrences saying their key.
#[test]
fn a_paneling_is_read_back_as_saved() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let p = open_carcass(&h, part);
    panel(&mut h, o, p).unwrap();
    let d = Document::from_file(&h.document().to_file().unwrap()).unwrap();
    assert_eq!(d.generators(), h.document().generators());
    let module = |d: &Document| d.resolve(&EntityPath::root(o)).unwrap().component;
    assert_eq!(d.module(module(&d)).unwrap().occurrences(), h.document().module(module(h.document())).unwrap().occurrences());
}

/// What a stretch's preview draws of a carcass panelled: its source once, where it lies, the
/// stretch in its axes, and the five panels it reaches.
#[test]
fn a_stretch_reaching_panels_reaches_their_source_once() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let p = open_carcass(&h, part);
    panel(&mut h, o, p).unwrap();
    let d = h.document();
    let reached = d.sources_stretched(&[], &[o], &DAffine3::IDENTITY, DVec3::X, &[300.0], &[0.0, 100.0]).unwrap();
    assert_eq!(reached.len(), 1);
    let r = &reached[0];
    assert_eq!(r.made.len(), 5);
    assert!(r.to_world.abs_diff_eq(DAffine3::IDENTITY, 1e-9), "{:?}", r.to_world);
    assert!(r.stretch.axis().abs_diff_eq(DVec3::X, 1e-9) && (r.stretch.move_at(500.0) - 100.0).abs() < 1e-9);
    // Its bottom lowered 100: the module's origin, at the bottom, goes down with it, the
    // source's top stretched up 100 relative to it, drawn 100 lower — its top kept, its bottom
    // at -100.
    let reached = d.sources_stretched(&[], &[o], &DAffine3::IDENTITY, DVec3::Z, &[150.0], &[-100.0, 0.0]).unwrap();
    let r = &reached[0];
    let at = |z: f64| r.to_world.transform_point3(DVec3::new(0.0, 0.0, z) + DVec3::Z * r.stretch.move_at(z)).z;
    assert!((at(0.0) + 100.0).abs() < 1e-9 && (at(300.0) - 300.0).abs() < 1e-9, "{} {}", at(0.0), at(300.0));
}

/// A panel of a paneling panelled again (chained): its source the panel, still made by the first
/// paneling; the panels made have volume — their source's faces named alike in both passes of the
/// operation, the panel computed in the same job — (reported 2026-12-11: empty), and follow when
/// either paneling changes.
#[test]
fn a_panel_panelled_again_makes_panels_that_follow() {
    let mut h = History::new(Document::new());
    let (o, first, again) = panelled_again(&mut h);
    let second = |h: &History| {
        h.document().generators().iter().find(|g| matches!(&*g.source.bodies, [b] if g.source.def_of(b).is_generated())).unwrap().clone()
    };
    let volumes = |h: &History| -> Vec<f64> {
        let d = h.document();
        second(h).outputs.iter().map(|out| d.part(out.part).unwrap().shape().volume().unwrap_or(0.0)).collect()
    };
    // The side panel 18 × 400 × 300 less the top's 18 (flat joint): its edges 10 thick, 18 × 282.
    let v = volumes(&h);
    assert_eq!(v.len(), 2);
    assert!(v.iter().all(|v| *v > 1.0), "empty panels: {v:?}");
    // The second paneling changed: 20 thick, its panels twice as thick.
    let g2 = second(&h);
    h.apply(Operation::SetGenerator { generator: g2.id, kind: GeneratorKind::Paneling(Paneling { thickness: 20.0, ..again }) }).unwrap();
    let w = volumes(&h);
    assert!(w.iter().zip(&v).all(|(w, v)| (w / v - 2.0).abs() < 0.2), "{w:?} {v:?}");
    // The first changed: its side panel 36 thick, the panels lining its edges follow.
    let g1 = h.document().generators().iter().find(|g| g.id != g2.id).unwrap().id;
    h.apply(Operation::SetGenerator { generator: g1, kind: GeneratorKind::Paneling(Paneling { thickness: 36.0, ..first.clone() }) })
        .unwrap();
    let x = volumes(&h);
    assert!(x.iter().zip(&w).all(|(x, w)| (x / w - 2.0).abs() < 0.2), "{x:?} {w:?}");
    // Where the side panel lies, 36 thick inward from the carcass's left face (x 0 to 36), its
    // panels lie: the module standing for it moved with it.
    let d = h.document();
    let within = |path: EntityPath| {
        let x = d.resolve(&path).unwrap();
        placed_box(d.part(x.component).unwrap().shape(), &(d.transform_of(&path.occurrences).unwrap() * x.transform))
    };
    let m = d.resolve(&EntityPath::root(o)).unwrap().component;
    let holder = d.module(m).unwrap().occurrences().iter().find(|x| d.module(x.component).is_ok()).unwrap().clone();
    for x in d.module(holder.component).unwrap().occurrences() {
        let (lo, hi) = within(EntityPath::new(vec![o, holder.id], x.id));
        assert!(lo.x > -1e-6 && hi.x < 36.0 + 1e-6, "a panel of the side off it: {lo} {hi}");
    }
    // Outward now: the side panel from x -36 to 0, its panels with it.
    let first = Paneling { thickness: 36.0, outward: true, ..first };
    h.apply(Operation::SetGenerator { generator: g1, kind: GeneratorKind::Paneling(first) }).unwrap();
    let d = h.document();
    let within = |path: EntityPath| {
        let x = d.resolve(&path).unwrap();
        placed_box(d.part(x.component).unwrap().shape(), &(d.transform_of(&path.occurrences).unwrap() * x.transform))
    };
    for x in d.module(holder.component).unwrap().occurrences() {
        let (lo, hi) = within(EntityPath::new(vec![o, holder.id], x.id));
        assert!(lo.x > -36.0 - 1e-6 && hi.x < 1e-6, "a panel of the side off it: {lo} {hi}");
    }
    // The carcass stretched 100 higher: the side face's middle 50 up, the panel's axes with it;
    // the panels lining its edges with it, together from the floor to 400.
    h.apply(Operation::Stretch {
        context: Vec::new(),
        occurrences: vec![o],
        frame: DAffine3::IDENTITY,
        axis: DVec3::Z,
        cuts: vec![150.0],
        moves: vec![0.0, 100.0],
        scope: Scope::All,
        cutters: None,
    })
    .unwrap();
    let d = h.document();
    let within = |path: EntityPath| {
        let x = d.resolve(&path).unwrap();
        placed_box(d.part(x.component).unwrap().shape(), &(d.transform_of(&path.occurrences).unwrap() * x.transform))
    };
    let boxes: Vec<(DVec3, DVec3)> =
        d.module(holder.component).unwrap().occurrences().iter().map(|x| within(EntityPath::new(vec![o, holder.id], x.id))).collect();
    let low = boxes.iter().map(|b| b.0.z).fold(f64::MAX, f64::min);
    let high = boxes.iter().map(|b| b.1.z).fold(f64::MIN, f64::max);
    assert!(low.abs() < 1e-6 && (high - 400.0).abs() < 1e-6, "the side's panels off it: {boxes:?}");
}

/// A carcass panelled on its left side and its top, its side panel panelled again on two
/// opposite edges: its occurrence, the two panelings.
fn panelled_again(h: &mut History) -> (Id, Paneling, Paneling) {
    let o = carcass(h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let all = faces(h, part);
    let first = Paneling {
        faces: vec![face(&all, DVec3::NEG_X), face(&all, DVec3::Z)],
        thickness: THICKNESS,
        outward: false,
        joint: Joint::Flat,
        joints: Vec::new(),
        reuse: true,
        mirrored: true,
    };
    panel(h, o, first.clone()).unwrap();
    let d = h.document();
    let module = d.resolve(&EntityPath::root(o)).unwrap().component;
    let side = d.module(module).unwrap().occurrences()[0].clone();
    // Two opposite edges of the side panel (its normals ±Y in its own axes).
    let side_faces = faces(h, side.component);
    let again = Paneling {
        faces: vec![face(&side_faces, DVec3::Y), face(&side_faces, DVec3::NEG_Y)],
        thickness: 10.0,
        outward: false,
        joint: Joint::Flat,
        joints: Vec::new(),
        reuse: false,
        mirrored: true,
    };
    h.apply(Operation::Generate {
        kept: Vec::new(),
        removed: Vec::new(),
        targets: vec![(EntityPath::new(vec![o], side.id), GeneratorKind::Paneling(again.clone()))],
        scope: Scope::This,
    })
    .unwrap();
    (o, first, again)
}

/// The boxes, in the world, of the parts the module standing for the side panel of
/// [`panelled_again`] places.
fn side_panels(h: &History, o: Id) -> Vec<(DVec3, DVec3)> {
    let d = h.document();
    let m = d.resolve(&EntityPath::root(o)).unwrap().component;
    let holder = d.module(m).unwrap().occurrences().iter().find(|x| d.module(x.component).is_ok()).unwrap().clone();
    d.module(holder.component)
        .unwrap()
        .occurrences()
        .iter()
        .map(|x| {
            let path = EntityPath::new(vec![o, holder.id], x.id);
            let at = d.transform_of(&path.occurrences).unwrap() * x.transform;
            placed_box(d.part(x.component).unwrap().shape(), &at)
        })
        .collect()
}

/// A carcass whose side panel is panelled again, stretched from below: the module standing for
/// the side panel is not moved by the stretch, only with the side panel when its generator makes
/// it again — the panels lining its edges from -100 to 300, not twice lower (reported
/// 2026-12-12).
#[test]
fn a_panel_panelled_again_follows_a_stretch_once() {
    let mut h = History::new(Document::new());
    let (o, _, _) = panelled_again(&mut h);
    h.apply(Operation::Stretch {
        context: Vec::new(),
        occurrences: vec![o],
        frame: DAffine3::IDENTITY,
        axis: DVec3::NEG_Z,
        cuts: vec![-150.0],
        moves: vec![0.0, 100.0],
        scope: Scope::All,
        cutters: None,
    })
    .unwrap();
    let boxes = side_panels(&h, o);
    let low = boxes.iter().map(|b| b.0.z).fold(f64::MAX, f64::min);
    let high = boxes.iter().map(|b| b.1.z).fold(f64::MIN, f64::max);
    assert!((low + 100.0).abs() < 1e-6 && (high - 300.0).abs() < 1e-6, "the side's panels off it: {boxes:?}");
}

/// A panelled carcass lying above a stretch's cut is only moved: its panels with it, once —
/// their source unchanged, the module holding them carrying them.
#[test]
fn a_paneling_moved_whole_by_a_stretch_moves_once() {
    let mut h = History::new(Document::new());
    let (o, _, _) = panelled_again(&mut h);
    h.apply(Operation::Stretch {
        context: Vec::new(),
        occurrences: vec![o],
        frame: DAffine3::IDENTITY,
        axis: DVec3::Z,
        cuts: vec![-50.0],
        moves: vec![0.0, 100.0],
        scope: Scope::All,
        cutters: None,
    })
    .unwrap();
    let boxes = side_panels(&h, o);
    let low = boxes.iter().map(|b| b.0.z).fold(f64::MAX, f64::min);
    let high = boxes.iter().map(|b| b.1.z).fold(f64::MIN, f64::max);
    assert!((low - 100.0).abs() < 1e-6 && (high - 400.0).abs() < 1e-6, "the side's panels off it: {boxes:?}");
}

/// The carcass's two sides, equal, one part placed mirrored: its occurrence, the module's, the
/// generator.
fn two_sides(h: &mut History, extra: &[DVec3]) -> (Id, Id, Paneling) {
    let o = carcass(h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let all = faces(h, part);
    let faces = [DVec3::NEG_X, DVec3::X].iter().chain(extra).map(|n| face(&all, *n)).collect();
    let p = Paneling { faces, thickness: THICKNESS, outward: false, joint: Joint::Flat, joints: Vec::new(), reuse: true, mirrored: true };
    panel(h, o, p.clone()).unwrap();
    let module = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    (o, module, p)
}

/// « Rendre unique » on one of two equal panels sharing a part: separated, not detached — the
/// copy made for its key by the generator, which still remakes both (docs/model/generators.md).
#[test]
fn a_shared_panel_made_unique_keeps_its_generator() {
    let mut h = History::new(Document::new());
    let (_, module, p) = two_sides(&mut h, &[]);
    let occurrences = h.document().module(module).unwrap().occurrences().to_vec();
    assert_eq!(occurrences[0].component, occurrences[1].component, "one part, shared");
    h.apply(Operation::MakeUnique { context: module, occurrence: occurrences[1].id }).unwrap();
    let d = h.document();
    let copy = d.module(module).unwrap().occurrence(occurrences[1].id).unwrap().clone();
    assert_ne!(copy.component, occurrences[0].component);
    assert_eq!(copy.key, None);
    let g = d.generators()[0].clone();
    assert_eq!(g.outputs.iter().map(|o| o.part).collect::<Vec<_>>(), [occurrences[0].component, copy.component]);
    let made = |d: &Document, part: Id| d.part(part).unwrap().defs.iter().any(|x| x.is_generated());
    assert!(made(d, copy.component), "still made");
    // Thicker: both follow.
    let v = d.part(copy.component).unwrap().shape().volume().unwrap();
    h.apply(Operation::SetGenerator { generator: g.id, kind: GeneratorKind::Paneling(Paneling { thickness: 36.0, ..p }) }).unwrap();
    let d = h.document();
    for part in [occurrences[0].component, copy.component] {
        let w = d.part(part).unwrap().shape().volume().unwrap();
        assert!((w / v - 2.0).abs() < 1e-6, "{w} {v}");
    }
}

/// A part made shared by two equal panels, panelled again, then the two no longer equal (the top
/// laid between them, one shortened): the second paneling copied for the one that changed, each
/// side lined by panels of its own size (reported 2026-12-11: both by the last one's).
#[test]
fn a_shared_panel_panelled_again_splits_when_no_longer_equal() {
    let mut h = History::new(Document::new());
    let (o, module, p) = two_sides(&mut h, &[]);
    let side = h.document().module(module).unwrap().occurrences()[0].clone();
    let side_faces = faces(&h, side.component);
    let edges = Paneling {
        faces: vec![face(&side_faces, DVec3::Y), face(&side_faces, DVec3::NEG_Y)],
        thickness: 10.0,
        outward: false,
        joint: Joint::Flat,
        joints: Vec::new(),
        reuse: false,
        mirrored: true,
    };
    h.apply(Operation::Generate {
        kept: Vec::new(),
        removed: Vec::new(),
        targets: vec![(EntityPath::new(vec![o], side.id), GeneratorKind::Paneling(edges))],
        scope: Scope::All,
    })
    .unwrap();
    assert_eq!(h.document().generators().len(), 2);
    // Thicker, the sides still equal: the split tried undone, one second paneling, one module.
    let g1 = h.document().generators()[0].id;
    h.apply(Operation::SetGenerator { generator: g1, kind: GeneratorKind::Paneling(Paneling { thickness: 36.0, ..p.clone() }) }).unwrap();
    let d = h.document();
    assert_eq!(d.generators().len(), 2, "still one second paneling");
    let held: std::collections::BTreeSet<Id> = d.module(module).unwrap().occurrences().iter().map(|x| x.component).collect();
    assert_eq!(held.len(), 1, "one module for both sides: {held:?}");
    // The top between the sides, after the left one: the right one shortened by it.
    let g1 = h.document().generators()[0].clone();
    let carcass_faces: Vec<(FaceTag, DVec3)> = {
        let source = &g1.source;
        let tags = source_face_tags(source);
        let (mesh, records) = source.shape().panel_mesh().unwrap();
        (0..mesh.faces.len())
            .map(|f| {
                let ring = &mesh.faces[f];
                let n =
                    (0..ring.len()).map(|i| mesh.points[ring[i]].cross(mesh.points[ring[(i + 1) % ring.len()]])).sum::<DVec3>().normalize();
                (tags[records[f] as usize][0].clone(), n)
            })
            .collect()
    };
    let faces = vec![face(&carcass_faces, DVec3::NEG_X), face(&carcass_faces, DVec3::Z), face(&carcass_faces, DVec3::X)];
    h.apply(Operation::SetGenerator { generator: g1.id, kind: GeneratorKind::Paneling(Paneling { faces, thickness: 36.0, ..p }) }).unwrap();
    let d = h.document();
    assert_eq!(d.generators().len(), 3, "the second paneling copied for the side that changed");
    // Each side's edge panels, up to its top: the left's 300, the right's under the top, 264.
    let holders: Vec<Occurrence> =
        d.module(module).unwrap().occurrences().iter().filter(|x| d.module(x.component).is_ok()).cloned().collect();
    assert_eq!(holders.len(), 2);
    assert_ne!(holders[0].component, holders[1].component, "a module of its own for each side");
    let heights: Vec<f64> = holders
        .iter()
        .map(|x| {
            let t = d.transform_of(&[o, x.id]).unwrap();
            d.module(x.component)
                .unwrap()
                .occurrences()
                .iter()
                .map(|y| {
                    let (lo, hi) = placed_box(d.part(y.component).unwrap().shape(), &(t * y.transform));
                    let _ = lo;
                    hi.z
                })
                .fold(0.0, f64::max)
        })
        .collect();
    let mut heights = heights;
    heights.sort_by(f64::total_cmp);
    assert!((heights[0] - 264.0).abs() < 1e-6 && (heights[1] - 300.0).abs() < 1e-6, "the sides' edges: {heights:?}");
}

/// One of two equal panels sharing a part sliced alone (« Celui-ci »), then cut alone: the
/// generator made takes that panel's key along, its source still made by the paneling — as
/// « Rendre unique » separates it — and both follow it (reported 2026-12-12: the source frozen).
#[test]
fn a_shared_panel_sliced_alone_keeps_its_source_made() {
    for dropped in [vec![], vec![1]] {
        let mut h = History::new(Document::new());
        let (o, module, p) = two_sides(&mut h, &[]);
        let sides = h.document().module(module).unwrap().occurrences().to_vec();
        let shared = sides[0].component;
        let slice = Slice {
            frame: frame_across(DVec3::ZERO, DVec3::Z),
            cuts: vec![skraft_kernel::Bound::Extent { fraction: 0.5, offset: 0.0 }],
            dropped: dropped.clone(),
            reuse: false,
        };
        h.apply(Operation::Generate {
            kept: Vec::new(),
            removed: Vec::new(),
            targets: vec![(EntityPath::new(vec![o], sides[1].id), GeneratorKind::Slice(slice))],
            scope: Scope::This,
        })
        .unwrap();
        let d = h.document();
        let panels = d.generators()[0].clone();
        let sliced = d.generators()[1].clone();
        assert_eq!(d.module(module).unwrap().occurrence(sides[0].id).unwrap().component, shared, "the other side left");
        assert_eq!(panels.outputs.iter().map(|x| x.part).collect::<Vec<_>>(), [shared, sliced.id], "{dropped:?}: the key taken along");
        assert!(sliced.source.defs.iter().any(|x| x.is_generated()), "{dropped:?}: the source still made");
        // Thicker: the side left and the slices follow.
        let volumes = |d: &Document| -> Vec<f64> {
            [shared]
                .into_iter()
                .chain(sliced.outputs.iter().map(|x| x.part))
                .map(|x| d.part(x).unwrap().shape().volume().unwrap())
                .collect()
        };
        let before = volumes(d);
        h.apply(Operation::SetGenerator { generator: panels.id, kind: GeneratorKind::Paneling(Paneling { thickness: 36.0, ..p }) })
            .unwrap();
        for (w, v) in volumes(h.document()).iter().zip(&before) {
            assert!((w / v - 2.0).abs() < 1e-6, "{dropped:?}: {w} {v}");
        }
    }
}

/// A body added to one of two equal panels sharing a part, « Celui-ci »: its copy still made by
/// the paneling for its key, as « Rendre unique » separates it (`separate`), and both follow it.
#[test]
fn a_shared_panel_changed_alone_keeps_its_generator() {
    let mut h = History::new(Document::new());
    let (o, module, p) = two_sides(&mut h, &[]);
    let sides = h.document().module(module).unwrap().occurrences().to_vec();
    let shared = sides[0].component;
    let primitive = Primitive::Box { origin: DVec3::ZERO, size: DVec3::splat(5.0) };
    h.apply(Operation::AddBody {
        target: EntityPath::new(vec![o], sides[1].id),
        primitive,
        placement: DAffine3::IDENTITY,
        sign: Sign::Negative,
        scope: Scope::This,
    })
    .unwrap();
    let d = h.document();
    let copy = d.module(module).unwrap().occurrence(sides[1].id).unwrap().component;
    assert_ne!(copy, shared, "a copy of its own");
    let g = d.generators()[0].clone();
    assert_eq!(g.outputs.iter().map(|x| x.part).collect::<Vec<_>>(), [shared, copy], "the key taken along");
    assert!(d.part(copy).unwrap().defs.iter().any(|x| x.is_generated()), "still made");
    // Thicker: both sides follow.
    let v = [shared, copy].map(|x| d.part(x).unwrap().shape().volume().unwrap());
    h.apply(Operation::SetGenerator { generator: g.id, kind: GeneratorKind::Paneling(Paneling { thickness: 36.0, ..p }) }).unwrap();
    let d = h.document();
    let w = [shared, copy].map(|x| d.part(x).unwrap().shape().volume().unwrap());
    assert!((w[0] / v[0] - 2.0).abs() < 1e-6, "{w:?} {v:?}");
    assert!(w[1] > v[1] * 1.5, "the copy thicker too: {w:?} {v:?}");
}

/// A panelled carcass copied, one copy stretched under « Celle-ci »: its module made its own and
/// its panels with it — a generator of their own, its source stretched —, the other copy's
/// panels as they were (reported 2026-12-13: both stretched, the generator shared).
#[test]
fn a_paneling_copy_stretched_alone_gets_its_own_generator() {
    let mut h = History::new(Document::new());
    let o = carcass(&mut h);
    let part = h.document().resolve(&EntityPath::root(o)).unwrap().component;
    let p = open_carcass(&h, part);
    panel(&mut h, o, p).unwrap();
    let root = h.document().root();
    let t = DAffine3::from_translation(DVec3::Y * 1000.0);
    let o2 = h.apply(Operation::Duplicate { context: root, entities: vec![o], transform: t }).unwrap().created[0];
    let before = panels(&h, o2);
    h.apply(Operation::Stretch {
        context: Vec::new(),
        occurrences: vec![o],
        frame: DAffine3::IDENTITY,
        axis: DVec3::X,
        cuts: vec![300.0],
        moves: vec![0.0, 100.0],
        scope: Scope::This,
        cutters: None,
    })
    .unwrap();
    let wide = |boxes: &[(Id, (DVec3, DVec3))]| boxes.iter().map(|(_, b)| b.1.x).fold(f64::MIN, f64::max);
    assert!((wide(&panels(&h, o)) - 700.0).abs() < 1e-6, "{:?}", panels(&h, o));
    assert_eq!(panels(&h, o2), before, "the other copy's panels changed");
    let d = h.document();
    assert_eq!(d.generators().len(), 2);
    let module = |occ: Id| d.resolve(&EntityPath::root(occ)).unwrap().component;
    assert_ne!(module(o), module(o2));
    assert_ne!(d.module_generator(module(o)), d.module_generator(module(o2)));
}
