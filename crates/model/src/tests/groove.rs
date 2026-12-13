//! « Rainure et languette » (docs/tools/tongue-groove.md): two boards joined edge to edge.

use glam::{DAffine3, DVec3};

use crate::*;

const BOARD: DVec3 = DVec3::new(400.0, 100.0, 18.0);
const VOLUME: f64 = 400.0 * 100.0 * 18.0;

fn part_at(h: &mut History, size: DVec3, placement: DAffine3) -> Id {
    let root = h.document().root();
    let primitive = Primitive::Box { origin: DVec3::ZERO, size };
    h.apply(Operation::AddPrimitive { context: root, primitive, placement, material: None }).unwrap().created[0]
}

/// Two boards side by side, the second at `y = 100`: occurrences.
pub(super) fn boards(h: &mut History) -> (Id, Id) {
    let a = part_at(h, BOARD, DAffine3::IDENTITY);
    let b = part_at(h, BOARD, DAffine3::from_translation(DVec3::Y * 100.0));
    (a, b)
}

fn volume(h: &History, occurrence: Id) -> f64 {
    let doc = h.document();
    let part = doc.resolve(&EntityPath::root(occurrence)).unwrap().component;
    doc.part(part).unwrap().shape().volume().unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 0.5, "{a} against {b}");
}

fn join(h: &mut History, a: Id, b: Id, spec: GrooveSpec) -> Result<Outcome> {
    h.apply(Operation::Groove { groove: vec![a], tongue: vec![b], spec })
}

fn root_occurrences(h: &History) -> usize {
    let doc = h.document();
    doc.module(doc.root()).unwrap().occurrences().len()
}

#[test]
fn a_tongue_and_its_groove_are_made_changed_and_taken_away() {
    let mut h = History::default();
    let (a, b) = boards(&mut h);
    let there = h.document().groove_joint(&[a], &[b]).unwrap();
    close(there.contact.length, 400.0);
    close(there.contact.width, 18.0);
    let steps = h.journal().count();
    join(&mut h, a, b, GrooveSpec::default()).unwrap();
    assert_eq!(h.journal().count(), steps + 1);
    close(volume(&h, b) - VOLUME, 400.0 * 6.0 * 8.0);
    close(VOLUME - volume(&h, a), 400.0 * 6.0 * 9.0);
    assert_eq!(h.document().groove_joint(&[a], &[b]).unwrap().current, Some(GrooveSpec::default()));

    // Stopped at both ends.
    let stopped = GrooveSpec { shoulder1: 20.0, shoulder2: 30.0, ..GrooveSpec::default() };
    join(&mut h, a, b, stopped).unwrap();
    close(volume(&h, b) - VOLUME, 350.0 * 6.0 * 8.0);
    close(VOLUME - volume(&h, a), 350.0 * 6.0 * 9.0);
    // Off centre and thicker.
    let off = GrooveSpec { third: false, thickness: 8.0, centred: false, offset: 2.0, depth: 10.0, gap: 0.0, ..GrooveSpec::default() };
    join(&mut h, a, b, off).unwrap();
    close(volume(&h, b) - VOLUME, 400.0 * 8.0 * 10.0);
    close(VOLUME - volume(&h, a), 400.0 * 8.0 * 10.0);

    h.apply(Operation::RemoveGroove { groove: vec![a], tongue: vec![b] }).unwrap();
    close(volume(&h, a), VOLUME);
    close(volume(&h, b), VOLUME);
    assert!(h.document().module(h.document().root()).unwrap().links().is_empty());
}

#[test]
fn a_dovetail_and_teeth_are_tongues_of_other_sections() {
    let mut h = History::default();
    let (a, b) = boards(&mut h);
    let dovetail = GrooveSpec { kind: GrooveKind::Dovetail, thickness: 8.0, angle: 10.0, depth: 8.0, gap: 0.0, ..GrooveSpec::default() };
    join(&mut h, a, b, dovetail).unwrap();
    let section = (8.0 + 8.0 - 16.0 * 10.0_f64.to_radians().tan()) / 2.0 * 8.0;
    close(volume(&h, b) - VOLUME, 400.0 * section);
    close(VOLUME - volume(&h, a), 400.0 * section);

    // Three teeth 6 apart, 4 deep, across 18.
    let teeth = GrooveSpec { kind: GrooveKind::Teeth, pitch: 6.0, tip: 0.0, depth: 4.0, gap: 0.0, ..GrooveSpec::default() };
    join(&mut h, a, b, teeth).unwrap();
    close(volume(&h, b) - VOLUME, 400.0 * 3.0 * 12.0);
    close(VOLUME - volume(&h, a), 400.0 * 3.0 * 12.0);
    let flat = GrooveSpec { tip: 2.0, ..teeth };
    join(&mut h, a, b, flat).unwrap();
    close(volume(&h, b) - VOLUME, 400.0 * 3.0 * 16.0);
}

