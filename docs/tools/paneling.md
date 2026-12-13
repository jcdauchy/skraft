---
status: built
code: [crates/tools/src/tools/paneling.rs, crates/kernel/src/paneling/mod.rs, crates/kernel/src/paneling/compute.rs, crates/kernel/src/paneling/geom.rs, crates/kernel/src/paneling/engine.rs, crates/model/src/generators/, crates/model/src/ops/solver.rs]
---

# Paneling

« Panneauter » (the ribbon's « Remodeler » group, in the section of « Trancher » and
« Rogner ») lines faces of a part with panels of a thickness: a carcass drawn as a volume becomes
its sides, top, bottom and back. What it makes is a **generator**
([Generators](../model/generators.md)): the part becomes a module « Panneautage#n » holding the
panels, which follow their source, the faces picked, their order and their joints. The
interaction is OpenCutList's `SmartReshapePanelingActionHandler`'s, its states, picking,
previews and keys (a ported tool copies its interaction), and its panels are computed by
OpenCutList's `CommonPanelingComputeWorker`, ported; what OCL does not have is the history. Why,
and the choices made: [0078](../decisions/0078-generators-parts-made-from-a-source.md), points
30–35.

## The steps

The steps bar: the part; the faces.

- **The part**: the selection, else a click on a part (OCL: a closed solid), a part alone
  (`Tool::parts_only`): a module selected is not taken, a click takes the part under it at
  any depth whatever the selection's scope, the bar showing none. Its solid is the source; a
  part with no planar face is refused. Not offered in a part open (`ToolKind::whole_parts`):
  a generator consumes a whole part, never some of its bodies.
