//! OpenCutList's paneling corpus (`test/TC_Ladb_Worker_PanelingCompute.rb`), ported: its shapes,
//! its named cases with their volumes, and a seeded random corpus over every shape. Each panel
//! must come out, closed, manifold and orientable ([`Polyhedron::oriented`]); the volumes are
//! OCL's, recorded from its verified runs (the cube's checked by hand).

use std::collections::HashMap;
use std::f64::consts::PI;

use glam::{DAffine3, DVec3};

use super::*;

const THICKNESS: f64 = 18.0;
const VOLUME_TOLERANCE: f64 = 0.01; // litres

fn star() -> Vec<[f64; 2]> {
    (0..10)
        .map(|i| {
            let r = if i % 2 == 0 { 300.0 } else { 120.0 };
            let a = PI / 2.0 + i as f64 * PI / 5.0;
            [300.0 + r * a.cos(), 300.0 + r * a.sin()]
        })
        .collect()
}

fn prism_outline(shape: &str) -> Option<Vec<[f64; 2]>> {
    Some(match shape {
        "cube" => vec![[0., 0.], [500., 0.], [500., 500.], [0., 500.]],
        "L" => vec![[0., 0.], [500., 0.], [500., 200.], [200., 200.], [200., 500.], [0., 500.]],
        "U" => vec![[0., 0.], [600., 0.], [600., 500.], [400., 500.], [400., 150.], [200., 150.], [200., 500.], [0., 500.]],
        "T" => vec![[0., 0.], [600., 0.], [600., 150.], [400., 150.], [400., 500.], [200., 500.], [200., 150.], [0., 150.]],
        "star" => star(),
        _ => return None,
    })
}

const PRISM_HEIGHT: f64 = 300.0;

/// Loops counter-clockwise seen from outside.
const VALLEY_FACES: [(&str, &[[f64; 3]]); 7] = [
    ("front", &[[500., 0., 0.], [500., 0., 500.], [0., 0., 250.], [0., 0., 0.]]),
    ("right", &[[500., 0., 500.], [500., 0., 0.], [500., 500., 0.], [500., 500., 250.]]),
    ("slope_a", &[[0., 500., 500.], [0., 0., 250.], [500., 500., 250.]]),
    ("left", &[[0., 0., 0.], [0., 0., 250.], [0., 500., 500.], [0., 500., 0.]]),
    ("back", &[[0., 500., 0.], [0., 500., 500.], [500., 500., 250.], [500., 500., 0.]]),
    ("slope_b", &[[500., 0., 500.], [500., 500., 250.], [0., 0., 250.]]),
    ("bottom", &[[500., 0., 0.], [0., 0., 0.], [0., 500., 0.], [500., 500., 0.]]),
];

fn valley_transform(shape: &str) -> Option<DAffine3> {
    Some(match shape {
        "valley" => DAffine3::IDENTITY,
        "ridge" => DAffine3::from_scale(DVec3::new(1., 1., -1.)),
        "vtilt" => DAffine3::from_axis_angle(DVec3::new(1., 2., 3.).normalize(), 0.7),
        _ => return None,
    })
}

const APEX5_POINTS: [[f64; 3]; 11] = [
    [700.32, 0.0, -213.85],
    [0.0, 0.0, -213.85],
    [-152.42, 671.32, -213.85],
    [310.91, 992.16, -213.85],
    [780.69, 497.55, -213.85],
    [310.91, 992.16, -43.03],
    [-152.42, 671.32, -43.03],
    [332.78, 408.02, 292.02],
    [780.69, 497.55, -43.03],
    [700.32, 0.0, -43.03],
    [0.0, 0.0, -43.03],
];
const APEX5_LOOPS: [&[usize]; 11] = [
    &[0, 1, 2, 3, 4],
    &[5, 6, 7],
    &[8, 7, 9],
    &[5, 7, 8],
    &[9, 7, 10],
    &[6, 10, 7],
    &[1, 0, 9, 10],
    &[5, 8, 4, 3],
    &[4, 8, 9, 0],
    &[2, 6, 5, 3],
    &[1, 10, 6, 2],
];
const APEX5_NAMES: [&str; 11] = ["bottom", "roof1", "roof2", "roof3", "roof4", "roof5", "wall1", "wall2", "wall3", "wall4", "wall5"];

const SHAPES: [&str; 9] = ["cube", "L", "U", "T", "star", "valley", "ridge", "vtilt", "apex5"];

fn signed_volume(points: &[DVec3], rings: &[Vec<usize>]) -> f64 {
    rings.iter().map(|r| points[r[0]].dot(newell_usize(points, r)) / 6.0).sum()
}

fn newell_usize(points: &[DVec3], ring: &[usize]) -> DVec3 {
    let r: Vec<u32> = ring.iter().map(|&i| i as u32).collect();
    newell(points, &r)
}

/// The shape as data, and its faces by name.
fn shape(name: &str) -> (PanelMesh, HashMap<String, usize>) {
    if let Some(mut outline) = prism_outline(name) {
        let area: f64 = (0..outline.len())
            .map(|i| {
                let ([x1, y1], [x2, y2]) = (outline[i], outline[(i + 1) % outline.len()]);
                x1 * y2 - x2 * y1
            })
            .sum();
        if area < 0.0 {
            outline.reverse();
        }
        let n = outline.len();
        let points: Vec<DVec3> = outline
            .iter()
            .map(|[x, y]| DVec3::new(*x, *y, 0.0))
            .chain(outline.iter().map(|[x, y]| DVec3::new(*x, *y, PRISM_HEIGHT)))
            .collect();
        let mut faces: Vec<Vec<usize>> = vec![(0..n).rev().collect(), (n..2 * n).collect()];
        faces.extend((0..n).map(|i| vec![i, (i + 1) % n, n + (i + 1) % n, n + i]));
        let mut names: HashMap<String, usize> = HashMap::from([("bottom".into(), 0), ("top".into(), 1)]);
        for i in 0..n {
            // The side names follow the outline AS WRITTEN
            let index = if area < 0.0 { 2 + (2 * n - 2 - i) % n } else { 2 + i };
            names.insert(format!("side{i}"), index);
        }
        return (PanelMesh { points, faces, ..Default::default() }, names);
    }
    if name == "apex5" {
        let points = APEX5_POINTS.iter().map(|p| DVec3::from_array(*p)).collect();
        let faces = APEX5_LOOPS.iter().map(|l| l.to_vec()).collect();
        let names = APEX5_NAMES.iter().enumerate().map(|(i, n)| (n.to_string(), i)).collect();
        return (PanelMesh { points, faces, ..Default::default() }, names);
    }
    let t = valley_transform(name).expect("a shape");
    let mut points: Vec<DVec3> = Vec::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    let mut names = HashMap::new();
    for (face, corners) in VALLEY_FACES {
        let ring = corners
            .iter()
            .map(|c| {
                let p = t.transform_point3(DVec3::from_array(*c));
                match points.iter().position(|o| o.distance(p) < 0.0254) {
                    Some(i) => i,
                    None => {
                        points.push(p);
                        points.len() - 1
                    }
                }
            })
            .collect();
        faces.push(ring);
        names.insert(face.to_string(), faces.len() - 1);
    }
    if signed_volume(&points, &faces) < 0.0 {
        faces.iter_mut().for_each(|f| f.reverse()); // Mirrored
    }
    (PanelMesh { points, faces, ..Default::default() }, names)
}

