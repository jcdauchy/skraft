---
status: built (« Trancher », « Panneauter »)
code: [crates/model/src/generators/, crates/kernel/src/slab.rs, crates/kernel/src/paneling/engine.rs, crates/model/src/ops/solver.rs, crates/tools/src/editor/node_menu.rs, crates/tools/src/tools/generator.rs, crates/tools/src/scene.rs]
---

# Generators

A **generator** makes several parts from one shape, and keeps what it made them from and how:
its **source** and its **parameters**. Changing either remakes the parts, which keep what is
their own (machinings, rounds, names). « Trancher » is the first kind
([Slice](../tools/slice.md)), « Panneauter » the next ([Paneling](../tools/paneling.md)); the
frame is the generators', any kind of them, a kind bringing only its parameters, the keys of
the parts it makes, how it computes one, its tool and its texts. Why, and what it must carry
next (OpenCutList's SmartBuild, SmartJoin):
[0078](../decisions/0078-generators-parts-made-from-a-source.md).

## The model

```
Document  { components, …, generators: Vec<Generator> }
Generator { id, name, named, source: Arc<Part>, kind: GeneratorKind, outputs: Vec<GeneratorOutput> }
  kind = Slice    { frame, cuts: Vec<Bound>, dropped: Vec<u32>, reuse }
       | Paneling { faces: Vec<FaceTag>, thickness, outward, joint, joints, reuse, mirrored }
GeneratorOutput { key: OutputKey, part, def, placement }
  key = Rank(u32) | Face(FaceTag)
Occurrence { …, key: Option<OutputKey> }
```

- **The parts made carry it together**: no module holds a generator; it lies in the document,
  lives while one of the parts it made does, and goes with the last (`settle_generated`, an
  output chained to a generator gone going too). The module its gesture made is a plain one,
  ungrouped or made unique without touching it.
- **The source is the generator's own**: the content of the part it was made from — its body
  definitions and bodies, the whole tree with its machinings and nodes —, no part of the model.
  It is in no parts list, cutting diagram or export, has no occurrence to hide or purge: it lives
  and goes with its generator. `name` and `named` are the part's it consumed.
- **Each output is an ordinary part** whose root holds a positive **generated body**
  (`BodySource::Generated`, its definition `def`): its solid the cache of what the generator
  computes for its `key`. Above it, the part keeps a tree of its own; the generated body is its
  past, the generator that body's.
- **Keys are stable**: Slice's are the ranks of its slabs in its cuts, not their positions — a
  slab `dropped` has no output (« Rogner », one side kept); Paneling's the names of the source's
  faces it lines.
- **Several keys may share a part** (equal panels, equal slabs): one part, one generated body
  definition, each key its `placement` — where the part's axes lie in the source's for it. An
  occurrence of a part made for several keys says the one it places (`Occurrence::key`; none:
  the part's first).
- **Chained**: an output's `part` may be another generator's id — the part made was consumed by
  that generator and now lies in its source (a top sliced, a slat sliced again). The module that
  generator's gesture made stands where the part made was: for the first generator it stands
  for that key (`Document::standing_for`), so a module whose every part was consumed so still
  belongs to its generator (`Document::module_generator`) — opened on one of those modules, the
  source standing in the stead of all it holds (`Scene::replaced`, the others hidden with what
  they hold, `show_generator_source`); its source entered two sources deep
  (`Editor::source_entry_at`, [Reaching the source](#reaching-the-source)).

`GeneratorKind` (`keys`, `check`, `twin_key`, `module_name`) and its update
(`update_slice`, `update_paneling`) are all a kind adds; the rest is shared. Its update computes
each key's solid, the axes a part of its own gets for it and the earlier keys it may equal
(`KeyMade`); what becomes of the key's part — its own, shared with an earlier key's, split from
it, chained — is `Document::settle_key`'s, the same for every kind.

## Making and changing them

- **`Operation::Generate { targets: Vec<(EntityPath, GeneratorKind)>, scope }`** makes a
  generator on each part a path leads to — one for the occurrences of a part made alike, its
  twins ([Twins](twins.md)), the parts taken but not changed (`kept`) keeping their shape. The part is **consumed**: its content becomes the
  source, and a module **named after the kind**, automatic and numbered (« Tranchage#1 »), takes
  its place — that occurrence (`Scope::This`) or all of them (`Scope::All`) —, holding the parts
  made, numbered after the source (« Plateau#1 », « Plateau#2 », automatic when its name is).
  The part goes when no occurrence is left. The parts made take its material, finish and
  properties.
- **A generator making one part makes it in the part itself** (`generate_in_place`;
  « Rogner »): no module, nothing replaced; the part keeps its id, name, occurrences, material
  and finish, its content becoming the source, its root the generated body. With `Scope::This`
  a part placed elsewhere too is copied for that occurrence first (`separate`).
- **`Operation::SetGenerator { generator, kind }`** changes one, of its own kind: an
  output whose key stays keeps its part (its machinings, rounds, name) — and a generator
  making one part before and after keeps it whatever its key (« Rogner », the other side
  kept) —, a new key makes a part
  placed beside the first part made, at each of its occurrences (`placements_of`, OpenCutList
  laying its pieces beside the part), a key gone takes its part out of the modules placing it.
- **`Operation::Detach`** (« Détacher », the part made's right-click menu): the generated body
  becomes a plain body, its link gone — OpenCutList's one-shot result.
- **A part made made unique** (« Rendre unique ») is separated, not detached, when it is shared
  by several keys and no other occurrence stands for the key its occurrence does: the copy takes
  that key, still made (`made_unique`), as a panel no longer equal gets a part of its own. Else
  — a key is one part — the copy is detached. So does every gesture under « Celui-ci » that
  copies a part made (`separate`: painting, adding a body, a round…).
- **A module made unique** places the same parts made: they share their generator. Parts made
  pasted keep their shape, not their generator. A file read checks the generators (an output
  at least, each made or chained, the source sound, keys within the kind, ids apart from the
  components': `FileError::BadGenerator`).

## Recomputing

`Document::update_generators`, in the operation's job (one step of undo): the generators whose
source changed, in dependency order (an output that is another generator's source before it),
each output's solid computed (`GeneratorKind::solid`) and given to its generated body
(`renew`), which recomputes the compositions and nodes holding it, innermost first.

- **Paneling's panels are made together** (`Document::update_paneling`): they depend on one
  another (their order, their joints). Each key is a kernel task (`Task::Panel`,
  `crates/kernel/src/paneling/`) computing the whole paneling and building its key's panel in
  its own axes, telling where they lie in the source (`PanelMade::frame`) and which of its
  candidates it is equal to. A key new (not in the generator before) and asked to share
  (`reuse`) has the earlier keys as candidates and, equal to one, shares its part — its own,
  plain and new, gone; a key sharing a part has its first as its candidate and, no longer
  equal, gets a part of its own (`split_part`): the part it would get is computed in both passes
  of the operation (`member_part`), so they record the same tasks, and kept in the second only.
  A face gone gives an empty panel.
- **Each key's placement changed moves the occurrences standing for it** (`move_made`): by the
  old placement undone and the new one — for a key chained (its part consumed by another
  generator), the occurrences of the modules placing that generator's parts
  (`modules_of_generator`): a panel panelled again moves its panels with it. A key chained and
  shared with an earlier one (equal panels, one part, panelled again) gets a copy of the
  generator chained to it (`split_chained`: its parts and the modules standing for that key
  copied), its source this key's panel: tried in both passes of the operation, which record the
  same tasks, and undone once all is made when the second pass finds it equal after all
  (`TriedSplit`, `undo_split`) — the copy's parts computed for nothing then; a stretch
  reaching a part made reaches its source in the
  source's axes (its own undone by its placement).
- **Slice's slab** is a kernel task (`Task::Slab`, `crates/kernel/src/slab.rs`): what of the
  source lies between two bounds along its frame's Z, each `Bound::Open`, `At(z)` or
  `Extent { fraction, offset }` — a share of the source's extent the kernel reads itself, so a
  spreading over one part follows it when stretched. The slabs are made in order
  (`Document::update_slice`); with `reuse`, as Paneling's: when the slicing is made or changed, a
  slab whose part is untouched and its own alone shares the part of an earlier one equal to it
  (`Task::Congruent`, `Solid::congruent_to`, `crates/kernel/src/congruent.rs`: a proper motion
  only), untouched and alike (`untouched`, `alike`), its part gone; a slab sharing a part,
  no longer equal, gets one of its own (`split_part`).
- **Equal parts** (« Réutiliser les pièces », `crates/kernel/src/congruent.rs`): a part laid on
  another, its points one to one (`superposes`), the motion kept OpenCutList's (`Best`: a kind's
  own preference, then the nearest a translation). What is compared is each kind's: a slab, an
  exact solid, by its vertices, edges (circles by centre and radius), faces' kinds and volume, to
  1e-5 mm, never mirrored (OCL's slice); a panel before it is built, by its polyhedron and points
  of its arcs, to the paneling's 0.01 mm, mirrored when « Pose en miroir » asks, its front face
  kept outside first. *Why*: a panel's exact solid costs up to hundreds of milliseconds along an
  arc, its polyhedron a millisecond, and only the key's panel is built.
- **The parts made are numbered again** (`renumber_made`, OpenCutList's `_name_pieces`) in the
  order of their keys, from the first number free for all — the part consumed no longer holding
  one —, a part renamed keeping its name: when the generator is made or changed, or a key split
  from a shared part, whatever its kind. A generator making one part (« Rogner ») leaves its name.
- **The faces are named**: the slab is a named recipe, the source's faces keeping their names
  under `SLAB_SOURCE`, its two cuts the caps of a box under `SLAB_CUT`. The generated body keeps
  that face map (`kept_faces`), so a round, a chamfer or a taper over it finds its edges again
  when the source changes. The source's faces are always named as a part of several bodies
  names them, under each body's id (`SlabNames`): `Leaf` for one leaf, named by the kernel on
  the solid itself — never a generated body, whose names are its generator's (a panel panelled
  again, a slab sliced again); `EarlierBody` for such a body remade in the same job, named by
  the map its task gives under its id; `Earlier` for a source computed in the same job, named
  by the map its recipe gives; else `Given`. Whether a slab is named never hangs on a solid's content, which
  differs between an operation's two passes ([The kernel](kernel.md)).
- **What was previewed is taken as it is**: a slab the tool previewed is remembered
  (`remember_slab`, keyed by the source, the frame, the bounds and the names) and reused by the
  operation, whose second pass takes what its first did (`Previewed`, handed from
  `Document::prepare` to `Document::commit`): what is remembered or forgotten between them —
  another document's preview — changes nothing. So is a panel previewed along an arc
  (`remember_panel`, keyed by the source, the names and its task but its candidates): which
  candidate it equals depends on the operation, so a panel with candidates still asks that of
  the kernel (`Task::PanelMade`, the paneling computed, the panel not built). The key's
  fingerprint reads the source's counts and vertices only: an entry keeps its source, and is
  taken only for an equal record (`same_source`) — a source of the same vertices but other
  curves (a bulge turned over keeps its ends) is another.

## The parts made

- **Their generated body follows**: drawn with its edges dashed, as a linked body; never moved,
  stretched, its sign changed, deleted (`Refusal::GeneratedBody`) nor taken out of its part.
  The modifiers — rounds, chamfers, tapers — take it as any body (`editable_by_nodes`), on the
  names its generator gives its faces.
- **Its name**: what its generator makes there (`GeneratorKind::body_name`) — « Tranche »,
  « Fragment » for a slicing with a side dropped (« Rogner »), « Panneau » —, automatic and not
  numbered, one to a part; the user may give it another. Settled by the document, which knows
  the generators (`Document::settle_generated_names`), not by its part
  ([Automatic names](bodies.md#automatic-names)): a slicing that drops a side or no longer
  does renames it. *Why*: the body is not the source, which lies under it in the navigator,
  named as the part consumed was; it is the share of it that part got.
- **Stretched, they stretch their source**: a stretch reaching parts made leaves them where they
  are (`make_occurrences` passes them by) and stretches each generator's source once, by the
  stretch the first of its parts reached sees (`parts_made_reached`, `stretch_sources`); the
  parts follow, as the generator's planes decide. That stretch is the one the walk hands down
  (`make_occurrences`): none within a module moved whole — it carries its parts, their source
  unchanged —, relative to its origin's move within one stretched. A module standing for a
  part made consumed by another generator (generators chained) counts as that part: passed
  by, never moved, only the outermost source stretched — its generator makes the generated
  body of the next source again, which carries that module where it goes. *Why*: stretching
  the inner source, a generated body, or moving the module would move its panels twice.
- **Stretched alone, they get a generator of their own**: under « Celle-ci » (`Scope::This`), a
  generator reached whose parts are placed elsewhere too — a module copied, made its own by the
  stretch — is copied first (`own_generators`, `copy_generator`), the occurrences reached
  placing the copy's parts (a module on the way still shared copied onto them,
  `copy_module_onto`): its source stretched, the other copies keep theirs. *Why*: the module
  made its own would else still share its panels' source, and the other copies follow.
- **Its preview shows the source stretched**: in wireframe where it lies, once per generator
  reached (`Document::sources_stretched`, the editor's `stretched_sources`), all the parts it
  made beside those reached hidden (`Preview::hides_deep`), since they all follow: neither
  drawn nor marked (the selection's mark would draw them as they were). They come
  back once the kernel has made them again, the preview held until then: never their old size
  in between.

## Reaching the source

An operation on bodies reaches the source through a part made: the path enters the part made,
then its generated body, as it enters a composition (`EntityPath::composition`).
`Document::source_through` walks that chain — under nodes too — to the generated body, and
`apply_in_source` applies the operation to the source standing as a part of its own, then gives
it back and remakes the parts; `resolve_container` gives the source at the part made's place.
« Éditer la pièce source » opens it so: every tool of bodies works there (a machining, a stretch, its
profile, rounds), the selection kept on the source's bodies. Open so, the parts made in that
module are hidden — the one it was opened through (its shape), the others too (the editor's
`source_siblings`, in the preview's `hides`): neither drawn, picked nor inferred on, whatever
« Masquer le reste du modèle » says. *Why*: together they fill the source's volume, faded over
the bodies being edited, and tell nothing the source does not; as the generator open and a
stretch reaching them hide them.

**Sources within sources** (generators chained: a panel panelled again): the path goes on, a
generated body in a source entering that one's generator's source, and so on
(`Document::sources_through`, the outermost first). Each level's generator is the one whose
output's part is what holds the body — the part, or the generator whose source it is — and its
source lies where the part made stands for its key: a part's own placement undone at the first
level, then the placement of the key the occurrence on the way standing for it stands for (the
module where its part made was, `key_on_path`). `resolve_container` gives the deepest source;
`apply_in_source` goes one level at a time, the source standing in the part's stead noted
(`Document::standing`, while the operation runs) so the next level finds its generator. Open so,
the parts hidden are those of the deepest generator and of the generators chained to it, in the
module holding the occurrence that stands for it.

## In the editor

- **Its tools take whole parts** (`ToolKind::whole_parts`: « Trancher », « Rogner »,
  « Panneauter »): not offered in a part open, where tools take bodies — the command greyed,
  the tool on giving way to Select when a part opens. *Why*: a generator consumes a part whole;
  its scope there would also stand beside the part open's own.
- **The menu**: a double-click on a part made opens it as any part; in it, a double-click on
  its generated body opens a menu as a body node's (`NodeMenu::generated`): « Modifier le
  tranchage » (its kind's words) and « Éditer la pièce source <its name> » — the name said only
  when the user gave it.
- **The object's menu** (a right click, on a navigator row or in the view,
  [Object menu](../tools/interaction.md#object-menu)) has the same two entries on a part made, wherever
  it lies (`Editor::edit_generator_at`, `Editor::edit_node_at`): its context edited, any part,
  node or generator open left. On a module whose parts one generator made all (the module
  « Trancher » made, `Editor::generator_at`), « Modifier le tranchage » alone, open on its first
  part; on a generated body, both, its own generator opened even deep in another's source
  (`Editor::edit_generator_for`); a node's two ways in likewise (« Modifier l'arrondi »,
  « Éditer le corps »). *Why*: the double-click needs the part made drawn — one whose key the
  source can no longer make (a panel whose face is gone) is empty in the view, its row the only
  way to its generator.
- **The generator open** (`GeneratorEdit`, `Editor::edit_generator`): a state of the editor,
  not of a tool, as a node open. Only its kind's tool works in it, at its last step (Slice: its
  planes); its source shown, the parts it made hidden, the rest of the model faded, the grey box
  around the source. Changes are **pending**: a click off the grey box or Enter applies them in
  one step (`SetGenerator`) and leaves it; Esc, at the tool's first step, or another tool gives
  them up. So does an undo, and only that, while changes are pending (`generator_pending`, the
  history untouched, its tool started again on it): a second undo undoes the last step. An undo
  or a redo of a step (`Editor::settle_generator_edit`) gives up changes pending too, the
  generator staying open while the part made it was opened on still stands for it, its source
  where that part is now; else it is left.
- **The source stands in the stead of the part made** it was opened on, at the same path
  (`Scene::stand_in_at`, its solid under `SOURCE_KEY`): drawn, picked and inferred on; that part
  is left out wherever it is looked up by path (`Scene::replaced`: shown, inferred on, its mesh,
  its bounds), and the tools' shared box measures the stand-in (`Cx::placed_shape`), whatever
  the tool.
- **Left validated**, what its tool shows it will make (`Preview::outcome`: the shapes it
  previews, what it shows and hides, not its gestures) and the stand-in are held until the
  kernel has made the parts (`held_generator`): the old parts are never shown meanwhile.

## In the navigator

- **The generator is the past of the parts it made**: the row of a part's generated body is
  its generator — its kind's tool's icon, its name —, unfolded to the source's tree (its bodies,
  machinings, nodes). A click on one of the source's bodies opens the source with it selected.
  The generator has no row of its own: deeper in the tree is earlier in the history.
- **A part made** has its generator's mark among its info marks, in the info ink
  ([The navigator](../ui/interface.md#navigator)); its tip says what it is, its generated body's
  name, and names the source when the user named it (« Panneau de « Caisson », qui suit sa pièce
  source… »), else not.

Not yet: new keys told rather than made when a source changes; what
becomes of the links imprinting the part consumed or imprinted in it; whether the parts made
keep following the source's material.
