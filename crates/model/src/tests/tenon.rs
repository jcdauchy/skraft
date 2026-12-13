//! « Tenon et mortaise » (docs/tools/tenon-mortise.md): the tenons on the end of a rail, the
//! mortises they cut in the leg it touches, and the joint changed.

use std::f64::consts::PI;

use glam::{DAffine3, DVec2, DVec3};
use skraft_kernel::profile::Corner;

use crate::*;

const RAIL: DVec3 = DVec3::new(300.0, 60.0, 20.0);
const LEG: DVec3 = DVec3::new(40.0, 60.0, 700.0);
const RAIL_VOLUME: f64 = 300.0 * 60.0 * 20.0;
const LEG_VOLUME: f64 = 40.0 * 60.0 * 700.0;

fn part_at(h: &mut History, size: DVec3, placement: DAffine3) -> Id {
    let root = h.document().root();
    let primitive = Primitive::Box { origin: DVec3::ZERO, size };
    h.apply(Operation::AddPrimitive { context: root, primitive, placement, material: None }).unwrap().created[0]
}

/// A rail along X whose end `x = 300` lies on a face of a leg, both moved by `by`: occurrences.
pub(super) fn rail_and_leg(h: &mut History, by: DAffine3) -> (Id, Id) {
    let rail = part_at(h, RAIL, by);
    let leg = part_at(h, LEG, by * DAffine3::from_translation(DVec3::new(300.0, 0.0, -340.0)));
    (rail, leg)
}

/// A tenon 40 × 8 × 25 on the rail's end.
pub(super) fn spec() -> TenonSpec {
    TenonSpec { offset: 6.0, thickness: 8.0, length: 25.0, shoulder1: 10.0, shoulder2: 10.0, gap: 2.0, ..TenonSpec::default() }
}

pub(super) fn both(rail: Id, leg: Id) -> TenonTarget {
    TenonTarget::Both { tenon: vec![rail], mortise: vec![leg] }
}

fn tenon(h: &mut History, rail: Id, leg: Id, spec: TenonSpec) -> Result<Outcome> {
    h.apply(Operation::TenonMortise { target: both(rail, leg), spec })
}

fn volume(h: &History, occurrence: Id) -> f64 {
    let doc = h.document();
    let part = doc.resolve(&EntityPath::root(occurrence)).unwrap().component;
    doc.part(part).unwrap().shape().volume().unwrap()
}

/// How many bodies of each sign the part of `occurrence` has, and its definitions.
fn bodies(h: &History, occurrence: Id) -> (usize, usize, usize) {
    let doc = h.document();
    let part = doc.resolve(&EntityPath::root(occurrence)).unwrap().component;
    let p = doc.part(part).unwrap();
    (p.positives().count(), p.negatives().count(), p.defs.len())
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3, "{a} against {b}");
}

fn refused(r: Result<Outcome>, why: TenonFault) {
    match r {
        Err(Error::Invalid(w)) => assert_eq!(w, Refusal::Tenon(why)),
        other => panic!("expected {why:?}, got {other:?}"),
    }
}

#[test]
fn a_tenon_and_its_mortise_are_one_step() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    let steps = h.journal().count();
    let o = tenon(&mut h, rail, leg, spec()).unwrap();
    assert_eq!(o.imprinted, (1, 1));
    assert_eq!(h.journal().count(), steps + 1);
    close(volume(&h, rail), RAIL_VOLUME + 40.0 * 8.0 * 25.0);
    close(volume(&h, leg), LEG_VOLUME - 40.0 * 8.0 * 27.0);
    assert_eq!(bodies(&h, rail).0, 2);
    assert_eq!(bodies(&h, leg).1, 1);
    assert!(h.document().link_status().off.is_empty());
    h.undo();
    close(volume(&h, rail), RAIL_VOLUME);
    close(volume(&h, leg), LEG_VOLUME);
}

#[test]
fn the_parts_turned_have_the_same_joint() {
    let mut h = History::default();
    let by = DAffine3::from_translation(DVec3::new(50.0, -20.0, 5.0)) * DAffine3::from_rotation_z(0.7) * DAffine3::from_rotation_x(1.1);
    let (rail, leg) = rail_and_leg(&mut h, by);
    tenon(&mut h, rail, leg, spec()).unwrap();
    close(volume(&h, rail), RAIL_VOLUME + 40.0 * 8.0 * 25.0);
    close(volume(&h, leg), LEG_VOLUME - 40.0 * 8.0 * 27.0);
}

