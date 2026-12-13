//! « Faux tenons » (docs/tools/loose-tenons.md): dowels, dominos and biscuits between two parts.

use std::f64::consts::PI;

use glam::{DAffine3, DVec3};

use crate::*;

/// Two dowels 8 × 40, half in each, 10 from the ends of a contact 60 long.
pub(super) fn spec() -> LooseSpec {
    LooseSpec { margin: 10.0, gap: 1.0, ..LooseSpec::default() }
}

fn volume(h: &History, occurrence: Id) -> f64 {
    let doc = h.document();
    let part = doc.resolve(&EntityPath::root(occurrence)).unwrap().component;
    doc.part(part).unwrap().shape().volume().unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 0.5, "{a} against {b}");
}

fn joined(h: &mut History, rail: Id, leg: Id, spec: LooseSpec) -> Result<Outcome> {
    h.apply(Operation::Loose { first: vec![rail], second: vec![leg], spec })
}

/// A rail 300 × 60 × 20 against a leg 40 × 60 × 700 (60 × 20 of contact).
fn parts(h: &mut History) -> (Id, Id, f64, f64) {
    let (rail, leg) = super::tenon::rail_and_leg(h, DAffine3::IDENTITY);
    let volumes = (volume(h, rail), volume(h, leg));
    (rail, leg, volumes.0, volumes.1)
}

#[test]
fn dowels_go_half_in_each_part() {
    let mut h = History::default();
    let (rail, leg, rail_volume, leg_volume) = parts(&mut h);
    let there = h.document().loose_joint(&[rail], &[leg]).unwrap();
    assert!((there.contact.length - 60.0).abs() < 1e-6 && (there.contact.width - 20.0).abs() < 1e-6);
    let o = joined(&mut h, rail, leg, spec()).unwrap();
    assert_eq!(o.created.len(), 2);
    let hole = PI * 16.0 * 21.0;
    close(rail_volume - volume(&h, rail), 2.0 * hole);
    close(leg_volume - volume(&h, leg), 2.0 * hole);
    close(volume(&h, o.created[0]), PI * 16.0 * 40.0);
    // One bought part for both.
    let doc = h.document();
    let component = |id| doc.resolve(&EntityPath::root(id)).unwrap().component;
    assert_eq!(component(o.created[0]), component(o.created[1]));
    assert_eq!(doc.component(component(o.created[0])).unwrap().source, Source::Bought);
    assert_eq!(doc.loose_joint(&[rail], &[leg]).unwrap().current, Some(spec()));
    // Changed: three of them, none left over.
    let three = LooseSpec { count: 3, ..spec() };
    let o = joined(&mut h, rail, leg, three).unwrap();
    assert_eq!(o.created.len(), 3);
    close(rail_volume - volume(&h, rail), 3.0 * hole);
    h.apply(Operation::RemoveLoose { first: vec![rail], second: vec![leg] }).unwrap();
    close(volume(&h, rail), rail_volume);
    close(volume(&h, leg), leg_volume);
    let root = h.document().root();
    assert_eq!(h.document().module(root).unwrap().occurrences().len(), 2);
}

#[test]
fn a_domino_and_a_biscuit_have_their_own_housings() {
    let mut h = History::default();
    let (rail, leg, rail_volume, leg_volume) = parts(&mut h);
    let domino = LooseSpec { kind: LooseKind::Domino, count: 1, thickness: 8.0, width: 22.0, length: 40.0, ..spec() };
    let o = joined(&mut h, rail, leg, domino).unwrap();
    let section = 14.0 * 8.0 + PI * 16.0;
    close(rail_volume - volume(&h, rail), section * 21.0);
    close(leg_volume - volume(&h, leg), section * 21.0);
    close(volume(&h, o.created[0]), section * 40.0);
    // A #0 biscuit: 47 × 15 × 4, its slot longer than itself, as the cutter leaves it.
    let biscuit = LooseSpec { kind: LooseKind::Biscuit, biscuit: Biscuit::No0, count: 1, gap: 0.5, ..spec() };
    let o = joined(&mut h, rail, leg, biscuit).unwrap();
    let deep: f64 = 8.0;
    let half = (50.0 - deep) / 50.0;
    let segment = 2500.0 * half.acos() - (50.0 - deep) * (deep * (100.0 - deep)).sqrt();
    let cut = rail_volume - volume(&h, rail);
    assert!((cut - segment * 4.0).abs() < 1.0, "{cut} against {}", segment * 4.0);
    close(leg_volume - volume(&h, leg), cut);
    assert!(volume(&h, o.created[0]) < cut * 2.0);
}

