---
status: built
code: [crates/tools/src/infer/mod.rs, crates/tools/src/infer/points.rs, crates/tools/src/infer/lines.rs, crates/tools/src/infer/crossings.rs, crates/tools/src/infer/curves.rs, crates/kernel/src/snaps.rs, crates/tools/src/tools/mod.rs, crates/tools/src/editor/mod.rs, crates/tools/src/tools/shapes.rs]
---

# Inferences

The point a tool takes under the cursor, as SketchUp infers it: endpoints, midpoints, thirds, centres,
lines along the axes or an edge, their crossings, where edges and faces of the solids cross, points tracked, with markers, guide lines and
a tooltip. One engine serves every tool. This page also holds the shape tools' drawing plane,
which is built on it.

## The engine

**A central engine** (`tools/src/infer/`, no UI, no GPU, no state) chooses the points for
every tool. A tool calls `cx.infer(px, keep, plane)`, `cx.infer_from(…)` or
`cx.infer_in_plane(…)`; the `Cx` fills a `Query` with what the editor holds and calls
`infer::infer(scene, camera, size, px, &query)`.

- `Query`: `keep` (the geometry to infer on, and that may hide others: all but what is
  moving), `plane` (fallback plane, world point and normal), `origin` (a point offered as
  `Origin`), `model_axes` (the axes are drawn: their lines through `origin` are inferred on),
  `from` (the tool's start point), `tracked` (the tracked points), `in_plane` (only lines
  lying in `plane`: the rotate tool's protractor, which then takes only the points and the
  lines through its centre, those that fix an angle), `axes` (the context's, in the world),
  `reference` (the last edge hovered, `EdgeRef`), `lock`, `tool_line` (a line the tool draws
  itself, the « Tournage » axis: inferred on as the axes as drawn, its origin as an endpoint,
  [Turned bodies](turned-bodies.md)), `box_corners`, `tool_points` (the points the tool
  placed itself, not geometry yet — the Prism's corners: endpoints, their axes tracked from
  the start).
- `Inference`: `point` (world), `kind` (`InferKind`), `path` (the solid it belongs to, if
  any), `hit` (what the ray hits, whatever was inferred: tools orient themselves on its
  face), `line` / `line2` (the line(s) the point is on: origin and unit direction; the app
  draws the guides from them), `edge` (the edge at the point, the next reference), `curve`
  (the curve `edge` is taken from, as drawn: `infer::Curve`), `crossed` (where two curves
  cross, each of them there — [Tape measure and guides](tape-measure.md)).

Decision record: [One inference engine on the exact B-rep](../decisions/0002-central-inference-engine.md).

## Exact geometry

Candidates come from the **B-rep record** (`f64` vertices, typed curves: exact midpoint of a
line, exact centre of a circle), not from the mesh. A `kernel::Snaps` per solid (its vertices,
its visible edges with their `SnapCurve` — segment, arc, or polyline —, each planar face's
plane) is built with the mesh by `Solid::display()` and cached per `Arc<Solid>` in the scene
like the meshes; it is transformed by each placement. A polyline or a spline whose points
(control points, a NURBS's once divided by their weights) all lie on the line through its ends
is a segment: a chamfer's edges are degree-1 splines, and as polylines they gave no direction
to infer along nor to offset a guide from (issue #10). Fallback on the mesher's polyline for
the other splines and intersection curves (`Mesh::edges` keeps the record's edge index). **Seams** (an
edge between a face and itself, or between two faces of one surface) are recognised on the
record and left out (the mesher does not fill `seams`).

## Priorities

`InferKind::rank`; at equal rank, the closest to the cursor on screen within `APERTURE_PX` =
10 px, then the nearest to the eye:

1. endpoint (`Endpoint`);
2. midpoint / middle of the tracked points / centre / origin (`Midpoint`, `TrackedMiddle`,
   `Center`, `Origin`);
3. third of an edge (`Third`) or constructed point: a line × an edge (`OnEdgeAndLine`), two lines of different origins
   (`OnTwoLines`), a line × a guide circle, a guide circle × an edge, two guide circles
   (`OnGuideAndLine`, `OnGuideAndEdge`, `OnTwoGuides`, [Tape measure and guides](tape-measure.md)),
   edges of two solids (`OnTwoEdges`), an edge × a face (`OnEdgeAndFace`), a line × a face
   (`OnFaceAndLine`);
4. on a line of the scene (`OnLine` of a guide line, an axis as drawn, the tool's own line:
   `LineKind::is_fixed`) or on a guide circle (`OnGuide`);
5. on edge (`OnEdge`);
6. on a line a point gives (`OnLine`: axes from `from` or from a tracked point, parallel /
   perpendicular to an edge, tangent / radial to an arc);
7. on face (`OnFace`; projected exactly if the face is planar);
8. fallback plane (`OnPlane`).

A lock comes before everything: the point stays on its line. Points of ranks 1–2, thirds and
the crossings of fixed things can be tracked (`InferKind::is_trackable`), but for the middle of
the tracked points; ranks 1–6 are features a tool takes as they are, even off its
working plane (`is_feature`). A tool working on a plane brings a feature onto it along its
normal, but takes a point of a face or of the fallback plane where the cursor's ray meets its
plane (`Cx::onto_plane`): brought along the normal, a face's point off the plane would leave
the cursor (a corner slid along a face seen askew).

**Why the edge before a point's lines:** an edge that runs through the start point or a
tracked point is what the cursor follows; near that point, its axes pass within the aperture
of the edge (along its whole length when they look alike on screen) and took the cursor off
it. Aligned with the point *on* an edge stays offered: a line × an edge is a crossing (rank 3).
The lines of the scene are drawn things, like the guide circles: they keep their rank above the
edges.

## Occlusion

A vertex or an edge behind the surface the ray hits is not a candidate (up to a tolerance);
the edges of the hovered face stay reachable. Inference covers the whole visible scene,
including outside the active context.

## Lines

The linear kinds are grouped in `LineKind`: `Axis(k)` (the context's axis through the start
point), `TrackedAxis(k)` (through a tracked point), `Parallel`, `Perpendicular` (to the last
straight edge hovered, in the tool's plane), `Tangent`, `Radial` (to the last arc hovered,
where it was hovered), `Guide`, `ModelAxis(k)` (the axes as drawn, through their origin) and
`Tool` (the tool's own line).

- Through the tool's start point: the context's axes and, for the straight edge hovered last,
  parallel and perpendicular (in the tool's plane). A line almost aligned with the view
  direction is ignored (it is only a point on screen). If it pierces the face under the cursor
  near it, that point is taken.
- **Tangent to arcs**: a point on an arc (or its midpoint) becomes the reference
  `EdgeRef::Arc { tangent, radial, center, radius }` at the exact point (centre and radius for
  the tape's concentric guides); a straight edge, `EdgeRef::Straight`. Hence "Tangent to arc"
  (parallel to the tangent through the start point) and "Perpendicular to arc" (towards the
  centre). A tangent or a radius that coincides with an axis is announced as the axis.
- The guides and the axes as drawn are lines of the scene (`LineKind::is_fixed`): drawn
  depth-tested, so not inferred where hidden, and an edge to refer to
  ([Tape measure and guides](tape-measure.md)).

## Crossings

A line crossing an edge, another line or a face at its own origin gives nothing there: that
point is offered itself (the start point, a tracked point, the origin). Not at a guide's origin,
no point of its own: a guide drawn from an axis, an edge or a face crosses it where it starts
(`Line::starts_at`).

- **Line × edge**: `InferKind::OnEdgeAndLine(l)` where a line crosses an edge (segment, arc —
  in its plane or through it —, polyline), within half a pixel brought to depth
  (`CROSSING_PX`); the point is taken on the line. Under a lock, the edge crossed near the
  cursor gives that crossing before any projection. Marker: an × in the line's colour; tooltip
  "Edge × red axis"…
- **Line × line**: two lines of different origins crossing within half a pixel give
  `InferKind::OnTwoLines(a, b)`, the point taken on the first (the start point's, if any).
  Strict 3D crossing: two lines at different heights do not cross, even when they overlap on
  screen.
- **Line × face**: `InferKind::OnFaceAndLine(l)` where a line pierces the planar face under the
  cursor near it, the point in the face (below); under a lock too, unless a feature is hovered.
  Marker: an × in the line's colour; tooltip "Face × red axis".
- **Edge × edge**: `InferKind::OnTwoEdges` where the edges of two different solids cross
  (within one solid, edges meet only at its vertices), within `CROSSING_PX`, the point taken
  on one of them; not at an edge's end (an endpoint already). Only the edges
  passing within the aperture are paired, and only when their boxes meet. Marker: an × in the
  on-edge marker's colour; tooltip "Edge × edge"; both edges are `crossed`.
- **Edge × face**: `InferKind::OnEdgeAndFace` where an edge near the cursor pierces a planar
  face of another solid near the cursor — not only the face under it: by the edge, the cursor
  is as often on the piercing solid's own sides —, once the edge's box meets that solid's.
  The point is **in the face**, not only on its plane, when the ray through it meets that face
  of that solid first at its depth (that solid alone: the edge's meets the ray there too) and
  nothing else hides it. Marker: an × in the on-edge marker's colour; tooltip
  "Edge × face". Curved faces are not
  pierced (their surfaces are not in `Snaps`).

Decision record: [Intersections of the scene inferred](../decisions/0061-intersections-of-the-scene-inferred.md).

**Why:** two 3D lines seldom meet exactly, hence the tolerance of a fraction of a pixel brought
to depth, and the point kept on one line so it stays exactly on it.

## Point tracking

A point of the geometry (endpoint, midpoint, third, centre, origin), or where fixed things
cross (edges, faces, guides, the axes as drawn — not a line through the start point or a
tracked point, which moves with the tool), hovered for `TRACK_AFTER` = 0.5 s becomes a
**temporary reference**, with no click or key, as in SketchUp. The editor gets the
time from the app (`Editor::tick`, called every frame; it asks for a repaint while a point is
waiting). `MAX_TRACKED` = 2 are kept, the most recent; each stays marked on screen with a
ring. Their axes are `LineKind::TrackedAxis(k)` lines ("From point, on red axis"), whose guides
are dashed from the reference. Tracked points drop with the locks. When a rotation's preview
starts, they drop: taken on what turns, they would stay behind it, their lines offered for
nothing; when it copies, the original stays, and only the latest is kept, so that the older one
and their middle leave the view. Resting on a point during the preview tracks it again.

With two tracked points, **their middle** is a point to infer (`TrackedMiddle`), marked by a
small violet dot. It is offered even inside a solid (the centre of a box from two opposite corners)
and is not tracked itself: it would replace one of the two points it stands on.

A tool's **own points** (`Query::tool_points`, the Prism's placed corners) are tracked from the
start, as many as there are, their axes `TrackedAxis` too, and offered as endpoints; the tool
rings the one an inferred line starts from, with its dashed line to the cursor. *Why:* they
are what the next point aligns on (a rectangle's fourth corner), and they are not geometry
the cursor could rest on.

## Thirds

Straight edges and open arcs offer their points at one and two thirds of their length
(`SnapCurve::thirds`, exact), marked by a yellow triangle. They are offered within
`THIRD_APERTURE_PX` = 6 px, and only when the two thirds are at least `2 × APERTURE_PX` apart on
screen.

**Why:** thirds must not take the edge away: with the midpoint's rank and aperture they would
hide nearby crossings and leave little of a short edge to click on (the tape's offset from an
edge starts there).

## Selection box

Move and Rotate, once what they act on is taken, infer on its box (`tools/box_grips.rs`): one
part or body in its own axes, several in one box in the context's axes, drawn dotted.

- **Its 8 corners** are points to start from (`InferKind::BoxCorner`, a green disc as an endpoint's, ranked
  with the midpoints): Move's start point, Rotate's centre. A real endpoint there comes first.
- **In Rotate only, the face of the box under the cursor**, unless something else stands before
  it, is outlined and offers **4 grips**, curved double arrows (their curve fixed on screen), on its two middle lines, `GRIP_INSET_PX` = 28 px inside its sides (at
  most half way to its centre; those too near the centre on screen are not offered). A click on
  a grip goes straight to the angle: centre at the face's centre, axis along its normal,
  reference at the grip. An axis locked by an arrow key turns the grips off.
- **Rotate also takes the face's centre**, its normal as the axis, then goes on as usual
  (reference, angle).

A grip is taken within `GRIP_HIT_PX` = 8 px of its arrow's curve, and shows the protractor it
would turn with as soon as it is aimed at, its zero at the grip. A point of the geometry keeps
the cursor unless the cursor is nearer to the arrow.

## Locks

Held by the editor for every tool: arrows → / ← / ↑ = red / green / blue axis, ↓ = free;
holding Shift locks the current linear inference. The lock (`Lock`) remembers its line's
origin: Shift also holds a line from a tracked point. A point hovered during a lock is
projected onto the line (alignment); where a tracked point's axis (or a tool point's) crosses
the line, within the aperture of the cursor's point on the line, the point snaps there
(`OnTwoLines`): aligned with that point without hovering it. Locks drop on every applied
operation, on Esc, on a change of tool and on undo.

Depending on the tool, the axis lock gives the direction (Move), the rotation axis (Rotate) or
the normal of the drawing plane (Cuboid, Cylinder: ↑ horizontal, → perpendicular to red, ← to
green, reversed so that the plane's second side points up). For the shape tools
(`Tool::down_locks_face`), ↓ locks the normal of the face under the cursor instead
(`face_lock`, taken when pressed); the same face again, or none, frees it (after
OpenCutList's smart draw tool).

## Visual feedback

Guide lines (axis colour), drawn by the editor with the other lines
([Drawing helpers](../render/drawer.md)); markers coloured by kind and a tooltip ("Endpoint",
"Midpoint", "On red axis"…: [Texts and languages](../ui/texts.md)) painted by egui over the
viewport (`camera.project`, `paint_inference`): no renderer work. A tool adds lines to it, or
has one of its own with no inference (`Preview::tip`); one saying why it refuses — a round too
large, a taper too steep, a panel the kernel cannot make — is drawn in an error toast's colours
(`Preview::tip_error`), next to where the eye is, never in the status bar.

A marker's shape tells what the point is, as SketchUp's — a disc a point, a square on a curve,
an × where two cross —, its colour the kind or the line, outlined in white (SketchUp's: it
parts the marker from the edges it sits on), and violet is kept for the temporary points; the shapes are the kit's (`overlay::marker`, one `Marker` each, shown in the kit's
gallery):

- points, discs: endpoint and a corner of the box of what the tool takes (green), midpoint
  (cyan), centre (pink, with a small cross), origin (orange); a third alone a
  (yellow) triangle;
- on a curve, a square: on an edge (red), on a line or a guide (in its colour); on a face, a
  blue diamond;
- where two cross, an × of one colour, the one that tells most: a line's when one crosses
  (the first of two lines, the start point's), else a guide circle's, else the edges' red;
  the tooltip names the other ("Edge × red axis"). *Why:* an × an arm in each colour was
  tried, too small to tell its two colours apart;
- temporary, violet on a light edge: a ring for a tracked point (wide enough to surround the marker
  of the point hovered there), the middle of two tracked points (a small dot; aimed at, a wide
  ring around the dot, with a dashed line between the two points).

A tool marks the points of its own with the same markers (`Drawer::marker`, a `PointMarker`):
the Prism's corner it aligns on is ringed as a tracked point, with the dashed line to the
cursor; « Tournage »'s axis origin is a point, a disc in the axis's colour; where a fillet's
round grip snaps to meet a neighbour's fillet, the point they touch at is an endpoint, a green
disc ([Fillet grip](prism.md#fillet-grip)). What a click takes and moves is a grip
instead ([Drawing helpers](../render/drawer.md#screen-overlays)).

## Lines seen through the model

**The move's line** (start point → cursor) and **the tape's measure** (or its offset) are seen
through what lies between — plain where they are seen, translucent dashes where faces hide them
(`Pen::x_ray`: the scene layer with its hidden part shown, [Drawing helpers](../render/drawer.md));
**the rotation's radii**, as every dimension's line, are dashed, translucent where hidden
(`Pen::dimension`, [Dimensions](../render/drawer.md#dimensions)); the protractor stays over
everything, as do the fine dotted lines joining a radius's end to the point inferred off the
protractor's plane that it is the projection of (the reference's stays while the angle is
chosen). While the angle is chosen, Rotate also marks the reference point with a disc in the
protractor's colour, and where it turns to on what turns: the radius to the cursor reaches the
cursor, not that point. Move writes its distance at the middle of its line,
Rotate its angle on the bisector of its radii, just past the protractor (`PreviewLabel`, as
Stretch). Move's line and the tape's are arrows, their head at the cursor (the destination,
the point measured to, the guide's side): heads `ARROW_PX` long on screen, in the plane facing
the eye (`Drawer::arrow_heads`), drawn over everything. The renderer draws such a line plain
with the depth-tested lines (depth written), then dashed with the depth test reversed
(`CompareFunction::Less`, the depth being reversed: what something nearer hides), blended at
`HIDDEN_ALPHA` of its colour, no depth written; where it was drawn plain, its own depth keeps the dashes off.

## Drawing plane

The rules in `tools/shapes.rs`, after OpenCutList's `SmartDrawShapeActionHandler`.

- **First click**: it takes the plane of the face hovered (on an edge, the face it bounds,
  else the ground or the upright plane through the edge), otherwise the context's ground; a
  straight edge askew to the axes there turns the base's sides along it (a guide line
  likewise, taken as an edge; a guide circle by its tangent there, in its plane off a face).
- **The box's second corner** sets the plane again: an axis plane through the first corner it
  lies in, the plane through an edge aimed at and the first corner, the plane of a face the
  first corner lies on, else the upright plane through both corners; a guide aimed at (a line,
  a circle by its tangent there) acts as an edge and always turns the base's sides along it
  (even locked plane). The cylinder keeps the plane of its centre.
- The height runs along the normal, towards the eye. Esc goes back one step.
- **Before the first click** a small shape at the cursor shows the plane (OCL's
  `_preview_shape_start`); with an offset or a fillet it is drawn dashed and the shape made
  solid, offset out or in by a tenth of its width and rounded: the signs, not the sizes.
- The lines take the colour of its normal's axis (magenta for another locked one) and the
  sides being drawn get their lengths written (`Drawing::lengths`, painted by egui like the
  tooltip, last, above everything). A length is written at the middle of its side; when that
  covers the cursor, a marker, the inference tooltip, a cross (`Drawing::marks`, a centre or a
  start, drawn by the app as a flat `+`) or a length placed before, it slides along its side,
  then off it on either side (the first spot free, else the middle).
- **Cuboid**: the opposite corner snaps to the square's within 10 px (not on a feature, nor on a
  plane seen edge on), its diagonal then drawn; its saved option "Centred" (the bar, or a tap
  of the copy modifier, through `Command::SetOption`) takes the first click as the centre of
  the base, typed lengths being the whole ones.
- **Cylinder**: the radius snaps likewise to the red, green or blue axis through the centre,
  and is dashed in that axis's colour when along it. Its saved option "Measure" (Radius or
  Diameter, Tab to turn it over) sets the length shown and typed for the base; the diameter is
  drawn across, through the centre.

### First point and height

- The copy modifier held over a face takes its centroid and, with Shift tapped, the whole face
  as the base (OpenCutList does this for its polygon only; here the box takes the rectangle
  around the face along its longest side, the cylinder a disc's circle); the other modifier
  tapped (Command on macOS, Alt elsewhere) measures it from a corner, typed as `d` (along an
  edge) or `d1;d2` (across a face).
- The height: Shift held, or a double-click on the opposite corner, takes the last height
  again (kept by the editor across tools); the copy modifier held runs it to the first face
  along the normal from the middle of the base; tapped, it centres the height ("Centred
  height", saved).
- The app tells a modifier tapped alone (`Key::Copy`, `Key::Shift`, `Key::Alt`) when nothing
  else, nor another modifier pressed, came in between, and tells the copy modifier held every
  frame (`Editor::set_copy`), as Shift (`Editor::set_shift`).

### Shape offset

After OCL's `SmartDrawShapeActionHandler`, option `shape_offset`: a saved length option of
each tool (Cuboid and Cylinder each their own, unlike OCL where the draw actions share it), set
in the bar or by typing `<length>x`. It moves the outline only, never the height: the box's
base grows by it on every side (sharp corners), the cylinder's radius by it (in Diameter mode
too); negative, it shrinks them, and a shape left without width says so and is not made. The
lengths written and typed stay those of the shape drawn (clicked on a face's edges, typed);
while it is not zero the drawn shape is dashed and the one made is drawn solid, at every step.

### Cuboid fillet

The Prism's « Congé » ([Prism tool and profiled blanks](prism.md)): a saved length option of
the box, after the offset, set in the bar or by typing `<radius>r`. It rounds the four corners
of the base made (offset included): the box is then made a `Primitive::Prism`, its profile the
rectangle with the radius on each corner (recorded as radii, as the Prism's). At most half the
shorter side made (a stadium; within 1 µm, the clicks' rounding); over it, refused and said,
the height step kept to change it. Previewed as the offset is.

### What a shape makes

What a shape tool makes is not selected, nor what a boolean makes: the selection stays as it
was and the next shape follows at once. `Operation::AddPrimitive` takes a rigid frame for that
(`placement: DAffine3`, identity by default in serde); the primitive is built axis-aligned
then transformed.

## Performance

Culling by bounding boxes against the picking cone, through the scene's BVH
([Display](../render/display.md#spatial-index)).

## Tests

Without display, fixed camera: each kind, priorities, occlusion, inference inside a
transformed component, scene 100 km from the origin.