#[test]
fn the_joint_is_changed_in_place() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    tenon(&mut h, rail, leg, spec()).unwrap();
    let there = h.document().tenon_joint(&both(rail, leg)).unwrap();
    assert_eq!(there.current, Some(spec()));
    close(there.face.width, 60.0);
    close(there.face.thickness, 20.0);

    let changed = TenonSpec { length: 30.0, clearance: 0.5, gap: 3.0, ..spec() };
    tenon(&mut h, rail, leg, changed).unwrap();
    close(volume(&h, rail), RAIL_VOLUME + 40.0 * 8.0 * 30.0);
    close(volume(&h, leg), LEG_VOLUME - 41.0 * 9.0 * 33.0);
    assert_eq!(bodies(&h, rail), (2, 0, 2), "the old tenon gone, not added to");
    assert_eq!(bodies(&h, leg).1, 1);
    assert_eq!(h.document().tenon_joint(&both(rail, leg)).unwrap().current, Some(changed));

    // Two tenons side by side, then one again.
    let two = TenonSpec { count: 2, spacing: 10.0, ..changed };
    tenon(&mut h, rail, leg, two).unwrap();
    close(volume(&h, rail), RAIL_VOLUME + 2.0 * 15.0 * 8.0 * 30.0);
    close(volume(&h, leg), LEG_VOLUME - 2.0 * 16.0 * 9.0 * 33.0);
    assert_eq!(bodies(&h, rail).0, 3);
    tenon(&mut h, rail, leg, changed).unwrap();
    close(volume(&h, leg), LEG_VOLUME - 41.0 * 9.0 * 33.0);
    assert_eq!(bodies(&h, rail), (2, 0, 2));
}

#[test]
fn a_tenon_flush_with_the_reference_face_is_found_again() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    let flush = TenonSpec { offset: 0.0, shoulder1: 0.0, ..spec() };
    tenon(&mut h, rail, leg, flush).unwrap();
    close(volume(&h, rail), RAIL_VOLUME + 50.0 * 8.0 * 25.0);
    let there = h.document().tenon_joint(&both(rail, leg)).unwrap();
    close(there.face.width, 60.0);
    close(there.face.thickness, 20.0);
    assert_eq!(there.current, Some(flush));
}

#[test]
fn a_third_of_the_thickness_is_centred() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    tenon(&mut h, rail, leg, TenonSpec { third: true, ..spec() }).unwrap();
    close(volume(&h, rail), RAIL_VOLUME + 40.0 * (20.0 / 3.0) * 25.0);
}

#[test]
fn a_round_tenon_has_half_circle_sides() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    tenon(&mut h, rail, leg, TenonSpec { shape: TenonShape::Round, gap: 0.0, ..spec() }).unwrap();
    let section = 32.0 * 8.0 + PI * 16.0;
    close(volume(&h, rail), RAIL_VOLUME + section * 25.0);
    close(volume(&h, leg), LEG_VOLUME - section * 25.0);
    // Its mortise wider by the clearance all round.
    tenon(&mut h, rail, leg, TenonSpec { shape: TenonShape::Round, gap: 0.0, clearance: 0.5, ..spec() }).unwrap();
    close(volume(&h, leg), LEG_VOLUME - (32.0 * 9.0 + PI * 4.5 * 4.5) * 25.0);
}

#[test]
fn copies_placed_alike_get_their_mortise() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    let root = h.document().root();
    let apart = DAffine3::from_translation(DVec3::new(0.0, 500.0, 0.0));
    let copies = h.apply(Operation::Duplicate { context: root, entities: vec![rail, leg], transform: apart }).unwrap().created;
    let o = tenon(&mut h, rail, leg, spec()).unwrap();
    assert_eq!(o.imprinted, (1, 2), "one machining of the leg, a link per pair");
    close(volume(&h, copies[1]), LEG_VOLUME - 40.0 * 8.0 * 27.0);
    assert!(!h.document().tenon_joint(&both(rail, leg)).unwrap().lonely);
}

