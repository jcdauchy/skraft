---
status: built
code: [crates/model/src/joinery/tenon.rs, crates/model/src/joinery/faces.rs, crates/tools/src/tools/tenon.rs, apps/skraft/src/workspaces/modelling/dialogs/tenon.rs, crates/control/src/editor.rs, crates/kernel/src/topo.rs]
---

# Tenon and mortise

« Tenon et mortaise » (`tool.tenon_mortise`, Composer › Assembler) puts tenons on the end of a
part A and cuts their mortises in the part B that end touches, in one undo step; or a tenon or a
mortise alone. It does what the VMS_Up SketchUp extension's tenon tools do (single, haunched,
several, burst, removal), its behaviour rewritten; the interaction is Skraft's. Pegging is a
tool of its own ([Peg](peg.md)).

## Interaction

The option bar's « Faire » chooses what is made; the selection is ignored.

- **Both** (the default): two steps ([Steps bar](../ui/interface.md#steps-bar)), as « Soustraire »
  picks: A, the part whose end takes the tenon, then B. Two parts that do not touch are told on
  the second click, A kept. Esc goes back to A.
- **« Tenon seul »**: one click on the end. **« Mortaise seule »**: one click on a face; the
  mortise is measured from the corner of that face nearest the click, along its longer side.
- **« En rafale »** (both): one click on A, near the end; the part touching it is found
  (`Document::tenon_partner`, the end nearest the click) and the joint made at once with the
  last settings. A joint already there, or settings that do not fit the wood, open the box.
- **The box** (`tenon`, [Presets and action boxes](../ui/presets.md), dictionary `tenon`): the
  fields of what is made, and drawings to scale of the face, of the tenon from above (haunches,
  slope) and of the joint from the side, what the field being typed measures tinted. It opens
  on the joint there, else on the last settings, the third chosen when those do not fit the
  wood. Its button reads « Assembler », or « Modifier » on a joint there, which « Retirer »
  takes away. « Direction » is offered on an end cut aslant only.

Parts that do not touch are refused, with how far apart they are
([loose tenons](loose-tenons.md#parts-that-do-not-touch)).

## The end

No face is picked for both: the end is found from the two parts' records, no kernel
(`Document::tenon_joint`). Among A's planar faces with all of A on one side, the one lying on a
face of B with B's wood beyond, covering it the most (within 0.01 mm). It must be a rectangle
(`EndNotRectangular`). Across it, the lesser side is the **thickness**, the greater the
**width** (a square's: the thickness along A's Z); both run towards the positive axis of A they
are nearest, so that the offset and the first shoulder start from A's low side.

**Why** no face picked: the end to work is the one hidden against the other part.

An end made by a **machining** (the part cut aslant by a body taking away) would have its
tenon cut off with it, a machining cutting every body of its part: the part's bodies are first
put in a composition of their own, as a union does
([Booleans between parts](../model/bodies.md#booleans-between-parts)), the tenons beside it.

## What it makes

`Operation::TenonMortise { target, spec }`, the target both parts, or one with a point:

- **A body per tenon** (positive) or per mortise alone (negative), a profiled prism
  ([Prism tool and profiled blanks](prism.md)), placed by the face:
  - a rectangle on the face, or its narrow sides half circles (« Rond »), pushed out of the end
    or into the face;
  - **haunched** (« Renfort 1 » / « 2 »): the outline across the width and out of the end, the
    haunch of its length over the shoulder, pushed across the thickness. The first haunch goes
    on the first tenon, the second on the last;
  - **along the sides** (« Parallèle »): on an end cut aslant, one way or both. The joint is
    then measured on the part's **section** across its sides (the wood's own width and
    thickness), the length square to the end. Each tenon is a prism along the sides, kept
    between the end and a plane parallel to it (`∩`), a haunch the same beside it: a free
    shape, not a profile. An end aslant both ways is a parallelogram, no rectangle: only this
    way takes it. Sides that are not parallel are refused (`Sides`); a round tenon is not
    haunched (`RoundOnly`).
  Every copy of the part has them. The part's length grows by the tenon's, as the cut list must
  read it.
- **The mortise of a tenon is « Empreindre »'s** ([Links](../model/bodies.md#links)): A imprinted
  in B, the clearance on the cheeks and the gap at the bottom. It follows the tenon, and every
  pair of copies placed as A and B are is linked too. Copies left without their match are told
  in the box (`lonely`).
- **The settings stay on the bodies** (`BodyDef::tenon`, a `TenonRecipe`: the spec, the role,
  the face in the body's axes, the slope), so the joint is **changed** through the same gesture:
  the end of an A whose tenons already touch B, or a face holding them, is taken from them, as
  it now is — a stretched rail keeps its joint —, the bodies are made again and the mortise's
  clearance set.

`Operation::RemoveTenon { target }` takes the bodies away, and the mortises linked to the
tenons.

**Why** bodies and a link rather than a joint object: everything that edits bodies — moving,
stretching, deleting, opening the part — works on them already
([0081](../decisions/0081-joints-as-bodies-and-links.md)).

## Driving

`joint.inspect`, `joint.tenon_mortise` and `joint.remove`
([Control protocol](../control-protocol.md)), through MCP `joint_inspect`,
`joint_tenon_mortise` and `joint_remove`. The box publishes `tenon.<field>`, `tenon:shape`,
`tenon:direction`, `tenon:third`, `tenon.ok`, `tenon.cancel`, `tenon:side`.

## Not yet

- A preview of the tenon in the view while the box is open.
- Mortises alone in a face that is not an outer one (the bottom of a housing).
