---
status: built
code: [crates/model/src/joinery/loose.rs, crates/tools/src/tools/loose.rs, apps/skraft/src/workspaces/modelling/dialogs/loose.rs, crates/control/src/editor.rs]
---

# Loose tenons

« Faux tenons » (`tool.loose_tenons`, Composer › Assembler) joins two parts that touch by
dowels, dominos or biscuits: what the VMS_Up extension's « Assemblages » does for those three,
its behaviour rewritten.

- **Two steps**, A then B, as « Soustraire » picks. The contact is the largest overlap of a face
  of one with a face of the other (`Document::loose_joint`, no kernel): end to face, edge to
  edge or face to face. Its longer side carries the places; across it, centred or from the
  reference side (the low side along the part's axis).
- **The box** (`loose`, dictionary `loose`): type, size (usual sizes or typed), share of the
  length in A, number, distance from the ends, spacing (0: spread evenly), clearances; the
  contact drawn to scale with the elements. « Retirer » on a joint there.
- **The elements**: a dowel a cylinder; a domino a stadium (its widths the usual ones, to check
  against one's own); a biscuit two arcs, #0 47 × 15, #10 53 × 19, #20 56 × 23, 4 thick. Each
  is a bought part, alike ones one part, placed at every pair of copies placed as A and B are.
- **The housings** are negative bodies of each part (`BodyDef::loose`): a hole or a domino slot
  as deep as the element's share and the gap; a biscuit's slot the arc of a 100 mm cutter, half
  the biscuit and the gap deep, longer than the biscuit. They are kept out of what a part cuts in
  others ([Links](../model/bodies.md#links)).

**Why** bodies of their own and no link: each part is drilled by itself, and a biscuit's slot is
not the biscuit's shape.

## Parts that do not touch

Two faces touch when they lie in one plane (to 0.01 mm), look opposite ways and share some area.
Which way a face looks is read from the solid's shells, so a tongue or a lug elsewhere on the
part hides nothing. When none do, the error says how far apart the flat faces of the two parts
are at the nearest, in the document's unit: tenons, loose tenons and tongue and groove alike. It
says nothing of a distance when the parts meet by an edge only or run into one another. *Why* a
distance: a gap of a few millimetres cannot be seen on screen.

## Following

The elements and their housings follow the parts, as the linked machinings do
(`Document::follow_joints`, after each operation, in its job). The **first part leads**: the
elements are held by its housings (`BodyDef::follow`, `Follow`).

- Its housings moved (the part moved, turned, stretched): the elements go with them, and the
  second part's housings too, **if they were in line before**. They are then where the dowels
  now are.
- The first part taken out of the second: the second's holes stay where they were drilled;
  back in its place, they are led again.
- The second part moved alone: nothing follows it; its holes go with it.
- The first part deleted: its elements go too; the second stays drilled.
- Copies of a second part asked different places for one hole leave it where it is.

**Why** not links: a link's machining is one part's whole solid cut in another; here each part
is drilled by itself and the elements are parts of their own.

`Operation::Loose { first, second, spec }` (the joint there made again),
`Operation::RemoveLoose` (whether the parts still touch or not). MCP: `joint_loose`,
`joint_loose_remove`.

## Not yet

- Cam locks, Clamex, Tenso and Divario connectors, screws and pocket screws (VMS_Up's other
  assemblies).
- Places picked one by one. Elements copied by hand are plain parts, following nothing.
