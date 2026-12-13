//! « Panneauter »'s panels (docs/tools/paneling.md, docs/decisions/0078-generators-parts-made-from-a-source.md
//! point 30): OpenCutList's `CommonPanelingComputeWorker` ported — its algorithm, with Skraft's
//! thresholds in millimetres (`geom`).
//!
//! The source is a polyhedral mesh (its planar faces' outer loops); each face picked, in order,
//! gives a panel between its plane and that plane offset by the thickness, bounded by one plane
//! per edge of its face — the bisector for a mitre; for a flat joint, the neighbour's plane
//! offset by the thickness when the neighbour comes earlier (this panel butts against it), else
//! the neighbour's plane (it runs through) —, faces meeting it at a vertex only bounding it
//! too, reflex corners and joints that disagree settled by the zones a panel gives up. A panel
//! comes out as its sections on the two levels and its sides, made a [`Polyhedron`].

mod compute;
mod congruent;
#[cfg(feature = "engine")]
mod engine;
mod geom;
mod mesh;
mod named;
mod sides;
mod source;

use std::collections::HashMap;

use glam::{DAffine3, DMat3, DVec3};
use serde::{Deserialize, Serialize};

use crate::{PolyFace, Polyhedron};

pub use mesh::Edge;
pub use named::{PANEL_LEVEL, PANEL_SOURCE, PANEL_ZONE, PanelMade, PanelTask, source_tags};
pub use source::SourceError;

/// The joint along an edge between two panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Joint {
    /// The earlier panel runs through, the later butts against it.
    Flat,
    /// Both cut along the bisector.
    Mitre,
}

/// A closed polyhedral source (mm): points, and each face's outer loop turning counter-clockwise
/// about its outward normal, two faces sharing an edge sharing its two points. A curved face of
/// the solid is cut in facets, as OpenCutList's SketchUp mesh has them: they bound their
/// neighbours, never lined.
#[derive(Clone, Debug, Default)]
pub struct PanelMesh {
    pub points: Vec<DVec3>,
    pub faces: Vec<Vec<usize>>,
    /// Which faces are facets of a curved face (empty: none).
    pub facets: Vec<bool>,
    /// The circles of the planar faces' circular edges (docs/decisions/0079-paneling-exact-curved-edges.md).
    pub circles: Vec<Circle>,
    /// Each edge of a planar face's loop along a circular edge (a chord of it), with its circle.
    pub chords: HashMap<Edge, usize>,
    /// The cylinders of the curved faces that are.
    pub cylinders: Vec<Cylinder>,
    /// Each facet of a cylinder, with it.
    pub facet_cylinders: HashMap<usize, usize>,
}

/// A cylinder a curved face of the source lies on (mm): a point of its axis, its unit
/// direction, its radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    pub point: DVec3,
    pub axis: DVec3,
    pub radius: f64,
}

/// The circle a circular edge of the source lies on (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub centre: DVec3,
    pub radius: f64,
}

impl PanelMesh {
    /// Is face `f` a facet of a curved face?
    pub fn is_facet(&self, f: usize) -> bool {
        self.facets.get(f).copied().unwrap_or(false)
    }
}

impl PanelMesh {
    /// The edge between faces `a` and `b`, if they share one.
    pub fn edge_between(&self, a: usize, b: usize) -> Option<Edge> {
        self.edges_between(a, b).into_iter().next()
    }

    /// The edges between faces `a` and `b`: several where a point splits their edge.
    pub fn edges_between(&self, a: usize, b: usize) -> Vec<Edge> {
        let eb = self.ring_edges(b);
        self.ring_edges(a).into_iter().filter(|e| eb.contains(e)).collect()
    }

    /// The edges of face `f`'s loop, in its order.
    pub fn ring_edges(&self, f: usize) -> Vec<Edge> {
        let ring = &self.faces[f];
        (0..ring.len()).map(|i| mesh::edge_key(ring[i], ring[(i + 1) % ring.len()])).collect()
    }

    fn mesh(&self) -> mesh::Mesh {
        mesh::Mesh::new(self.points.clone(), self.faces.clone(), &self.facets)
    }
}

/// What to panel and how.
#[derive(Clone, Debug)]
pub struct Paneling {
    /// The faces, in the order of the panels: with a flat joint, the earlier runs through.
    pub faces: Vec<usize>,
    /// Signed (mm): outward along the faces' normals when positive, inward when negative.
    pub thickness: f64,
    pub joint: Joint,
    /// The edges whose joint is not `joint`.
    pub joints: HashMap<Edge, Joint>,
}

/// What a face of a panel is, for its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PanelFace {
    /// On the face it lines.
    Ground,
    /// Across, at the thickness.
    Up,
    /// A side, made on the plane a face of the source gives (the face across an edge, or met
    /// at a vertex), or on a zone given up (`None`).
    Side(Option<usize>),
}

