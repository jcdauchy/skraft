//! « Cheviller » (docs/tools/peg.md): a tenon pegged in its mortise.

use std::f64::consts::PI;

use glam::{DAffine3, DVec3};

use crate::*;

/// A rail tenoned into a leg 40 × 60 (the tenon 30 long along X, 8 thick from z = 6): the point
/// of the leg's front face (y = 0) facing the tenon, and the way in.
pub(super) fn pegged(h: &mut History) -> (DVec3, DVec3) {
    let (rail, leg) = super::tenon::rail_and_leg(h, DAffine3::IDENTITY);
    let spec = TenonSpec { offset: 6.0, thickness: 8.0, length: 30.0, gap: 2.0, ..TenonSpec::default() };
    h.apply(Operation::TenonMortise { target: super::tenon::both(rail, leg), spec }).unwrap();
    // The tenon lies across the rail's width: y from 10 to 50. Peg it down through the leg's
    // top cheek, along Z: the leg, the tenon, the leg.
    (DVec3::new(315.0, 30.0, 360.0), DVec3::NEG_Z)
}

fn volume(h: &History, occurrence: Id) -> f64 {
    let doc = h.document();
    let part = doc.resolve(&EntityPath::root(occurrence)).unwrap().component;
    doc.part(part).unwrap().shape().volume().unwrap()
}

fn occurrences(h: &History) -> Vec<Id> {
    let doc = h.document();
    doc.module(doc.root()).unwrap().occurrences().iter().map(|o| o.id).collect()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-2, "{a} against {b}");
}

#[test]
fn a_peg_drills_what_it_crosses_and_goes_away_with_its_holes() {
    let mut h = History::default();
    let (at, into) = pegged(&mut h);
    let parts = occurrences(&h);
    let (rail, leg) = (parts[0], parts[1]);
    let (rail_volume, leg_volume) = (volume(&h, rail), volume(&h, leg));
    let spec = PegSpec { diameter: 6.0, shape: PegShape::Round, taper: 1.0, ..PegSpec::default() };
    let o = h.apply(Operation::Peg { at, into, spec }).unwrap();
    let peg = o.created[0];
    // The leg from its top (z = 360) down through the tenon (rail z 6..14) to its far side:
    // the leg's top is 360 above the rail's z = 0, its bottom 340 below.
    let drill = PI * 9.0;
    close(rail_volume - volume(&h, rail), drill * 8.0);
    assert!(leg_volume - volume(&h, leg) > drill * 100.0);
    // The peg: a bought part, as long as the wood and both protrusions.
    let doc = h.document();
    let component = doc.resolve(&EntityPath::root(peg)).unwrap().component;
    assert_eq!(doc.component(component).unwrap().source, Source::Bought);
    let recipe = doc.peg_of(&[peg]).unwrap();
    close(volume(&h, peg), drill * recipe.length);
    h.apply(Operation::RemovePeg { peg: vec![peg] }).unwrap();
    close(volume(&h, rail), rail_volume);
    close(volume(&h, leg), leg_volume);
    assert_eq!(occurrences(&h), parts);
    assert!(h.document().component(component).is_err());
}

#[test]
fn pegs_alike_are_one_part_and_taper() {
    let mut h = History::default();
    let (at, into) = pegged(&mut h);
    for shape in [PegShape::Square, PegShape::Octagon, PegShape::Round] {
        let spec = PegSpec { shape, ..PegSpec::default() };
        let a = h.apply(Operation::Peg { at: at + DVec3::X * 8.0, into, spec }).unwrap().created[0];
        let b = h.apply(Operation::Peg { at: at - DVec3::X * 8.0, into, spec }).unwrap().created[0];
        let doc = h.document();
        let component = |id| doc.resolve(&EntityPath::root(id)).unwrap().component;
        assert_eq!(component(a), component(b), "{shape:?}");
        let length = doc.peg_of(&[a]).unwrap().length;
        let straight = match shape {
            PegShape::Square => 25.0 * length,
            PegShape::Octagon => 8.0 * (PI / 8.0).tan() * 6.25 * length,
            _ => PI * 6.25 * length,
        };
        let tapered = volume(&h, a);
        assert!(tapered < straight * 0.95 && tapered > straight * 0.85, "{shape:?}: {tapered} against {straight}");
        h.undo();
        h.undo();
    }
}