#[test]
fn what_cannot_be_a_tenon_is_refused() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    let far = part_at(&mut h, LEG, DAffine3::from_translation(DVec3::new(900.0, 0.0, 0.0)));
    // 600 mm past the rail's end.
    let apart = Apart { microns: 600_000, unit: LengthUnit::Millimeter, decimals: 1 };
    refused(tenon(&mut h, rail, far, spec()), TenonFault::NoContact(Some(apart)));
    refused(tenon(&mut h, rail, rail, spec()), TenonFault::SamePart);
    refused(tenon(&mut h, rail, leg, TenonSpec { thickness: 15.0, ..spec() }), TenonFault::Thickness);
    refused(tenon(&mut h, rail, leg, TenonSpec { shoulder1: 55.0, ..spec() }), TenonFault::Width);
    refused(tenon(&mut h, rail, leg, TenonSpec { length: 0.0, ..spec() }), TenonFault::Size);
    refused(tenon(&mut h, rail, leg, TenonSpec { count: 0, ..spec() }), TenonFault::Count);
    let thin = TenonSpec { shape: TenonShape::Round, count: 4, spacing: 8.0, ..spec() };
    refused(tenon(&mut h, rail, leg, thin), TenonFault::Round);
    close(volume(&h, rail), RAIL_VOLUME);
}

#[test]
fn the_joint_stays_through_the_file() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    tenon(&mut h, rail, leg, spec()).unwrap();
    let read = Document::from_json(&h.document().to_json().unwrap()).unwrap();
    assert_eq!(read.tenon_joint(&both(rail, leg)).unwrap().current, Some(spec()));
}

/// The end `x = 300` of the rail, at its middle.
const END: DVec3 = DVec3::new(300.0, 30.0, 10.0);

fn make(h: &mut History, target: &TenonTarget, spec: TenonSpec) -> Result<Outcome> {
    h.apply(Operation::TenonMortise { target: target.clone(), spec })
}

#[test]
fn a_tenon_alone_is_made_and_changed() {
    let mut h = History::default();
    let rail = part_at(&mut h, RAIL, DAffine3::IDENTITY);
    let target = TenonTarget::Tenon { part: vec![rail], at: END };
    make(&mut h, &target, spec()).unwrap();
    close(volume(&h, rail), RAIL_VOLUME + 40.0 * 8.0 * 25.0);
    // Found again by the same point, on the shoulder.
    assert_eq!(h.document().tenon_joint(&target).unwrap().current, Some(spec()));
    make(&mut h, &target, TenonSpec { length: 40.0, ..spec() }).unwrap();
    close(volume(&h, rail), RAIL_VOLUME + 40.0 * 8.0 * 40.0);
    assert_eq!(bodies(&h, rail), (2, 0, 2));
}

#[test]
fn a_mortise_alone_is_measured_from_the_corner_clicked() {
    let mut h = History::default();
    let leg = part_at(&mut h, LEG, DAffine3::IDENTITY);
    // The face x = 0 of the leg, near its corner (y = 0, z = 0): long side up Z.
    let target = TenonTarget::Mortise { part: vec![leg], at: DVec3::new(0.0, 5.0, 20.0) };
    let spec = TenonSpec { offset: 10.0, thickness: 8.0, shoulder1: 50.0, run: 40.0, length: 20.0, ..spec() };
    make(&mut h, &target, spec).unwrap();
    close(volume(&h, leg), LEG_VOLUME - 8.0 * 40.0 * 20.0);
    let part = h.document().resolve(&EntityPath::root(leg)).unwrap().component;
    let (low, high) = h
        .document()
        .part(part)
        .unwrap()
        .negatives()
        .next()
        .map(|b| {
            let (lo, hi) = h.document().part(part).unwrap().solid_of(b).vertex_bounds().unwrap();
            let (a, c) = (b.placement.transform_point3(lo), b.placement.transform_point3(hi));
            (a.min(c), a.max(c))
        })
        .unwrap();
    assert!(low.abs_diff_eq(DVec3::new(0.0, 10.0, 50.0), 1e-6), "{low}");
    assert!(high.abs_diff_eq(DVec3::new(20.0, 18.0, 90.0), 1e-6), "{high}");
    // A click inside the mortise changes it.
    let inside = TenonTarget::Mortise { part: vec![leg], at: DVec3::new(20.0, 14.0, 70.0) };
    assert_eq!(h.document().tenon_joint(&inside).unwrap().current, Some(spec));
    make(&mut h, &inside, TenonSpec { length: 25.0, ..spec }).unwrap();
    close(volume(&h, leg), LEG_VOLUME - 8.0 * 40.0 * 25.0);
}