/// One panel (mm, the source's space).
#[derive(Clone, Debug)]
pub struct Panel {
    /// The face of the source it lines.
    pub face: usize,
    /// Its faces, each a polygon and what it is.
    pub faces: Vec<(Vec<DVec3>, PanelFace)>,
    /// Its axes, OpenCutList's: blue on the outward normal of the face it lines, red along that
    /// face's longest outer edge (run as its loop runs), the origin at the face's centroid.
    pub frame: DAffine3,
    /// The centroid of its front face's corners: the one outside the source (on the face it
    /// lines when inward, across when outward).
    pub front: DVec3,
    /// What its face's arcs cut off it: its faces are loose along them
    /// (docs/decisions/0079-paneling-exact-curved-edges.md).
    pub cuts: Vec<ArcCut>,
    /// What lies past a straight edge's side at the end of a concave run of arcs, cut off too:
    /// each a box by its corners (bit 0: along the edge, 1: out of the face, 2: across the
    /// thickness).
    pub wedges: Vec<[DVec3; 8]>,
}

/// The cut an arc of a face's outline makes in that face's panel: what lies beyond its edge,
/// offset as its neighbours are, between the rays from its centre through its ends, is taken off
/// (docs/decisions/0079-paneling-exact-curved-edges.md). Also the cut a cylinder met at a corner
/// makes in the panel along it, about the cylinder's axis (point 5).
#[derive(Clone, Debug, PartialEq)]
pub struct ArcCut {
    /// The arc's centre, on the face's plane.
    pub centre: DVec3,
    /// The face's outward unit normal: the arc's axis.
    pub axis: DVec3,
    pub radius: f64,
    /// Where it starts, as the face's loop runs.
    pub start: DVec3,
    /// Its angle about `axis` from `start` (positive: counter-clockwise, the arc convex).
    pub sweep: f64,
    /// Its edge's offset out of the face at the face's plane and at the thickness.
    pub offset: [f64; 2],
    /// The thickness, signed along `axis` (the panel between 0 and it).
    pub thickness: f64,
    /// What the panel spans along `axis`, from the centre: an arc's between 0 and the
    /// thickness, a cylinder's along its whole edge.
    pub heights: [f64; 2],
    /// The angles it goes on past its start and its end, its rays otherwise on the panel's
    /// sides (a pie's flanks): taken off again should the boolean fail so
    /// (docs/decisions/0079-paneling-exact-curved-edges.md).
    pub nudged: [f64; 2],
    /// A length past everything the panel may reach, from the centre.
    pub reach: f64,
    /// The face of the mesh across the arc (one of the curved face's facets): its edge's name.
    pub across: Option<usize>,
}

impl ArcCut {
    /// The same cut with its rays back on its arc's ends ([`ArcCut::nudged`] taken off).
    pub fn unnudged(&self) -> ArcCut {
        let turn = self.sweep.signum();
        let back = glam::DQuat::from_axis_angle(self.axis.normalize(), turn * self.nudged[0]);
        ArcCut {
            start: self.centre + back * (self.start - self.centre),
            sweep: self.sweep - turn * (self.nudged[0] + self.nudged[1]),
            nudged: [0.0, 0.0],
            ..self.clone()
        }
    }

    /// The same cut moved by the rigid `t`.
    pub fn moved(&self, t: &DAffine3) -> ArcCut {
        ArcCut {
            centre: t.transform_point3(self.centre),
            axis: t.transform_vector3(self.axis),
            start: t.transform_point3(self.start),
            ..self.clone()
        }
    }

    /// Is `p` on its edge (a point of the cylinder or cone it makes)?
    pub fn holds(&self, p: DVec3) -> bool {
        let h = (p - self.centre).dot(self.axis);
        let rho = (p - self.centre - self.axis * h).length();
        (rho - self.radius_at(h)).abs() < geom::TOLERANCE
    }

    /// Its edge's distance from the axis at height `h` along it.
    pub fn radius_at(&self, h: f64) -> f64 {
        let (o0, o1) = (self.offset[0], self.offset[1]);
        let o = if self.thickness == 0.0 { o0 } else { o0 + (o1 - o0) * h / self.thickness };
        if self.sweep > 0.0 { self.radius + o } else { self.radius - o }
    }
}

/// An arc of a face's loop: the ring indices of its ends (equal for a whole circle), its circle,
/// its sweep about the face's normal.
struct Arc {
    from: usize,
    to: usize,
    circle: usize,
    sweep: f64,
}

