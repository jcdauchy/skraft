---
status: built
code: [crates/tools/src/tools/shapes/prism.rs, crates/tools/src/tools/profile.rs, crates/kernel/src/profile.rs, crates/kernel/src/engine.rs, crates/model/src/profile.rs, crates/model/src/ops/]
---

# Prism tool and profiled blanks

The « Prisme » tool draws a closed outline and pulls it into a prism, after OpenCutList's
`SmartDrawPolygonActionHandler` (`tool/smart_draw_tool.rb`): it places the corners of a polygon,
lines only, its corners rounded and its sides bent by grips as it is drawn. The outline is kept as the profile of the body it makes, and edited later in the open part by the
Profile tool, which keeps the outline's shape (directions, fillets, tangencies) without a
constraint solver.

## The sketch lives in the part

No free-standing sketch entity in the model, no live link between a sketch and the parts made
from it (that would be a parametric history, [Skraft — design](../README.md)). The profile
belongs to a body placed in the part ([Bodies](../model/bodies.md)): a profiled body is
`Profile × thickness`, the profile stored in the body's definition; to change the outline
later, the part is opened and its profile with it ([Opening a part](../model/opening-a-part.md)).
The cut list reads the final B-rep, not the profile: a profile is an editing parameter of its
body ([Bodies](../model/bodies.md)). A prism drawn in an open part is a body of
it ([Opening a part](../model/opening-a-part.md)).

There is no geometric constraint solver: inferences and typed values play that part, SketchUp's
way.

Decision record: [The sketch lives in the part](../decisions/0016-sketch-lives-in-the-part.md)

## The Prism primitive

`Primitive::Prism { origin, profile, height }` — `profile`, the outer loop's corners in the XY
plane through `origin` (relative to it, at least three, a simple outline, either way round: the
kernel turns it), extruded along +Z by `height`. Its `at_origin` puts the part's origin at the
lowest corner of the profile's box (arcs included), as a cuboid's. Built by SolidCore's
`prism::extrude::extrude_region` (a `Region2` of `Seg2::Line`s and `Seg2::Arc`s on the frame,
swept from 0 to `height`; `Solid::new_prism`), the arcs that follow one another on one circle
made one (`profile::merged_arcs`): a disc's two half circles are one side, as a drawn cylinder's
— a taper, a round on it keep it whole once its radius changes. One outer loop only: no holes. The tool refuses a
profile that crosses itself before the kernel does.

## Arcs

Each corner is `Corner { p, bulge, fillet, id }`, as DXF's LWPOLYLINE (OCL's DXF export): `bulge` =
tan(sweep / 4) curves the side from that corner to the next one, 0 straight, positive turning
counter-clockwise; `fillet` is a radius on a sharp corner ([Fillets are
radii](#fillets-are-radii)); `id` names the side leaving it ([Sides have ids](#sides-have-ids)).
The ends are shared, so the outline cannot open.
`kernel::profile` works on these outlines: area, clean-up, simplicity (lines and arcs crossing),
the box, the offset (an arc offset is the concentric arc, as SolidCraft's; an arc the offset
turns over or shrinks to nothing is taken out as a line would be), the fillets, and points along
it for the previews.

## The Prism tool

« Prisme » (`tool.prism`, P, ribbon group Draw after the cylinder: what it makes is
a prism, the polygon only its outline). Its states are OCL's: the first point, the points, the
height.

- **First point**: the cuboid's first step ([Interaction](interaction.md), [Inferences](inferences.md): the plane of the face aimed at, an edge,
  the ground; the arrows lock the plane, ↓ the face's; the copy modifier held takes a face's
  centroid, Shift tapped then its whole outer loop as the profile, and the height follows; the other modifier measures from a corner). The plane
  locked then stays for the whole profile (OCL's `@locked_normal`), and the arrow locks are
  dropped once the point is placed: from there they lock an axis.
- **Points**: each click adds a corner; the cursor's point is inferred with the lines through
  the last corner (red, green, blue, parallels), the arrows lock the axis through it (→ red,
  ← green, ↑ blue, ↓ frees it; a beep — a word in the status bar — when the axis leaves a
  plane already set), Shift held keeps the line inferred. Each corner placed drops the locks.
  As OCL, an endless guide, dashed, runs from the last corner through the cursor: it takes
  the axis colour when it runs along one (a faint ink otherwise, translucent), while the side drawn keeps the
  plane's colour — bold in the colour of the line it is held on when locked (an axis's,
  magenta for another line Shift keeps).
  The plane, as OCL: with one corner, the cuboid's second-corner rules (an axis plane through
  the first corner the point lies in, an edge or a guide and the first corner, a face the
  first corner lies on, else the upright plane through both); with two, the plane through
  them and the cursor's point; from three on it is set, and the
  cursor's point is brought onto it (a feature along its normal, over a face where the
  cursor's ray meets it: [Inferences](inferences.md)). A plane locked at the first point
  overrides all of this.
  The placed corners are the inference's own points ([Inferences](inferences.md), `tool_points`):
  their axes are inferred from the start, so the cursor aligns on a corner along an axis (a
  locked one too), that corner ringed as a tracked point.
  From three corners, the cursor within 10 px of a placed corner snaps to it (on the locked
  axis, its foot there); from two, off any feature, it snaps to the foot of a placed corner on
  the line from the last one (OCL's alignment), that corner ringed as a tracked point and the
  tracked points' dashed line from it to the cursor ([Inferences](inferences.md#visual-feedback);
  OCL draws them magenta).