#[test]
fn a_haunched_tenon_stands_out_over_its_shoulders() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    let haunched = TenonSpec { haunch1: 8.0, haunch2: 5.0, gap: 0.0, ..spec() };
    tenon(&mut h, rail, leg, haunched).unwrap();
    let section = 40.0 * 25.0 + 10.0 * 8.0 + 10.0 * 5.0;
    close(volume(&h, rail), RAIL_VOLUME + section * 8.0);
    close(volume(&h, leg), LEG_VOLUME - section * 8.0);
    // With clearance, the mortise is wider all round.
    tenon(&mut h, rail, leg, TenonSpec { clearance: 0.5, ..haunched }).unwrap();
    assert!(volume(&h, leg) < LEG_VOLUME - section * 9.0 + 1.0, "{}", LEG_VOLUME - volume(&h, leg));
    // One haunch only, two tenons: the haunch on the first.
    let two = TenonSpec { haunch1: 8.0, count: 2, spacing: 10.0, gap: 0.0, ..spec() };
    tenon(&mut h, rail, leg, two).unwrap();
    close(volume(&h, rail), RAIL_VOLUME + (2.0 * 15.0 * 25.0 + 10.0 * 8.0) * 8.0);
}

#[test]
fn an_end_cut_aslant_takes_a_tenon_along_its_sides() {
    let mut h = History::default();
    let root = h.document().root();
    // A rail whose end runs from (300, 0) to (330, 60): aslant across its width.
    let corner = |x: f64, y: f64| Corner::new(DVec2::new(x, y));
    let profile = vec![corner(0.0, 0.0), corner(300.0, 0.0), corner(330.0, 60.0), corner(0.0, 60.0)];
    let primitive = Primitive::Prism { origin: DVec3::ZERO, profile, height: 20.0 };
    let rail =
        h.apply(Operation::AddPrimitive { context: root, primitive, placement: DAffine3::IDENTITY, material: None }).unwrap().created[0];
    let target = TenonTarget::Tenon { part: vec![rail], at: DVec3::new(315.0, 30.0, 10.0) };
    let joint = h.document().tenon_joint(&target).unwrap();
    assert!(joint.square && joint.is_aslant());
    // Along the sides, the dimensions are the wood's: 60 across, not the face's 67.
    close(joint.frame(TenonDirection::Along).unwrap().width, 60.0);
    close(joint.frame(TenonDirection::Square).unwrap().width, (30.0_f64 * 30.0 + 60.0 * 60.0).sqrt());
    let along = TenonSpec { direction: TenonDirection::Along, ..spec() };
    let before = volume(&h, rail);
    make(&mut h, &target, along).unwrap();
    // Its section across the sides, its length square to the end.
    let cos = 2.0 / 5.0_f64.sqrt();
    close(volume(&h, rail) - before, 40.0 * 8.0 * 25.0 / cos);
    // Its far end has not slid off the rail's axis: its sides run along X.
    let part = h.document().resolve(&EntityPath::root(rail)).unwrap().component;
    let (_, high) = h.document().part(part).unwrap().shape().vertex_bounds().unwrap();
    assert!(high.y <= 60.0 + 1e-6, "{high}");
    // Changed, then square to the end.
    make(&mut h, &target, TenonSpec { length: 30.0, ..along }).unwrap();
    close(volume(&h, rail) - before, 40.0 * 8.0 * 30.0 / cos);
    make(&mut h, &target, spec()).unwrap();
    let width = (30.0_f64 * 30.0 + 60.0 * 60.0).sqrt();
    close(volume(&h, rail) - before, (width - 20.0) * 8.0 * 25.0);
    // A square end has no slope: the same settings give a square tenon.
    let mut h = History::default();
    let square = part_at(&mut h, RAIL, DAffine3::IDENTITY);
    make(&mut h, &TenonTarget::Tenon { part: vec![square], at: END }, along).unwrap();
    close(volume(&h, square), RAIL_VOLUME + 40.0 * 8.0 * 25.0);
}

