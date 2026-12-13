//! Every operation passes the same checks on a sample of its own (docs/tests.md#samples):
//! applied, it changes the document; the operation and the document come back equal from their
//! JSON and their file; undo and redo bring back the states and revisions on both sides.
//!
//! The variants waiting for their sample are listed in `unsampled.txt`, a list that only goes
//! down: a variant sampled must leave it, a new variant needs a sample — or to be added to the
//! list, in the diff.

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::{DAffine3, DVec2, DVec3};

use crate::*;

use super::support::*;

/// A sample: builds its document in `h`, returns the operation to check on it.
type Sample = fn(&mut History) -> Operation;

fn moved(x: f64, y: f64, z: f64) -> DAffine3 {
    DAffine3::from_translation(DVec3::new(x, y, z))
}

/// A board, 100 × 50 × 18, at the root.
fn board(h: &mut History) -> Id {
    add(h, Primitive::Box { origin: DVec3::ZERO, size: DVec3::new(100.0, 50.0, 18.0) })
}

/// A board and a pin through it, at the root.
fn board_and_pin(h: &mut History) -> (Id, Id) {
    let a = board(h);
    let b = add(h, Primitive::Cylinder { origin: DVec3::new(50.0, 25.0, -5.0), radius: 4.0, height: 30.0 });
    (a, b)
}

fn part_of(h: &History, occurrence: Id) -> Id {
    occ(h.document(), &EntityPath::root(occurrence)).component
}