#[test]
fn a_spline_grooves_both_parts() {
    let mut h = History::default();
    let (a, b) = boards(&mut h);
    let spline = GrooveSpec { kind: GrooveKind::Spline, ..GrooveSpec::default() };
    let o = join(&mut h, a, b, spline).unwrap();
    close(VOLUME - volume(&h, a), 400.0 * 6.0 * 9.0);
    close(VOLUME - volume(&h, b), 400.0 * 6.0 * 9.0);
    assert_eq!(o.created.len(), 1);
    close(volume(&h, o.created[0]), 400.0 * 16.0 * 6.0);
    assert_eq!(root_occurrences(&h), 3);
    assert_eq!(h.document().groove_joint(&[a], &[b]).unwrap().current, Some(spline));

    // Stopped: its ends cut at 45°.
    let stopped = GrooveSpec { shoulder1: 20.0, shoulder2: 20.0, ..spline };
    let o = join(&mut h, a, b, stopped).unwrap();
    close(volume(&h, o.created[0]), (360.0 * 16.0 - 2.0 * 64.0) * 6.0);
    assert_eq!(root_occurrences(&h), 3, "the old spline gone");

    // It follows the board holding it.
    let place = |h: &History| {
        let doc = h.document();
        doc.module(doc.root()).unwrap().occurrence(o.created[0]).unwrap().transform.translation
    };
    let was = place(&h);
    let context = h.document().root();
    let by = DVec3::new(0.0, 50.0, 200.0);
    h.apply(Operation::Transform { context, entities: vec![a, b], transform: DAffine3::from_translation(by) }).unwrap();
    assert!(place(&h).abs_diff_eq(was + by, 1e-6));

    h.apply(Operation::RemoveGroove { groove: vec![a], tongue: vec![b] }).unwrap();
    close(volume(&h, a), VOLUME);
    close(volume(&h, b), VOLUME);
    assert_eq!(root_occurrences(&h), 2);
}

#[test]
fn a_shelf_end_tongued_into_a_side_and_its_copies() {
    let mut h = History::default();
    // A side 18 thick standing, a shelf against its face, both copied 500 apart.
    let side = part_at(&mut h, DVec3::new(18.0, 300.0, 700.0), DAffine3::IDENTITY);
    let shelf = part_at(&mut h, DVec3::new(400.0, 300.0, 18.0), DAffine3::from_translation(DVec3::new(18.0, 0.0, 300.0)));
    let context = h.document().root();
    let apart = DAffine3::from_translation(DVec3::Y * 500.0);
    let copies = h.apply(Operation::Duplicate { context, entities: vec![side, shelf], transform: apart }).unwrap().created;
    let spec = GrooveSpec { depth: 6.0, gap: 0.0, ..GrooveSpec::default() };
    join(&mut h, side, shelf, spec).unwrap();
    let tongue = 300.0 * 6.0 * 6.0;
    close(volume(&h, shelf) - 400.0 * 300.0 * 18.0, tongue);
    close(18.0 * 300.0 * 700.0 - volume(&h, copies[0]), tongue);
    assert!(!h.document().groove_joint(&[side], &[shelf]).unwrap().lonely);
}