/// A rail along X cut at its end by a plane aslant both ways through (300, 30, 10), and a leg
/// against that plane: `(rail, leg, the plane's normal)`.
fn compound(h: &mut History) -> (Id, Id, DVec3) {
    let turn = DAffine3::from_rotation_z(0.35) * DAffine3::from_rotation_y(-0.45);
    let plane = DAffine3::from_translation(DVec3::new(300.0, 30.0, 10.0)) * turn;
    let rail = part_at(h, DVec3::new(360.0, 60.0, 20.0), DAffine3::IDENTITY);
    let cut = Primitive::Box { origin: DVec3::new(0.0, -200.0, -200.0), size: DVec3::new(200.0, 400.0, 400.0) };
    let target = EntityPath::root(rail);
    h.apply(Operation::AddBody { target, primitive: cut, placement: plane, sign: Sign::Negative, scope: Scope::All }).unwrap();
    let leg = part_at(h, DVec3::new(60.0, 200.0, 200.0), plane * DAffine3::from_translation(DVec3::new(0.0, -100.0, -100.0)));
    (rail, leg, turn.transform_vector3(DVec3::X))
}

#[test]
fn an_end_aslant_both_ways_takes_a_tenon_along_its_sides() {
    let mut h = History::default();
    let (rail, leg, n) = compound(&mut h);
    let target = both(rail, leg);
    let joint = h.document().tenon_joint(&target).unwrap();
    assert!(!joint.square, "a parallelogram");
    let face = joint.frame(TenonDirection::Along).unwrap();
    close(face.width, 60.0);
    close(face.thickness, 20.0);
    assert_eq!(joint.frame(TenonDirection::Square), Err(TenonFault::EndNotRectangular));
    let (rail_volume, leg_volume) = (volume(&h, rail), volume(&h, leg));
    let along = TenonSpec { direction: TenonDirection::Along, gap: 0.0, ..spec() };
    make(&mut h, &target, along).unwrap();
    let tenon = 40.0 * 8.0 * 25.0 / n.x;
    close(volume(&h, rail) - rail_volume, tenon);
    close(leg_volume - volume(&h, leg), tenon);
    assert_eq!(h.document().tenon_joint(&target).unwrap().current, Some(along));
    // Changed: longer, with a gap and clearance; then haunched; then taken away.
    let changed = TenonSpec { length: 30.0, gap: 2.0, clearance: 0.3, ..along };
    make(&mut h, &target, changed).unwrap();
    close(volume(&h, rail) - rail_volume, 40.0 * 8.0 * 30.0 / n.x);
    assert!(leg_volume - volume(&h, leg) > 40.0 * 8.0 * 30.0 / n.x);
    let haunched = TenonSpec { haunch1: 8.0, haunch2: 6.0, ..along };
    make(&mut h, &target, haunched).unwrap();
    close(volume(&h, rail) - rail_volume, (40.0 * 25.0 + 10.0 * 8.0 + 10.0 * 6.0) * 8.0 / n.x);
    h.apply(Operation::RemoveTenon { target }).unwrap();
    close(volume(&h, rail), rail_volume);
    close(volume(&h, leg), leg_volume);
}

#[test]
fn a_joint_is_taken_away() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    tenon(&mut h, rail, leg, spec()).unwrap();
    h.apply(Operation::RemoveTenon { target: both(rail, leg) }).unwrap();
    close(volume(&h, rail), RAIL_VOLUME);
    close(volume(&h, leg), LEG_VOLUME);
    assert_eq!(bodies(&h, rail), (1, 0, 1));
    assert_eq!(bodies(&h, leg), (1, 0, 1));
    assert!(h.document().module(h.document().root()).unwrap().links().is_empty());
    refused(h.apply(Operation::RemoveTenon { target: both(rail, leg) }), TenonFault::Nothing);
    // From the tenon alone too, the mortise it cut going with it.
    tenon(&mut h, rail, leg, spec()).unwrap();
    h.apply(Operation::RemoveTenon { target: TenonTarget::Tenon { part: vec![rail], at: END } }).unwrap();
    close(volume(&h, rail), RAIL_VOLUME);
    close(volume(&h, leg), LEG_VOLUME);
}

#[test]
fn the_other_part_of_a_click_is_found() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    let other = part_at(&mut h, LEG, DAffine3::from_translation(DVec3::new(-40.0, 0.0, -340.0)));
    let doc = h.document();
    assert_eq!(doc.tenon_partner(&[rail], DVec3::new(280.0, 30.0, 20.0)), Some(vec![leg]));
    assert_eq!(doc.tenon_partner(&[rail], DVec3::new(20.0, 30.0, 20.0)), Some(vec![other]));
}