/// The samples: one per variant of `Operation` sampled so far, its variant read from its JSON.
fn samples() -> Vec<Sample> {
    vec![
        |h| Operation::AddPrimitive {
            context: h.document().root(),
            primitive: Primitive::Box { origin: DVec3::ZERO, size: DVec3::new(100.0, 50.0, 18.0) },
            placement: moved(0.0, 0.0, 10.0),
            material: None,
        },
        |h| Operation::DrawPrimitive {
            context: h.document().root(),
            primitive: Primitive::Cylinder { origin: DVec3::ZERO, radius: 10.0, height: 40.0 },
            placement: DAffine3::IDENTITY,
            material: None,
        },
        |h| {
            let a = board(h);
            Operation::ChangeAxes { component: part_of(h, a), axes: DAffine3::from_rotation_z(std::f64::consts::FRAC_PI_2) }
        },
        |h| {
            let a = board(h);
            Operation::Transform { context: h.document().root(), entities: vec![a], transform: moved(0.0, 200.0, 0.0) }
        },
        |h| {
            let a = board(h);
            Operation::Duplicate { context: h.document().root(), entities: vec![a], transform: moved(0.0, 200.0, 0.0) }
        },
        |h| {
            let a = board(h);
            Operation::Array { context: h.document().root(), entities: vec![a], step: moved(0.0, 100.0, 0.0), count: 3 }
        },
        |h| {
            let a = board(h);
            let placements = vec![moved(0.0, 100.0, 0.0), moved(0.0, 200.0, 0.0)];
            Operation::Copies { context: h.document().root(), entities: vec![a], moved: moved(0.0, 50.0, 0.0), placements }
        },
        |h| {
            let (a, _) = board_and_pin(h);
            Operation::Delete { context: h.document().root(), entities: vec![a] }
        },
        |h| {
            let a = board(h);
            Operation::RenameOccurrence { context: h.document().root(), occurrence: a, name: "Côté gauche".into() }
        },
        |h| {
            let a = board(h);
            Operation::RenameComponent { component: part_of(h, a), name: "Côté".into() }
        },
        |h| {
            let (a, b) = board_and_pin(h);
            Operation::Group { context: h.document().root(), entities: vec![a, b], name: Some("Tiroir".into()) }
        },
        |h| {
            let root = h.document().root();
            let (a, b) = board_and_pin(h);
            let drawer = h.apply(Operation::Group { context: root, entities: vec![a, b], name: None }).unwrap().created[0];
            Operation::Ungroup { context: root, occurrence: drawer }
        },
        |h| {
            let root = h.document().root();
            let a = board(h);
            h.apply(Operation::Duplicate { context: root, entities: vec![a], transform: moved(0.0, 200.0, 0.0) }).unwrap();
            Operation::MakeUnique { context: root, occurrence: a }
        },
        |h| {
            let a = board(h);
            Operation::PlaceOccurrence { context: h.document().root(), component: part_of(h, a), transform: moved(300.0, 0.0, 0.0) }
        },
        |h| {
            let (a, b) = board_and_pin(h);
            Operation::ReplaceOccurrences { context: h.document().root(), entities: vec![b], component: part_of(h, a) }
        },
        |h| {
            let (a, _) = board_and_pin(h);
            Operation::DeleteComponent { component: part_of(h, a) }
        },
        |h| {
            let root = h.document().root();
            let (a, _) = board_and_pin(h);
            h.apply(Operation::Delete { context: root, entities: vec![a] }).unwrap();
            Operation::PurgeUnused
        },
        |h| {
            let (a, b) = board_and_pin(h);
            Operation::boolean(EntityPath::root(a), EntityPath::root(b), Boolean::Difference, Scope::All)
        },
        // The bodies of a part (docs/model/bodies.md).
        |h| {
            let a = board(h);
            Operation::AddBody {
                target: EntityPath::root(a),
                primitive: Primitive::Cylinder { origin: DVec3::new(50.0, 25.0, -5.0), radius: 4.0, height: 30.0 },
                placement: DAffine3::IDENTITY,
                sign: Sign::Negative,
                scope: Scope::All,
            }
        },
        |h| {
            let (target, _, _, drill) = drilled(h);
            Operation::DeleteBodies { target, bodies: vec![drill], scope: Scope::All }
        },
        |h| {
            let (from, _, _, drill) = drilled(h);
            Operation::MoveBodies { from, bodies: vec![drill], to: BodiesTo::NewPart(vec![]), copy: false, scope: Scope::All }
        },
        |h| {
            let (a, b) = board_and_pin(h);
            Operation::MoveParts { from: vec![], occurrences: vec![b], to: EntityPath::root(a), copy: false }
        },
        |h| {
            let root = h.document().root();
            let (a, b) = board_and_pin(h);
            let group = h.apply(Operation::Group { context: root, entities: vec![b], name: None }).unwrap().created[0];
            Operation::MoveOccurrences { from: vec![], occurrences: vec![a], to: vec![group], copy: false }
        },
        |h| {
            let (target, _, _, drill) = drilled(h);
            let copy = h
                .apply(Operation::DuplicateBodies {
                    target: target.clone(),
                    bodies: vec![drill],
                    transform: moved(40.0, 0.0, 0.0),
                    scope: Scope::All,
                })
                .unwrap()
                .bodies[0];
            Operation::MakeBodiesUnique { target, bodies: vec![copy], scope: Scope::All }
        },
        |h| {
            let (target, _, blank, drill) = drilled(h);
            Operation::GroupBodies { target, bodies: vec![blank, drill], scope: Scope::All }
        },
        |h| {
            let (target, group) = grouped(h);
            Operation::UngroupBodies { target, bodies: vec![group], scope: Scope::All }
        },
        |h| {
            let (target, _, blank, drill) = drilled(h);
            let node = h.apply(round(target.clone(), vec![blank, drill], 3.0)).unwrap().bodies[0];
            Operation::DissolveNode { target, body: node, scope: Scope::All }
        },
        |h| {
            let (target, group) = grouped(h);
            Operation::FlattenBodies { target, bodies: vec![group], scope: Scope::All }
        },
        |h| {
            let (target, ..) = drilled(h);
            Operation::FlattenPart { target, scope: Scope::All }
        },
        |h| {
            let (target, _, _, drill) = drilled(h);
            Operation::SetSign { target, bodies: vec![drill], sign: Sign::Positive, scope: Scope::All }
        },
        |h| {
            let (target, _, _, drill) = drilled(h);
            Operation::TransformBodies { target, bodies: vec![drill], transform: moved(40.0, 0.0, 0.0), scope: Scope::All }
        },
        |h| {
            let (target, _, _, drill) = drilled(h);
            Operation::DuplicateBodies { target, bodies: vec![drill], transform: moved(40.0, 0.0, 0.0), scope: Scope::All }
        },
        |h| {
            let (target, _, _, drill) = drilled(h);
            Operation::ArrayBodies { target, bodies: vec![drill], step: moved(40.0, 0.0, 0.0), count: 3, scope: Scope::All }
        },
        |h| {
            let (target, _, _, drill) = drilled(h);
            let placements = vec![moved(40.0, 0.0, 0.0), moved(80.0, 0.0, 0.0)];
            Operation::CopyBodies { target, bodies: vec![drill], moved: DAffine3::IDENTITY, placements, scope: Scope::All }
        },
        |h| {
            let (_, part, _, drill) = drilled(h);
            let def = h.document().part(part).unwrap().body(drill).unwrap().def;
            Operation::RenameBodyDef { part, def, name: "Trou de tourillon".into() }
        },
        |h| {
            let (_, part, _, drill) = drilled(h);
            Operation::RenameBody { part, body: drill, name: "Haut".into() }
        },
        // Rounds and chamfers (docs/tools/rounds.md).
        |h| {
            let (target, _, blank, drill) = drilled(h);
            round(target, vec![blank, drill], 3.0)
        },
        |h| {
            let (target, _, blank, drill) = drilled(h);
            let node = h.apply(round(target.clone(), vec![blank, drill], 3.0)).unwrap().bodies[0];
            Operation::SetBlend { target, body: node, blend: kernel::names::Blend::Round, size: 5.0, picks: vec![], scope: Scope::All }
        },
        // Tapers (docs/tools/taper.md).
        |h| {
            let (target, _, blank, drill) = drilled(h);
            taper(target, vec![blank, drill], 3.0)
        },
        |h| {
            let (target, _, blank, drill) = drilled(h);
            let node = h.apply(taper(target.clone(), vec![blank, drill], 3.0)).unwrap().bodies[0];
            Operation::SetTaper { target, body: node, angle: 5.0, pull: None, picks: vec![], scope: Scope::All }
        },
        // A component's behaviour and source, the document's settings.
        |h| {
            let a = board(h);
            Operation::SetBehavior { component: part_of(h, a), behavior: Behavior { no_stretch: StretchMask(1), ..Default::default() } }
        },
        |h| {
            let a = board(h);
            Operation::SetSource { component: part_of(h, a), source: Source::Bought }
        },
        |h| {
            let a = board(h);
            Operation::SetSymmetric { component: part_of(h, a), symmetric: true }
        },
        |h| {
            let mut settings = h.document().settings().clone();
            settings.display.grid = !settings.display.grid;
            Operation::SetSettings(settings)
        },
        // The catalog of materials (docs/render/look.md).
        |_| Operation::AddMaterial { name: "Chêne".into(), color: [180, 140, 90], kind: Some(MaterialKind::Solid), spec: None },
        |h| Operation::SetMaterialKind { material: oak(h), kind: MaterialKind::Sheet, defaults: None },
        |h| Operation::SetCutting {
            material: oak(h),
            dim: StdDim::Thickness(18.0),
            settings: Some(crate::cutting::CuttingSettings { spacing: 4.0, ..Default::default() }),
        },
        |h| Operation::SetMaterialRates {
            material: oak(h),
            rates: Rates {
                prices: Rated { default: Some(Price { amount: 1200.0, per: Per::M3 }), by_std: Vec::new() },
                densities: Rated { default: Some(Density { value: 700.0, mass: MassUnit::Kg, per: Per::M3 }), by_std: Vec::new() },
            },
        },
        |h| Operation::SetMaterialSpec {
            material: oak(h),
            spec: TypeSpec::Material(MaterialSpec::Solid {
                thicknesses: vec![27.0, 18.0],
                allowances: Allowance3 { length: 50.0, width: 5.0, thickness: 5.0 },
                directed: true,
            }),
        },
        |h| Operation::EditMaterial { material: oak(h), name: "Chêne blanc".into(), color: [200, 170, 120] },
        |h| Operation::SetMaterialNotes {
            material: oak(h),
            description: "Chêne blanc d'Amérique, quartier".into(),
            url: "https://example.com/chene-blanc".into(),
        },
        |h| Operation::SetComponentNotes {
            component: {
                let a = board(h);
                part_of(h, a)
            },
            description: "Bibliothèque du salon".into(),
            url: "https://example.com/plans".into(),
        },
        |h| Operation::SetCoat { material: material(h, "Teinte noyer", None), blend: BlendMode::Tint, intensity: 0.4 },
        |h| {
            let stain = material(h, "Teinte noyer", None);
            let varnish = material(h, "Vernis ambré", Some(MaterialKind::Coat));
            let sequence = material(h, "Noyer verni", Some(MaterialKind::Sequence));
            Operation::SetCoats { material: sequence, coats: vec![stain, varnish] }
        },
        |h| {
            let (a, oak) = (board(h), oak(h));
            paint(h, a, oak);
            Operation::DeleteMaterial { material: oak }
        },
        |h| {
            oak(h);
            Operation::PurgeMaterials
        },
        |h| {
            let image = Asset::new([&b"\x89PNG\r\n\x1a\n"[..], &[1; 64]].concat()).unwrap();
            let texture = Texture { image: image.id(), size: [600.0, 300.0], rotation: 0.0 };
            Operation::SetTexture { material: oak(h), texture: Some(texture), image: Some(image), color: Some([10, 20, 30]) }
        },
        |_| {
            let mut other = History::new(Document::new());
            oak(&mut other);
            Operation::ImportMaterials { fragment: Arc::new(other.document().clone()) }
        },
        // Properties (docs/model/properties.md).
        |h| {
            let a = board(h);
            h.apply(Operation::SetPropDef { key: "user.densite".into(), def: Some(PropDef::new(ValueKind::Real)) }).unwrap();
            let props = [("user.densite".to_owned(), Some(Value::Real(0.7)))].into();
            Operation::SetProps { target: PropTarget::Component(part_of(h, a)), props }
        },
        |_| Operation::SetPropDef { key: "user.densite".into(), def: Some(PropDef::new(ValueKind::Real)) },
        // Painting, hiding.
        |h| {
            let (a, oak) = (board(h), oak(h));
            Operation::PaintParts { targets: vec![EntityPath::root(a)], layer: Family::Material, material: Some(oak), scope: Scope::All }
        },
        |h| {
            let (a, oak) = (board(h), oak(h));
            Operation::PaintPart { part: part_of(h, a), layer: Family::Material, material: Some(oak) }
        },
        |h| {
            let (a, stain) = (board(h), material(h, "Teinte noyer", None));
            Operation::PaintFaces { part: part_of(h, a), faces: vec![2], layer: Family::Finish, material: Some(stain) }
        },
        |h| {
            let a = board(h);
            Operation::SetHidden { context: h.document().root(), entities: vec![a], hidden: true }
        },
        |h| {
            let root = h.document().root();
            let a = board(h);
            h.apply(Operation::SetHidden { context: root, entities: vec![a], hidden: true }).unwrap();
            Operation::ShowAll
        },
        // A tenon and its mortise (docs/tools/tenon-mortise.md).
        |h| {
            let (rail, leg) = super::tenon::rail_and_leg(h, DAffine3::IDENTITY);
            Operation::TenonMortise { target: super::tenon::both(rail, leg), spec: super::tenon::spec() }
        },
        |h| {
            let (rail, leg) = super::tenon::rail_and_leg(h, DAffine3::IDENTITY);
            let target = super::tenon::both(rail, leg);
            h.apply(Operation::TenonMortise { target: target.clone(), spec: super::tenon::spec() }).unwrap();
            Operation::RemoveTenon { target }
        },
        // Dowels between two parts (docs/tools/loose-tenons.md).
        |h| {
            let (rail, leg) = super::tenon::rail_and_leg(h, DAffine3::IDENTITY);
            Operation::Loose { first: vec![rail], second: vec![leg], spec: super::loose::spec() }
        },
        |h| {
            let (rail, leg) = super::tenon::rail_and_leg(h, DAffine3::IDENTITY);
            h.apply(Operation::Loose { first: vec![rail], second: vec![leg], spec: super::loose::spec() }).unwrap();
            Operation::RemoveLoose { first: vec![rail], second: vec![leg] }
        },
        // A tongue and groove (docs/tools/tongue-groove.md).
        |h| {
            let (a, b) = super::groove::boards(h);
            Operation::Groove { groove: vec![a], tongue: vec![b], spec: GrooveSpec::default() }
        },
        |h| {
            let (a, b) = super::groove::boards(h);
            h.apply(Operation::Groove { groove: vec![a], tongue: vec![b], spec: GrooveSpec::default() }).unwrap();
            Operation::RemoveGroove { groove: vec![a], tongue: vec![b] }
        },
        // A peg through a tenon and its mortise (docs/tools/peg.md).
        |h| {
            let (at, into) = super::peg::pegged(h);
            Operation::Peg { at, into, spec: PegSpec::default() }
        },
        |h| {
            let (at, into) = super::peg::pegged(h);
            let o = h.apply(Operation::Peg { at, into, spec: PegSpec::default() }).unwrap();
            Operation::RemovePeg { peg: o.created }
        },
        // Links (docs/decisions/0055-linked-bodies-through-imprints.md): a rail's tenon imprinted
        // in a leg, or the links of a table whose first rail moved.
        |h| {
            let (rail, leg) = super::links::rail_and_leg(h);
            let pairs = vec![ImprintPair { source: vec![rail], receiver: vec![leg] }];
            Operation::Imprint { context: h.document().root(), pairs, around: 0.0, deep: 0.0 }
        },
        |h| {
            let (rail, leg) = super::links::rail_and_leg(h);
            let body = super::links::link(h, rail, leg);
            Operation::SetClearance { part: part_of(h, leg), body, around: 0.2, deep: 1.0 }
        },
        |h| {
            let mut table = super::links::turned_table();
            table.shift(&[0], DVec3::Z * 10.0);
            let sources = table.sources(&[1, 2, 3]);
            *h = table.h;
            Operation::ReseatSources { sources }
        },
        |h| {
            let mut table = super::links::turned_table();
            table.shift(&[0], DVec3::Z * 10.0);
            let sources = table.sources(&[0]);
            *h = table.h;
            Operation::SeparateReceivers { sources }
        },
        |h| {
            let mut table = super::links::turned_table();
            table.shift(&[0], DVec3::Y * -200.0);
            table.shift(&[0], DVec3::new(0.0, 200.0, 7.0));
            let source = table.source(0);
            *h = table.h;
            Operation::BringLinkedBody { source }
        },
        |h| {
            let (rail, leg) = super::links::rail_and_leg(h);
            let body = super::links::link(h, rail, leg);
            Operation::Unlink { part: part_of(h, leg), bodies: vec![body] }
        },
        |h| {
            let root = h.document().root();
            let (rail, leg) = super::links::rail_and_leg(h);
            let body = super::links::link(h, rail, leg);
            h.apply(Operation::Delete { context: root, entities: vec![rail] }).unwrap();
            Operation::RemoveLinked { bodies: vec![(part_of(h, leg), body)] }
        },
        // Generators (docs/decisions/0078-generators-parts-made-from-a-source.md): a board sliced
        // in halves, or one of its halves detached.
        |h| {
            let a = board(h);
            let slice = Slice {
                frame: frame_across(DVec3::ZERO, DVec3::X),
                cuts: vec![kernel::Bound::Extent { fraction: 0.5, offset: 0.0 }],
                dropped: vec![],
                reuse: true,
            };
            Operation::Generate {
                kept: Vec::new(),
                removed: Vec::new(),
                targets: vec![(EntityPath::root(a), GeneratorKind::Slice(slice))],
                scope: Scope::This,
            }
        },
        |h| {
            let a = board(h);
            let slice =
                Slice { frame: frame_across(DVec3::ZERO, DVec3::X), cuts: vec![kernel::Bound::At(40.0)], dropped: vec![], reuse: false };
            h.apply(Operation::Generate {
                kept: Vec::new(),
                removed: Vec::new(),
                targets: vec![(EntityPath::root(a), GeneratorKind::Slice(slice))],
                scope: Scope::This,
            })
            .unwrap();
            let half = h.document().generators()[0].outputs[0].part;
            Operation::Detach { parts: vec![half] }
        },
        |h| {
            let a = board(h);
            let slice =
                Slice { frame: frame_across(DVec3::ZERO, DVec3::X), cuts: vec![kernel::Bound::At(40.0)], dropped: vec![], reuse: false };
            h.apply(Operation::Generate {
                kept: Vec::new(),
                removed: Vec::new(),
                targets: vec![(EntityPath::root(a), GeneratorKind::Slice(slice.clone()))],
                scope: Scope::This,
            })
            .unwrap();
            let g = h.document().generators()[0].id;
            Operation::SetGenerator { generator: g, kind: GeneratorKind::Slice(Slice { cuts: vec![kernel::Bound::At(60.0)], ..slice }) }
        },
        // Stretching (docs/tools/stretch.md) and profiles (docs/tools/prism.md).
        |h| {
            let a = board(h);
            Operation::Stretch {
                context: vec![],
                occurrences: vec![a],
                frame: DAffine3::IDENTITY,
                axis: DVec3::X,
                cuts: vec![50.0],
                moves: vec![0.0, 20.0],
                scope: Scope::All,
                cutters: None,
            }
        },
        |h| {
            let (target, _, blank, _) = drilled(h);
            Operation::StretchBodies {
                target,
                bodies: vec![blank],
                frame: DAffine3::IDENTITY,
                axis: DVec3::X,
                cuts: vec![100.0],
                moves: vec![0.0, 20.0],
                scope: Scope::All,
            }
        },
        |h| {
            let (target, part, _, drill) = drilled(h);
            let p = h.document().part(part).unwrap();
            let mut profile = p.profile_of(p.body(drill).unwrap()).cloned().unwrap();
            profile.profile = kernel::profile::with_radius(&profile.profile, 6.0).unwrap();
            Operation::SetProfile { target, body: drill, profile, scope: Scope::All }
        },
        // Guides (docs/tools/tape-measure.md).
        |h| Operation::AddGuide { component: h.document().root(), shape: GuideShape::Line { origin: DVec3::ZERO, dir: DVec3::X } },
        // Fragments placed (docs/tools/copy-paste.md, docs/io/step-import.md): the fragment
        // travels in the operation, so its JSON carries a document.
        |h| {
            let mut other = History::new(Document::new());
            board(&mut other);
            Operation::Insert {
                context: h.document().root(),
                fragment: Arc::new(other.document().clone()),
                transform: moved(0.0, 200.0, 0.0),
            }
        },
        |h| {
            let a = board(h);
            let fragment = Arc::new(h.document().entities_fragment(&[], &[a]).unwrap());
            Operation::Paste { context: h.document().root(), fragment, transform: moved(0.0, 200.0, 0.0), reuse: true }
        },
        |h| {
            let (target, _, _, drill) = drilled(h);
            let fragment = Arc::new(h.document().bodies_fragment(&target, &[drill]).unwrap());
            Operation::PasteBodies { target, fragment, transform: moved(40.0, 0.0, 0.0), scope: Scope::All }
        },
        |h| {
            let (a, b) = board_and_pin(h);
            let fragment = Arc::new(h.document().entities_fragment(&[], &[b]).unwrap());
            Operation::PasteParts { target: EntityPath::root(a), fragment, transform: DAffine3::IDENTITY, scope: Scope::All }
        },
        |h| {
            let (target, _, _, drill) = drilled(h);
            let fragment = Arc::new(h.document().bodies_fragment(&target, &[drill]).unwrap());
            Operation::PasteAsPart { context: h.document().root(), fragment, transform: moved(0.0, 100.0, 0.0) }
        },
        // Operations at a path (docs/tools/selection.md), several in one step.
        |h| {
            let root = h.document().root();
            let (a, b) = board_and_pin(h);
            let g = h.apply(Operation::Group { context: root, entities: vec![a, b], name: None }).unwrap().created[0];
            let op = Operation::Transform { context: Id(0), entities: vec![a], transform: moved(0.0, 0.0, 50.0) };
            Operation::At { parent: vec![g], unique: false, op: Box::new(op) }
        },
        |h| {
            let root = h.document().root();
            let (a, b) = board_and_pin(h);
            Operation::Batch(vec![
                Operation::Transform { context: root, entities: vec![a], transform: moved(0.0, 0.0, 50.0) },
                Operation::RenameOccurrence { context: root, occurrence: b, name: "Tourillon".into() },
            ])
        },
        // The drawing (docs/ui/drawing.md): presentations and their sheets.
        |_| Operation::AddPresentation { name: Some("Atelier".into()), paper: Some(Paper::A4) },
        |h| Operation::AddPresentationFrom { template: template(h), name: Some("Copie".into()) },
        |h| {
            let presentation = presentation(h);
            Operation::SetPresentation { presentation, name: "Client".into(), projection: Projection::ThirdAngle }
        },
        |h| Operation::DeletePresentation { presentation: presentation(h) },
        |_| Operation::SetDimText { size: 5.0 },
        |h| {
            presentation(h);
            let last = h.apply(Operation::AddPresentation { name: None, paper: None }).unwrap().presentation.unwrap();
            Operation::MovePresentation { presentation: last, index: 0 }
        },
        |_| Operation::AddSheet { presentation: None, name: Some("Plan".into()), paper: Paper::A3 },
        |h| Operation::SetSheet { sheet: d::sheet(h), name: "Plan".into(), paper: Paper::A2, grid: 5.0, border: None },
        |h| Operation::DeleteSheet { sheet: d::sheet(h) },
        |h| {
            d::sheet(h);
            Operation::MoveSheet { sheet: d::sheet(h), presentation: None, index: 0 }
        },
        |h| {
            let sheet = d::sheet(h);
            let presentation = h.document().drawing().presentation_of(sheet).unwrap().id;
            Operation::CopySheet { sheet, presentation, index: 1 }
        },
        |h| Operation::AddSheetFrom { template: template(h), sheet: None, presentation: None, name: None },
        // Their elements.
        |h| Operation::AddElement { to: Container::Sheet(d::sheet(h)), element: d::rect() },
        |h| {
            let element = rect_on_sheet(h).1;
            Operation::SetElement { element, kind: ElementKind::Rect { min: DVec2::ZERO, max: DVec2::new(20.0, 10.0) } }
        },
        |h| Operation::DeleteElements { elements: vec![rect_on_sheet(h).1] },
        |h| Operation::SetElementState { elements: vec![rect_on_sheet(h).1], hidden: Some(true), locked: None },
        |h| {
            let (sheet, _) = rect_on_sheet(h);
            let top = d::add(h, sheet, d::rect()).unwrap();
            Operation::MoveElement { element: top, index: 0 }
        },
        |h| {
            let (sheet, element) = rect_on_sheet(h);
            let fragment = Arc::new(h.document().elements_fragment(Container::Sheet(sheet), &[element]).unwrap());
            let to = Container::Sheet(d::sheet_of(h, None, Paper::A4));
            Operation::PasteElements { fragment, to, offset: DVec2::new(5.0, -5.0), linked: true }
        },
        |h| {
            let (_, element) = rect_on_sheet(h);
            let to = d::sheet_of(h, None, Paper::A4);
            Operation::MoveElements { elements: vec![element], to, offset: DVec2::ZERO, copy: false }
        },
        // Compositions and their occurrences (decision 0049).
        |h| Operation::GroupElements { elements: vec![rect_on_sheet(h).1], name: Some("Cartouche".into()) },
        |h| Operation::UngroupOccurrence { occurrence: cartouche(h).2 },
        |h| {
            let (sheet, composition, _) = cartouche(h);
            let copy = d::add(h, sheet, d::occurrence(composition, Place::free(DVec2::new(50.0, 50.0)))).unwrap();
            Operation::MakeOccurrenceUnique { occurrence: copy }
        },
        |h| Operation::RenameComposition { composition: cartouche(h).1, name: "Cartouche client".into() },
        |h| Operation::DeleteComposition { composition: cartouche(h).1 },
        |h| {
            let (_, _, occurrence) = cartouche(h);
            h.apply(Operation::DeleteElements { elements: vec![occurrence] }).unwrap();
            Operation::PurgeCompositions
        },
        |h| {
            let on = FieldOn::Presentation(presentation(h));
            Operation::SetField { on, key: "user.client".into(), value: Some(Value::Text("Durand".into())) }
        },
    ]
}