#[test]
fn two_pegs_leave_the_mortise_as_it_was() {
    let mut h = History::default();
    let (at, into) = pegged(&mut h);
    let parts = occurrences(&h);
    let (rail, leg) = (parts[0], parts[1]);
    let (rail_volume, leg_volume) = (volume(&h, rail), volume(&h, leg));
    let first = h.apply(Operation::Peg { at: at + DVec3::X * 8.0, into, spec: PegSpec::default() }).unwrap().created[0];
    let after_one = (volume(&h, rail), volume(&h, leg));
    let round = PegSpec { shape: PegShape::Round, ..PegSpec::default() };
    let second = h.apply(Operation::Peg { at: at - DVec3::X * 8.0, into, spec: round }).unwrap().created[0];
    // The second takes as much as the first: the mortise is not cut again around the holes.
    close(rail_volume - volume(&h, rail), 2.0 * (rail_volume - after_one.0));
    close(leg_volume - volume(&h, leg), 2.0 * (leg_volume - after_one.1));
    h.apply(Operation::RemovePeg { peg: vec![first] }).unwrap();
    h.apply(Operation::RemovePeg { peg: vec![second] }).unwrap();
    close(volume(&h, rail), rail_volume);
    close(volume(&h, leg), leg_volume);
}

#[test]
fn a_line_through_one_part_is_no_assembly() {
    let mut h = History::default();
    let (_, into) = pegged(&mut h);
    let alone = Operation::Peg { at: DVec3::new(100.0, 30.0, 20.0), into, spec: PegSpec::default() };
    match h.apply(alone) {
        Err(Error::Invalid(w)) => assert_eq!(w, Refusal::Peg(PegFault::NoAssembly)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_peg_follows_the_part_it_goes_into() {
    let mut h = History::default();
    let (at, into) = pegged(&mut h);
    let parts = occurrences(&h);
    let (rail, leg) = (parts[0], parts[1]);
    let (rail_volume, leg_volume) = (volume(&h, rail), volume(&h, leg));
    let peg = h.apply(Operation::Peg { at, into, spec: PegSpec::default() }).unwrap().created[0];
    let drilled = (volume(&h, rail), volume(&h, leg));
    let place = |h: &History| {
        let doc = h.document();
        doc.module(doc.root()).unwrap().occurrence(peg).unwrap().transform.translation
    };
    let was = place(&h);
    let context = h.document().root();
    let by = DAffine3::from_translation(DVec3::new(20.0, 200.0, 30.0));
    h.apply(Operation::Transform { context, entities: vec![rail, leg], transform: by }).unwrap();
    assert!(place(&h).abs_diff_eq(by.transform_point3(was), 1e-6));
    close(volume(&h, rail), drilled.0);
    close(volume(&h, leg), drilled.1);
    // The leg alone moved away: the peg goes with it, the rail's hole, out of reach, stays.
    let away = DAffine3::from_translation(DVec3::Y * 500.0);
    h.apply(Operation::Transform { context, entities: vec![leg], transform: away }).unwrap();
    assert!(place(&h).abs_diff_eq(away.transform_point3(by.transform_point3(was)), 1e-6));
    close(volume(&h, rail), drilled.0);
    h.apply(Operation::RemovePeg { peg: vec![peg] }).unwrap();
    close(volume(&h, rail), rail_volume);
    close(volume(&h, leg), leg_volume);
}

#[test]
fn a_peg_goes_into_a_face_behind_a_relief() {
    let mut h = History::default();
    let (at, into) = pegged(&mut h);
    let parts = occurrences(&h);
    let (rail, leg) = (parts[0], parts[1]);
    // Past the leg's top, the face pegged, and past the rail's end.
    super::tenon::add(&mut h, leg, DVec3::new(0.0, -10.0, 690.0), DVec3::new(10.0, 10.0, 20.0));
    super::tenon::add(&mut h, rail, DVec3::new(290.0, -10.0, 0.0), DVec3::new(20.0, 10.0, 20.0));
    let (rail_volume, leg_volume) = (volume(&h, rail), volume(&h, leg));
    let spec = PegSpec { diameter: 6.0, shape: PegShape::Round, taper: 1.0, ..PegSpec::default() };
    let peg = h.apply(Operation::Peg { at, into, spec }).unwrap().created[0];
    close(rail_volume - volume(&h, rail), PI * 9.0 * 8.0);
    assert!(leg_volume - volume(&h, leg) > PI * 9.0 * 100.0);
    h.apply(Operation::RemovePeg { peg: vec![peg] }).unwrap();
    close(volume(&h, rail), rail_volume);
    close(volume(&h, leg), leg_volume);
}
