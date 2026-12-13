# A profile is drawn and edited as corners with radii

- Status: accepted (2026-12-07; built, but for the sagitta's suffix `f` and touch's held
  button, put off)
- Design: [Prism tool and profiled blanks](../tools/prism.md)
- Amends [0019](0019-profile-edits-keep-shape-without-solver.md) (chains of tangent arcs kept,
  a corner moving alone by default, no « Libre » toggle)
- Amended 2026-12-08: a fillet next to a bent side is made (point 5); Shift, not the copy
  modifier, keeps a corner's sides, and the copy modifier tapped turns a diamond's measure
  (point 3)
- Amended 2026-12-13: the round grip snaps to where its fillet meets a neighbour's (point 3,
  issue #45); a fillet made smaller has a half moon grip, the radius asked written (point 3)

## Context

A profile is `Corner { p, bulge, fillet, id }`: a side is straight or an arc of `bulge` (DXF's
LWPOLYLINE), a corner may carry a fillet radius, applied by `profile::rounded` between two
straight sides only (until point 5). Three things go wrong once an outline is more than
straight lines (feedback of 2026-12-07):

- **Drawing**: the Prism has three side modes — « Ligne », « Arc tangent », « Arc 2 points » —
  and a drag from the last corner that draws one tangent arc and goes back to the mode before.
  Two ways to the same tangent arc, one of them temporary, and an « Arc 2 points » blind to
  tangency: nothing leads to an outline whose arcs run into each other smoothly.
- **Editing**: tangency is read on the outline when a grip is taken (`profile::rearced`) and
  kept by rules against a straight neighbour only. Two arcs tangent to each other (an S, an
  ogee — « doucine ») follow no rule: pulling the corner between them breaks the tangency.
  0019 left that to a future sketch and its solver.
- **Grips**: the middle of a straight side moves the side or, « Libre » (the copy modifier
  tapped, or the toggle), inserts a corner; a corner moves with its sides kept parallel or,
  « Libre », alone. A toggle the user forgets, two gestures behind one grip.

A circular arc is always the fillet of the corner where its end tangents meet, at equal
distance from both ends: an arc tangent to its neighbours *is* a fillet, whatever those
neighbours are, if the control sides it sits between are kept. An ogee is two fillets of
opposite turns on a zigzag, the side between them used up entirely. The record already holds
that; `rounded` only refuses a side used up, `recognized` only finds arcs between two straight
sides, and the tools do not draw or edit that way.

Tried on a mockup (artifact « Profils arrondis », 2026-12-07): the ogee edited by its corners
and radii stays smooth under any gesture; judged simpler to handle.

## Decision

**The record does not change.** `Corner { p, bulge, fillet, id }` stays: a corner carries a
radius (a fillet: an arc tangent to both sides, by construction), a side carries a bulge (a
free arc, tangent to nothing). What changes is how the record is read, recognised, drawn and
edited.

1. **A fillet too big for its sides is reduced, not dropped.** `rounded` scales the fillets
   down where the two at the ends of a side need more than its length: each corner takes the
   smallest factor `L / (t_a + t_b)` of its two sides (one pass is enough: no side is then
   overrun). The radius stored stays the one asked for and comes back when there is room. A
   side used up entirely disappears from the result (two fillets meet, tangent): the ogee.
   This replaces « a corner whose sides are too short stays sharp », which depended on the
   outline's order.
