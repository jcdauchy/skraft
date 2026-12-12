---
status: built (Stretch, « Trancher »)
code: [crates/model/src/twins.rs, crates/model/src/stretch.rs, crates/model/src/generators/]
---

# Twins

A gesture taking several occurrences of one component may change them alike or not. Those
changed alike are **twins**: they keep sharing one component after it, as they shared one
before. That is OpenCutList's rule, its stretch's (`ContainerDef#compute_md5`, one definition
per deformation) and its slice's (`_slice_parts`, its twin groups); Stretch and the generators
share it in Skraft (`Twins`, `crates/model/src/twins.rs`), each gesture bringing only what makes
two changes the same.

## The rule

Each change is named by a key holding the component; each reach of an occurrence counts it
once (through every occurrence above). Then, for each component:

- **The change most of its reaches take** (the first met on a tie) is made **in place**: the
  component itself changes, and wherever it is placed it shows it — under « all occurrences »,
  or when nothing else places it (counted over every path of the document).
- **Each other change goes to a copy**, one per change, which its twins share.
- **A component reached unchanged** — an occurrence Stretch only moves, a part « Trancher »
  takes but no plane crosses (`kept`) — keeps its shape: every change of it goes to a copy.
- **Under « only these »**, the modules on each path are made their own first (`separate`,
  OpenCutList's make unique); then a change goes to a copy whenever its component is placed
  elsewhere too.

## What makes two changes the same

- **Stretch**: what the stretch does to each piece of the component, along its axis turned the
  canonical way, a copy turned half round or mirrored stretched alike taking the same
  ([What a component becomes](../tools/stretch.md#what-a-component-becomes)).
- **A generator** (`GeneratorKind::twin_key`): its parameters in the part's axes. Slice's, its
  planes and the slabs kept, its normal turned the canonical way (its first component not
  negative), so a copy turned half round slicing the same plane is a twin; a spreading's shares,
  the part's own, whatever the frame's origin. To a millionth of a millimetre.

## What a generator's change is

`Operation::Generate` groups its targets by part and key; each group is one generator
([Generators](generators.md#making-and-changing-them)):

- **Several parts made** (« Trancher »): one module of the parts made, placed at each twin's
  occurrence — made in place, at every occurrence of the part left too, the part consumed —;
- **One part made** (« Rogner »): the part makes it itself, or the copy the twins share.

The copies are made before the change in place, from the part as it was. A part made copied
leaves its own generator: in the copy's source its generated body is frozen (`own_source`) —
unless it is shared by several keys and the twins alone stand for some (`keys_of_twins`): the
copy takes those keys along, still made by its generator, chained (one of two mirrored panels
sliced under « only these »), as « Rendre unique » separates a part made
([Generators](generators.md#making-and-changing-them)).
An occurrence reached through a module placed twice is one occurrence; reached with two
changes, the module gets one of its own for the second (OpenCutList's parting ancestors).

Not to be mistaken for equal slabs of one part sharing one part (« Réutiliser les pièces »,
[Slice](../tools/slice.md#equal-slabs)): twins are occurrences, equal slabs keys of one
generator.