- **The faces**: a **dot** on each planar face of the source, at its centroid, drawn over
  everything (25 px): grey when off, magenta when taken, darker under the cursor, the face
  under the cursor shaded magenta. A press dragged over dots takes them, or lets them go
  when the first dot was taken (a click is a drag over one dot); the dots crossed between two
  moves of the cursor count (15 px). **The order taken is the order of the panels**: with a flat
  joint, the earlier runs through, the later butts against it.
  - **The copy modifier** (Option on macOS, Ctrl elsewhere, OCL's) held: the dot hovered and dragged
    takes every face congruent to it, mirrored included (« Sélectionner toutes les faces de forme
    identique »); hovered, they are all lit, shade and dot, before the click.
  - **An edge** between two faces taken, hovered with no dot under the cursor, is drawn magenta;
    a click switches its joint between flat and mitre.
  - **Shift** over a dot: the edges between that face and the faces taken, all switched by one
    click (« Sélectionner toutes les arêtes en contact »).
- **The panels shown are what it makes**: computed at each change, drawn as the parts will be,
  the source's faces hidden; a panel along an arc is asked of the kernel, as « Trancher »'s
  slabs, and drawn once made, its face's dot carrying meanwhile a third of a ring turning
  round it. Made, it is remembered and the paneling applied takes it as it is.
- **A panel the kernel cannot make** (the settings giving it no solid): its dot and its face
  turn red and its dot stops turning; over the dot, a tip in an error's look says « Ce panneau
  ne peut pas être calculé avec ces réglages ». It is asked no more (a job of several failing,
  the next are asked one at a time, to find which), and the paneling is refused while one is
  red, at once, rather than computed into the same failure.

**The measurements box** takes the thickness (« Épaisseur »), a length, a trailing `x` allowed
(`18x`, OCL's offset typed); a negative one refused. **Enter**, or the ✓ of the steps bar, makes
the panels; **Esc** lets the faces go and goes back to the part.

## Options

The tool's bar, saved with the tool, OCL's defaults:

- **« Épaisseur »**: 18 mm.
- **« Direction »**: « Intérieure » (the panels inside the volume, its outside kept) or
  « Extérieure ».
- **« Assemblage »**: « Joint plat » or « Coupe d'onglet », every edge's joint but those
  switched; changing it lets the switched edges go.
- **« Réutiliser les pièces »** (on): equal panels share a part; **« Pose en miroir »** (on,
  with the other): mirrored ones too, placed mirrored.

## The panels

Each face taken gives a panel between its plane and that plane offset by the thickness, bounded
by one plane per edge of its face — the bisector for a mitre; for a flat joint, the neighbour's
plane offset by the thickness when the neighbour was taken earlier, else the neighbour's plane —,
the faces meeting it at a vertex only bounding it too, reflex corners and joints that disagree
settled as OCL's « corner yields ». A curved face of the source is cut in **facets**, as
OCL's SketchUp mesh has them (the display mesh's, its points merged and its edges split where
another point lies on them, `PanelMesh::from_faceted`, in linear time): never lined, a facet
bounds its neighbour **square**, by the plane through their edge square to the face — its own
plane, nearly along the face where a round leaves it, would run the panel past the round —;
one met at a vertex only bounds nothing; a face a round leaves stops where the round starts.
A **cylinder met at a corner**, its axis along the panel, bounds it exactly instead: the edge
follows the cylinder, convex or concave, cut about its axis (a bowed front: the sides' edges a
piece of its cylinder, [0079](../decisions/0079-paneling-exact-curved-edges.md) point 6).
A face's holes are left out, as OCL's: its outer loop only.

**Along a circular arc** of its face's outline, a panel's edge is **exact**, a cylinder or a
cone, named by the curved face across it ([0079](../decisions/0079-paneling-exact-curved-edges.md)):
the panel is computed loose there (a convex arc's chords pushed out of reach, a concave arc's
all on the plane through its offset edge's ends; a corner along an arc judged by its tangent),
then each arc cuts off what lies beyond its edge, between the rays through its ends — a panel
with square sides is its outline extruded instead, each arc in it, no boolean. The edge is
**offset as its neighbours** it leaves tangent: a run of arcs between two straight edges takes
the offset of those edges' sides (the thickness where the panel runs under or over a
neighbour's edge, none where it stops on the outline, inward where it butts inside), a cone
with a mitre; two that disagree, or none (a cylinder's cap, made at once as a disc), keep the
source's outline, a step on a ray at the end that overhangs. A neighbour met at a **corner**
gives nothing: its side bounds the panel, the arc keeps the source's outline, carried on over
that neighbour where the panel runs over it. Ellipses and splines keep their
facets' chords. Panels found equal are equal along their arcs too.

**In 2D, `i_overlay`**: the outlines are computed in each face's plane, in millimetres, with
[`i_overlay`](https://crates.io/crates/i_overlay) (Apache-2.0), on a grid of a nanometre in
64-bit integers (`paneling/geom.rs`, `clip`): booleans by fill rule, a clip grown by a micron
(mitred) so that it cuts what it only touches, no collinear points kept; these are the calls
OCL makes to Clipper2, giving the same panels. *Why*: overlays on integers, robust by design,
pure Rust for the web, and the engine of georust's `geo`, which keeps it maintained; Clipper2
was OCL's, but its Rust port is young and has one maintainer. Not SolidCore's exact region
booleans (`solidcore_ops::prism::planar_regions_boolean`): they go through sheet bodies and the
kernel's boolean, about 1.5 ms an operation against a few microseconds (a paneling makes some
180), only in the kernel's worker on the web while the sections are computed on the
interface's thread for the preview, and they refuse an outline that crosses itself, which the
positive fill rule sorts out; they suit exact work on profiles with arcs, in the kernel. The
faces a preview fills (an L is no fan) are triangulated apart, by `profile::triangle_indices`:
`spade`, SolidCore's mesher's triangulator.

Its **axes** are OCL's: blue on the face's outward normal, red along its longest outer edge; its
thickness reads on blue in the parts list. **Its faces are named** by what they are — the face
lining the source, the face across, each edge face by the source's face across that edge —, so
a round, a chamfer or a machining above holds when the source changes.

## What it makes

`Operation::Generate` with a `Paneling` kind: the faces by their names in order, the thickness,
the direction, the joint and the edges switched, whether equal panels share a part. The part
is consumed: its content becomes the source, the module « Panneautage#1 » takes its place,
holding the panels « <source>#n ». **« Portée »** and the occurrences of one part panelled
alike (twins) are the generators' ([Twins](../model/twins.md)).

**Equal panels** share a part, each placed by its key's frame, mirrored when it is; a change of
the source making them differ splits them, never merged back. **The parts are numbered again**
in the order of the faces taken (« <source>#1 », « <source>#2 »…), as « Trancher »'s: when the
paneling is made or changed, or a panel splits ([Recomputing](../model/generators.md#recomputing)).

**Refused**: no face taken, a thickness of 0 or less, a panel left with no area, a panel the
kernel cannot make (its dot red).

## Editing the paneling

As every generator: a double-click on a panel opens it; in it, a double-click on its generated
body opens its menu: **« Modifier le panneautage »** opens the generator with « Panneauter » at
its faces step, the source in the stead of the panel, the dots and the panels shown; faces,
order, joints, thickness and direction changed there are pending until it is left (a click off
the grey box or Enter applies them, Esc gives them up). **« Éditer la pièce source »** opens the
source: a carcass stretched, its panels follow with their joints.