2. **Every arc tangent at both ends is recognised as a fillet** (`recognized`): tangent to a
   line or to another arc, sweep under a half turn. Its corner is where its end tangents meet;
   between two tangent arcs the control side is their common tangent. A chain of tangent arcs
   becomes a zigzag of corners with radii. Arcs tangent to nothing, half circles (a slot's end,
   0019's rule) and whole discs stay as they are.
3. **The Profile tool edits the corners, one gesture per grip, no « Libre »**:
   - a corner (square, on the sharp corner, a fillet's too) moves **alone**, its sides
     following; Shift **held** during the gesture keeps its two sides' directions (today's
     default, `corner_moved`), said at the cursor (amended 2026-12-08: first the copy
     modifier; Shift reads as a constraint, and the copy modifier stays the gesture's variant,
     below), Shift then holding no inferred line on a corner;
   - a **side**, taken anywhere along it (straight or bent), moves parallel to itself, its
     neighbours prolonged (`side_moved`); a bent side keeps its sagitta;
   - the **diamond** in a side's middle bends it (its sagitta; shown on a straight side under
     the cursor, always on a bent one); brought back within 6 px of the chord, the side is
     straight again; its measure drawn dashed (the chord and the sagitta, or the radius from
     the centre), the copy modifier tapped turning it between the two (added 2026-12-08, the
     Prism's diamond alike);
   - the **round** grip of a corner sets its radius (unchanged), past the room left the radius
     asked is kept and drawn reduced (its grip a half moon, « 33 · demandé 40 » and the arc
     asked dashed when hovered or held; amended 2026-12-13, first the « pick » colour, read as
     hovered); dragged
     towards a neighbour's fillet, it snaps to the radius at which the two meet, tangent, the
     point they touch at marked (amended 2026-12-13: the room being shared, nothing showed
     where they just touch);
   - a **double-click on a straight side** inserts a corner there;
   - typed on a round grip: `12` the radius, `3f` the sagitta (R = f / (1 − cos(φ/2)));
     on a diamond: `5` the sagitta, `40r` the radius (the shorter arc), `-5` bends the other
     way; the radius measured, `40` the radius. A typed radius too big for the room is
     taken, reduced as dragged.
   The option « Libre » and the copy modifier tapped for it are removed.
4. **The Prism draws lines only; the outline is curved with the Profile tool's grips, while it
   is drawn.** Drawing an outline is placing the corners of its polygon: a click places a
   corner, always. The option « Tracé » goes, with its three modes, Tab, and the drag from the
   last corner — OpenCutList's `SmartDrawPolygonActionHandler` draws lines only, as the Prism
   then does again. On the part already placed, the grips of 3 are live while drawing: the
   round grip of a placed corner (between two placed sides) sets its radius, the diamond of a
   placed side bends it, typed values included (the measurements box takes them while a grip
   is held; a click elsewhere places a corner again). The « Congé » option stays as it is:
   a radius on every corner at creation (`5r`), for the common case (a bracket, a top's
   corners). The Turn tool, which draws with the Prism, follows.
5. **A fillet rounds any corner, its sides straight or bent** (amended 2026-12-08, first « a
   fillet stays between two straight control sides », the radius waiting next to a bent one;
   asked for when trying step 5). No solver either: its centre is where the sides' carriers
   moved by the radius towards the turn meet (a line along its normal, an arc made the
   concentric one: a line–circle or circle–circle meeting, the nearest to the corner), it
   touches each side at the foot of that centre, and a bent side keeps its circle, shortened
   there. Inside an arc smaller than it, a radius takes the largest fillet that exists. The
   room shared on a side (point 1) is counted in shares of it (of its length, of an arc's
   sweep); next to an arc a share no longer goes with the radius, so the radius that fits is
   found by halving. Only the corners where the sides run on tangent (a slot's end) take no
   fillet. Recognising a fillet tangent to a free arc (point 2) is left for later: an outline
   taken whole from a face keeps it as two arcs.

## Alternatives considered

- **Tangency flags on the corners** (`smooth`), `rearced` keeping them along chains (a biarc
  between two fixed tangents and a junction point): keeps the arcs as the record's sides, but
  adds a field, rules for every chain, and edits the outline's points rather than its intent.
  The corners with radii give the same tangencies by construction, from the record we have.
- **A parametric sketch with a solver** (ezpz, 0019): needed for driving dimensions, not for
  this. Corners and radii would become its first constraints; nothing here blocks it.
- **A « Courbe » mode in the Prism** (Ligne / Courbe / Arc, the corner placed in « Courbe »
  taking the « Congé » radius): tried in the mockup first. A mode again, switched by Tab, the
  switching the feedback is about; the grips while drawing do the same without one, and are
  the ones the Profile tool edits with afterwards.
- **Curving only afterwards, in the Profile tool**: one drawing gesture too, but every curve
  would cost closing, pulling, opening the part and taking the tool.
- **A corner keeping its sides' directions by default** (today's): kept behind the held
  modifier. The control polygon is a skeleton whose corners are pulled; a rectangle is resized
  by its sides, which keep it one, or by the Stretch tool.

## Consequences

- An ogee, a « congé + doucine » moulding, an S, are drawn as a zigzag of lines, its corners
  then rounded, and stay smooth whatever is pulled. No solver, no new field: **no file
  revision**.
- **One vocabulary** for drawing and editing: corners (squares), radii (rounds), sagittas
  (diamonds). What is drawn is the polygon of the tangents, not the curve itself: the guide
  shows it with an image.
- **Files**: a profile whose fillets did not fit was left sharp; it is now reduced. A body's
  solid is its stored cache, rebuilt only when edited: an old file looks the same until its
  profile is edited. Said in the changelog.
- **Names** (0042): a side used up by two fillets is no longer in the result; a body node on
  its edges loses them, as when a side shrinks to nothing today.
- **Recognition widens**: an outline taken whole from a face (Shift with the copy modifier)
  or a profile set keeps its tangent chains as corners with radii; its corners lie off the
  outline, where tangents meet (squares in the void, as a fillet's today).
- **Gestures change**: a corner moves alone; resizing a rectangle by a corner needs Shift
  held. On a touch screen, with no key, that modifier needs a held on-screen button
  ([Touch](../ui/touch.md)).
- **Measurements box**: `f` becomes a value suffix of the Profile tool (sagitta); the box gets
  value suffixes beside the option suffixes it has (`5x`, `5r`). `f` is no length unit (`ft`
  is), so no clash.
- The guide's « Prisme » and profile pages are written again: modes, grips, typed values.