- **Closing**: a click on a placed corner (three at least), a double-click (the corner added,
  then closed), or Enter with the measurements box empty (a deviation from OCL). The profile
  then goes to the height.
- **Reversed** (« Inversé », OCL's `measure_reversed`, saved toggle drawn with OCL's icon, the copy modifier tapped): new corners
  go before the first one instead of after the last, so the outline can grow at either end;
  the lines, the locks and the typed lengths then start from the first corner.
- **Guides**: Shift tapped adds a guide from the last corner (the first, reversed) towards the
  cursor: a real guide of the context ([Tape measure and guides](tape-measure.md), its own undo step), where OCL draws a
  construction line it erases when leaving the step.
- **Esc** gives a grip held back, else takes away the last corner placed (in the order placed,
  OCL's stack), its radius with it; with none left, back to the first point. From the height, back to the points,
  all kept.
- **Typed**: a length along the cursor's direction from the last corner (first, reversed), or
  a point (`[x;y;z]`, `<dx;dy;dz>`), brought onto the plane once it is set.
- **Height**: the cuboid's ([Interaction](interaction.md)): Shift held or a double-click take the last height, the copy
  modifier held runs it to the first face along the normal from the profile's middle, tapped
  it centres it (« Hauteur centrée », shared with Cuboid and Cylinder).
- **Made**: in the frame of the profile's plane through the first corner (the frame of
  [Interaction](interaction.md)'s shapes, its `u` horizontal, or red on a horizontal plane): built as is on an axis
  plane, else in that frame and placed. In an open part, a body of it ([Opening a part](../model/opening-a-part.md)).
- **Offset**: the « Décalage » option, shared with Cuboid and Cylinder ([Application interface](../ui/interface.md),
  saved for the tool, `3x` at any step), moves the outline made, never the height; the outline
  drawn is dashed then, the one made solid, from three corners (the cursor's included), and
  the lengths written and typed stay the drawn ones'. Computed as SolidCraft's sketch offset
  (`crates/sketch/src/offset.rs`), in `kernel::profile::offset`: each side moved along its
  normal, the corners sharp where neighbouring sides meet — exact, no polygon library, arcs
  included (an arc offset is a concentric arc). As Clipper's miter offset (OCL's), a side the
  offset turns over is taken out and its neighbours meet instead (a trapezoid can become a
  triangle). Refused, said in a toast, the height step kept: nothing left (inward past
  the middle), or an outline that would cross itself (an outward offset closing a notch, an
  inward one pinching a neck: one outline cannot be two pieces).
- **Sides**: lines only, as OCL's: a click places a corner, always. Arcs are not drawn, they
  are made by the grips of the part already placed, the Profile tool's ([Editing the
  profile](#editing-the-profile), [A profile is drawn and edited as corners with
  radii](../decisions/0076-profiles-as-corners-with-radii.md)), live once the plane is set:
  - a **round** inside each corner between two placed sides sets its fillet's radius (the arc
    through the cursor's point on the bisector; back within 10 px of the corner, sharp again;
    held, its radius drawn and written as the Profile tool's, a half moon when made smaller;
    snapping to where it meets a neighbour's fillet, as the Profile tool's, [Fillet
    grip](#fillet-grip));
  - a **diamond** in each placed side's middle bends it (the arc through the cursor), snapping
    to the chord (straight again) and to the half circle within 10 px.

  A grip shows when it is set (its fillet or its bend made), or near the cursor (40 px). Taken
  by a click (dropped by another) or a drag, it takes the measurements box while held: a
  round's radius (« Congé »); a diamond's sagitta (« Flèche », a straight side bent outwards,
  negative the other way) or its radius with `r` (`40r`, the shorter arc; under half the
  chord, refused, said). A diamond held draws its measure dashed, as a move does: the chord
  and the sagitta from its middle, or the radius from the arc's centre; the copy modifier
  tapped turns it (« Flèche » or « Rayon », the radius then typed without `r`), kept for the
  next diamonds of the tool's session — tapped with no diamond held, it turns « Inversé » as
  before. Esc gives the gesture back. The outline made is previewed while a
  grip is held. So that a grip never takes a click meant for a corner: a placed corner the
  outline could close on wins, a grip not set yet is taken within 6 px only (a set one 10), and
  the grips show on sides at least 60 px long on screen (a small outline: zoom in). *Why:* the
  modes « Ligne », « Arc tangent », « Arc 2 points » (Tab) and Fusion's drag from the last
  corner, built first, were two ways to one tangent arc and an arc blind to tangency; a corner
  rounded is tangent by construction, and the grips are the ones the outline is edited with
  afterwards.
- **Fillet**: the « Congé » length option (saved for the tool, `5r` at any step, as
  the offset's `5x`) rounds every corner at creation (not where the sides run on tangent),
  after the offset — the radius is the made part's. A corner rounded by its own grip keeps its
  own radius. A corner whose sides are too short for it is rounded less ([Fillets are
  radii](#fillets-are-radii)). Previewed with the offset's outline. Recorded as radii on the
  sharp corners (`profile::with_fillets`, [Fillets are radii](#fillets-are-radii)), carried by
  the offset (each corner made keeps the radius and id of the one its side leaves).
- **Whole face**: Shift with the copy modifier held takes a face's outer outline with its arcs
  too (a face with edges neither straight nor arcs — an ellipse, a free curve — is refused,
  said).

## The profile in the part

- **The recipe keeps it**: `BodyDef::profile: Option<BodyProfile { profile, sweep }>`, in the
  body's axes; for a prism `Sweep::Extrusion { z0, height }` — the outline in the body's XY
  plane, extruded from `z0` by `height` along its Z ([Turned bodies](turned-bodies.md) for
  `Sweep::Revolution`). The body's solid is built from it (`BodyProfile::primitive`,
  `Primitive::Prism`) and stays its cache ([Data model](../model/data-model.md),
  [Bodies](../model/bodies.md)). Cuboid, Cylinder and Prism all record theirs (`BodyProfile::of`: a
  rectangle; a disc as two half circles; the outline made, offset included, fillets as radii).
  Imports, booleans' results and shapes stretched askew are free (none).
- **Stretching keeps it when it can** ([Stretch](stretch.md), in the body's axes;
  `BodyProfile::stretched`): along Z, `z0` and `height` follow their sections; along any axis in
  its plane, each corner moves with its section (its fillet's radius kept), an arc — a fillet's
  too — whole in one section rigidly; an arc across a cutter (it would not stay an arc), or an
  axis neither in its plane nor along Z, drops it — the body becomes free. (The kernel refuses
  these stretches anyway, an edge across a cutter having to run along the axis: a safeguard.)
- **The other bodies stay where they are** in the part's axes, and so does the origin when the
  outline grows or shrinks.
- **`Operation::SetProfile { target, body, profile, scope }`**: the body's definition gets the
  new profile and its solid built again from it (every copy of the body shows it), then the
  part ([Data model](../model/data-model.md)); the scope of the open part ([Opening a part](../model/opening-a-part.md)),
  "only this one" making it a separate part. Refused (`Refusal::BadProfile`) for a body without
  a profile, an outline that is not simple, or no height.

## Editing the profile

The Profile tool (`ToolKind::Profile`, « Profil ») edits a body's profile: the body open, the
deepest edit level ([Bodies](../model/bodies.md) « Edit levels »). The outline is drawn where the
profile lies, on the bottom cap (its `z0`), whatever the view, with grips: its corners (squares),
its sides' middles (diamonds: an arc's always, a straight side's while the side is under the
cursor), its fillets ([Fillet grip](#fillet-grip)); a side itself is taken anywhere along it
(within 6 px, when no grip is nearer), drawn in magenta while under the cursor. The thickness is
the Stretch tool's, along the body's Z ([Bodies](../model/bodies.md)). A grip is taken by a click
and dropped by another (SketchUp's Move; a drag works too), Esc dropping the gesture; each
gesture is one `Operation::SetProfile` (one undo step), under the open part's scope. One
gesture per grip, no free mode ([A profile is drawn and edited as corners with
radii](../decisions/0076-profiles-as-corners-with-radii.md)):

- a corner follows the cursor alone, its sides pivoting, inferred with the lines through where
  it was and brought onto the cap's plane (a feature along its normal, over a face where the
  cursor's ray meets it: [Inferences](inferences.md)); Shift **held** (pressed or released during the
  gesture: the editor hovers again) keeps its two sides' directions instead ([Sides keep
  their direction](#sides-keep-their-direction)), the cursor carrying « Côtés gardés »; on a
  corner, Shift then holds no inferred line (on a side it does, as elsewhere). Typed: a
  distance along the move, or a point. Dropped on a neighbour (alone, the cursor snaps to it
  within 10 px, when nearer it than where the corner was), it merges into it, said at the
  cursor (« Fusionner les coins ») before the drop: the corner goes with the side between
  them, the neighbour keeps its place, its fillet and its sides' ids (the names downstream
  nodes hold). On a corner that is not a neighbour, the outline pinches: refused, as any
  crossing;
- a side, taken anywhere along it, straight or bent, moves across itself, its neighbours
  extended; a bent side moves whole, its sagitta kept. A double-click on a straight side
  inserts a corner where it was clicked;
- a side's middle sets its bulge (the arc through the cursor), snapping to the half circle
  and to straight (the chord) within 10 px: a straight side bent, a bent one straightened.
  Typed: its height (sagitta) — on a straight side outwards, negative the other way — or its
  radius followed by `r` (`40r`: the shorter arc of it on the chord; under half the chord,
  refused, said), a suffix of the box's value (`Vcb::suffixed`), not an option's. Its measure
  is drawn dashed, and the copy modifier tapped turns it between the sagitta and the radius
  (typed then without `r`), as the Prism's diamond. A double-click on it takes the last bend
  set, by the measure shown (the sagitta, or the radius), on the side it was (outwards or
  in) — the last of any profile of the document, kept for its session, as a fillet's radius
  (`Command::RememberBend`);
- Delete over a corner takes it away (the outline must stay simple, at least three corners
  or an arc); over a bent side's diamond, makes the side straight (over a straight side's,
  nothing, the selection not erased).

An outline that would cross itself is refused, said in a toast; one left with fewer than three
corners, all its sides straight (a corner deleted or merged), too, with a message of its own.

## The shape kept while editing

A profile edited grip by grip keeps the designer's shape: a cuboid's profile stays a rectangle, a
cylinder's disc stays round, a fillet next to a moved corner stays tangent. This is done by
editing by sides with no stored constraint (SpaceClaim's, Shapr3D's direct editing) and by
keeping the designer's intent in the recipe (fillets as radii) — no parametric sketch, no
solver. A chain of arcs tangent to each other (an S) is recorded as corners with radii
([Fillets are radii](#fillets-are-radii)) and stays tangent the same way.

Decision record: [Profile edits keep the shape without a solver](../decisions/0019-profile-edits-keep-shape-without-solver.md)

### Sides have ids

Each corner carries the **id of the side leaving it** (`Corner::id`), kept by every edit (a
corner moved, a side shifted, a fillet's radius, the outline reversed: the id goes with its
side); a corner inserted, or one split from another, gets the next free id
(`profile::settle_ids`, when a profile is made, read or set). The faces a side makes are
named by it, a fillet's by its corner's — what a body node's edges are named by
([Body nodes](../model/bodies.md#body-nodes)): a name by the side's position would move to
another edge when a corner is inserted.

### Fillets are radii

`Corner { p, bulge, fillet }` — `fillet`, a radius on a sharp corner, its sides straight or bent
(0: sharp); the outline stores the sharp corner, the arc is computed wherever the outline is used
(the body built, its box, the display; `profile::rounded`), so it follows every edit
and stays tangent. The Prism's « Congé » option and its round grips record radii, not arcs. An
arc tangent at both ends, under a half turn, however it was made (a face taken whole, an older
file), is a fillet: recognised when the profile is recorded (`profile::recognized`), it becomes
its radius on the sharp corner where its end tangents meet. Its neighbours may be straight sides
or other such arcs: a chain of tangent arcs (an S, an ogee) becomes a zigzag of corners with
radii, the control side between two of them their common tangent. An arc tangent to nothing or
next to a free arc, a half circle or more, stay as they are. A radius that does not fit is reduced, not dropped:
where the fillets at both ends of a side need more than its length, both are scaled down to fit,
each corner taking the smaller factor of its two sides (`profile::fillet_cuts`, whatever the
outline's order); a side used up entirely leaves the two fillets meeting, tangent — an ogee is
two fillets of opposite turns on a zigzag. The radius stored stays the one asked for and comes
back when there is room again (`profile::fillet_effective`, the radius made).

Next to a bent side, the fillet is tangent to its arc: its centre is where the sides' carriers
moved by the radius towards the turn meet (a line along its normal, an arc made the concentric
one; the meeting nearest the corner), it touches each side at the foot of that centre, and the
bent side keeps its circle, shortened there (`profile::fillet_cut`). Closed forms, no solver.
Inside an arc smaller than it, a radius takes the largest fillet that exists. The room is
counted in shares of each side (of its length, of an arc's sweep); next to an arc a share no
longer goes with the radius, so the radius that fits is found by halving. A fillet tangent to
a free arc is not recognised yet: a face taken whole keeps it as two arcs.

Decision record: [A profile is drawn and edited as corners with radii](../decisions/0076-profiles-as-corners-with-radii.md)

### Sides keep their direction

The grip of a corner, Shift held, moves the two sides meeting there parallel to themselves, through the
cursor's point, and the neighbouring corners slide along the sides beyond (a rectangle stays a
rectangle, a trapezoid keeps its angles; 2 degrees of freedom: inferred on the cap's plane, typed
as a distance along the move or a point). When that would move every corner (a triangle: a mere
scaling), the corner moves alone. A side taken moves parallel to itself (to its chord, a bent
one), its neighbours extended (1 degree: the cursor's point taken along the side's normal,
typed as a distance). A neighbour that cannot meet the moved side any more refuses the move.
Without the modifier, a corner moves alone, its sides pivoting. Built by
`kernel::profile::{shift_sides, corner_moved, side_moved}`.

### Tangencies kept by rules

Read on the outline as it was when the grip was taken, no solver; a corner moved alone too
(`kernel::profile::rearced`):

- a fillet ([Fillets are radii](#fillets-are-radii));
- a half circle tangent to two parallel sides (a rounded end, a slot's end) stays tangent, its
  radius half the gap (its still end slides along its side to face the moved one);
- a whole disc (a cylinder's) has one grip, its radius (typed too; `profile::circle`);
- an arc tangent to a straight neighbour keeps that tangency: its ends go where their sides take
  them, and the one arc leaving that side along it to its other end is taken (tangent at both
  ends to sides that are not parallel, the start's tangency wins, unless only its end moved);
- **an arc tangent to nothing keeps its sagitta** (the rise over its chord, the dimension a
  bent rail is given): its ends follow their sides, its height stays.

### Fillet grip

Hovering a sharp corner (its sides straight or bent; not where they run on tangent) shows a small grip on its bisector, 18 px
inside; dragging it rounds the corner, the arc through the cursor's point on the bisector (typed:
the radius). On a fillet, the grip sits at the arc's middle, always shown; brought back onto the
corner (10 px) it makes it sharp again, as Delete over it does. Dragged or typed too big for the
sides, the radius asked is kept and the fillet made smaller ([Fillets are
radii](#fillets-are-radii)): its grip at the arc made, a half moon (`PointShape::Half`, its
lower half filled; hovered, it grows but keeps its white, where the other grips are filled
with their own colour, [Drawer](../render/drawer.md#screen-overlays)), the Prism's alike. Hovered or taken, its radius is drawn from the arc
to its centre, written « 300 · demandé 400 » (the radius made, then the one recorded), and the
arc of the radius recorded dashed, however far past the sides it runs (`profile::fillet_arc`);
the measurements box shows the one recorded (`profile::{fillet_middle, fillet_through,
fillet_effective}`; next to a bent side the radius through the cursor is found by halving).
*Why:* a fillet made smaller is often wanted (an ogee's two, rounded all alike), so it is told,
not warned of: a shape apart from a colour, the pick colour first used having read as
hovered. The pieces of the sides it cuts off run on to the sharp corner, dashed
(`profile::fillet_stubs`). Where no fillet can round the corner, it is refused, said.
Dragged towards a neighbour's fillet, it snaps to the radius at which the two meet, tangent,
its grip within 10 px of that one's (the grip's place, not the cursor's, which lies off it
next to a bent side): the point they touch at is marked as an endpoint, a green disc, and
said at the cursor (« Tangent au congé voisin »). That neighbour is taken as it is made
without this fillet (`profile::fillet_meet`). Past it the two share the side and are both
made smaller; where the fillet runs out of its other side at a sharp corner first, there is
no meeting and no snap. *Why:* the room is shared, whatever the order the fillets were set
in, so nothing else shows the radius where they would just touch (issue #45).
Shift held takes the last radius set, a double-click on the grip sets it — the last of any
profile of the document, kept for its session, so that a fillet goes from one part to another
(`Command::RememberFillet`, as the box's last height).
