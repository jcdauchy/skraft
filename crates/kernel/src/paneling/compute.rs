//! OpenCutList's `CommonPanelingComputeWorker`, ported (its `run` and everything but the sides,
//! [`super::sides`]): the panel of each face, in the order given, bounded by the planes of its
//! neighbours and, around the reflex corners and the vertices shared with no edge, by the zones
//! it gives up to the panel it would otherwise overlap.

use std::collections::HashMap;

use geom::clip::{Path as PathD, Paths as PathsD};
use glam::DVec3;

use super::Joint;
use super::geom::{self, AREA_NIL, Frame, GROW, Line, NIL, Plane, ZONE_AREA, clip, same, valid, zone_radius};
use super::mesh::{Edge, Mesh};

/// The half space kept: X when `sign * normal · (X - point) >= 0`.
#[derive(Clone, Copy, Debug)]
pub(super) struct HalfSpace {
    pub point: DVec3,
    pub normal: DVec3,
    pub sign: f64,
}

impl HalfSpace {
    fn not(self) -> HalfSpace {
        HalfSpace { sign: -self.sign, ..self }
    }

    pub fn plane(&self) -> Plane {
        Plane::new(self.point, self.normal)
    }
}

/// The planes bounding a panel along one edge of its face: the plane across the edge (none
/// when nothing is across, or a mitre with no bisector), and the planes of the faces meeting
/// the edge's start vertex only.
pub(super) type Constraint = (Option<Plane>, Vec<Plane>);

/// A zone a panel gives up: its corner point and the half spaces whose intersection it is.
pub(super) type Zone = (DVec3, Vec<HalfSpace>);

/// One panel's sections (the mesh's space) and its sides.
#[derive(Clone, Debug)]
pub(super) struct PanelDef {
    pub face: usize,
    pub ground: Vec<Vec<DVec3>>,
    pub up: Vec<Vec<DVec3>>,
    pub sides: Vec<Vec<DVec3>>,
    /// The planes the sides were made on, each with the face it comes from (`None`: a zone's).
    pub side_planes: Vec<(Plane, Option<usize>)>,
    /// The plane bounding the panel along each edge of its face's loop, in its order.
    pub edge_planes: Vec<Option<Plane>>,
}

pub(super) struct Worker<'a> {
    pub mesh: &'a Mesh,
    /// The faces to panel, in extrusion order.
    pub faces: Vec<usize>,
    pub thickness: f64,
    pub joints: &'a HashMap<Edge, Joint>,
    pub default_joint: Joint,
    /// The plane each chord of a circular edge bounds its face's panel by, in the stead of its
    /// square one, its normal out of the face: the arc's cut bounds the panel exactly there
    /// (docs/decisions/0079-paneling-exact-curved-edges.md).
    pub planes: &'a HashMap<Edge, Plane>,
    /// The centre of the circle each chord of a circular edge follows: a corner is reflex or not
    /// by the arc's tangent there, not by its chord's turn.
    pub centres: &'a HashMap<Edge, DVec3>,
}

