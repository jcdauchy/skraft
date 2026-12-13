---
status: built
code: [crates/model/src/joinery/groove.rs, crates/tools/src/tools/groove.rs, apps/skraft/src/workspaces/modelling/dialogs/groove.rs, crates/control/src/editor.rs]
---

# Tongue and groove

« Rainure et languette » (`tool.tongue_groove`, Composer › Assembler) joins two parts that
touch: what the VMS_Up extension's « Bouvetage » does, its behaviour rewritten.

- **Two steps**, A the grooved part then B the tongued one. The contact is the one
  [loose tenons](loose-tenons.md) find: its longer side carries the joint, the lesser is the
  thickness.
- **Four kinds** (`GrooveKind`): a rectangular **tongue**; a loose **spline**, both parts
  grooved; a sliding **dovetail** (widest at the bottom of the groove, flanks by an angle);
  **teeth** across the whole thickness (pitch, flat at the tip: sharp gives finger-joint
  teeth), which stand for VMS_Up's two cutter profiles.
- **The box** (`groove`, dictionary `groove`): kind, thickness (free or a third), centred or
  from the reference face, depth, shoulders for a stopped groove, clearances; the end view
  drawn to scale. « Retirer » on a joint there.

Parts that do not touch are refused, with how far apart they are
([loose tenons](loose-tenons.md#parts-that-do-not-touch)).

## What it makes

`Operation::Groove { groove, tongue, spec }`, one step:

- **Tongue, dovetail, teeth**: positive bodies on B, prisms of the outline along the joint
  between the shoulders; B then imprinted in A ([Links](../model/bodies.md#links)), the
  clearance on the cheeks, the gap at the bottom. The groove follows the tongue; every pair of
  copies placed as A and B are is linked.
- **Spline**: a negative body in each part and the spline, a part of its own made in the
  workshop, its stopped ends cut at 45° as VMS_Up's. It follows A as loose tenons do
  ([Following](loose-tenons.md#following)).
- **The settings** lie on those bodies (`BodyDef::groove`, `GrooveRecipe`: the spec, the pairs,
  the contact in the body's axes), so the joint is changed or taken away
  (`Operation::RemoveGroove`) through the same gesture, the contact measured again from the two
  parts' vertices in its plane.

MCP: `joint_groove`, `joint_groove_remove`.

## Not yet

- A groove or a rebate alone, on a face away from any second part.
- The exact profiles of given cutters.
