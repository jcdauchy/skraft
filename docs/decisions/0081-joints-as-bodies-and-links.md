# A joint is bodies and links, its settings kept on what it made

- Status: accepted (2026-12-12; built: « Tenon et mortaise »)
- Design: [Tenon and mortise](../tools/tenon-mortise.md)
- Builds on [0018](0018-part-bodies.md) (bodies) and [0055](0055-linked-bodies-through-imprints.md)
  (links)

## Context

Woodworking joints (tenon and mortise, dowels, loose tenons, dovetails) need a box of dimensions,
a way to change them afterwards, and the same reach from the control protocol. VMS_Up, the
SketchUp extension they are modelled on, cuts its faces and forgets what it made them from.

## Decision

1. **A joint adds no object to the document.** It is made of what the model has: positive
   bodies on one part, « Empreindre »'s linked machinings in the other.
2. **Its settings lie on the definitions of the bodies it made** (`BodyDef::tenon`), with the
   face they stand on in the body's axes. The same operation on a face that carries them
   replaces those bodies and sets the machining's clearance.
3. **One operation per joint kind** (`Operation::TenonMortise`), which finds the face itself
   from the two parts: the box and `joint.tenon_mortise` send the same two paths and settings.

4. **What has no link follows by its housings** (`BodyDef::follow`): for pegs and loose
   tenons one part leads; after each operation its housings' places move the elements and the
   other parts' housings that were in line.

## Alternatives

- **A joint object in the document**, as a generator ([0078](0078-generators-parts-made-from-a-source.md)):
  it would have to follow every edit of the two parts and be kept through copies, pastes and
  modules; links already do, for the half that needs following.
- **A batch of existing operations** (`AddBody`, then `Imprint`): nothing would keep the
  settings, and « Imprint »'s pairs come from a kernel probe before the operation.