#[test]
fn what_does_not_fit_is_refused() {
    let mut h = History::default();
    let (rail, leg, rail_volume, _) = parts(&mut h);
    let refused = |r: Result<Outcome>, why: LooseFault| match r {
        Err(Error::Invalid(w)) => assert_eq!(w, Refusal::Loose(why)),
        other => panic!("expected {why:?}, got {other:?}"),
    };
    refused(joined(&mut h, rail, leg, LooseSpec { thickness: 30.0, ..spec() }), LooseFault::Room);
    refused(joined(&mut h, rail, leg, LooseSpec { count: 10, margin: 5.0, ..spec() }), LooseFault::Room);
    refused(joined(&mut h, rail, leg, LooseSpec { count: 0, ..spec() }), LooseFault::Count);
    refused(joined(&mut h, rail, rail, spec()), LooseFault::SamePart);
    close(volume(&h, rail), rail_volume);
}

#[test]
fn copies_placed_alike_get_their_elements() {
    let mut h = History::default();
    let (rail, leg, rail_volume, _) = parts(&mut h);
    let root = h.document().root();
    let apart = DAffine3::from_translation(DVec3::new(0.0, 500.0, 0.0));
    let copies = h.apply(Operation::Duplicate { context: root, entities: vec![rail, leg], transform: apart }).unwrap().created;
    let o = joined(&mut h, rail, leg, spec()).unwrap();
    assert_eq!(o.created.len(), 4, "two dowels at each pair");
    close(rail_volume - volume(&h, copies[0]), 2.0 * PI * 16.0 * 21.0);
}

#[test]
fn a_new_joint_takes_places_that_fit() {
    let mut h = History::default();
    let (rail, leg, _, _) = parts(&mut h);
    let contact = h.document().loose_joint(&[rail], &[leg]).unwrap().contact;
    // The usual 30 from each end leaves two dowels on one another on a 60 contact.
    let usual = LooseSpec::default();
    assert!(contact.places(&usual).is_err());
    let fitted = contact.fitted(usual);
    let places = contact.places(&fitted).unwrap();
    assert_eq!((places.len(), places[0].x, places[1].x), (2, 15.0, 45.0));
    // Too many for the length: fewer.
    let many = contact.fitted(LooseSpec { count: 20, ..usual });
    assert!(contact.places(&many).is_ok() && many.count < 20);
}

/// The world places of the occurrences `ids`, at the root.
fn places(h: &History, ids: &[Id]) -> Vec<DVec3> {
    let doc = h.document();
    let root = doc.module(doc.root()).unwrap();
    ids.iter().map(|id| root.occurrence(*id).unwrap().transform.translation).collect()
}

fn moved(h: &mut History, ids: Vec<Id>, by: DAffine3) {
    let context = h.document().root();
    h.apply(Operation::Transform { context, entities: ids, transform: by }).unwrap();
}

#[test]
fn dowels_follow_the_part_holding_them() {
    let mut h = History::default();
    let (rail, leg, rail_volume, leg_volume) = parts(&mut h);
    let o = joined(&mut h, rail, leg, spec()).unwrap();
    let before = places(&h, &o.created);
    let hole = 2.0 * PI * 16.0 * 21.0;

    // Both moved, the dowels not picked: they follow the rail, the leg's holes as they were.
    let apart = DVec3::new(0.0, 300.0, 50.0);
    moved(&mut h, vec![rail, leg], DAffine3::from_translation(apart));
    for (now, was) in places(&h, &o.created).iter().zip(&before) {
        assert!(now.abs_diff_eq(*was + apart, 1e-6), "{now} {was}");
    }
    close(leg_volume - volume(&h, leg), hole);

    // The rail alone, raised along the leg: the leg's holes go up with it.
    let low = |h: &History| {
        let doc = h.document();
        let part = doc.resolve(&EntityPath::root(leg)).unwrap().component;
        doc.part(part).unwrap().negatives().next().unwrap().placement.translation.z
    };
    let z = low(&h);
    let up = DAffine3::from_translation(DVec3::Z * 100.0);
    moved(&mut h, vec![rail], up);
    assert!((low(&h) - z - 100.0).abs() < 1e-6, "{} against {z}", low(&h));
    close(leg_volume - volume(&h, leg), hole);
    close(rail_volume - volume(&h, rail), hole);
    assert!((places(&h, &o.created)[0].z - before[0].z - 150.0).abs() < 1e-6);

    // Pulled out of the leg: its holes stay; seated again when the rail comes back, then led.
    let out = DAffine3::from_translation(DVec3::X * -500.0);
    let z = low(&h);
    moved(&mut h, vec![rail], out);
    assert!((low(&h) - z).abs() < 1e-6);
    moved(&mut h, vec![rail], out.inverse());
    moved(&mut h, vec![rail], up.inverse());
    assert!((low(&h) - z + 100.0).abs() < 1e-6, "{} against {z}", low(&h));

    // The leg alone moved: nothing follows it.
    let there = places(&h, &o.created);
    moved(&mut h, vec![leg], DAffine3::from_translation(DVec3::Y * 40.0));
    assert_eq!(places(&h, &o.created), there);
    close(leg_volume - volume(&h, leg), hole);
    // Taken away though the two no longer sit as they did.
    h.apply(Operation::RemoveLoose { first: vec![rail], second: vec![leg] }).unwrap();
    close(volume(&h, rail), rail_volume);
    close(volume(&h, leg), leg_volume);
}