/// The arcs of face `f`'s loop, in its order: each run of chords along one circle.
fn arcs_of(m: &mesh::Mesh, mesh: &PanelMesh, f: usize) -> Vec<Arc> {
    let ring = &m.faces[f].ring;
    let n = ring.len();
    let circle_of = |i: usize| mesh.chords.get(&mesh::edge_key(ring[i % n], ring[(i + 1) % n])).copied();
    let normal = m.faces[f].normal;
    let sweep = |c: usize, from: usize, count: usize| {
        let centre = mesh.circles[c].centre;
        (0..count)
            .map(|k| {
                let (a, b) = (m.points[ring[(from + k) % n]] - centre, m.points[ring[(from + k + 1) % n]] - centre);
                a.cross(b).dot(normal).atan2(a.dot(b))
            })
            .sum::<f64>()
    };
    // A whole loop along one circle: one arc, round.
    if let Some(c) = circle_of(0)
        && (1..n).all(|i| circle_of(i) == Some(c))
    {
        return vec![Arc { from: 0, to: 0, circle: c, sweep: sweep(c, 0, n) }];
    }
    // Else from an edge starting a run, once round.
    let Some(first) = (0..n).find(|&i| circle_of(i).is_some() && circle_of(i + n - 1) != circle_of(i)) else { return Vec::new() };
    let mut arcs = Vec::new();
    let mut i = first;
    while i < first + n {
        let Some(c) = circle_of(i) else {
            i += 1;
            continue;
        };
        let mut count = 1;
        while count < n && circle_of(i + count) == Some(c) {
            count += 1;
        }
        arcs.push(Arc { from: i % n, to: (i + count) % n, circle: c, sweep: sweep(c, i, count) });
        i += count;
    }
    arcs
}