use super::drawing as d;

/// A presentation with one sheet; its id.
fn presentation(h: &mut History) -> Id {
    let sheet = d::sheet(h);
    h.document().drawing().presentation_of(sheet).unwrap().id
}

/// A rectangle on a new sheet: the sheet and the rectangle.
fn rect_on_sheet(h: &mut History) -> (Id, Id) {
    let sheet = d::sheet(h);
    (sheet, d::add(h, sheet, d::rect()).unwrap())
}

/// A composition « Cartouche » holding a rectangle, its one occurrence on a new sheet: the sheet,
/// the composition, the occurrence.
fn cartouche(h: &mut History) -> (Id, Id, Id) {
    let sheet = d::sheet(h);
    let (composition, occurrence) = d::composition_with(h, sheet, d::rect(), "Cartouche");
    (sheet, composition, occurrence)
}

/// A template made of this document's presentation, a cartouche on its sheet.
fn template(h: &mut History) -> Arc<Document> {
    cartouche(h);
    let presentation = h.document().drawing().presentations[0].id;
    Arc::new(h.document().template_of(presentation).unwrap())
}

/// A round of `size` on the front top edge of [`drilled`]'s board.
fn round(target: EntityPath, bodies: Vec<Id>, size: f64) -> Operation {
    let blend = kernel::names::Blend::Round;
    Operation::Blend { target, bodies, blend, size, picks: vec![DVec3::new(100.0, 0.0, 18.0)], scope: Scope::All }
}