struct Case {
    shape: &'static str,
    /// Empty: every face, in the mesh's order.
    faces: Vec<&'static str>,
    joint: Joint,
    miters: Vec<[&'static str; 2]>,
    flats: Vec<[&'static str; 2]>,
    outward: bool,
    volume: Option<f64>,
}

fn case(shape: &'static str, faces: &[&'static str], joint: Joint, outward: bool) -> Case {
    Case { shape, faces: faces.to_vec(), joint, miters: Vec::new(), flats: Vec::new(), outward, volume: None }
}

fn cases() -> Vec<(String, Case)> {
    let mut out = Vec::new();
    for (shape, volume_in, volume_out) in [("valley", 21.48, 25.66), ("cube", 18.16, 21.53), ("L", 14.92, 18.29), ("U", 21.72, 26.25)] {
        for joint in [Joint::Flat, Joint::Mitre] {
            for (outward, volume) in [(false, volume_in), (true, volume_out)] {
                let mut c = case(shape, &[], joint, outward);
                c.volume = Some(volume);
                out.push((format!("{shape}_all_{joint:?}_{}", if outward { "out" } else { "in" }), c));
            }
        }
    }
    use Joint::{Flat, Mitre};
    // Reflex edge, flat: the second slope runs past the valley to the first's offset plane
    out.push(("valley_slopes_flat_in".into(), case("valley", &["slope_a", "slope_b"], Flat, false)));
    out.push(("valley_slopes_flat_out".into(), case("valley", &["slope_a", "slope_b"], Flat, true)));
    // Partial selection across the valley: topology change across the thickness
    out.push(("valley_slopes_front_right_in".into(), case("valley", &["front", "slope_a", "slope_b", "right"], Flat, false)));
    // Degree 4 vertex, mixed joints: slope_a stretched past the valley runs into right's
    // thickness, which it only meets at the valley end (500, 500)
    let mut c = case("ridge", &["slope_b", "slope_a", "right"], Flat, false);
    c.miters = vec![["right", "slope_b"]];
    out.push(("ridge_degree4_mixed_in".into(), c));
    // Reflex outline corner, mixed joints (the L inner corner)
    let mut c = case("L", &["bottom", "side2", "side3"], Flat, false);
    c.miters = vec![["bottom", "side2"]];
    out.push(("L_reflex_corner_mixed_in".into(), c));
    let mut c = case("L", &["side3", "bottom", "side2"], Mitre, true);
    c.flats = vec![["side2", "side3"]];
    out.push(("L_reflex_corner_mixed_out".into(), c));
    // U arm ends: coplanar faces, the sides must not pair across the arms
    out.push(("U_arm_ends_in".into(), case("U", &["top", "side2", "side6", "side4"], Mitre, false)));
    let mut c = case("star", &[], Mitre, true);
    c.flats = vec![["side0", "top"], ["side3", "bottom"], ["side6", "side7"]];
    out.push(("star_all_mixed_out".into(), c));
    // A fan trim triangle sharing the corner and running along the outline edges
    out.push(("vtilt_fan_trim_on_outline_out".into(), case("vtilt", &["right", "left", "back", "slope_a"], Flat, true)));
    // A section edge on two planes (the bisector of a zone and the first slope's offset plane)
    let mut c = case("valley", &["back", "right", "front", "bottom", "slope_a", "slope_b"], Flat, false);
    c.miters =
        vec![["front", "slope_b"], ["right", "back"], ["right", "slope_b"], ["slope_a", "left"], ["left", "back"], ["left", "bottom"]];
    out.push(("valley_edge_on_two_planes_mixed_in".into(), c));
    // Degree 4 vertex: the zone touches the later panel's up level at a point inside its
    // section — yielding it would pinch that panel, the other one yields
    let mut c = case("valley", &["slope_b", "back", "slope_a", "bottom", "left", "front"], Flat, true);
    c.miters = vec![
        ["front", "right"],
        ["front", "slope_b"],
        ["right", "back"],
        ["right", "slope_b"],
        ["slope_a", "back"],
        ["left", "back"],
        ["left", "bottom"],
    ];
    out.push(("valley_degree4_zone_pinch_mixed_out".into(), c));
    // Degree 4 vertex: the zone a tetrahedron standing on a corner of the up level
    let mut c = case("valley", &["bottom", "back", "slope_a", "front", "right", "left", "slope_b"], Flat, true);
    c.miters = vec![
        ["front", "slope_b"],
        ["front", "bottom"],
        ["right", "back"],
        ["slope_a", "slope_b"],
        ["slope_a", "back"],
        ["left", "back"],
        ["left", "bottom"],
        ["back", "bottom"],
    ];
    out.push(("valley_degree4_zone_on_corner_mixed_out".into(), c));
    // Degree 5 apex: two apexes between a side's ground and up edges
    out.push(("apex5_two_apexes_side_in".into(), case("apex5", &["roof4", "roof2", "roof3"], Flat, false)));
    out.push(("apex5_two_apexes_side_out".into(), case("apex5", &["roof4", "roof2", "roof3"], Flat, true)));
    // Degree 5 apex, roof3 mitred with its fan faces roof4 and roof5: wall1 tapers to an apex
    // 0.04 mm off its up level (a side OCL's SketchUp refuses to draw, kept here)
    let mut c = case("apex5", &["wall5", "roof5", "roof2", "roof3", "roof4", "wall1"], Flat, false);
    c.miters = vec![
        ["bottom", "wall1"],
        ["bottom", "wall2"],
        ["roof1", "wall4"],
        ["roof1", "roof5"],
        ["roof1", "roof3"],
        ["roof2", "roof4"],
        ["roof4", "roof5"],
        ["roof5", "wall5"],
    ];
    out.push(("apex5_fan_bisectors_corner_mixed_in".into(), c));
    out
}

fn paneling(mesh: &PanelMesh, names: &HashMap<String, usize>, c: &Case) -> Paneling {
    let faces = if c.faces.is_empty() { (0..mesh.faces.len()).collect() } else { c.faces.iter().map(|n| names[*n]).collect() };
    let mut joints = HashMap::new();
    for (joint, pairs) in [(Joint::Mitre, &c.miters), (Joint::Flat, &c.flats)] {
        for [a, b] in pairs {
            let edge = mesh.edge_between(names[*a], names[*b]).unwrap_or_else(|| panic!("no edge between {a} and {b}"));
            joints.insert(edge, joint);
        }
    }
    Paneling { faces, thickness: if c.outward { THICKNESS } else { -THICKNESS }, joint: c.joint, joints }
}

/// The failure of a run, or none: a panel per face, each a closed, manifold, orientable solid;
/// the volume when known.
fn failure(mesh: &PanelMesh, p: &Paneling, volume: Option<f64>) -> (Option<String>, f64) {
    let panels = panels(mesh, p);
    let mut litres = 0.0;
    let mut fail = None;
    if panels.len() != p.faces.len() {
        fail = Some(format!("{} panels for {} faces", panels.len(), p.faces.len()));
    }
    for panel in &panels {
        match panel.polyhedron().0.oriented() {
            Ok((_, v)) => litres += v / 1e6,
            Err(e) => {
                fail.get_or_insert(format!("panel of face {}: {e}", panel.face));
            }
        }
    }
    if fail.is_none()
        && let Some(v) = volume
        && (litres - v).abs() > VOLUME_TOLERANCE
    {
        fail = Some(format!("volume {litres:.2} L expected {v}"));
    }
    (fail, litres)
}

#[test]
fn the_named_cases_make_their_panels() {
    let mut failures = Vec::new();
    for (name, c) in cases() {
        let (mesh, names) = shape(c.shape);
        let (fail, _) = failure(&mesh, &paneling(&mesh, &names, &c), c.volume);
        if let Some(f) = fail {
            failures.push(format!("{name}: {f}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A small seeded generator (SplitMix64): OCL's random corpus, with its own draws.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n - 1)
    }
}

const SEEDS: u64 = 30;

/// Every shape, seeded random selections (order shuffled), joints uniform flat, uniform mitre
/// or mixed per edge, both directions.
#[test]
fn the_random_corpus_makes_its_panels() {
    let mut failures = Vec::new();
    let mut count = 0;
    for shape_name in SHAPES {
        let (mesh, _) = shape(shape_name);
        for seed in 0..SEEDS {
            for outward in [false, true] {
                let mut rng = Rng(seed * 31 + shape_name.len() as u64 + if outward { 7 } else { 0 });
                let mode = seed % 3;
                let all: Vec<usize> = (0..mesh.faces.len()).collect();
                let mut faces: Vec<usize> =
                    if seed == 0 { all.clone() } else { all.iter().copied().filter(|_| rng.next() < 0.6).collect() };
                if faces.len() < 2 {
                    let a = rng.below(all.len());
                    let b = (a + 1 + rng.below(all.len() - 1)) % all.len();
                    faces = vec![a, b];
                }
                for i in (1..faces.len()).rev() {
                    let j = rng.below(i + 1);
                    faces.swap(i, j);
                }
                let mut joints = HashMap::new();
                if mode == 2 {
                    let mut edges: Vec<Edge> = Vec::new();
                    for f in 0..mesh.faces.len() {
                        let ring = &mesh.faces[f];
                        for i in 0..ring.len() {
                            let e = mesh::edge_key(ring[i], ring[(i + 1) % ring.len()]);
                            if !edges.contains(&e) {
                                edges.push(e);
                            }
                        }
                    }
                    for e in edges {
                        if rng.next() < 0.5 {
                            joints.insert(e, Joint::Mitre);
                        }
                    }
                }
                let p = Paneling {
                    faces,
                    thickness: if outward { THICKNESS } else { -THICKNESS },
                    joint: if mode == 1 { Joint::Mitre } else { Joint::Flat },
                    joints,
                };
                count += 1;
                if let (Some(f), _) = failure(&mesh, &p, None) {
                    failures.push(format!(
                        "{shape_name} seed={seed} mode={mode} {}: {f} ({:?})",
                        if outward { "out" } else { "in" },
                        p.faces
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}/{count} failed:\n{}", failures.len(), failures.join("\n"));
}

/// The cube's panels by hand: inward, its outside kept, 75 L less a cube of 464 × 464 × 264.
#[test]
fn a_cube_lined_inward_keeps_its_outside() {
    let (mesh, _) = shape("cube");
    let p = Paneling { faces: (0..6).collect(), thickness: -18.0, joint: Joint::Flat, joints: HashMap::new() };
    let panels = panels(&mesh, &p);
    assert_eq!(panels.len(), 6);
    let (min, max) = panels
        .iter()
        .flat_map(|p| p.faces.iter().flat_map(|(f, _)| f.iter().copied()))
        .fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(lo, hi), q| (lo.min(q), hi.max(q)));
    assert!(min.distance(DVec3::ZERO) < 1e-6 && max.distance(DVec3::new(500., 500., 300.)) < 1e-6, "{min} {max}");
    // The bottom, first, runs through: its ground is the whole face.
    let bottom = &panels[0];
    let ground: Vec<&Vec<DVec3>> = bottom.faces.iter().filter(|(_, k)| *k == PanelFace::Ground).map(|(f, _)| f).collect();
    assert_eq!(ground.len(), 1);
    assert_eq!(ground[0].len(), 4);
    // Every side of the bottom is on a face of the source.
    assert!(bottom.faces.iter().all(|(_, k)| !matches!(k, PanelFace::Side(None))));
}

/// The oriented triangles of a polyhedron (a fan per loop: a planar polygon's solid angle is
/// its fan's, concave too).
fn triangles(poly: &Polyhedron) -> Vec<[DVec3; 3]> {
    let (poly, _) = poly.oriented().expect("a solid");
    let v = |i: u32| poly.vertices[i as usize];
    poly.faces.iter().flat_map(|f| f.loops.iter()).flat_map(|l| (1..l.len() - 1).map(move |k| [v(l[0]), v(l[k]), v(l[k + 1])])).collect()
}

/// The winding number of `p` (Van Oosterom and Strackee's solid angles): 1 inside, 0 outside.
fn winding(triangles: &[[DVec3; 3]], p: DVec3) -> f64 {
    let mut total = 0.0;
    for [a, b, c] in triangles {
        let (a, b, c) = (*a - p, *b - p, *c - p);
        let (la, lb, lc) = (a.length(), b.length(), c.length());
        let num = a.dot(b.cross(c));
        let den = la * lb * lc + a.dot(b) * lc + b.dot(c) * la + c.dot(a) * lb;
        total += 2.0 * num.atan2(den);
    }
    total / (4.0 * PI)
}

/// The volume two panels share (mm³), sampled on a grid of `step` across their common box, off
/// any round coordinate so that no sample lies on a face they share.
fn overlap(a: &Polyhedron, b: &Polyhedron, step: f64) -> f64 {
    let bounds =
        |p: &Polyhedron| p.vertices.iter().fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
    let ((a0, a1), (b0, b1)) = (bounds(a), bounds(b));
    let (lo, hi) = (a0.max(b0), a1.min(b1));
    if (hi - lo).min_element() <= 0.0 {
        return 0.0;
    }
    let (ta, tb) = (triangles(a), triangles(b));
    let phase = DVec3::new(0.3271, 0.2843, 0.1529) * step;
    let mut inside = 0usize;
    let mut z = lo.z + phase.z;
    while z < hi.z {
        let mut y = lo.y + phase.y;
        while y < hi.y {
            let mut x = lo.x + phase.x;
            while x < hi.x {
                let p = DVec3::new(x, y, z);
                if winding(&ta, p) > 0.5 && winding(&tb, p) > 0.5 {
                    inside += 1;
                }
                x += step;
            }
            y += step;
        }
        z += step;
    }
    inside as f64 * step.powi(3)
}

/// No two panels of a named case overlap (OCL's check, by Meshy: under 0.05 cm³), sampled every
/// 4 mm: one sample inside both (64 mm³) is already too much. The sampling itself checked on a
/// panel against itself, its volume found again (to a quarter: 18 mm sampled every 4).
#[test]
fn the_named_cases_panels_do_not_overlap() {
    // A case per thread: the sampling is the test's cost.
    let failures: Vec<String> = std::thread::scope(|scope| {
        let runs: Vec<_> = cases()
            .into_iter()
            .map(|(name, c)| {
                scope.spawn(move || {
                    let (mesh, names) = shape(c.shape);
                    let polys: Vec<(usize, Polyhedron)> =
                        panels(&mesh, &paneling(&mesh, &names, &c)).iter().map(|p| (p.face, p.polyhedron().0)).collect();
                    let mut failures = Vec::new();
                    if let Some((_, first)) = polys.first() {
                        let (_, volume) = first.oriented().expect("a solid");
                        let sampled = overlap(first, first, 4.0);
                        if (sampled - volume).abs() > 0.25 * volume {
                            failures.push(format!("{name}: sampled {sampled} against {volume}"));
                        }
                    }
                    for i in 0..polys.len() {
                        for j in i + 1..polys.len() {
                            let v = overlap(&polys[i].1, &polys[j].1, 4.0);
                            if v > 50.0 {
                                failures.push(format!("{name}: {}/{} overlap {:.2} cm³", polys[i].0, polys[j].0, v / 1000.0));
                            }
                        }
                    }
                    failures
                })
            })
            .collect();
        runs.into_iter().flat_map(|r| r.join().expect("a run")).collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The named cases' panels as SolidCore makes them: each an exact solid of the volume its
/// polyhedron has.
#[cfg(feature = "engine")]
#[test]
fn the_named_cases_are_exact_solids() {
    use crate::Solid;
    let mut failures = Vec::new();
    for (name, c) in cases() {
        let (mesh, names) = shape(c.shape);
        for panel in panels(&mesh, &paneling(&mesh, &names, &c)) {
            let (poly, _) = panel.polyhedron();
            let (_, volume) = poly.oriented().expect("a solid");
            match Solid::from_polyhedron(&poly) {
                Ok(s) => {
                    let v = s.volume().unwrap_or(0.0);
                    if (v - volume).abs() > 1e-3 * volume.max(1.0) {
                        failures.push(format!("{name}: face {} volume {v} against {volume}", panel.face));
                    }
                }
                Err(e) => failures.push(format!("{name}: face {}: {e:?}", panel.face)),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A box drawn in Skraft, its faces named by its record index (a free shape's).
#[cfg(feature = "engine")]
fn drawn_box() -> crate::Solid {
    crate::Solid::new_box(DVec3::ZERO, DVec3::new(500.0, 500.0, 300.0)).expect("a box")
}

#[cfg(feature = "engine")]
#[test]
fn a_solid_reads_as_its_faces_outward() {
    let solid = drawn_box();
    let (mesh, records) = PanelMesh::from_record(solid.record()).expect("a polyhedral solid");
    assert_eq!(mesh.faces.len(), 6);
    assert_eq!(records.len(), 6);
    let center = DVec3::new(250.0, 250.0, 150.0);
    for ring in &mesh.faces {
        assert_eq!(ring.len(), 4);
        let n = newell_usize(&mesh.points, ring);
        let c = ring.iter().map(|&i| mesh.points[i]).sum::<DVec3>() / 4.0;
        assert!(n.dot(c - center) > 0.0, "a face turned inward");
    }
}

/// Is every edge of `mesh` between exactly two of its faces, run once each way?
#[cfg(feature = "engine")]
fn closed(mesh: &PanelMesh) -> bool {
    let mut runs: HashMap<(usize, usize), i32> = HashMap::new();
    for ring in &mesh.faces {
        for i in 0..ring.len() {
            *runs.entry((ring[i], ring[(i + 1) % ring.len()])).or_default() += 1;
        }
    }
    runs.iter().all(|(&(a, b), &n)| n == 1 && runs.get(&(b, a)) == Some(&1))
}

/// Each planar face of `source` panelled in the mesh's order, `thickness` signed, every joint
/// `joint`: each panel built exact, with its face's normal (docs/decisions/0079-paneling-exact-curved-edges.md).
#[cfg(feature = "engine")]
fn exact(source: &crate::Solid, thickness: f64, joint: Joint) -> Vec<(DVec3, Panel)> {
    exact_in(source, thickness, joint, |_| 0)
}

/// [`exact`], the faces ordered by the rank `rank` gives their outward normal (the mesh's order
/// among equals).
#[cfg(feature = "engine")]
fn exact_in(source: &crate::Solid, thickness: f64, joint: Joint, rank: impl Fn(DVec3) -> i32) -> Vec<(DVec3, Panel)> {
    let (mesh, _) = source.panel_mesh().expect("a source");
    assert!(closed(&mesh), "open or non-manifold");
    let mut planar: Vec<usize> = (0..mesh.faces.len()).filter(|&f| !mesh.is_facet(f)).collect();
    planar.sort_by_key(|&f| rank(super::mesh::loop_normal(&mesh.points, &mesh.faces[f]).normalize()));
    let p = Paneling { faces: planar, thickness, joint, joints: HashMap::new() };
    panels(&mesh, &p).into_iter().map(|q| (q.frame.matrix3.z_axis, q)).collect()
}

/// The panel whose face looks along `normal`, built exact.
#[cfg(feature = "engine")]
fn facing(panels: &[(DVec3, Panel)], normal: DVec3) -> crate::Solid {
    let q = &panels.iter().find(|(n, _)| n.distance(normal) < 1e-9).expect("a panel facing so").1;
    q.built().unwrap_or_else(|e| panic!("panel of face {}: {e}", q.face)).solid
}

#[cfg(feature = "engine")]
fn close(volume: f64, expected: f64, what: &str) {
    assert!((volume - expected).abs() < 1e-6 * expected, "{what}: {volume} against {expected}");
}

/// A cylinder's caps lined: discs of its radius exactly, flush with it whatever the direction
/// or the joint (no straight edge to follow), each a cylinder's face and two levels.
#[cfg(feature = "engine")]
#[test]
fn a_cylinder_s_caps_are_exact_discs() {
    let cylinder = crate::Solid::new_cylinder(DVec3::ZERO, 300.0, 300.0).expect("a cylinder");
    let disc = std::f64::consts::PI * 300.0 * 300.0 * 18.0;
    for joint in [Joint::Flat, Joint::Mitre] {
        for thickness in [-18.0, 18.0] {
            let all = exact(&cylinder, thickness, joint);
            assert_eq!(all.len(), 2);
            for normal in [DVec3::Z, -DVec3::Z] {
                let s = facing(&all, normal);
                close(s.volume().unwrap(), disc, &format!("{joint:?} {thickness}"));
                assert_eq!(s.record().faces.len(), 3, "{joint:?} {thickness}");
            }
        }
    }
}

/// A box with four rounded vertical edges (600 × 400 × 300, r 80), its six planar faces lined,
/// the top first, the sides, the bottom last: each panel's rounds offset as its straight edges
/// (0079, point 2). The top runs through, flush with the source; the bottom butts against the
/// sides, its outline the source's offset by the thickness, out (r 98) or in (r 62).
#[cfg(feature = "engine")]
#[test]
fn rounds_are_offset_as_their_neighbours() {
    use crate::profile::Corner;
    use std::f64::consts::PI;
    let corner = |x: f64, y: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge: 0.0, fillet: 80.0, id };
    let profile = vec![corner(0.0, 0.0, 1), corner(600.0, 0.0, 2), corner(600.0, 400.0, 3), corner(0.0, 400.0, 4)];
    let source = crate::Solid::new_prism(DVec3::ZERO, &profile, 300.0).expect("a prism");
    // A rounded rectangle offset by d: its area.
    let area = |d: f64| (600.0 + 2.0 * d) * (400.0 + 2.0 * d) - (4.0 - PI) * (80.0 + d).powi(2);
    for thickness in [18.0, -18.0] {
        let all = exact(&source, thickness, Joint::Flat);
        assert_eq!(all.len(), 6);
        let d = thickness;
        // Which of top and bottom comes first is the mesh's order: the first one runs through,
        // flush; the last butts, offset.
        let (top, bottom) = (facing(&all, DVec3::Z), facing(&all, -DVec3::Z));
        let (tv, bv) = (top.volume().unwrap(), bottom.volume().unwrap());
        let (flush, offset) = (area(0.0) * 18.0, area(d) * 18.0);
        let (first, last) = if (tv - flush).abs() < (bv - flush).abs() { (tv, bv) } else { (bv, tv) };
        close(first, flush, &format!("{thickness}: the panel running through"));
        close(last, offset, &format!("{thickness}: the panel butting"));
        // Four sides, four rounds, two levels.
        assert_eq!(top.record().faces.len(), 10, "{thickness}");
        assert_eq!(bottom.record().faces.len(), 10, "{thickness}");
    }
}

/// With mitres, the sides' offset goes from 0 on the face to the thickness across it: a round's
/// edge is a cone following them, the bottom outward a rounded rectangle growing by d at height
/// d (volume ∫ A(d) dd).
#[cfg(feature = "engine")]
#[test]
fn a_mitre_makes_a_round_s_edge_a_cone() {
    use crate::profile::Corner;
    use std::f64::consts::PI;
    let corner = |x: f64, y: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge: 0.0, fillet: 80.0, id };
    let profile = vec![corner(0.0, 0.0, 1), corner(600.0, 0.0, 2), corner(600.0, 400.0, 3), corner(0.0, 400.0, 4)];
    let source = crate::Solid::new_prism(DVec3::ZERO, &profile, 300.0).expect("a prism");
    let perimeter = 2.0 * (440.0 + 240.0) + 2.0 * PI * 80.0;
    let a0 = 600.0 * 400.0 - (4.0 - PI) * 80.0 * 80.0;
    let t: f64 = 18.0;
    let outward = 18.0 * a0 + perimeter * t * t / 2.0 + PI * t.powi(3) / 3.0;
    let inward = 18.0 * a0 - perimeter * t * t / 2.0 + PI * t.powi(3) / 3.0;
    for (thickness, expected) in [(18.0, outward), (-18.0, inward)] {
        let all = exact(&source, thickness, Joint::Mitre);
        for normal in [DVec3::Z, -DVec3::Z] {
            close(facing(&all, normal).volume().unwrap(), expected, &format!("{thickness} {normal}"));
        }
    }
}

/// The rank of a face looking along `normal`: the caps (±Z) at `caps`, the others at 0.
#[cfg(feature = "engine")]
fn caps_at(caps: i32) -> impl Fn(DVec3) -> i32 {
    move |n: DVec3| if n.z.abs() > 0.5 { caps } else { 0 }
}

/// An L-shaped board (600 × 400, its arms 200 wide) whose inner corner is rounded (r 50, a
/// concave arc of the caps), lined inward: caps first, they run through, flush; sides first,
/// they butt, inset by the thickness, their round grown to r 68; the sides looking along +X
/// (x = 600 and the inner one, x = 300) last, the round between an inset side and a flush one
/// keeps the source's, a step at its end.
#[cfg(feature = "engine")]
#[test]
fn a_concave_round_is_offset_as_its_neighbours() {
    use crate::profile::Corner;
    use std::f64::consts::PI;
    let c = |x: f64, y: f64, fillet: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge: 0.0, fillet, id };
    let profile = vec![
        c(0.0, 0.0, 0.0, 1),
        c(600.0, 0.0, 0.0, 2),
        c(600.0, 200.0, 0.0, 3),
        c(300.0, 200.0, 50.0, 4),
        c(300.0, 400.0, 0.0, 5),
        c(0.0, 400.0, 0.0, 6),
    ];
    let source = crate::Solid::new_prism(DVec3::ZERO, &profile, 300.0).expect("a prism");
    let fillet = |r: f64| (1.0 - PI / 4.0) * r * r;
    let flush = (600.0 * 200.0 + 300.0 * 200.0 + fillet(50.0)) * 18.0;
    let inset = (564.0 * 164.0 + 264.0 * 200.0 + fillet(68.0)) * 18.0;
    for (normal, ranked) in [(DVec3::Z, caps_at(-1)), (-DVec3::Z, caps_at(-1))] {
        close(facing(&exact_in(&source, -18.0, Joint::Flat, ranked), normal).volume().unwrap(), flush, "caps first");
    }
    for normal in [DVec3::Z, -DVec3::Z] {
        close(facing(&exact_in(&source, -18.0, Joint::Flat, caps_at(1)), normal).volume().unwrap(), inset, "sides first");
    }
    let x_last = |n: DVec3| {
        if n.z.abs() > 0.5 {
            1
        } else if n.x > 0.5 {
            2
        } else {
            0
        }
    };
    let all = exact_in(&source, -18.0, Joint::Flat, x_last);
    // Inset but along x = 600 and x = 300 (flush); the round at r 50 from B (300, 250) to
    // A (350, 200), then a step down to the inset y = 182.
    let stepped = (582.0 * 164.0 + 282.0 * 200.0 + 50.0 * 18.0 + fillet(50.0)) * 18.0;
    for normal in [DVec3::Z, -DVec3::Z] {
        close(facing(&all, normal).volume().unwrap(), stepped, "the sides along +X last");
    }
}

/// The rounded box's bottom lined outward after its right side only: its right edge runs under
/// that side's edge (+18), the others stop on the outline; its two right rounds, between them,
/// keep the source's, a step at the right side's ends.
#[cfg(feature = "engine")]
#[test]
fn a_round_between_disagreeing_neighbours_keeps_the_source_s() {
    use crate::profile::Corner;
    use std::f64::consts::PI;
    let corner = |x: f64, y: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge: 0.0, fillet: 80.0, id };
    let profile = vec![corner(0.0, 0.0, 1), corner(600.0, 0.0, 2), corner(600.0, 400.0, 3), corner(0.0, 400.0, 4)];
    let source = crate::Solid::new_prism(DVec3::ZERO, &profile, 300.0).expect("a prism");
    let right_first = |n: DVec3| {
        if n.x > 0.5 {
            0
        } else if n.z < -0.5 {
            1
        } else {
            2
        }
    };
    let all = exact_in(&source, 18.0, Joint::Flat, right_first);
    let a0 = 600.0 * 400.0 - (4.0 - PI) * 80.0 * 80.0;
    close(facing(&all, -DVec3::Z).volume().unwrap(), (a0 + 18.0 * 240.0) * 18.0, "the bottom");
}

/// A half cylinder (a D): the arc meets the straight edge at a right angle, no tangent. The flat
/// side's panel and the caps build; a cap running through is the half disc exactly.
#[cfg(feature = "engine")]
#[test]
fn a_half_cylinder_s_caps_are_exact() {
    use crate::profile::Corner;
    use std::f64::consts::PI;
    let profile = vec![
        Corner { p: glam::DVec2::new(300.0, 0.0), bulge: 1.0, fillet: 0.0, id: 1 },
        Corner { p: glam::DVec2::new(-300.0, 0.0), bulge: 0.0, fillet: 0.0, id: 2 },
    ];
    let source = crate::Solid::new_prism(DVec3::ZERO, &profile, 300.0).expect("a prism");
    let half = PI * 300.0 * 300.0 / 2.0 * 18.0;
    for thickness in [-18.0, 18.0] {
        let all = exact(&source, thickness, Joint::Flat);
        assert_eq!(all.len(), 3, "two caps and the flat side");
        let caps: Vec<f64> = [DVec3::Z, -DVec3::Z].iter().map(|&n| facing(&all, n).volume().unwrap()).collect();
        assert!(caps.iter().any(|&v| (v - half).abs() < 1e-6 * half), "{thickness}: {caps:?} against {half}");
    }
}

/// A box whose front is bowed (an arc of the caps, 800 wide, 100 out or in, r 850, meeting the
/// sides at a corner), lined: the bottom, the two sides, then the top. Inward, the top butts
/// against the sides, its arc kept the source's (0079, point 2: offset as its neighbours only
/// where tangent to them); outward, it runs over them, its bow carried on over them. The sides'
/// edges along the bow follow it, a piece of its cylinder carried on across their thickness
/// (point 5).
#[cfg(feature = "engine")]
#[test]
fn a_bow_met_at_corners_keeps_the_source_s() {
    use crate::profile::Corner;
    let c = |x: f64, y: f64, bulge: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge, fillet: 0.0, id };
    // Out (convex, centre (400, 750)) or in (concave, centre (400, -750)).
    for (bulge, side) in [(0.25, 1.0), (-0.25, -1.0)] {
        let profile = vec![c(0.0, 0.0, bulge, 1), c(800.0, 0.0, 0.0, 2), c(800.0, 450.0, 0.0, 3), c(0.0, 450.0, 0.0, 4)];
        let source = crate::Solid::new_prism(DVec3::ZERO, &profile, 500.0).expect("a prism");
        let (mesh, _) = source.panel_mesh().expect("a source");
        let facing = |normal: DVec3| {
            (0..mesh.faces.len())
                .find(|&f| !mesh.is_facet(f) && super::mesh::loop_normal(&mesh.points, &mesh.faces[f]).normalize().distance(normal) < 1e-9)
                .expect("a face")
        };
        let faces = vec![facing(-DVec3::Z), facing(-DVec3::X), facing(DVec3::X), facing(DVec3::Z)];
        let volume_of = |all: &[Panel], f: usize| {
            let q = all.iter().find(|q| q.face == f).expect("a panel");
            let solid = q.built().unwrap_or_else(|e| panic!("{bulge}: panel of face {f}: {e}")).solid;
            // Two levels and four sides, one of them the bow's cylinder, whole.
            assert_eq!(solid.record().faces.len(), 6, "{bulge}: panel of face {f}");
            solid.volume().unwrap()
        };
        // The area between x = a and x = b, from the bow (r 850) to y = 450.
        let r: f64 = 850.0;
        let primitive = |u: f64| (u * (r * r - u * u).sqrt() + r * r * (u / r).asin()) / 2.0;
        let area = |a: f64, b: f64| (450.0 - side * 750.0) * (b - a) + side * (primitive(b - 400.0) - primitive(a - 400.0));
        let p = Paneling { faces: faces.clone(), thickness: -18.0, joint: Joint::Flat, joints: HashMap::new() };
        let all = panels(&mesh, &p);
        close(volume_of(&all, faces[0]), area(0.0, 800.0) * 18.0, &format!("{bulge}: the bottom, running through"));
        close(volume_of(&all, faces[1]), area(0.0, 18.0) * 482.0, &format!("{bulge}: the left side, its edge on the bow"));
        close(volume_of(&all, faces[2]), area(782.0, 800.0) * 482.0, &format!("{bulge}: the right side, its edge on the bow"));
        close(volume_of(&all, faces[3]), area(18.0, 782.0) * 18.0, &format!("{bulge}: the top, between the sides"));
        // Outward: the sides run under the top (518 long), the top over them.
        let p = Paneling { thickness: 18.0, ..p };
        let all = panels(&mesh, &p);
        close(volume_of(&all, faces[0]), area(0.0, 800.0) * 18.0, &format!("{bulge}: outward, the bottom"));
        close(volume_of(&all, faces[1]), area(-18.0, 0.0) * 518.0, &format!("{bulge}: outward, the left side"));
        close(volume_of(&all, faces[2]), area(800.0, 818.0) * 518.0, &format!("{bulge}: outward, the right side"));
        close(volume_of(&all, faces[3]), area(-18.0, 818.0) * 18.0, &format!("{bulge}: outward, the top"));
    }
}

/// A pie (a 60° slice of a cylinder, r 421.6), its caps then its flanks lined, the flanks mitred
/// where they meet on the axis: every panel builds, whatever the thickness and the direction.
/// The caps' arc cut ends on rays along the flanks' planes, the panel's sides, where SolidCore's
/// boolean fails by the case: a millimetre past them, else on them, else in turned axes (0079,
/// point 2). Each cap is the slice exactly.
#[cfg(feature = "engine")]
#[test]
fn a_pie_s_panels_build() {
    use crate::profile::Corner;
    let c = |x: f64, y: f64, bulge: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge, fillet: 0.0, id };
    let (r, h) = (421.61725619261597, 617.7420899244412);
    let drum = crate::Solid::new_prism(DVec3::ZERO, &[c(r, 0.0, 1.0, 1), c(-r, 0.0, 1.0, 2)], h).expect("a drum");
    let corner = (60f64.to_radians().cos() * 800.0, 60f64.to_radians().sin() * 800.0);
    let wedge = crate::Solid::new_prism(DVec3::ZERO, &[c(0.0, 0.0, 0.0, 1), c(800.0, 0.0, 0.0, 2), c(corner.0, corner.1, 0.0, 3)], h)
        .expect("a wedge");
    let source = drum.boolean(&wedge, crate::BooleanOp::Intersection).expect("a pie");
    let (mesh, _) = source.panel_mesh().expect("a source");
    let normal = |f: usize| super::mesh::loop_normal(&mesh.points, &mesh.faces[f]).normalize();
    let planar: Vec<usize> = (0..mesh.faces.len()).filter(|&f| !mesh.is_facet(f)).collect();
    let cap = |z: f64| *planar.iter().find(|&&f| (normal(f).z - z).abs() < 1e-6).expect("a cap");
    let flanks: Vec<usize> = planar.iter().copied().filter(|&f| normal(f).z.abs() < 0.5).collect();
    assert_eq!(flanks.len(), 2);
    let faces = vec![cap(1.0), cap(-1.0), flanks[0], flanks[1]];
    let joints: HashMap<_, _> = mesh.edges_between(flanks[0], flanks[1]).into_iter().map(|e| (e, Joint::Mitre)).collect();
    for t in [-18.0, -38.0, 18.0, 38.0] {
        let p = Paneling { faces: faces.clone(), thickness: t, joint: Joint::Flat, joints: joints.clone() };
        let all = panels(&mesh, &p);
        assert_eq!(all.len(), 4, "{t}");
        for q in &all {
            let solid = q.built().unwrap_or_else(|e| panic!("{t}: panel of face {}: {e}", q.face)).solid;
            if faces[..2].contains(&q.face) {
                close(solid.volume().unwrap(), std::f64::consts::PI * r * r / 6.0 * t.abs(), &format!("{t}: a cap"));
            }
        }
    }
}

/// Each panel of a drawn box made by the kernel task's way: the faces by name, the panel built
/// in its axes; the volumes the corpus's, its faces named — the face lined, the face across, the
/// sides by the source's faces.
#[cfg(feature = "engine")]
#[test]
fn a_drawn_box_is_panelled_by_its_face_names() {
    use crate::names::{FaceName, InputNames};
    let solid = drawn_box();
    let names = InputNames::Recipe(None);
    let tags = source_tags(solid.record(), &names);
    let (mesh, records) = PanelMesh::from_record(solid.record()).unwrap();
    let order: Vec<_> = records.iter().map(|&r| tags[r as usize][0].clone()).collect();
    let mut litres = 0.0;
    let plain = Paneling { faces: (0..6).collect(), thickness: -18.0, joint: Joint::Flat, joints: HashMap::new() };
    let computed = panels(&mesh, &plain);
    for (i, key) in order.iter().enumerate() {
        let task = PanelTask {
            faces: order.clone(),
            thickness: -18.0,
            joint: Joint::Flat,
            joints: Vec::new(),
            key: key.clone(),
            candidates: Vec::new(),
            mirrored: false,
        };
        let (panel, map, made) = solid.panel_named(&names, &task).expect("a panel");
        // Its axes the panel's own.
        let frame = computed.iter().find(|p| p.face == i).unwrap().frame;
        assert!(made.frame.abs_diff_eq(frame, 1e-9));
        assert!(made.equal.is_none());
        litres += panel.volume().unwrap() / 1e6;
        // Built in its axes: its thickness along blue.
        let (lo, hi) = panel.bounds().unwrap();
        assert!(((hi - lo).z - 18.0).abs() < 1e-6, "{i}: {lo} {hi}");
        let map = map.expect("a face map");
        assert_eq!(map.len(), panel.record().faces.len());
        assert!(map.iter().all(|t| t.len() == 1), "{i}: a face unnamed or twice: {map:?}");
        let levels = map.iter().filter(|t| t[0].path == vec![PANEL_LEVEL]).count();
        assert_eq!(levels, 2);
        assert!(map.iter().any(|t| t[0].face == FaceName::Bottom) && map.iter().any(|t| t[0].face == FaceName::Top));
        assert!(map.iter().filter(|t| t[0].path.first() == Some(&PANEL_SOURCE)).count() == 4);
    }
    assert!((litres - 18.16).abs() < 0.01, "{litres}");
}

/// A rounded box's top made by the kernel task's way: each face named once, its rounds' edge
/// faces by the source's rounds, one each, under the source's path as a straight edge's
/// (docs/decisions/0079-paneling-exact-curved-edges.md).
#[cfg(feature = "engine")]
#[test]
fn a_round_s_edge_is_named_by_the_source_s_round() {
    use crate::names::InputNames;
    use crate::profile::Corner;
    let corner = |x: f64, y: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge: 0.0, fillet: 80.0, id };
    let profile = vec![corner(0.0, 0.0, 1), corner(600.0, 0.0, 2), corner(600.0, 400.0, 3), corner(0.0, 400.0, 4)];
    let solid = crate::Solid::new_prism(DVec3::ZERO, &profile, 300.0).expect("a prism");
    let names = InputNames::Recipe(None);
    let tags = source_tags(solid.record(), &names);
    let (mesh, records) = solid.panel_mesh().unwrap();
    let planar: Vec<usize> = (0..mesh.faces.len()).filter(|&f| !mesh.is_facet(f)).collect();
    let order: Vec<_> = planar.iter().map(|&f| tags[records[f] as usize][0].clone()).collect();
    let top = planar.iter().position(|&f| super::mesh::loop_normal(&mesh.points, &mesh.faces[f]).normalize().z > 0.5).unwrap();
    let rounds: Vec<_> = (0..mesh.faces.len()).filter(|&f| mesh.is_facet(f)).map(|f| tags[records[f] as usize][0].clone()).collect();
    for thickness in [-18.0, 18.0] {
        let task = PanelTask {
            faces: order.clone(),
            thickness,
            joint: Joint::Flat,
            joints: Vec::new(),
            key: order[top].clone(),
            candidates: Vec::new(),
            mirrored: false,
        };
        let (panel, map, _) = solid.panel_named(&names, &task).expect("a panel");
        let map = map.expect("a face map");
        let r = panel.record();
        assert_eq!(map.len(), r.faces.len());
        assert!(map.iter().all(|t| t.len() == 1), "{thickness}: a face unnamed or twice: {map:?}");
        let curved: Vec<_> = (0..r.faces.len()).filter(|&i| super::engine::plane_of(&r.faces[i].surface).is_none()).collect();
        assert_eq!(curved.len(), 4, "{thickness}");
        let mut seen = Vec::new();
        for &i in &curved {
            let t = &map[i][0];
            assert_eq!(t.path.first(), Some(&PANEL_SOURCE), "{thickness}: {t:?}");
            let source = rounds
                .iter()
                .find(|s| crate::names::under(&[PANEL_SOURCE], s) == *t)
                .unwrap_or_else(|| panic!("{thickness}: {t:?} no round's"));
            assert!(!seen.contains(source), "{thickness}: two edges named {source:?}");
            seen.push(source.clone());
        }
    }
}

/// Panels along arcs found equal only when they are: one laid on the other by the placement
/// found, the same solid (its bounds there and its volume) — their polyhedra, loose along the
/// arcs, may be equal while their arcs are not.
#[cfg(feature = "engine")]
#[test]
fn panels_along_arcs_are_equal_only_with_their_arcs() {
    use crate::profile::Corner;
    let c = |x: f64, y: f64, fillet: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge: 0.0, fillet, id };
    let sources = [
        vec![c(0.0, 0.0, 0.0, 1), c(600.0, 0.0, 0.0, 2), c(600.0, 400.0, 80.0, 3), c(0.0, 400.0, 0.0, 4)],
        vec![c(0.0, 0.0, 80.0, 1), c(600.0, 0.0, 0.0, 2), c(600.0, 400.0, 80.0, 3), c(0.0, 400.0, 0.0, 4)],
        vec![
            c(0.0, 0.0, 0.0, 1),
            c(600.0, 0.0, 0.0, 2),
            c(600.0, 200.0, 0.0, 3),
            c(300.0, 200.0, 50.0, 4),
            c(300.0, 400.0, 0.0, 5),
            c(0.0, 400.0, 0.0, 6),
        ],
    ];
    let mut equal = 0;
    for profile in &sources {
        let source = crate::Solid::new_prism(DVec3::ZERO, profile, 300.0).expect("a prism");
        let (mesh, _) = source.panel_mesh().unwrap();
        let planar: Vec<usize> = (0..mesh.faces.len()).filter(|&f| !mesh.is_facet(f)).collect();
        let mut caps_first = planar.clone();
        caps_first.sort_by_key(|&f| super::mesh::loop_normal(&mesh.points, &mesh.faces[f]).z.abs() < 1e-6);
        for (order, thickness) in [(&planar, -18.0), (&planar, 18.0), (&caps_first, -18.0), (&caps_first, 18.0)] {
            let p = Paneling { faces: order.clone(), thickness, joint: Joint::Flat, joints: HashMap::new() };
            let all = panels(&mesh, &p);
            let curved: Vec<&Panel> = all.iter().filter(|q| !q.cuts.is_empty()).collect();
            for a in &curved {
                for b in &curved {
                    if a.face == b.face {
                        continue;
                    }
                    let Some(t) = a.congruent(b, true) else { continue };
                    equal += 1;
                    let (sa, sb) = (a.built().unwrap().solid, b.built().unwrap().solid);
                    // Both in the source's space: b laid by t on a.
                    let placed_b = sb.transformed(&(t * b.frame)).unwrap();
                    let placed_a = sa.transformed(&a.frame).unwrap();
                    let (la, ha) = placed_a.bounds().unwrap();
                    let (lb, hb) = placed_b.bounds().unwrap();
                    assert!(la.distance(lb) < 0.01 && ha.distance(hb) < 0.01, "{} onto {}: {la} {ha} against {lb} {hb}", b.face, a.face);
                    let (va, vb) = (sa.volume().unwrap(), sb.volume().unwrap());
                    assert!((va - vb).abs() < 1e-6 * va, "{} onto {}: {va} against {vb}", b.face, a.face);
                }
            }
        }
    }
    assert!(equal > 0, "some equal");
}

/// A box's bottom and top, lined first, are equal: mirrored when a mirror may be used (OCL's
/// « Pose en miroir », the placement nearest the identity), else turned half round; a side is
/// not equal to them.
#[test]
fn equal_panels_lie_on_one_another() {
    let (mesh, names) = shape("cube");
    let p = Paneling { faces: (0..6).collect(), thickness: -18.0, joint: Joint::Flat, joints: HashMap::new() };
    let panels = panels(&mesh, &p);
    let of = |n: &str| panels.iter().find(|q| q.face == names[n]).unwrap();
    let (bottom, top, side) = (of("bottom"), of("top"), of("side0"));
    let mirrored = top.congruent(bottom, true).expect("equal");
    assert!(mirrored.matrix3.determinant() < 0.0);
    let turned = top.congruent(bottom, false).expect("equal");
    assert!(turned.matrix3.determinant() > 0.0);
    for t in [mirrored, turned] {
        // The bottom's front face, outside, onto the top's.
        assert!(t.transform_point3(bottom.front).distance(top.front) < 1e-6);
    }
    assert!(side.congruent(bottom, true).is_none());
}

/// A panel's axes: blue on the outward normal of its face, red along its longest edge.
#[test]
fn a_panel_has_its_face_s_axes() {
    let (mesh, names) = shape("L");
    let p = Paneling { faces: vec![names["bottom"]], thickness: -18.0, joint: Joint::Flat, joints: HashMap::new() };
    let panel = &panels(&mesh, &p)[0];
    assert!(panel.frame.matrix3.z_axis.distance(DVec3::NEG_Z) < 1e-9);
    let x = panel.frame.matrix3.x_axis;
    assert!((x.x.abs() - 1.0).abs() < 1e-9 || (x.y.abs() - 1.0).abs() < 1e-9, "{x}");
    assert!((panel.frame.matrix3.determinant() - 1.0).abs() < 1e-9);
}

/// [`crate::Task::Panel`] in a job, through its messages (as the web worker gets it): the panel
/// with its face map.
#[cfg(feature = "engine")]
#[test]
fn a_panel_task_makes_its_panel() {
    use std::sync::Arc;

    use crate::names::InputNames;
    use crate::{Job, Output, SlabNames, Task};
    let solid = drawn_box();
    let names = InputNames::Recipe(None);
    let tags = source_tags(solid.record(), &names);
    let (mesh, records) = PanelMesh::from_record(solid.record()).unwrap();
    // The first face and the one across from it lined first: both run through, equal.
    let normal = |f: usize| newell_usize(&mesh.points, &mesh.faces[f]).normalize();
    let across = (1..6).find(|&f| normal(f).dot(normal(0)) < -0.99).expect("the face across");
    let mut faces = vec![0, across];
    faces.extend((1..6).filter(|&f| f != across));
    let order: Vec<_> = faces.iter().map(|&f| tags[records[f] as usize][0].clone()).collect();
    let panel = PanelTask {
        faces: order.clone(),
        thickness: -18.0,
        joint: Joint::Flat,
        joints: Vec::new(),
        key: order[1].clone(),
        candidates: vec![order[2].clone(), order[0].clone()],
        mirrored: true,
    };
    let job = Job {
        inputs: vec![Arc::new(solid)],
        tasks: vec![Task::Panel { solid: 0, names: SlabNames::Given(names), panel: Box::new(panel) }],
    };
    let job: Job = crate::decode(&crate::encode(&job).unwrap()).unwrap();
    let result = crate::run(&job);
    match result.as_deref() {
        Ok([Output::Panel { solid, faces: Some(faces), made, .. }]) => {
            // It runs through: its face's area by the thickness, in its own axes.
            let area = newell_usize(&mesh.points, &mesh.faces[across]).length() / 2.0;
            assert!((solid.volume().unwrap() - area * 18.0).abs() < 1e-3);
            assert_eq!(faces.len(), 6);
            assert!(made.frame.matrix3.z_axis.distance(normal(across)) < 1e-9);
            // Equal to the second candidate (the first face), mirrored onto it.
            let (which, t) = made.equal.expect("equal");
            assert_eq!(which, 1);
            assert!(t.matrix3.determinant() < 0.0);
        }
        other => panic!("{other:?}"),
    }
}

/// A panel's triangles cover its faces, no more: each within its box.
#[test]
fn a_panel_s_triangles_lie_on_it() {
    let (mesh, _) = shape("L");
    let p = Paneling { faces: (0..mesh.faces.len()).collect(), thickness: -18.0, joint: Joint::Flat, joints: HashMap::new() };
    for panel in panels(&mesh, &p) {
        let corners: Vec<DVec3> = panel.faces.iter().flat_map(|(f, _)| f.iter().copied()).collect();
        let (lo, hi) = corners.iter().fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(l, h), c| (l.min(*c), h.max(*c)));
        let tris = panel.triangles();
        assert!(!tris.is_empty());
        for t in &tris {
            for c in t {
                assert!(c.cmpge(lo - 1e-3).all() && c.cmple(hi + 1e-3).all(), "face {}: {c} out of {lo} {hi}", panel.face);
            }
        }
        // Their area, the faces' own.
        let area: f64 = tris.iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).length() / 2.0).sum();
        let faces: f64 = panel.faces.iter().map(|(f, _)| newell(f, &(0..f.len() as u32).collect::<Vec<_>>()).length() / 2.0).sum();
        assert!((area - faces).abs() < 1e-3 * faces, "face {}: {area} against {faces}", panel.face);
    }
}

/// Timings of a curved source (ignored; run with `cargo nextest run --workspace
/// bench_curved_source --run-ignored only --no-capture`): its mesh, its panels computed, their
/// exact solids (their arcs cut) — a cylinder's facets, long and thin, once cost most of it.
#[cfg(feature = "engine")]
#[test]
#[ignore]
fn bench_curved_source() {
    use crate::profile::Corner;
    use std::time::Instant;
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let corner = |x: f64, y: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge: 0.0, fillet: 80.0, id };
    let profile = vec![corner(0.0, 0.0, 1), corner(600.0, 0.0, 2), corner(600.0, 400.0, 3), corner(0.0, 400.0, 4)];
    let l = |x: f64, y: f64, fillet: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge: 0.0, fillet, id };
    let l_profile = vec![
        l(0.0, 0.0, 0.0, 1),
        l(600.0, 0.0, 0.0, 2),
        l(600.0, 200.0, 0.0, 3),
        l(300.0, 200.0, 50.0, 4),
        l(300.0, 400.0, 0.0, 5),
        l(0.0, 400.0, 0.0, 6),
    ];
    let sources = [
        ("box, 4 rounded corners", crate::Solid::new_prism(DVec3::ZERO, &profile, 300.0).expect("a prism")),
        ("cylinder Ø 600", crate::Solid::new_cylinder(DVec3::ZERO, 300.0, 300.0).expect("a cylinder")),
        ("L, concave round", crate::Solid::new_prism(DVec3::ZERO, &l_profile, 300.0).expect("a prism")),
    ];
    for (name, solid) in sources {
        let t = Instant::now();
        let display = solid.display().expect("a display");
        let display_ms = ms(t);
        let t = Instant::now();
        let (mesh, _) = PanelMesh::from_faceted(solid.record(), &display.mesh).expect("a source");
        let mesh_ms = ms(t);
        let planar: Vec<usize> = (0..mesh.faces.len()).filter(|&f| !mesh.is_facet(f)).collect();
        let facets = mesh.faces.len() - planar.len();
        let p = Paneling { faces: planar, thickness: -18.0, joint: Joint::Flat, joints: HashMap::new() };
        let t = Instant::now();
        let all = panels(&mesh, &p);
        let panels_ms = ms(t);
        let t = Instant::now();
        let mut faces = 0;
        for q in &all {
            faces += q.built().expect("a solid").solid.record().faces.len();
        }
        let solids_ms = ms(t);
        eprintln!(
            "{name:<24} {facets:>4} facets  display {display_ms:>7.1} ms  mesh {mesh_ms:>7.1} ms  panels {panels_ms:>6.1} ms  solids {solids_ms:>6.1} ms ({faces} faces)"
        );
    }
}

/// An L-shaped board whose inner corner is rounded (a concave arc of its caps), every planar
/// face lined: each panel builds, the caps first or last, inward or outward, flat or mitred, and
/// inward stays within the board. A side the round leaves tangent makes no reflex corner with
/// the cap: by its first chord, a turn of a few degrees, it did, and its zone, along a plane
/// nearly the side's, cut the side's panel to a sliver. With mitres, the round's chords tilt as
/// its edge's offset does across the thickness: square, they met the neighbour far off, a cap
/// running past the board.
#[cfg(feature = "engine")]
#[test]
fn an_l_with_a_concave_round_makes_every_panel() {
    use crate::profile::Corner;
    let c = |x: f64, y: f64, fillet: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge: 0.0, fillet, id };
    let profile = vec![
        c(0.0, 0.0, 0.0, 1),
        c(600.0, 0.0, 0.0, 2),
        c(600.0, 200.0, 0.0, 3),
        c(300.0, 200.0, 50.0, 4),
        c(300.0, 400.0, 0.0, 5),
        c(0.0, 400.0, 0.0, 6),
    ];
    let source = crate::Solid::new_prism(DVec3::ZERO, &profile, 300.0).expect("a prism");
    for caps in [-1, 1] {
        for thickness in [-18.0, 18.0] {
            for joint in [Joint::Flat, Joint::Mitre] {
                let all = exact_in(&source, thickness, joint, caps_at(caps));
                assert_eq!(all.len(), 8, "{caps} {thickness} {joint:?}");
                for (n, q) in &all {
                    let b = q.built().unwrap_or_else(|e| panic!("{caps} {thickness} {joint:?}: the panel along {n}: {e}"));
                    assert!(b.solid.volume().unwrap() > 0.0);
                    if thickness < 0.0 {
                        let (lo, hi) = b.solid.transformed(&q.frame).unwrap().bounds().unwrap();
                        let inside = lo.cmpge(DVec3::splat(-0.01)).all() && hi.cmple(DVec3::new(600.01, 400.01, 300.01)).all();
                        assert!(inside, "{caps} {joint:?}: the panel along {n} runs past the board: {lo} {hi}");
                    }
                }
            }
        }
    }
}

/// A concave polygon (an L) as triangles: its area, none outside it — a fan from a corner ran
/// across the L's notch (the hovered face's shade).
#[test]
fn a_concave_polygon_is_triangulated_within_it() {
    let l = [(0.0, 0.0), (600.0, 0.0), (600.0, 200.0), (300.0, 200.0), (300.0, 400.0), (0.0, 400.0)].map(|(x, y)| DVec3::new(x, y, 300.0));
    let tris = super::triangles(&l);
    let area: f64 = tris.iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).z / 2.0).sum();
    assert!((area - 180_000.0).abs() < 1e-6, "{area}");
    for t in &tris {
        let c = (t[0] + t[1] + t[2]) / 3.0;
        assert!(!(c.x > 300.0 && c.y > 200.0), "a triangle in the notch: {t:?}");
    }
}