impl Worker<'_> {
    fn selected(&self, face: usize) -> bool {
        self.faces.contains(&face)
    }

    pub fn run(&self) -> Vec<PanelDef> {
        let thickness = self.thickness;
        let order: HashMap<usize, usize> = self.faces.iter().enumerate().map(|(i, &f)| (f, i)).collect();
        let corner_yields = self.corner_yields(thickness, &order);
        let mut extruded: Vec<usize> = Vec::new();
        let mut panels = Vec::new();
        for &sfm in &self.faces {
            let face = &self.mesh.faces[sfm];
            let gd_plane = Plane::new(face.position, face.normal);
            let up_plane = Plane::new(geom::offset(face.position, face.normal, thickness), face.normal);

            // 1. The sections on the ground and up planes
            let constraints = self.constraints(sfm, thickness, &extruded);
            let corner_trims: &[Zone] = corner_yields.get(&sfm).map(Vec::as_slice).unwrap_or(&[]);
            let mut gd_polygons = self.section(sfm, &constraints, &gd_plane, corner_trims, thickness);
            let mut up_polygons =
                if thickness == 0.0 { Vec::new() } else { self.section(sfm, &constraints, &up_plane, corner_trims, thickness) };
            if gd_polygons.iter().map(Vec::len).sum::<usize>() < 3 || up_polygons.iter().map(Vec::len).sum::<usize>() < 3 {
                continue;
            }

            // 2. The side faces: one or more per constraint plane the panel touches. Sections
            // may gain corners (apexes on a level).
            let mut side_planes: Vec<(Plane, Option<usize>)> = Vec::new();
            let tagged = self.constraint_sources(sfm, &constraints);
            let zone_planes = corner_trims.iter().flat_map(|(_, hs)| hs.iter().map(|h| (h.plane(), None)));
            for (plane, source) in tagged.into_iter().chain(zone_planes) {
                if geom::parallel(plane.normal, face.normal) {
                    continue; // A level itself, not a side
                }
                if !side_planes.iter().any(|(o, _)| geom::parallel(o.normal, plane.normal) && geom::on_plane(plane.point, o)) {
                    side_planes.push((plane, source));
                }
            }
            let md_plane = Plane::new(geom::offset(face.position, face.normal, thickness / 2.0), face.normal);
            let md_polygons = self.section(sfm, &constraints, &md_plane, corner_trims, thickness);
            let mut sections: HashMap<i64, Vec<Vec<DVec3>>> = HashMap::new();
            let mut section_at = |height: f64| -> Vec<Vec<DVec3>> {
                let key = (height * 1e9).round() as i64;
                sections
                    .entry(key)
                    .or_insert_with(|| {
                        let level = Plane::new(geom::offset(face.position, face.normal, height), face.normal);
                        self.section(sfm, &constraints, &level, corner_trims, thickness)
                    })
                    .clone()
            };
            let planes: Vec<Plane> = side_planes.iter().map(|(p, _)| *p).collect();
            let sides = super::sides::sides_points(
                &planes,
                &mut gd_polygons,
                &mut up_polygons,
                &md_polygons,
                &gd_plane,
                thickness,
                Some(&mut section_at),
            );
            let edge_planes = constraints.iter().map(|(plane, _)| *plane).collect();
            panels.push(PanelDef { face: sfm, ground: gd_polygons, up: up_polygons, sides, side_planes, edge_planes });
            extruded.push(sfm);
        }
        panels
    }

    fn joint_miter(&self, edge: Option<Edge>) -> bool {
        edge.and_then(|e| self.joints.get(&e)).copied().unwrap_or(self.default_joint) == Joint::Mitre
    }

    /// Same rule as the tool: two selected faces are mitred when the edge they share is;
    /// sharing a vertex only, the first edge of that vertex decides.
    fn faces_miter(&self, f1: usize, f2: usize) -> bool {
        if !(f1 == f2 || self.selected(f1) && self.selected(f2)) {
            return false;
        }
        let e2 = self.mesh.face_edges(f2);
        if let Some(shared) = self.mesh.face_edges(f1).into_iter().find(|e| e2.contains(e)) {
            return self.joint_miter(Some(shared));
        }
        let ring2 = &self.mesh.faces[f2].ring;
        if let Some(&vertex) = self.mesh.faces[f1].ring.iter().find(|v| ring2.contains(v)) {
            return self.joint_miter(self.mesh.vertex_edges(vertex).first().copied());
        }
        false
    }

    /// The neighbours of `sfm` across each edge of its loop.
    fn ring_edges(&self, face: usize) -> (Vec<Option<Edge>>, Vec<Option<usize>>) {
        let ring = &self.mesh.faces[face].ring;
        let n = ring.len();
        let edges: Vec<Option<Edge>> = (0..n).map(|i| self.mesh.common_edge(ring[i], ring[(i + 1) % n])).collect();
        let neighbours = edges.iter().map(|e| e.and_then(|e| self.mesh.across(e, face))).collect();
        (edges, neighbours)
    }

    fn facet(&self, f: usize) -> bool {
        self.mesh.faces[f].facet
    }

    /// The plane square to `sfm` through its `edge`, its normal out of the face: what a facet of
    /// a curved face bounds it by — its own plane, nearly along the face where a round leaves
    /// it, would run the panel past the round. A curved face square to the face gives the
    /// facet's plane again.
    fn square(&self, sfm: usize, edge: Edge) -> Option<Plane> {
        let d = self.mesh.edge_direction_in(edge, sfm)?;
        let normal = d.cross(self.mesh.faces[sfm].normal);
        if !valid(normal) {
            return None;
        }
        if let Some(p) = self.planes.get(&edge) {
            return Some(*p);
        }
        Some(Plane::new(self.mesh.points[edge.0], normal.normalize()))
    }

    /// The plane a neighbour bounds the panel of `sfm` by.
    fn neighbour_plane(&self, fm: usize, sfm: usize, point: DVec3, thickness: f64, extruded: &[usize]) -> Option<Plane> {
        let (f, s) = (&self.mesh.faces[fm], &self.mesh.faces[sfm]);
        if self.faces_miter(fm, sfm) {
            let normal = s.normal - f.normal;
            valid(normal).then(|| Plane::new(point, normal.normalize()))
        } else if extruded.contains(&fm) {
            Some(Plane::new(geom::offset(f.position, f.normal, thickness), f.normal))
        } else {
            Some(f.plane())
        }
    }

    /// The constraints bounding the panel of `sfm`, in its outer loop order: one per loop
    /// edge, the edge plane from the neighbour across the edge, the fan planes from the faces
    /// that only share the edge's START vertex with `sfm` (in fan order).
    pub fn constraints(&self, sfm: usize, thickness: f64, extruded: &[usize]) -> Vec<Constraint> {
        let ring = &self.mesh.faces[sfm].ring;
        let n = ring.len();
        let (edges, neighbours) = self.ring_edges(sfm);
        (0..n)
            .map(|i| {
                let prev = (i + n - 1) % n;
                let point = self.mesh.points[ring[i]];
                // A facet met at the vertex only bounds nothing: its neighbours across edges do.
                let fan_planes = self
                    .vertex_fan(ring[i], edges[prev], neighbours[prev], neighbours[i], sfm)
                    .into_iter()
                    .filter(|&nb| !self.facet(nb))
                    .filter_map(|nb| self.neighbour_plane(nb, sfm, point, thickness, extruded))
                    .collect();
                let plane = match (neighbours[i], edges[i]) {
                    (Some(nb), Some(edge)) if self.facet(nb) => self.square(sfm, edge),
                    (Some(nb), _) => self.neighbour_plane(nb, sfm, point, thickness, extruded),
                    _ => None,
                };
                (plane, fan_planes)
            })
            .collect()
    }

    /// The face each constraint plane comes from, in the order the planes are listed.
    fn constraint_sources(&self, sfm: usize, constraints: &[Constraint]) -> Vec<(Plane, Option<usize>)> {
        let ring = &self.mesh.faces[sfm].ring;
        let n = ring.len();
        let (edges, neighbours) = self.ring_edges(sfm);
        let mut out = Vec::new();
        for (i, (plane, fans)) in constraints.iter().enumerate() {
            let prev = (i + n - 1) % n;
            if let Some(p) = plane {
                out.push((*p, neighbours[i]));
            }
            // The fan planes kept are those of the fan faces whose plane exists, in order.
            let fan_faces = self.vertex_fan(ring[i], edges[prev], neighbours[prev], neighbours[i], sfm);
            let mut faces = fan_faces.into_iter().filter(|&nb| {
                let (f, s) = (&self.mesh.faces[nb], &self.mesh.faces[sfm]);
                !self.facet(nb) && !(self.faces_miter(nb, sfm) && !valid(s.normal - f.normal))
            });
            for p in fans {
                out.push((*p, faces.next()));
            }
        }
        out
    }

    /// The faces around `vertex` met walking from `from_face` (reached through `from_edge`) to
    /// `to_face`, both excluded.
    fn vertex_fan(
        &self,
        vertex: usize,
        from_edge: Option<Edge>,
        from_face: Option<usize>,
        to_face: Option<usize>,
        face: usize,
    ) -> Vec<usize> {
        let mut fan = Vec::new();
        let (Some(from_edge), Some(from_face), Some(to_face)) = (from_edge, from_face, to_face) else {
            return fan;
        };
        let (mut current_edge, mut current_face) = (from_edge, from_face);
        for _ in 0..self.mesh.vertex_faces(vertex).len() {
            let Some(next_edge) =
                self.mesh.face_edges(current_face).into_iter().find(|&e| e != current_edge && (e.0 == vertex || e.1 == vertex))
            else {
                break;
            };
            let Some(next_face) = self.mesh.across(next_edge, current_face) else { break };
            if next_face == to_face || next_face == face {
                break;
            }
            fan.push(next_face);
            current_edge = next_edge;
            current_face = next_face;
        }
        fan
    }

    /// Is the edge between the faces of `x` and `y` convex?
    fn edge_convex(&self, x: usize, y: usize, edge: Edge) -> bool {
        let direction = self.mesh.edge_direction_in(edge, y).unwrap_or(DVec3::ZERO);
        let inside = self.mesh.faces[y].normal.cross(direction); // Points into the face of y
        self.mesh.faces[x].normal.dot(inside) < 0.0
    }

    /// The half space `x`'s panel keeps against `y`'s across `edge`. Same joint rules as
    /// [`Worker::constraints`], the extrusion order read from `order`, so that it can be asked
    /// about any pair, not only the panel being computed.
    fn half_space(&self, x: usize, y: usize, edge: Edge, thickness: f64, order: &HashMap<usize, usize>) -> Option<HalfSpace> {
        if self.facet(y) {
            let square = self.square(x, edge)?;
            return Some(HalfSpace { point: square.point, normal: square.normal, sign: -1.0 });
        }
        let convex = self.edge_convex(x, y, edge);
        let (xf, yf) = (&self.mesh.faces[x], &self.mesh.faces[y]);
        if self.faces_miter(y, x) {
            let normal = xf.normal - yf.normal;
            if !valid(normal) {
                return None;
            }
            Some(HalfSpace { point: self.mesh.points[edge.0], normal, sign: if convex { 1.0 } else { -1.0 } })
        } else {
            let earlier = matches!((order.get(&y), order.get(&x)), (Some(a), Some(b)) if a < b);
            let off = if earlier { thickness } else { 0.0 };
            let point = if off == 0.0 { yf.position } else { geom::offset(yf.position, yf.normal, off) };
            Some(HalfSpace { point, normal: yf.normal, sign: if convex { -1.0 } else { 1.0 } })
        }
    }

    fn slab(&self, fm: usize, thickness: f64) -> [HalfSpace; 2] {
        let f = &self.mesh.faces[fm];
        let (min, max) = (thickness.min(0.0), thickness.max(0.0));
        [
            HalfSpace { point: geom::offset(f.position, f.normal, max), normal: f.normal, sign: -1.0 },
            HalfSpace { point: geom::offset(f.position, f.normal, min), normal: f.normal, sign: 1.0 },
        ]
    }

    fn levels(&self, fm: usize, thickness: f64) -> [Plane; 2] {
        let f = &self.mesh.faces[fm];
        [Plane::new(f.position, f.normal), Plane::new(geom::offset(f.position, f.normal, thickness), f.normal)]
    }

    /// The zones panels give up around the REFLEX corners of the selection, by face.
    ///
    /// At a reflex corner, a panel P is the UNION of what its two edge constraints allow:
    /// stretched past its neighbour X's edge by its other constraint, it runs into X's
    /// thickness. When the three joints around the corner are not consistent (two mitres and a
    /// flat), X claims part of that zone too, and the two overlap. One of them gives the
    /// overlap up: X when the overlap shows on one of X's levels (it chamfers X's corner), else
    /// P when it shows on one of P's (a notch), never a panel that would only lose a zone
    /// touching its levels by a line — that would pinch it.
    fn corner_yields(&self, thickness: f64, order: &HashMap<usize, usize>) -> HashMap<usize, Vec<Zone>> {
        let radius = zone_radius(thickness);
        let mut yields: HashMap<usize, Vec<Zone>> = HashMap::new();
        let points = &self.mesh.points;
        for &sfm in &self.faces {
            let face = &self.mesh.faces[sfm];
            let ring = &face.ring;
            let count = ring.len();
            if count < 3 {
                continue;
            }
            let (edges, _) = self.ring_edges(sfm);
            for index in 0..count {
                let vertex = ring[index];
                let prev = (index + count - 1) % count;
                let (Some(previous_edge), Some(next_edge)) = (edges[prev], edges[index]) else { continue };
                // Reflex corner of the face outline? Along an arc, by its tangent: a straight edge
                // an arc leaves tangent makes no corner, whatever its first chord's turn.
                let tangent = |edge: Edge, chord: DVec3| match self.centres.get(&edge) {
                    Some(c) => {
                        let t = face.normal.cross(points[vertex] - *c);
                        if t.dot(chord) < 0.0 { -t } else { t }
                    }
                    None => chord,
                };
                let previous_direction = tangent(previous_edge, points[vertex] - points[ring[prev]]).normalize_or_zero();
                let next_direction = tangent(next_edge, points[ring[(index + 1) % count]] - points[vertex]).normalize_or_zero();
                if previous_direction.cross(next_direction).dot(face.normal) >= -1e-9 {
                    continue;
                }
                let (Some(q), Some(r)) = (self.mesh.across(previous_edge, sfm), self.mesh.across(next_edge, sfm)) else {
                    continue;
                };
                if q == r {
                    continue;
                }
                let (Some(p_q), Some(p_r)) =
                    (self.half_space(sfm, q, previous_edge, thickness, order), self.half_space(sfm, r, next_edge, thickness, order))
                else {
                    continue;
                };
                let qr_edge = self.mesh.vertex_edges(vertex).iter().copied().find(|&e| {
                    let ef = self.mesh.edge_faces(e);
                    ef.contains(&q) && ef.contains(&r)
                });
                let point = points[vertex];
                for (x, other, p_x, p_other, x_edge) in [(q, r, p_q, p_r, previous_edge), (r, q, p_r, p_q, next_edge)] {
                    if !self.selected(x) {
                        continue;
                    }
                    // The overlap: P stretched by its other constraint into X's thickness,
                    // where X keeps the material against P and the other
                    let mut half_spaces: Vec<HalfSpace> = self.slab(sfm, thickness).into_iter().chain(self.slab(x, thickness)).collect();
                    half_spaces.push(p_other);
                    half_spaces.push(p_x.not());
                    let Some(x_p) = self.half_space(x, sfm, x_edge, thickness, order) else { continue };
                    half_spaces.push(x_p);
                    if let Some(qr) = qr_edge {
                        let Some(x_other) = self.half_space(x, other, qr, thickness, order) else { continue };
                        half_spaces.push(x_other);
                    }
                    let shows = |fm: usize| self.levels(fm, thickness).iter().any(|l| zone_path(point, &half_spaces, l, radius).is_some());
                    if shows(x) {
                        yields.entry(x).or_default().push((point, half_spaces));
                    } else if shows(sfm) {
                        yields.entry(sfm).or_default().push((point, half_spaces));
                    }
                }
            }
        }

        // Panels sharing only a vertex (around a degree 4 vertex at the end of a valley): a
        // panel stretched past a reflex edge can run into the thickness of a panel it only
        // meets at that vertex, whose fan trim is a local triangle that does not exclude it.
        // The overlap is the intersection of the two slabs and of what each corner keeps. The
        // later panel gives it up when it shows on one of its levels, else the earlier one —
        // never a panel the zone would pinch: touching one of its levels inside its section by
        // a point or a line only.
        let mut sections: HashMap<(usize, i64), Vec<Vec<DVec3>>> = HashMap::new();
        for &sfm in &self.faces {
            for &vertex in &self.mesh.faces[sfm].ring {
                for &x in self.mesh.vertex_faces(vertex) {
                    if x == sfm || !self.selected(x) {
                        continue;
                    }
                    if order[&x] < order[&sfm] {
                        continue; // Each pair once, from the earlier panel
                    }
                    if self.mesh.vertex_edges(vertex).iter().any(|&e| {
                        let ef = self.mesh.edge_faces(e);
                        ef.contains(&sfm) && ef.contains(&x)
                    }) {
                        continue;
                    }
                    let Some(p_corners) = self.corner_half_spaces(sfm, vertex, thickness, order) else { continue };
                    let Some(x_corners) = self.corner_half_spaces(x, vertex, thickness, order) else { continue };
                    let point = self.mesh.points[vertex];
                    for p_hs in &p_corners {
                        for x_hs in &x_corners {
                            let half_spaces: Vec<HalfSpace> = self
                                .slab(sfm, thickness)
                                .into_iter()
                                .chain(self.slab(x, thickness))
                                .chain(p_hs.iter().copied())
                                .chain(x_hs.iter().copied())
                                .collect();
                            let yielders: Vec<usize> = [x, sfm]
                                .into_iter()
                                .filter(|&fm| {
                                    self.levels(fm, thickness).iter().any(|l| zone_path(point, &half_spaces, l, radius).is_some())
                                })
                                .collect();
                            let yielder = yielders
                                .iter()
                                .copied()
                                .find(|&fm| !self.pinches(fm, point, &half_spaces, thickness, radius, order, &mut sections))
                                .or(yielders.first().copied());
                            if let Some(y) = yielder {
                                yields.entry(y).or_default().push((point, half_spaces));
                            }
                        }
                    }
                }
            }
        }
        yields
    }

    /// Would the zone pinch the panel of `fm`: touch one of its levels inside its section by a
    /// point or a line only?
    #[allow(clippy::too_many_arguments)]
    fn pinches(
        &self,
        fm: usize,
        point: DVec3,
        half_spaces: &[HalfSpace],
        thickness: f64,
        radius: f64,
        order: &HashMap<usize, usize>,
        sections: &mut HashMap<(usize, i64), Vec<Vec<DVec3>>>,
    ) -> bool {
        let mut zone_vertices: Option<Vec<DVec3>> = None;
        for level in self.levels(fm, thickness) {
            if zone_path(point, half_spaces, &level, radius).is_some() {
                continue; // A notch
            }
            let vertices = zone_vertices.get_or_insert_with(|| zone_vertices_of(half_spaces));
            let touching: Vec<DVec3> =
                vertices.iter().copied().filter(|v| geom::on_plane(*v, &level) && v.distance(point) <= radius).collect();
            if touching.is_empty() {
                continue;
            }
            let frame = Frame::of(&level);
            let key = (fm, (level.point.dot(level.normal) * 1e9).round() as i64);
            let polygons = sections
                .entry(key)
                .or_insert_with(|| {
                    let extruded: Vec<usize> = order.iter().filter(|(_, i)| **i < order[&fm]).map(|(f, _)| *f).collect();
                    self.section(fm, &self.constraints(fm, thickness, &extruded), &level, &[], 0.0)
                })
                .clone();
            let polygons: Vec<Vec<DVec3>> = polygons.iter().map(|p| p.iter().map(|q| frame.local(*q)).collect()).collect();
            if touching.iter().any(|v| {
                let v = frame.local(*v);
                polygons.iter().any(|p| geom::point_in_polygon_2d(v, p, false))
            }) {
                return true;
            }
        }
        false
    }

    /// What the panel of `fm` keeps at its outline corner `vertex`, as lists of half spaces
    /// whose union is the corner: one list at a convex corner, one per edge at a reflex corner.
    /// Fan planes (faces met at the vertex only) trim the corner: they keep the side away from
    /// the corner point. None when the corner can't be read.
    fn corner_half_spaces(&self, fm: usize, vertex: usize, thickness: f64, order: &HashMap<usize, usize>) -> Option<Vec<Vec<HalfSpace>>> {
        let face = &self.mesh.faces[fm];
        let ring = &face.ring;
        let count = ring.len();
        let index = ring.iter().position(|&v| v == vertex)?;
        if count < 3 {
            return None;
        }
        let previous_vertex = ring[(index + count - 1) % count];
        let next_vertex = ring[(index + 1) % count];
        let previous_edge = self.mesh.common_edge(previous_vertex, vertex)?;
        let next_edge = self.mesh.common_edge(vertex, next_vertex)?;
        let q = self.mesh.across(previous_edge, fm)?;
        let r = self.mesh.across(next_edge, fm)?;
        if q == r {
            return None;
        }
        let p_q = self.half_space(fm, q, previous_edge, thickness, order)?;
        let p_r = self.half_space(fm, r, next_edge, thickness, order)?;

        let points = &self.mesh.points;
        // The corner on each level, and the two edge lines from it
        let corners: Vec<(DVec3, Line, Line)> = [0.0, thickness]
            .into_iter()
            .filter_map(|off| {
                let level = Plane::new(geom::offset(face.position, face.normal, off), face.normal);
                let q_line = geom::plane_plane(&level, &p_q.plane())?;
                let r_line = geom::plane_plane(&level, &p_r.plane())?;
                let corner = geom::line_line(&q_line, &r_line)?;
                Some((corner, q_line, r_line))
            })
            .collect();
        let q_direction = points[previous_vertex] - points[vertex];
        let r_direction = points[next_vertex] - points[vertex];
        let previous_direction = points[vertex] - points[previous_vertex];
        let next_direction = points[next_vertex] - points[vertex];
        let reflex = previous_direction.cross(next_direction).dot(face.normal) < 0.0;

        let point = points[vertex];
        let mut fan_half_spaces = Vec::new();
        if !reflex {
            for c in self.vertex_fan(vertex, Some(previous_edge), Some(q), Some(r), fm).into_iter().filter(|&c| !self.facet(c)) {
                let cf = &self.mesh.faces[c];
                let (plane_point, normal) = if self.faces_miter(c, fm) {
                    let normal = face.normal - cf.normal;
                    if !valid(normal) {
                        continue;
                    }
                    (point, normal)
                } else {
                    let earlier = matches!((order.get(&c), order.get(&fm)), (Some(a), Some(b)) if a < b);
                    (if earlier { geom::offset(cf.position, cf.normal, thickness) } else { cf.position }, cf.normal)
                };
                let fan_plane = Plane::new(plane_point, normal);
                // The fan line trims the corner on a level where it crosses both edges of the
                // corner (a mitre line often passes through the ground corner); otherwise its
                // trim triangle lies outside the panel
                let mut sign = None;
                for (corner, q_line, r_line) in &corners {
                    let distance = normal.dot(*corner - plane_point);
                    if distance.abs() < NIL {
                        continue;
                    }
                    let (Some(q_point), Some(r_point)) = (geom::line_plane(q_line, &fan_plane), geom::line_plane(r_line, &fan_plane))
                    else {
                        continue;
                    };
                    if !((q_point - *corner).dot(q_direction) > 0.0 && (r_point - *corner).dot(r_direction) > 0.0) {
                        continue;
                    }
                    sign = Some(if distance > 0.0 { -1.0 } else { 1.0 });
                    break;
                }
                if let Some(sign) = sign {
                    fan_half_spaces.push(HalfSpace { point: plane_point, normal, sign });
                }
            }
        }
        Some(if reflex {
            vec![
                std::iter::once(p_q).chain(fan_half_spaces.iter().copied()).collect(),
                std::iter::once(p_r).chain(fan_half_spaces).collect(),
            ]
        } else {
            vec![[p_q, p_r].into_iter().chain(fan_half_spaces).collect()]
        })
    }

    /// The panel section in `level`: its polygons.
    ///
    /// Each edge plane cuts the level plane along a line; the raw outline joins consecutive
    /// lines in the loop order, which keeps concave outlines right. An edge that does not bind
    /// (swallowed by its neighbours) makes the raw outline fold back on itself into a
    /// negatively wound loop, that the POSITIVE fill rule drops.
    ///
    /// A fan plane may only trim the corner it belongs to, never grow it: it takes off the
    /// triangle between the corner and the points where its line crosses the two edge lines.
    /// That triangle lies outside the outline when the fan line passes beyond the corner. This
    /// is what clips a panel stretched past a concave edge by the faces its stretch runs into.
    pub fn section(&self, sfm: usize, constraints: &[Constraint], level: &Plane, corner_trims: &[Zone], thickness: f64) -> Vec<Vec<DVec3>> {
        let frame = Frame::of(level);
        let line_of = |plane: &Plane| geom::plane_plane(level, plane);

        // (edge line, fan lines at its start corner)
        let mut entries: Vec<(Line, Vec<Line>)> = Vec::new();
        let mut pending: Vec<Line> = Vec::new();
        for (plane, fans) in constraints {
            pending.extend(fans.iter().filter_map(line_of));
            let Some(line) = plane.as_ref().and_then(line_of) else { continue };
            if entries.last().is_some_and(|(last, _)| geom::parallel(line.direction, last.direction)) {
                continue;
            }
            entries.push((line, std::mem::take(&mut pending)));
        }
        if let Some(first) = entries.first_mut() {
            first.1.extend(pending);
        }
        while entries.len() > 1 && geom::parallel(entries[entries.len() - 1].0.direction, entries[0].0.direction) {
            let (_, fans) = entries.pop().unwrap();
            entries[0].1.extend(fans);
        }
        let n = entries.len();
        if n < 3 {
            return Vec::new();
        }
        let mut points = Vec::with_capacity(n);
        for i in 0..n {
            match geom::line_line(&entries[(i + n - 1) % n].0, &entries[i].0) {
                Some(p) => points.push(p),
                None => return Vec::new(),
            }
        }

        // Corner trims
        let mut triangles: Vec<[DVec3; 3]> = Vec::new();
        for (index, (line, fan_lines)) in entries.iter().enumerate() {
            let previous_line = &entries[(index + n - 1) % n].0;
            for fan_line in fan_lines {
                if let (Some(p1), Some(p2)) = (geom::line_line(previous_line, fan_line), geom::line_line(fan_line, line)) {
                    triangles.push([points[index], p1, p2]);
                }
            }
        }

        let to_path = |pts: &[DVec3]| -> PathD {
            clip::path(pts.iter().map(|p| {
                let l = frame.local(*p);
                (l.x, l.y)
            }))
        };
        let mut path = to_path(&points);
        if !clip::is_positive(&to_path(&self.mesh.loop_points(sfm))) {
            path.reverse();
        }
        let mut paths = clip::union(clip::Fill::Positive, &vec![path]);
        // A clip shares edges with the outline only up to rounding, the overlay may then read it
        // as a hole touching the outline: grown by a hair, it cuts a notch (i_overlay as Clipper)
        let mut clips: PathsD =
            triangles.iter().map(|t| to_path(t)).filter(|p| clip::area(p).abs() > AREA_NIL).flat_map(|p| clip::grow(&p, GROW)).collect();

        // Corner zones given up to a neighbour — see corner_yields
        let radius = zone_radius(thickness);
        for (point, half_spaces) in corner_trims {
            if let Some(zone) = zone_path(*point, half_spaces, level, radius) {
                clips.extend(clip::grow(&zone, GROW));
            }
        }
        if !clips.is_empty() && !paths.is_empty() {
            paths = clip::difference(clip::Fill::NonZero, &paths, &clips);
        }

        // The overlay keeps corners SketchUp would merge, and the trims leave corners in the
        // middle of an edge: drop them, a side face pairs whole edges
        let mut polygons: Vec<Vec<DVec3>> = paths
            .iter()
            .filter(|p| clip::is_positive(p) && clip::area(p) > AREA_NIL)
            .map(|p| {
                let mut polygon: Vec<DVec3> = Vec::new();
                for q in p {
                    let point = frame.world(DVec3::new(q[0], q[1], 0.0));
                    if !polygon.last().is_some_and(|l| same(*l, point)) {
                        polygon.push(point);
                    }
                }
                while polygon.len() > 1 && same(polygon[polygon.len() - 1], polygon[0]) {
                    polygon.pop();
                }
                loop {
                    let m = polygon.len();
                    let index = (0..m).find(|&i| {
                        m > 3 && {
                            let a = polygon[(i + m - 1) % m];
                            geom::on_line(polygon[i], a, polygon[(i + 1) % m] - a)
                        }
                    });
                    match index {
                        Some(i) => {
                            polygon.remove(i);
                        }
                        None => break,
                    }
                }
                polygon
            })
            .filter(|p| p.len() >= 3)
            .collect();
        // A zone touching the level along a line only (no area) still needs its corners on the
        // section edges, for the sides
        for polygon in &mut polygons {
            for (point, half_spaces) in corner_trims {
                let vertices: Vec<DVec3> = zone_vertices_of(half_spaces)
                    .into_iter()
                    .filter(|v| geom::on_plane(*v, level) && v.distance(*point) <= radius)
                    .collect();
                if vertices.len() < 2 || zone_path(*point, half_spaces, level, radius).is_some() {
                    continue;
                }
                for vertex in vertices {
                    if let Some(i) = edge_holding(polygon, vertex) {
                        polygon.insert(i + 1, vertex);
                    }
                }
            }
        }
        polygons
    }
}

