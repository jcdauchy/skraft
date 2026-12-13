---
status: built
code: [crates/model/src/joinery/peg.rs, crates/tools/src/tools/peg.rs, apps/skraft/src/workspaces/modelling/dialogs/peg.rs, crates/control/src/editor.rs]
---

# Peg

« Cheviller » (`tool.peg`, Composer › Assembler) pegs an assembly, typically a tenon in its
mortise: what the VMS_Up extension's « Chevillage » does, its behaviour rewritten.

- **One click on a face**: the line goes from that point square into the wood. Every part it
  crosses without a break (a gap of 2 mm at most: a mortise's clearance) is drilled; two at
  least, else there is no assembly. The stretches of the line inside each part are read from its
  planar faces, no kernel (`Document::peg_line`).
- **The box** (`peg`, dictionary `peg`): the hole's diameter, how far the peg stands out, its
  section (square as wide as the hole, its corners biting; round; hexagonal; octagonal), the far
  end's size in percent.
- **The peg** is a part of its own, bought in (listed with the bought items), placed out on both
  sides; pegs alike are one part. A round one is a cone, the others a prism then tapered
  ([Tapers](taper.md)).
- **The holes** are a negative body per part, through its wood along the line. They are kept
  **out of what the part cuts in others** ([Links](../model/bodies.md#links)): a peg goes
  through a joint already made, and the mortise is not cut again around its holes.
- **A click on a peg there** opens its box: « Modifier » puts it in again, « Retirer » takes it
  away with its holes (`Operation::Peg`, `Operation::RemovePeg`; `BodyDef::peg` on both).

## Following

A peg follows the part it goes into, which leads as the first of two does for
[loose tenons](loose-tenons.md#following): the peg goes with it, and the other parts' holes
too while they were in line with it.

## Not yet

- Parts crossed through a curved face.