/// The pie's top, 1 mm thin, in any order with its flanks, inward and outward: it builds, its
/// arc exact — a square sided panel is its outline extruded, no boolean (SolidCore's failed on
/// such thin plates by the order, 0079 point 2); lined first, the slice exactly.
#[cfg(feature = "engine")]
#[test]
fn a_pie_s_thin_top_builds_in_any_order() {
    use crate::profile::Corner;
    let c = |x: f64, y: f64, bulge: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge, fillet: 0.0, id };
    let (r, h) = (421.61725619261597, 617.7420899244412);
    let drum = crate::Solid::new_prism(DVec3::ZERO, &[c(r, 0.0, 1.0, 1), c(-r, 0.0, 1.0, 2)], h).expect("a drum");
    let corner = (60f64.to_radians().cos() * 800.0, 60f64.to_radians().sin() * 800.0);
    let wedge = crate::Solid::new_prism(DVec3::ZERO, &[c(0.0, 0.0, 0.0, 1), c(800.0, 0.0, 0.0, 2), c(corner.0, corner.1, 0.0, 3)], h)
        .expect("a wedge");
    let source = drum.boolean(&wedge, crate::BooleanOp::Intersection).expect("a pie");
    let (mesh, _) = source.panel_mesh().expect("a source");
    let normal = |f: usize| super::mesh::loop_normal(&mesh.points, &mesh.faces[f]).normalize();
    let planar: Vec<usize> = (0..mesh.faces.len()).filter(|&f| !mesh.is_facet(f)).collect();
    let by = |n: DVec3| *planar.iter().find(|&&f| normal(f).distance(n) < 1e-6).expect("a face");
    let (top, bottom, red) = (by(DVec3::Z), by(-DVec3::Z), by(-DVec3::Y));
    let other = *planar.iter().find(|&&f| f != top && f != bottom && f != red).expect("the other flank");
    let joints: HashMap<_, _> = mesh.edges_between(red, other).into_iter().map(|e| (e, Joint::Mitre)).collect();
    let orders = [vec![red, top], vec![other, top], vec![top, other], vec![other, red, top, bottom], vec![top, bottom, red, other]];
    for faces in orders {
        for t in [-1.0, 1.0, -18.0, 18.0] {
            let p = Paneling { faces: faces.clone(), thickness: t, joint: Joint::Flat, joints: joints.clone() };
            let q = panels(&mesh, &p).into_iter().find(|q| q.face == top).expect("the top's panel");
            let solid = q.built().unwrap_or_else(|e| panic!("{faces:?} {t}: {e}")).solid;
            if faces[0] == top {
                close(solid.volume().unwrap(), std::f64::consts::PI * r * r / 6.0 * t.abs(), &format!("{faces:?} {t}"));
            }
        }
    }
}