#[test]
fn what_cannot_be_grooved_is_refused() {
    let mut h = History::default();
    let (a, b) = boards(&mut h);
    let far = part_at(&mut h, BOARD, DAffine3::from_translation(DVec3::Y * 900.0));
    let refused = |r: Result<Outcome>, why: GrooveFault| match r {
        Err(Error::Invalid(w)) => assert_eq!(w, Refusal::Groove(why)),
        other => panic!("expected {why:?}, got {other:?}"),
    };
    let spec = GrooveSpec::default();
    // 800 mm between the two boards.
    let apart = Apart { microns: 800_000, unit: LengthUnit::Millimeter, decimals: 1 };
    refused(join(&mut h, a, far, spec), GrooveFault::NoContact(Some(apart)));
    refused(join(&mut h, a, a, spec), GrooveFault::SamePart);
    refused(join(&mut h, a, b, GrooveSpec { third: false, thickness: 30.0, ..spec }), GrooveFault::Thickness);
    refused(join(&mut h, a, b, GrooveSpec { shoulder1: 400.0, ..spec }), GrooveFault::Length);
    let narrow = GrooveSpec { kind: GrooveKind::Dovetail, thickness: 6.0, depth: 20.0, ..spec };
    refused(join(&mut h, a, b, narrow), GrooveFault::Neck);
    refused(h.apply(Operation::RemoveGroove { groove: vec![a], tongue: vec![b] }), GrooveFault::Nothing);
    close(volume(&h, a), VOLUME);
}

#[test]
fn boards_with_reliefs_are_grooved_changed_and_freed() {
    let mut h = History::default();
    let (a, b) = boards(&mut h);
    // A lug on each past the edge it is joined by.
    super::tenon::add(&mut h, a, DVec3::new(400.0, 90.0, 0.0), DVec3::new(10.0, 20.0, 18.0));
    super::tenon::add(&mut h, b, DVec3::new(-10.0, -10.0, 0.0), DVec3::new(10.0, 20.0, 18.0));
    let (before_a, before_b) = (volume(&h, a), volume(&h, b));
    for kind in [GrooveKind::Tongue, GrooveKind::Spline, GrooveKind::Dovetail, GrooveKind::Teeth] {
        let spec = GrooveSpec { kind, thickness: 8.0, third: false, ..GrooveSpec::default() };
        join(&mut h, a, b, spec).unwrap();
        close(h.document().groove_joint(&[a], &[b]).unwrap().contact.length, 400.0);
        assert!(volume(&h, a) < before_a - 100.0, "{kind:?}");
        // Changed, on the contact measured again.
        join(&mut h, a, b, GrooveSpec { depth: 6.0, ..spec }).unwrap();
        close(h.document().groove_joint(&[a], &[b]).unwrap().contact.length, 400.0);
    }
    h.apply(Operation::RemoveGroove { groove: vec![a], tongue: vec![b] }).unwrap();
    close(volume(&h, a), before_a);
    close(volume(&h, b), before_b);
}

/// Lugs in the plane of the joint, apart from it: the contact measured again is the joint's.
#[test]
fn a_joint_is_measured_again_on_its_own_faces() {
    let mut h = History::default();
    let (a, b) = boards(&mut h);
    super::tenon::add(&mut h, a, DVec3::new(400.0, 40.0, 0.0), DVec3::new(100.0, 20.0, 18.0));
    super::tenon::add(&mut h, a, DVec3::new(480.0, 60.0, 0.0), DVec3::new(20.0, 40.0, 18.0));
    super::tenon::add(&mut h, b, DVec3::new(400.0, 40.0, 0.0), DVec3::new(100.0, 20.0, 18.0));
    super::tenon::add(&mut h, b, DVec3::new(480.0, 0.0, 0.0), DVec3::new(20.0, 40.0, 18.0));
    for kind in [GrooveKind::Tongue, GrooveKind::Teeth] {
        join(&mut h, a, b, GrooveSpec { kind, ..GrooveSpec::default() }).unwrap();
        close(h.document().groove_joint(&[a], &[b]).unwrap().contact.length, 400.0);
    }
}

#[test]
fn adjoining_teeth_are_measured_again() {
    let mut h = History::default();
    let (a, b) = boards(&mut h);
    for depth in [8.0, 6.0, 4.0, 10.0] {
        let spec = GrooveSpec { kind: GrooveKind::Teeth, depth, ..GrooveSpec::default() };
        join(&mut h, a, b, spec).unwrap();
        let contact = h.document().groove_joint(&[a], &[b]).unwrap().contact;
        close(contact.length, 400.0);
        close(contact.width, 18.0);
    }
    h.apply(Operation::RemoveGroove { groove: vec![a], tongue: vec![b] }).unwrap();
    close(volume(&h, a), VOLUME);
    close(volume(&h, b), VOLUME);
}