/// The panels of `paneling` over `mesh`, in its order; a face giving no panel (nothing left of
/// it) is left out. A panel along an arc of its face comes loose there (its chords pushed out of
/// reach), with the cut that bounds it exactly.
pub fn panels(mesh: &PanelMesh, paneling: &Paneling) -> Vec<Panel> {
    let m = mesh.mesh();
    let thickness = paneling.thickness;
    // Past anything a panel reaches: the source's size and twice the thickness.
    let (lo, hi) = m.points.iter().fold((DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let reach = if m.points.is_empty() { 1.0 } else { lo.distance(hi) } + 2.0 * thickness.abs() + 10.0;
    let arcs: HashMap<usize, Vec<Arc>> = paneling.faces.iter().map(|&f| (f, arcs_of(&m, mesh, f))).collect();
    // A convex arc's chords out of reach: its cut takes what lies beyond its edge. A concave
    // one's all on one plane, through its offset edge's ends at both levels (tilted with a
    // mitre): it holds the arc (bulging out of the face, away from it), meets the neighbours'
    // sides where its edge does, and crosses the cut's cylinder at a clear angle — chords
    // through the arc's points crossed it nearly tangent, the boolean's slowest case, and
    // pushed further, nearly along the neighbours, met them far off. That offset is known once
    // computed: a second pass then.
    let chords_of = |f: usize, arc: &Arc| {
        let ring = &m.faces[f].ring;
        let n = ring.len();
        let count = if arc.to > arc.from { arc.to - arc.from } else { arc.to + n - arc.from };
        (0..count).map(|k| mesh::edge_key(ring[(arc.from + k) % n], ring[(arc.from + k + 1) % n])).collect::<Vec<Edge>>()
    };
    // The plane through a concave arc's ends offset by `offset` (on the face's plane, at the
    // thickness), its normal out of the face.
    let across = |f: usize, arc: &Arc, offset: [f64; 2]| -> Option<geom::Plane> {
        let face = &m.faces[f];
        let ring = &face.ring;
        let circle = mesh.circles[arc.circle];
        let centre = circle.centre - face.normal * (circle.centre - face.position).dot(face.normal);
        let (a, b) = (m.points[ring[arc.from]], m.points[ring[arc.to]]);
        let at = |p: DVec3, o: f64, h: f64| centre + (p - centre) * ((circle.radius - o) / circle.radius) + face.normal * h;
        let (a0, b0) = (at(a, offset[0], 0.0), at(b, offset[0], 0.0));
        let out = (b - a).cross(face.normal);
        let normal = if thickness == 0.0 { out } else { (b0 - a0).cross(at(a, offset[1], thickness) - a0) };
        let normal = normal.normalize_or_zero();
        geom::valid(normal).then(|| geom::Plane::new(a0, if normal.dot(out) < 0.0 { -normal } else { normal }))
    };
    let mut planes: HashMap<Edge, geom::Plane> = HashMap::new();
    let chants = chants_of(&m, mesh, &paneling.faces, thickness, reach);
    planes.extend(chants.iter().map(|c| (c.edge, c.plane)));
    for (&f, list) in &arcs {
        let face = &m.faces[f];
        for arc in list {
            if arc.sweep > 0.0 {
                for e in chords_of(f, arc) {
                    let (a, b) = (m.points[e.0], m.points[e.1]);
                    let d = m.edge_direction_in(e, f).unwrap_or(b - a);
                    let out = d.cross(face.normal).normalize_or_zero();
                    planes.insert(e, geom::Plane::new(a + out * reach, out));
                }
            } else if let Some(p) = across(f, arc, [0.0, 0.0]) {
                planes.extend(chords_of(f, arc).into_iter().map(|e| (e, p)));
            }
        }
    }
    let centres: HashMap<Edge, DVec3> = mesh.chords.iter().map(|(&e, &c)| (e, mesh.circles[c].centre)).collect();
    let run = |planes: &HashMap<Edge, geom::Plane>| {
        let worker = compute::Worker {
            mesh: &m,
            faces: paneling.faces.clone(),
            thickness,
            joints: &paneling.joints,
            default_joint: paneling.joint,
            planes,
            centres: &centres,
        };
        let defs = worker.run();
        let cuts: Vec<Cuts> = defs
            .iter()
            .map(|p| {
                let (mut list, wedges, ends) =
                    cuts_of(&m, mesh, p, arcs.get(&p.face).map(Vec::as_slice).unwrap_or(&[]), planes, thickness, reach);
                list.extend(chants.iter().filter(|c| c.face == p.face && !c.shared).map(|c| c.cut_of(p)));
                (list, wedges, ends)
            })
            .collect();
        (defs, cuts)
    };
    let (mut defs, mut cuts) = run(&planes);
    let mut again = false;
    for (p, (list, _, _)) in defs.iter().zip(&cuts) {
        // Each arc's cut by its rank ([`cuts_of`]), the chants' after them.
        let face_arcs = arcs.get(&p.face).map(Vec::as_slice).unwrap_or(&[]);
        for (arc, cut) in face_arcs.iter().zip(list).filter(|(a, _)| a.sweep < 0.0) {
            if cut.offset != [0.0, 0.0]
                && let Some(plane) = across(p.face, arc, cut.offset)
            {
                planes.extend(chords_of(p.face, arc).into_iter().map(|e| (e, plane)));
                again = true;
            }
        }
    }
    // A concave arc's end chords at the corners the panel runs over, out past the cylinder
    // carried on there (see cuts_of).
    for (_, _, corner_planes) in &cuts {
        for &(edge, plane) in corner_planes {
            if planes.get(&edge).is_none_or(|q| (plane.point - q.point).dot(q.normal.normalize()) > geom::TOLERANCE) {
                planes.insert(edge, plane);
                again = true;
            }
        }
    }
    if again {
        (defs, cuts) = run(&planes);
    }
    defs.into_iter()
        .zip(cuts)
        .map(|(p, (cuts, wedges, _))| {
            let mut faces: Vec<(Vec<DVec3>, PanelFace)> = Vec::new();
            faces.extend(p.ground.iter().map(|g| (g.clone(), PanelFace::Ground)));
            faces.extend(p.up.iter().map(|u| (u.clone(), PanelFace::Up)));
            for side in &p.sides {
                let source = p.side_planes.iter().find(|(plane, _)| side.iter().all(|q| geom::on_plane(*q, plane))).and_then(|(_, s)| *s);
                faces.push((side.clone(), PanelFace::Side(source)));
            }
            let level = if thickness > 0.0 { &p.up } else { &p.ground };
            let corners: Vec<DVec3> = level.iter().flatten().copied().collect();
            let front = corners.iter().copied().sum::<DVec3>() / corners.len().max(1) as f64;
            Panel { face: p.face, faces, frame: frame_of(&m, p.face), front, cuts, wedges }
        })
        .collect()
}

/// An edge of a face to panel along a cylinder of the source, its axis along the face, the face
/// meeting it at a corner: the panel's edge there follows the cylinder, its square plane pushed
/// past the cylinder across the thickness, what lies beyond the cylinder then cut off — outside
/// it when convex, inside it (between it and its axis) when concave
/// (docs/decisions/0079-paneling-exact-curved-edges.md, point 5).
struct Chant {
    face: usize,
    edge: Edge,
    /// Its square plane, pushed out of the face.
    plane: geom::Plane,
    /// Another edge of the same line along the cylinder (the face's edge split there) came
    /// first: its cut, along the panel's whole span, is this one's too.
    shared: bool,
    /// Its cut, but for its heights (the panel's span along the axis, known once computed).
    cut: ArcCut,
}

impl Chant {
    fn cut_of(&self, p: &compute::PanelDef) -> ArcCut {
        let (centre, axis) = (self.cut.centre, self.cut.axis);
        let (lo, hi) = p.ground.iter().chain(&p.up).flatten().fold((f64::MAX, f64::MIN), |(lo, hi), q| {
            let h = (*q - centre).dot(axis);
            (lo.min(h), hi.max(h))
        });
        ArcCut { heights: [lo, hi], ..self.cut.clone() }
    }
}

/// The [`Chant`]s of the faces to panel.
fn chants_of(m: &mesh::Mesh, mesh: &PanelMesh, faces: &[usize], thickness: f64, reach: f64) -> Vec<Chant> {
    let mut out = Vec::new();
    let mut lines = Vec::new();
    for &f in faces {
        let face = &m.faces[f];
        let normal = face.normal.normalize();
        let ring = &face.ring;
        let n = ring.len();
        for i in 0..n {
            let edge = mesh::edge_key(ring[i], ring[(i + 1) % n]);
            let Some(across) = m.across(edge, f) else { continue };
            let Some(&index) = mesh.facet_cylinders.get(&across) else { continue };
            let cylinder = mesh.cylinders[index];
            let (a, b) = (m.points[ring[i]], m.points[ring[(i + 1) % n]]);
            let axis = cylinder.axis;
            if normal.dot(axis).abs() > 1e-3 || !geom::parallel(b - a, axis) {
                continue;
            }
            // In the section square to the axis through the edge.
            let flat = |v: DVec3| v - axis * v.dot(axis);
            let centre = cylinder.point + axis * (a - cylinder.point).dot(axis);
            let radial = a - centre;
            let facet = m.loop_points(across);
            let middle = facet.iter().copied().sum::<DVec3>() / facet.len().max(1) as f64;
            let convex = m.faces[across].normal.dot(flat(middle - centre)) > 0.0;
            // Tangent, the face runs on along the cylinder: its square plane bounds the panel.
            if !geom::valid(radial) || geom::parallel(radial, normal) {
                continue;
            }
            let away = (b - a).normalize().cross(normal);
            let r = cylinder.radius;
            // Where the level across meets the cylinder, nearest the edge.
            let w = flat(a + normal * thickness - centre);
            let half = w.dot(away);
            let disc = half * half - (w.length_squared() - r * r);
            if disc < 0.0 {
                continue;
            }
            let s = [-half + disc.sqrt(), -half - disc.sqrt()].into_iter().min_by(|x, y| x.abs().total_cmp(&y.abs())).unwrap_or(0.0);
            let across_level = a + normal * thickness + away * s;
            let mut points = vec![a, across_level];
            let mut push = s.max(0.0);
            // A convex cylinder's furthest point along `away`, when between the levels (a
            // concave one's are its ends there).
            let level = (centre - a).dot(normal);
            if convex && level >= thickness.min(0.0) && level <= thickness.max(0.0) {
                let furthest = centre + away * r;
                push = push.max((furthest - a).dot(away));
                points.push(furthest);
            }
            // Pushed a little past it, so that the cut takes the whole of the square plane; a
            // concave one's lying all behind it takes off what lies inside it, the plane kept.
            if convex || push > 0.0 {
                push += 1.0;
            }
            points.extend([a + away * push, a + normal * thickness + away * push]);
            let u = radial.normalize();
            let v = axis.cross(u);
            let angles = points.iter().map(|q| {
                let d = flat(*q - centre);
                d.dot(v).atan2(d.dot(u))
            });
            let (lo, hi) = angles.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
            let margin = geom::past_angle(hi - lo);
            // Turning about the axis from its first ray: outside the cylinder a positive sweep,
            // inside it a negative one, as an arc's cut.
            let (start, sweep) = if convex { (lo - margin, hi - lo + 2.0 * margin) } else { (hi + margin, -(hi - lo + 2.0 * margin)) };
            let shared =
                lines.iter().any(|&(g, c, q): &(usize, usize, DVec3)| g == f && c == index && flat(q - a).length() < geom::TOLERANCE);
            lines.push((f, index, a));
            out.push(Chant {
                face: f,
                edge,
                plane: geom::Plane::new(a + away * push, away),
                shared,
                cut: ArcCut {
                    centre,
                    axis,
                    radius: r,
                    start: centre + (u * start.cos() + v * start.sin()) * r,
                    sweep,
                    offset: [0.0, 0.0],
                    thickness,
                    heights: [0.0, 0.0],
                    nudged: [0.0, 0.0],
                    reach,
                    across: Some(across),
                },
            });
        }
    }
    out
}

/// What a panel's arcs cut off it ([`ArcCut`]s, then boxes past its sides), and the planes its
/// concave arcs' end chords take at the corners it runs over.
type Cuts = (Vec<ArcCut>, Vec<[DVec3; 8]>, Vec<(Edge, geom::Plane)>);

/// The cuts of panel `p`'s arcs: each run of arcs between two straight edges offset as those
/// edges' sides are when they agree, else (or with none) not offset. One cut per arc, in the
/// arcs' order: the cut of `arcs[i]` is the list's `i`-th.
fn cuts_of(
    m: &mesh::Mesh,
    mesh: &PanelMesh,
    p: &compute::PanelDef,
    arcs: &[Arc],
    planes: &HashMap<Edge, geom::Plane>,
    thickness: f64,
    reach: f64,
) -> Cuts {
    let face = &m.faces[p.face];
    let (ring, normal) = (&face.ring, face.normal);
    let n = ring.len();
    let point = |i: usize| m.points[ring[i % n]];
    // How far out of the face the side along loop edge `i` lies at its end `at` (its start when
    // `start`), at the face's plane and at the thickness.
    let offset = |i: usize, start: bool| -> Option<[f64; 2]> {
        let plane = p.edge_planes.get(i % n).copied().flatten()?;
        let (a, b) = (point(i), point(i + 1));
        let out = (b - a).normalize_or_zero().cross(normal);
        let along = out.dot(plane.normal);
        if along.abs() < 1e-9 {
            return None;
        }
        let at = if start { a } else { b };
        let s = |h: f64| (plane.point - (at + normal * h)).dot(plane.normal) / along;
        Some([s(0.0), s(thickness)])
    };
    // Is `arc` tangent at its end `at` (a ring index) to loop edge `i`?
    let tangent = |arc: &Arc, at: usize, i: usize| {
        let centre = mesh.circles[arc.circle].centre;
        let along = normal.cross(point(at) - centre) * arc.sweep.signum();
        let edge = point(i + 1) - point(i);
        geom::parallel(along, edge) && along.dot(edge) > 0.0
    };
    let agree = |x: [f64; 2], y: [f64; 2]| (x[0] - y[0]).abs() < geom::TOLERANCE && (x[1] - y[1]).abs() < geom::TOLERANCE;
    // Past the side along loop edge `i`, over that edge from its end `start` (else its end).
    let wedge = |i: usize, start: bool| -> Option<[DVec3; 8]> {
        let [s0, s1] = offset(i, start)?;
        let (a, b) = (point(i), point(i + 1));
        let out = (b - a).normalize_or_zero().cross(normal);
        let (at, far) = if start { (a, b) } else { (b, a) };
        let along = far - at;
        let (h0, h1) = (thickness.min(0.0) - 1.0, thickness.max(0.0) + 1.0);
        let s = |h: f64| if thickness == 0.0 { s0 } else { s0 + (s1 - s0) * h / thickness };
        let beyond = s0.abs().max(s1.abs()) + reach;
        let mut corners = [DVec3::ZERO; 8];
        for (k, c) in corners.iter_mut().enumerate() {
            let h = if k & 4 == 0 { h0 } else { h1 };
            let w = if k & 2 == 0 { s(h) } else { beyond };
            let u = if k & 1 == 0 { 0.0 } else { 1.0 };
            *c = at + along * u + out * w + normal * h;
        }
        Some(corners)
    };
    let mut cuts = Vec::new();
    let mut wedges = Vec::new();
    let mut ends = Vec::new();
    let mut k = 0;
    while k < arcs.len() {
        // A run: arcs end to end.
        let mut end = k;
        while end + 1 < arcs.len() && arcs[end].to == arcs[end + 1].from {
            end += 1;
        }
        let closed = arcs[k].from == arcs[end].to;
        let tangent_before = !closed && tangent(&arcs[k], arcs[k].from, arcs[k].from + n - 1);
        let tangent_after = !closed && tangent(&arcs[end], arcs[end].to, arcs[end].to);
        // Only a straight edge the run leaves along (a round's) gives it its offset: one met at
        // a corner bounds it by its side, the arc keeping the source's outline.
        let run_offset = if closed {
            [0.0, 0.0]
        } else {
            let before = tangent_before.then(|| offset(arcs[k].from + n - 1, false));
            let after = tangent_after.then(|| offset(arcs[end].to, true));
            match (before, after) {
                (Some(Some(x)), Some(Some(y))) if agree(x, y) => x,
                (Some(Some(x)), None) | (None, Some(Some(x))) => x,
                _ => [0.0, 0.0],
            }
        };
        // At an end whose neighbour's side is offset otherwise than the run (a step), what
        // lies past that side, over its edge, is cut off: the concave run's plane meets it off
        // the arc's end.
        if !closed && arcs[k..=end].iter().any(|a| a.sweep < 0.0) {
            let stepped = |o: Option<[f64; 2]>| !o.is_some_and(|o| agree(o, run_offset));
            if stepped(offset(arcs[k].from + n - 1, false)) {
                wedges.extend(wedge(arcs[k].from + n - 1, false));
            }
            if stepped(offset(arcs[end].to, true)) {
                wedges.extend(wedge(arcs[end].to, true));
            }
        }
        for (j, arc) in arcs[k..=end].iter().enumerate() {
            let circle = mesh.circles[arc.circle];
            // Its centre on the face's plane (the record's circle lies on it).
            let centre = circle.centre - normal * (circle.centre - face.position).dot(normal);
            let first = mesh::edge_key(ring[arc.from], ring[(arc.from + 1) % n]);
            // A convex run's end at a corner whose neighbour's side lies out of the outline (the
            // panel running over that neighbour): its cut goes on past the end, over what the
            // panel has there, the cylinder followed (0079, point 2).
            // A concave one's end chord there moved out past the cylinder carried on (its plane
            // pushed along its normal), so that the panel has something to cut there; the cut
            // then goes on to where that plane meets the side.
            let past = |at: usize, i: usize, start: bool, chord: usize| -> Option<(f64, Option<(Edge, geom::Plane)>)> {
                let side = offset(i, start)?;
                let out = side[0].max(side[1]);
                if out < geom::TOLERANCE {
                    return None;
                }
                let (a, b) = (point(i), point(i + 1));
                let along = (b - a).normalize_or_zero();
                let on_side = point(at) + along.cross(normal) * out;
                let rho = circle.radius + arc.sweep.signum() * run_offset[0].max(run_offset[1]);
                let w = on_side - centre;
                let half = w.dot(along);
                let disc = half * half - (w.length_squared() - rho * rho);
                if disc < 0.0 {
                    return None;
                }
                let t = [-half + disc.sqrt(), -half - disc.sqrt()].into_iter().min_by(|x, y| x.abs().total_cmp(&y.abs()))?;
                let from = point(at) - centre;
                let unsigned = |to: DVec3| from.cross(to).length().atan2(from.dot(to));
                let to = w + along * t;
                let mut angle = unsigned(to);
                let mut moved = None;
                if arc.sweep < 0.0 {
                    let edge = mesh::edge_key(ring[chord % n], ring[(chord + 1) % n]);
                    let (c0, c1) = (point(chord), point(chord + 1));
                    let current = planes.get(&edge).copied().unwrap_or(geom::Plane::new(c0, (c1 - c0).cross(normal)));
                    let unit = current.normal.normalize();
                    let depth = (centre + to - current.point).dot(unit) + 1.0;
                    let plane = geom::Plane::new(current.point + unit * depth.max(0.0), unit);
                    // Where it meets the side, on the face's plane.
                    let slope = along.dot(unit);
                    if slope.abs() > 1e-9 {
                        let q = on_side + along * ((plane.point - on_side).dot(unit) / slope);
                        let q = q - normal * (q - face.position).dot(normal);
                        angle = angle.max(unsigned(q - centre));
                    }
                    moved = Some((edge, plane));
                }
                Some((angle + geom::past_angle(angle), moved))
            };
            let mut extend = |e: Option<(f64, Option<(Edge, geom::Plane)>)>| {
                let (angle, push) = e.unwrap_or((0.0, None));
                ends.extend(push);
                angle
            };
            let mut back =
                extend(if j == 0 && !closed && !tangent_before { past(arc.from, arc.from + n - 1, false, arc.from) } else { None });
            let to = if arc.to == 0 { n } else { arc.to };
            let mut on = extend(if k + j == end && !closed && !tangent_after { past(arc.to, arc.to, true, to - 1) } else { None });
            // At a corner whose outline leaves the arc's end on the arc's side of its ray (a
            // pie's flank, along it): the cut goes a millimetre past that ray, its side otherwise
            // on the panel's — the boolean's weak case. Never where the outline goes on past
            // the ray: the cut would notch the panel there.
            let travel = |at: usize| normal.cross(point(at) - centre) * arc.sweep.signum();
            let clear = |away: DVec3, beyond: DVec3| away.normalize_or_zero().dot(beyond.normalize_or_zero()) <= 1e-6;
            let nudge = 1.0 / (circle.radius + arc.sweep.signum() * run_offset[0].max(run_offset[1])).max(1.0);
            let mut nudged = [0.0, 0.0];
            if back == 0.0 && j == 0 && !closed && !tangent_before && clear(point(arc.from + n - 1) - point(arc.from), -travel(arc.from)) {
                back = nudge;
                nudged[0] = nudge;
            }
            if on == 0.0 && k + j == end && !closed && !tangent_after && clear(point(arc.to + 1) - point(arc.to), travel(arc.to)) {
                on = nudge;
                nudged[1] = nudge;
            }
            let turn = arc.sweep.signum();
            let rotation = glam::DQuat::from_axis_angle(normal, -turn * back);
            cuts.push(ArcCut {
                centre,
                axis: normal,
                radius: circle.radius,
                start: centre + rotation * (point(arc.from) - centre),
                sweep: arc.sweep + turn * (back + on),
                offset: run_offset,
                thickness,
                heights: [thickness.min(0.0), thickness.max(0.0)],
                nudged,
                reach,
                across: m.across(first, p.face),
            });
        }
        k = end + 1;
    }
    (cuts, wedges, ends)
}

/// The axes of the panel lining `face`: blue on its outward normal, red along its longest edge,
/// the origin at its centroid.
fn frame_of(m: &mesh::Mesh, face: usize) -> DAffine3 {
    let f = &m.faces[face];
    let ring = m.loop_points(face);
    let n = ring.len();
    let longest = (0..n).max_by(|&a, &b| ring[a].distance(ring[(a + 1) % n]).total_cmp(&ring[b].distance(ring[(b + 1) % n]))).unwrap_or(0);
    let z = f.normal;
    let along = ring[(longest + 1) % n] - ring[longest];
    let x = (along - z * along.dot(z)).normalize();
    let y = z.cross(x);
    // The area centroid, from a fan about the first corner.
    let (mut sum, mut area) = (DVec3::ZERO, 0.0);
    for k in 1..n.saturating_sub(1) {
        let a = (ring[k] - ring[0]).cross(ring[k + 1] - ring[0]).dot(z) / 2.0;
        sum += (ring[0] + ring[k] + ring[k + 1]) / 3.0 * a;
        area += a;
    }
    let origin = if area.abs() > geom::AREA_NIL { sum / area } else { ring.iter().copied().sum::<DVec3>() / n as f64 };
    DAffine3::from_mat3_translation(DMat3::from_cols(x, y, z), origin)
}

impl Panel {
    /// Its faces as triangles, each turning as its polygon (a preview draws them; concave ones
    /// too).
    pub fn triangles(&self) -> Vec<[DVec3; 3]> {
        self.faces.iter().flat_map(|(polygon, _)| triangles(polygon)).collect()
    }

    /// The panel as planar faces over shared vertices: its corners merged within SketchUp's
    /// tolerance, each edge split where another corner lies on it (a conforming soup), the
    /// normals by Newell (turned by [`Polyhedron::oriented`]). With each face, what it is.
    pub fn polyhedron(&self) -> (Polyhedron, Vec<PanelFace>) {
        let tolerance = geom::TOLERANCE;
        let mut corners: Vec<DVec3> = Vec::new();
        let mut id = |p: DVec3| -> u32 {
            match corners.iter().position(|c| c.distance(p) < tolerance) {
                Some(i) => i as u32,
                None => {
                    corners.push(p);
                    (corners.len() - 1) as u32
                }
            }
        };
        let mut rings: Vec<(Vec<u32>, PanelFace)> = Vec::new();
        for (polygon, what) in &self.faces {
            let mut ring: Vec<u32> = polygon.iter().map(|p| id(*p)).collect();
            ring.dedup();
            while ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            rings.push((ring, *what));
        }
        let on_segment = |c: DVec3, a: DVec3, b: DVec3| {
            let d = b - a;
            if d.length() < 1e-12 {
                return false;
            }
            let u = d.normalize();
            let v = c - a;
            (v - u * v.dot(u)).length() < tolerance && (c - a).dot(b - c) > 0.0
        };
        let mut faces = Vec::new();
        let mut kinds = Vec::new();
        for (ring, what) in rings {
            let mut split: Vec<u32> = Vec::new();
            for (i, &a) in ring.iter().enumerate() {
                let b = ring[(i + 1) % ring.len()];
                let (pa, pb) = (corners[a as usize], corners[b as usize]);
                split.push(a);
                let mut inner: Vec<u32> =
                    (0..corners.len() as u32).filter(|&c| c != a && c != b && on_segment(corners[c as usize], pa, pb)).collect();
                inner.sort_by(|x, y| pa.distance(corners[*x as usize]).total_cmp(&pa.distance(corners[*y as usize])));
                split.extend(inner);
            }
            if split.len() < 3 {
                continue;
            }
            let normal = newell(&corners, &split);
            faces.push(PolyFace { normal, loops: vec![split] });
            kinds.push(what);
        }
        (Polyhedron { vertices: corners, faces }, kinds)
    }
}

/// The planar polygon `polygon` (concave maybe) as triangles of its own points, each turning as
/// it does: what a preview fills (a fan from a corner runs out of a concave one).
pub fn triangles(polygon: &[DVec3]) -> Vec<[DVec3; 3]> {
    let n = polygon.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![[polygon[0], polygon[1], polygon[2]]];
    }
    let ids: Vec<u32> = (0..n as u32).collect();
    let normal = newell(polygon, &ids);
    if normal.length() < 1e-12 {
        return Vec::new();
    }
    let frame = geom::Frame::of(&geom::Plane::new(polygon[0], normal));
    let local: Vec<glam::DVec2> = polygon.iter().map(|p| frame.local(*p).truncate()).collect();
    let mut out = Vec::new();
    for t in crate::profile::triangle_indices(&local) {
        // Turning as the polygon: about its normal.
        let tri = t.map(|i| polygon[i]);
        if (tri[1] - tri[0]).cross(tri[2] - tri[0]).dot(normal) < 0.0 {
            out.push([tri[0], tri[2], tri[1]]);
        } else {
            out.push(tri);
        }
    }
    out
}

fn newell(points: &[DVec3], ring: &[u32]) -> DVec3 {
    let mut n = DVec3::ZERO;
    for (i, &a) in ring.iter().enumerate() {
        let (p1, p2) = (points[a as usize], points[ring[(i + 1) % ring.len()] as usize]);
        n += DVec3::new((p1.y - p2.y) * (p1.z + p2.z), (p1.z - p2.z) * (p1.x + p2.x), (p1.x - p2.x) * (p1.y + p2.y));
    }
    n
}

#[cfg(test)]
mod tests;