/// A taper of `angle` degrees of [`drilled`]'s board's front, its top fixed.
fn taper(target: EntityPath, bodies: Vec<Id>, angle: f64) -> Operation {
    let picks = vec![DVec3::new(100.0, 25.0, 18.0), DVec3::new(100.0, 0.0, 9.0)];
    Operation::Taper { target, bodies, angle, pull: DVec3::NEG_Z, picks, scope: Scope::All }
}

/// A new item of the catalog.
fn material(h: &mut History, name: &str, kind: Option<MaterialKind>) -> Id {
    h.apply(Operation::AddMaterial { name: name.into(), color: [120, 80, 40], kind, spec: None }).unwrap().material.unwrap()
}

/// Solid oak, new in the catalog.
fn oak(h: &mut History) -> Id {
    material(h, "Chêne", Some(MaterialKind::Solid))
}

/// The occurrence `a` painted with `material`.
fn paint(h: &mut History, a: Id, material: Id) {
    let op =
        Operation::PaintParts { targets: vec![EntityPath::root(a)], layer: Family::Material, material: Some(material), scope: Scope::All };
    h.apply(op).unwrap();
}

/// A board, 200 × 50 × 18, drilled near its end, at the root: its path, its part, its blank and
/// its drill.
fn drilled(h: &mut History) -> (EntityPath, Id, Id, Id) {
    let (target, part, drill) = super::machinings::drilled_board(h);
    let blank = h.document().part(part).unwrap().positives().next().unwrap().id;
    (target, part, blank, drill)
}