#[test]
fn a_tenon_goes_from_an_end_something_else_stands_past() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    // A lug past the rail's end, beside the leg.
    let primitive = Primitive::Box { origin: DVec3::new(290.0, -10.0, 0.0), size: DVec3::new(20.0, 10.0, 20.0) };
    let target = EntityPath::root(rail);
    h.apply(Operation::AddBody { target, primitive, placement: DAffine3::IDENTITY, sign: Sign::Positive, scope: Scope::All }).unwrap();
    let before = volume(&h, rail);
    let there = h.document().tenon_joint(&both(rail, leg)).unwrap();
    close(there.face.width, 60.0);
    tenon(&mut h, rail, leg, spec()).unwrap();
    close(volume(&h, rail) - before, 40.0 * 8.0 * 25.0);
}

/// A box added to the part of `occurrence`, in its axes.
pub(super) fn add(h: &mut History, occurrence: Id, origin: DVec3, size: DVec3) {
    let primitive = Primitive::Box { origin, size };
    let target = EntityPath::root(occurrence);
    h.apply(Operation::AddBody { target, primitive, placement: DAffine3::IDENTITY, sign: Sign::Positive, scope: Scope::All }).unwrap();
}

/// Reliefs that leave neither face of the rail and leg contact at the edge of its part: a
/// tongue standing out of the leg's face well below the rail, a lug past the rail's end.
fn relieve(h: &mut History, rail: Id, leg: Id) {
    add(h, leg, DVec3::new(-10.0, 25.0, 0.0), DVec3::new(10.0, 10.0, 200.0));
    add(h, rail, DVec3::new(290.0, -10.0, 0.0), DVec3::new(20.0, 10.0, 20.0));
}

#[test]
fn a_joint_behind_reliefs_is_changed_and_taken_away() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    relieve(&mut h, rail, leg);
    let (before_rail, before_leg) = (volume(&h, rail), volume(&h, leg));
    tenon(&mut h, rail, leg, spec()).unwrap();
    close(volume(&h, leg) - before_leg, -40.0 * 8.0 * 27.0);
    let longer = TenonSpec { length: 30.0, ..spec() };
    tenon(&mut h, rail, leg, longer).unwrap();
    close(volume(&h, rail) - before_rail, 40.0 * 8.0 * 30.0);
    close(volume(&h, leg) - before_leg, -40.0 * 8.0 * 32.0);
    h.apply(Operation::RemoveTenon { target: both(rail, leg) }).unwrap();
    close(volume(&h, rail), before_rail);
    close(volume(&h, leg), before_leg);
}

#[test]
fn a_tenon_and_a_mortise_alone_go_on_faces_behind_reliefs() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    relieve(&mut h, rail, leg);
    let (before_rail, before_leg) = (volume(&h, rail), volume(&h, leg));
    let end = TenonTarget::Tenon { part: vec![rail], at: DVec3::new(300.0, 30.0, 10.0) };
    make(&mut h, &end, spec()).unwrap();
    close(volume(&h, rail) - before_rail, 40.0 * 8.0 * 25.0);
    // The leg's face, clear of its tongue.
    let face = TenonTarget::Mortise { part: vec![leg], at: DVec3::new(300.0, 5.0, 100.0) };
    let thin = TenonSpec { shoulder1: 2.0, shoulder2: 2.0, ..spec() };
    make(&mut h, &face, thin).unwrap();
    assert!(volume(&h, leg) < before_leg - 1000.0);
}

/// A lug in the plane of the rail's end, apart from it: what the end measures is the end.
#[test]
fn a_joint_is_measured_on_its_own_face_when_another_lies_in_its_plane() {
    let mut h = History::default();
    let (rail, leg) = rail_and_leg(&mut h, DAffine3::IDENTITY);
    add(&mut h, rail, DVec3::new(250.0, -30.0, 0.0), DVec3::new(10.0, 30.0, 20.0));
    add(&mut h, rail, DVec3::new(260.0, -30.0, 0.0), DVec3::new(40.0, 10.0, 20.0));
    tenon(&mut h, rail, leg, spec()).unwrap();
    close(h.document().tenon_joint(&both(rail, leg)).unwrap().face.width, 60.0);
}