/// Timings of the jobs generators send (ignored; run with `cargo nextest run --workspace
/// bench_generator_jobs --run-ignored only --no-capture`): a paneling's panels, one task each,
/// the keys before as candidates (« Réutiliser les pièces »); a slicing's slabs, each compared
/// with those before (docs/model/generators.md#recomputing).
#[cfg(feature = "engine")]
#[test]
#[ignore]
fn bench_generator_jobs() {
    use std::sync::Arc;
    use std::time::Instant;

    use crate::names::InputNames;
    use crate::profile::Corner;
    use crate::{Bound, Job, SlabNames, Task};
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let polygon = |n: u32, fillet: f64| -> Vec<Corner> {
        (0..n)
            .map(|k| {
                let a = std::f64::consts::TAU * f64::from(k) / f64::from(n);
                Corner { p: glam::DVec2::new(400.0 * a.cos(), 400.0 * a.sin()), bulge: 0.0, fillet, id: k + 1 }
            })
            .collect()
    };
    let sources = [
        ("box", drawn_box()),
        ("prism, 24 sides", crate::Solid::new_prism(DVec3::ZERO, &polygon(24, 0.0), 300.0).expect("a prism")),
        ("box, 4 rounded corners", crate::Solid::new_prism(DVec3::ZERO, &polygon(4, 80.0), 300.0).expect("a prism")),
    ];
    for (name, solid) in sources {
        let names = InputNames::Recipe(None);
        let tags = source_tags(solid.record(), &names);
        let (mesh, records) = solid.panel_mesh().expect("a source");
        let order: Vec<_> =
            (0..mesh.faces.len()).filter(|&f| !mesh.is_facet(f)).filter_map(|f| tags[records[f] as usize].first().cloned()).collect();
        let tasks = (0..order.len())
            .map(|k| {
                let panel = PanelTask {
                    faces: order.clone(),
                    thickness: -18.0,
                    joint: Joint::Flat,
                    joints: Vec::new(),
                    key: order[k].clone(),
                    candidates: order[..k].to_vec(),
                    mirrored: true,
                };
                Task::Panel { solid: 0, names: SlabNames::Given(names.clone()), panel: Box::new(panel) }
            })
            .collect();
        let job = Job { inputs: vec![Arc::new(solid)], tasks };
        let t = Instant::now();
        crate::run(&job).expect("the panels");
        eprintln!("panels  {name:<24} {:>3} panels  {:>8.1} ms", order.len(), ms(t));
    }
    // A board sliced in n equal slabs: each slab, then each compared with those before.
    for n in [8u32, 24] {
        let board = crate::Solid::new_box(DVec3::ZERO, DVec3::new(2400.0, 200.0, 20.0)).expect("a board");
        let frame = DAffine3::from_cols(DVec3::Y, DVec3::Z, DVec3::X, DVec3::ZERO);
        let cut = |k: u32| if k == 0 || k == n { Bound::Open } else { Bound::At(2400.0 * f64::from(k) / f64::from(n)) };
        let mut tasks: Vec<Task> = (0..n).map(|k| Task::Slab { solid: 0, frame, lower: cut(k), upper: cut(k + 1), names: None }).collect();
        let slabs = Job { inputs: vec![Arc::new(board.clone())], tasks: tasks.clone() };
        let t = Instant::now();
        crate::run(&slabs).expect("the slabs");
        eprintln!("slabs   board in {n:<17} {n:>3} slabs   {:>8.1} ms, made alone", ms(t));
        for k in 1..n {
            tasks.push(Task::Congruent { solid: crate::EARLIER | k, candidates: (0..k).map(|j| crate::EARLIER | j).collect() });
        }
        let job = Job { inputs: vec![Arc::new(board)], tasks };
        let t = Instant::now();
        crate::run(&job).expect("the slabs");
        eprintln!("slabs   board in {n:<17} {n:>3} slabs   {:>8.1} ms", ms(t));
    }
}