#[test]
fn dowels_go_with_the_part_holding_them_when_it_goes() {
    let mut h = History::default();
    let (rail, leg, _, leg_volume) = parts(&mut h);
    joined(&mut h, rail, leg, spec()).unwrap();
    let context = h.document().root();
    h.apply(Operation::Delete { context, entities: vec![rail] }).unwrap();
    let doc = h.document();
    assert_eq!(doc.module(doc.root()).unwrap().occurrences().len(), 1, "the leg alone, its holes drilled");
    assert!(volume(&h, leg) < leg_volume);
}

/// A tongue or a haunch elsewhere on a part leaves the face touched short of the part's edge:
/// it is touched all the same (seen on a real model, legs tongued for their panels).
#[test]
fn a_face_behind_something_standing_out_is_touched_all_the_same() {
    let mut h = History::default();
    let (rail, leg, _, _) = parts(&mut h);
    // On the leg, a tongue standing out of the face the rail touches, well below the rail; on
    // the rail, a lug past its end, beside the leg.
    for (target, origin) in [(leg, DVec3::new(-10.0, 25.0, 0.0)), (rail, DVec3::new(290.0, -10.0, 0.0))] {
        let size = if target == leg { DVec3::new(10.0, 10.0, 200.0) } else { DVec3::new(20.0, 10.0, 20.0) };
        let primitive = Primitive::Box { origin, size };
        let target = EntityPath::root(target);
        h.apply(Operation::AddBody { target, primitive, placement: DAffine3::IDENTITY, sign: Sign::Positive, scope: Scope::All }).unwrap();
    }
    for (first, second) in [(rail, leg), (leg, rail)] {
        let contact = h.document().loose_joint(&[first], &[second]).unwrap().contact;
        assert!((contact.length - 60.0).abs() < 1e-6 && (contact.width - 20.0).abs() < 1e-6, "{contact:?}");
    }
    assert!(h.document().groove_joint(&[leg], &[rail]).is_ok());
    let (rail_volume, leg_volume) = (volume(&h, rail), volume(&h, leg));
    joined(&mut h, rail, leg, spec()).unwrap();
    close(rail_volume - volume(&h, rail), 2.0 * PI * 16.0 * 21.0);
    close(leg_volume - volume(&h, leg), 2.0 * PI * 16.0 * 21.0);
}

#[test]
fn loose_tenons_behind_reliefs_are_changed_and_taken_away() {
    let mut h = History::default();
    let (rail, leg, _, _) = parts(&mut h);
    super::tenon::add(&mut h, leg, DVec3::new(-10.0, 25.0, 0.0), DVec3::new(10.0, 10.0, 200.0));
    super::tenon::add(&mut h, rail, DVec3::new(290.0, -10.0, 0.0), DVec3::new(20.0, 10.0, 20.0));
    let (rail_volume, leg_volume) = (volume(&h, rail), volume(&h, leg));
    for kind in [LooseKind::Dowel, LooseKind::Domino, LooseKind::Biscuit] {
        let wanted = LooseSpec { kind, count: 1, ..spec() };
        joined(&mut h, rail, leg, wanted).unwrap();
        assert!(volume(&h, rail) < rail_volume - 100.0, "{kind:?}");
        assert!(volume(&h, leg) < leg_volume - 100.0, "{kind:?}");
    }
    h.apply(Operation::RemoveLoose { first: vec![rail], second: vec![leg] }).unwrap();
    close(volume(&h, rail), rail_volume);
    close(volume(&h, leg), leg_volume);
}

/// The message of parts that do not touch says how far apart they are.
#[test]
fn parts_apart_are_told_how_far() {
    let mut h = History::default();
    let (rail, leg, _, _) = parts(&mut h);
    let told = |h: &History| match h.document().loose_joint(&[rail], &[leg]) {
        Err(Error::Invalid(Refusal::Loose(LooseFault::NoContact(apart)))) => apart.map(|a| a.mm()),
        other => panic!("expected no contact, got {other:?}"),
    };
    let context = h.document().root();
    let moved = |h: &mut History, by: DVec3| {
        let transform = DAffine3::from_translation(by);
        h.apply(Operation::Transform { context, entities: vec![rail], transform }).unwrap();
    };
    // 4 mm short of the leg.
    moved(&mut h, DVec3::X * -4.0);
    assert_eq!(told(&h), Some(4.0));
    let error = h.document().loose_joint(&[rail], &[leg]).unwrap_err().to_string();
    assert!(error.contains("4 mm"), "{error}");
    // Past its side as well: from edge to edge.
    moved(&mut h, DVec3::Y * 63.0);
    close(told(&h).unwrap(), 5.0);
    // Into one another: no distance to tell.
    moved(&mut h, DVec3::new(14.0, -63.0, 0.0));
    assert_eq!(told(&h), None);
}