/// [`drilled`]'s blank and drill grouped: the part's path and the composition.
fn grouped(h: &mut History) -> (EntityPath, Id) {
    let (target, _, blank, drill) = drilled(h);
    let group = Operation::GroupBodies { target: target.clone(), bodies: vec![blank, drill], scope: Scope::All };
    (target, h.apply(group).unwrap().bodies[0])
}

/// An operation's variant, as its JSON names it.
fn variant(op: &Operation) -> String {
    match serde_json::to_value(op).unwrap() {
        serde_json::Value::String(name) => name,
        serde_json::Value::Object(map) if map.len() == 1 => map.keys().next().unwrap().clone(),
        other => panic!("not an externally tagged variant: {other}"),
    }
}

/// The variants of `Operation`, read from its source.
fn variants() -> Vec<String> {
    let source = include_str!("../ops/operation.rs");
    let body = source.split("pub enum Operation {").nth(1).expect("the enum").split("\n}").next().unwrap();
    body.lines()
        .filter_map(|l| l.strip_prefix("    "))
        .filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase()))
        .map(|l| l.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap().to_owned())
        .collect()
}

/// The variants of `unsampled.txt` (one per line, `#` comments).
fn unsampled() -> Vec<String> {
    include_str!("unsampled.txt")
        .lines()
        .map(|l| l.split('#').next().unwrap_or_default().trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect()
}

/// The checks on one sample; what failed, if anything.
fn check(sample: Sample) -> std::result::Result<String, String> {
    let mut h = History::new(Document::new());
    let op = sample(&mut h);
    let name = variant(&op);
    let fail = |what: String| Err(format!("{name}: {what}"));
    let (before, before_rev) = (h.document().clone(), h.revision());

    // Its JSON (the journal's) gives it back.
    let json = serde_json::to_string(&op).unwrap();
    match serde_json::from_str::<Operation>(&json) {
        Ok(back) if back == op => {}
        Ok(back) => return fail(format!("its JSON gives back another operation: {back:?}")),
        Err(e) => return fail(format!("its JSON does not read back: {e}")),
    }

    // Applied, it changes the document.
    if let Err(e) = h.apply(op) {
        return fail(format!("refused: {e:?}"));
    }
    let (after, after_rev) = (h.document().clone(), h.revision());
    if after == before {
        return fail("applied, the document is unchanged: the sample shows nothing".into());
    }

    // The document comes back equal from its file, the same bytes each time.
    let file = match after.to_file() {
        Ok(file) => file,
        Err(e) => return fail(format!("the document does not save: {e:?}")),
    };
    match Document::from_file(&file) {
        Ok(back) if back == after => {}
        Ok(_) => return fail("the document read back from its file differs".into()),
        Err(e) => return fail(format!("its file does not read back: {e:?}")),
    }
    if after.to_file().unwrap() != file {
        return fail("saved twice, the document gives other bytes".into());
    }

    // Undo and redo bring back both states and their revisions.
    if !h.undo() || *h.document() != before || h.revision() != before_rev {
        return fail("undo does not bring back the state before".into());
    }
    if !h.redo() || *h.document() != after || h.revision() != after_rev {
        return fail("redo does not bring back the state after".into());
    }
    Ok(name)
}

#[test]
fn every_operation_passes_the_checks_on_its_sample() {
    let all = variants();
    assert!(all.len() > 50 && all.contains(&"PurgeUnused".to_owned()), "the enum's variants read: {all:?}");
    let waiting = unsampled();
    let mut problems = Vec::new();
    let mut sampled = BTreeSet::new();
    for (i, sample) in samples().into_iter().enumerate() {
        // A sample whose building panics is told by its rank, the others still checked.
        let Ok(checked) = std::panic::catch_unwind(|| check(sample)) else {
            problems.push(format!("the sample #{i} of samples() panicked (see above)"));
            continue;
        };
        match checked {
            Ok(name) if !sampled.insert(name.clone()) => problems.push(format!("{name}: two samples")),
            Ok(_) => {}
            Err(problem) => {
                // Still counted as sampled: it is the check that failed.
                sampled.insert(problem.split(':').next().unwrap().to_owned());
                problems.push(problem);
            }
        }
    }
    for name in &waiting {
        if !all.contains(name) {
            problems.push(format!("unsampled.txt: {name} is no variant of Operation"));
        } else if sampled.contains(name) {
            problems.push(format!("unsampled.txt: {name} has its sample now: take it off the list"));
        }
    }
    for name in &all {
        if !sampled.contains(name) && !waiting.contains(name) {
            problems.push(format!("{name}: no sample — write one in samples(), or add it to unsampled.txt"));
        }
    }
    assert!(problems.is_empty(), "{}\n(docs/tests.md#samples)", problems.join("\n"));
}