#[cfg(feature = "engine")]
/// Every face of a faceted source (a pie, an L with a bowed and a hollow side) and of its panels
/// is filled whole for its preview — one with a coordinate next to 0 (1e-47) was left empty.
#[test]
fn every_face_and_panel_preview_fills_whole() {
    use crate::profile::Corner;
    let c = |x: f64, y: f64, bulge: f64, id: u32| Corner { p: glam::DVec2::new(x, y), bulge, fillet: 0.0, id };
    let (r, h) = (421.6, 617.7);
    let drum = crate::Solid::new_prism(DVec3::ZERO, &[c(r, 0.0, 1.0, 1), c(-r, 0.0, 1.0, 2)], h).unwrap();
    let corner = (60f64.to_radians().cos() * 800.0, 60f64.to_radians().sin() * 800.0);
    let wedge =
        crate::Solid::new_prism(DVec3::ZERO, &[c(0.0, 0.0, 0.0, 1), c(800.0, 0.0, 0.0, 2), c(corner.0, corner.1, 0.0, 3)], h).unwrap();
    let pie = drum.boolean(&wedge, crate::BooleanOp::Intersection).unwrap();
    let l = crate::Solid::new_prism(
        DVec3::ZERO,
        &[
            c(0.0, 0.0, 0.3, 1),
            c(600.0, 0.0, 0.0, 2),
            c(600.0, 200.0, -0.4, 3),
            c(300.0, 200.0, 0.0, 4),
            c(300.0, 400.0, 0.0, 5),
            c(0.0, 400.0, 0.0, 6),
        ],
        300.0,
    )
    .unwrap();
    let check = |poly: &[DVec3], what: &str| {
        let n = poly.len();
        let mut nv = DVec3::ZERO;
        for i in 0..n {
            nv += poly[i].cross(poly[(i + 1) % n]);
        }
        let want = nv.length() / 2.0;
        let got: f64 = super::triangles(poly).iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).length() / 2.0).sum();
        assert!((got - want).abs() <= 1e-6 * want.max(1.0), "{what}: {n} points, {got} vs {want}");
    };
    for (name, source) in [("pie", &pie), ("l", &l)] {
        let (mesh, _) = source.panel_mesh().unwrap();
        for (f, face) in mesh.faces.iter().enumerate() {
            let poly: Vec<DVec3> = face.iter().map(|&i| mesh.points[i]).collect();
            check(&poly, &format!("{name} face {f}"));
        }
        let planar: Vec<usize> = (0..mesh.faces.len()).filter(|&f| !mesh.is_facet(f)).collect();
        for t in [18.0, -18.0] {
            let p = Paneling { faces: planar.clone(), thickness: t, joint: Joint::Flat, joints: HashMap::new() };
            for q in panels(&mesh, &p) {
                for (poly, _) in &q.faces {
                    check(poly, &format!("{name} panel {} {t}", q.face))
                }
            }
        }
    }
}