/// The index of the polygon's edge `vertex` lies strictly inside of.
pub(super) fn edge_holding(polygon: &[DVec3], vertex: DVec3) -> Option<usize> {
    let m = polygon.len();
    (0..m).find(|&i| {
        let (p1, p2) = (polygon[i], polygon[(i + 1) % m]);
        !same(vertex, p1) && !same(vertex, p2) && geom::on_line(vertex, p1, p2 - p1) && (vertex - p1).dot(p2 - vertex) > 0.0
    })
}

/// The intersection of `half_spaces` on `level` within `radius` of `point`, as a path in the
/// level's frame, or none when empty or flat.
pub(super) fn zone_path(point: DVec3, half_spaces: &[HalfSpace], level: &Plane, radius: f64) -> Option<PathD> {
    let frame = Frame::of(level);
    let center = frame.local(geom::project(point, level));
    let (cu, cv) = (center.x, center.y);
    let mut zone: PathD =
        clip::path([(cu - radius, cv - radius), (cu + radius, cv - radius), (cu + radius, cv + radius), (cu - radius, cv + radius)]);
    let mut flush_sides: Vec<bool> = Vec::new();
    for hs in half_spaces {
        // sign * normal · (X - point) >= 0 on the level frame: a * u + b * v + c >= 0
        let a = hs.sign * hs.normal.dot(frame.x);
        let b = hs.sign * hs.normal.dot(frame.y);
        let c = hs.sign * hs.normal.dot(frame.origin - hs.point);
        let norm = (a * a + b * b).sqrt();
        if norm < 1e-9 {
            // Parallel to the level: keeps all of it, or nothing
            if c < -NIL {
                return None;
            }
            if c < NIL {
                // Bounded by the level itself: on one side only, else the zone is flat,
                // squeezed onto the level
                let side = hs.sign * hs.normal.dot(frame.z) > 0.0;
                if !flush_sides.contains(&side) {
                    flush_sides.push(side);
                }
                if flush_sides.len() > 1 {
                    return None;
                }
            }
            continue;
        }
        let (gu, gv) = (a / norm, b / norm); // Towards the kept side
        let (du, dv) = (-gv, gu); // Along the boundary
        let distance = (a * cu + b * cv + c) / norm;
        let (qu, qv) = (cu - distance * gu, cv - distance * gv); // Center projected on the boundary
        let size = 4.0 * radius + distance.abs();
        let rect = clip::path([
            (qu - du * size, qv - dv * size),
            (qu + du * size, qv + dv * size),
            (qu + du * size + gu * size, qv + dv * size + gv * size),
            (qu - du * size + gu * size, qv - dv * size + gv * size),
        ]);
        zone = clip::intersection(clip::Fill::NonZero, &vec![zone], &vec![rect]).into_iter().next()?;
    }
    if zone.len() < 3 || clip::area(&zone).abs() < ZONE_AREA {
        return None;
    }
    Some(zone)
}

/// The corners of the zone bounded by `half_spaces`: the points where three of their planes
/// meet, kept by all of them.
pub(super) fn zone_vertices_of(half_spaces: &[HalfSpace]) -> Vec<DVec3> {
    let planes: Vec<Plane> = half_spaces.iter().map(|h| Plane::new(h.point, h.normal.normalize())).collect();
    let mut vertices: Vec<DVec3> = Vec::new();
    let n = planes.len();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let Some(line) = geom::plane_plane(&planes[i], &planes[j]) else { continue };
                let Some(vertex) = geom::line_plane(&line, &planes[k]) else { continue };
                if !half_spaces.iter().all(|h| h.sign * h.normal.normalize().dot(vertex - h.point) >= -NIL) {
                    continue;
                }
                if !vertices.iter().any(|o| same(*o, vertex)) {
                    vertices.push(vertex);
                }
            }
        }
    }
    vertices
}
