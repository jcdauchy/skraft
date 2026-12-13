---
status: built
code: [crates/render/src/lib.rs, crates/render/src/shader.wgsl, crates/tools/src/scene.rs, apps/skraft/src/workspaces/common/cards/navigator.rs, crates/model/src/io/assets.rs, crates/theme/src/lib.rs, apps/skraft/src/kit/style.rs, apps/skraft/src/workspaces/common/viewport.rs, crates/tools/src/section_cut.rs, crates/tools/src/tools/paint.rs, crates/tools/src/texture.rs, crates/tools/src/tools/sample.rs, crates/tools/src/editor/view.rs, crates/tools/src/tools/section.rs, crates/model/src/settings.rs]
---

# Rendering and look

How the app looks and how the model is shaded: the still image that costs no GPU work, the
colour tokens of the theme and the interface's palettes, the fonts, the materials and their
rendering, silhouettes, the section view with its caps, hatches and cut lines, and x-ray. How
the document becomes meshes and lines is in [Display](display.md).

Parts of the rendering are adapted from SolidCraft's, under the MIT license (the third-party
notices; questions / answers, 2026-11-10).

## Still image

`Renderer::render` computes a **fingerprint** of everything the picture depends on: `Frame`
(view, projection, background, style, batches, highlights, lines, grid, axes, pixel density,
section), the target size, and a generation counter bumped by every mesh upload and target
change. Same fingerprint as the last picture: nothing is encoded, the target keeps it, `render`
returns `false`. A still view costs no GPU work.

### Render statistics

*View › Statistiques de rendu* (command `view.render_stats`, a preference): a card in the view's
top right corner — frames painted over the last second (egui repaints on demand: a still view
paints none), the interval between the last two, the CPU time of the editor's view and of the
picture's preparation, whether the picture was redrawn, and `Renderer::stats` (draw calls,
triangles, instances, lines, boxes, bytes uploaded) with the meshes' GPU memory.

## Theme

- **`crates/theme`** (no egui, like `render`): named **tokens** in linear RGBA — default front
  and back faces, edge ink, highlights (selected, hover, picked, ghost, other occurrences, those of a target picked),
  fading outside the context, section cap shade, axes, selection rectangle, inference markers,
  tooltip. Two themes, **light** and **dark**; the app sets egui's theme from the user's
  `theme` preference (system by default, light, dark).
- `render` keeps no colour of its own: faces and ink come in `Frame::style`.
- **Marks** (`Mark`, the app's `mark_colors`): a highlight tints its part's faces and edges,
  drawn over it in the order given. A part hovered (in the view or the navigator) has only its
  faces tinted: its edge tint is transparent, and a highlight without one draws neither its
  edges nor its section cut lines again (`Highlight::edge_tint`), those under it keeping their
  colour. A part selected and hovered shows both: faces tinted, edges the selection's blue.
  *Why:* hovered edges drawn over the selection's hid it while the cursor stayed on it.

### View background

A token of each palette and mode (`UiTokens::view`, with `view_text` for the shown tab's text),
not a setting of the document (unlike SketchUp, whose style is saved in the model), and not
changeable. Light in the light mode; in the dark one a dark grey, a little lighter than the
panels (the translucent cards over it, [Application interface](../ui/interface.md#context-card),
stay apart from it).

What is drawn on the view takes the mode's **inks** (`Theme::inks`, `Inks::LIGHT` /
`Inks::dark()`): the tools' preview lines, the axes' red, green and blue, a line along no axis,
what a tool picked, the outline a tool edits (the selection's blue, `SELECTION`: the Profile
tool's) — deep in the light mode (the y axis's green and the picked orange deep ones:
a bright green or orange had a light view's luminance and faded into it), light in the dark
mode. The tools name them by the light mode's constants (`GUIDE_INK`, `AXIS_X`…, the `tools`
crate's `INK`, `RED`…); the app turns each into the mode's where it resolves a drawing's
colours (`Theme::ink`: a colour of one of those hues, of any opacity, becomes the mode's, its
opacity kept; the viewport's lines, grips and crosses). The guides, the context box, the grid
(`Theme::grid`, to `render::Style::grid`, mixed over the view a little, its tens more) and the
selection's and hover's edges have a dark mode's value of their own. The lengths keep their
light inks: they are written on a white label. The model keeps its colours in both modes — its
faces, and its edges black, read against the faces (on the dark view the faces show the shape,
the silhouettes against it no longer). A test holds the inks' contrast with the view of each
palette and mode, the edges' with the faces.

**Why:** with the light view kept in the dark mode, the translucent cards and the dark panels
sat on a bright ground. The tools' inks map by hue rather than each tool naming a token: their
colours go as plain RGBA through every drawing API (lengths, grips, previews) — one mapping
where they are drawn covers them all.

### Interface tokens and palettes

- **Interface tokens** (`UiTokens`): panel, header, field, border, text, dim text, hover,
  accent and soft accent, the accent on the drawing's paper (white in either mode: the palette's
  light accent), corner radii, spacing.
- **Palettes**: a `Palette` (user preference `palette`) gives the interface's colours, **each in
  a light and a dark variant**; the `theme` preference (system, light, dark) picks the variant,
  so the two settings are independent. Built in code, no theme files: *Navy* (navy-tinted
  greys, blue accent), *Warm* (warm greys, amber, the default), *Graphite* (cool, deeper
  greys, teal). A palette changes the interface only: the model's and the overlays' tokens stay
  the theme's. A test holds every variant to text ≥ 7:1 and dim text ≥ 3:1 on its grounds.
- `apps/skraft/src/kit/style.rs` turns a palette's tokens into egui's visuals and spacing for
  **both** egui styles (light and dark) when it is chosen (at start-up, then on a change); egui
  switches with its theme, nothing is restyled per frame. *Preferences › Interface* shows each
  palette as a card drawn in its colours (the variant shown now); a click applies it at once.

### Part colours

A part on the cutting diagrams, and its letter in the parts list's « N° » column, takes a colour of
its letter (`skraft_theme::part_colors`, [Parts list](../ui/parts-list.md#a-groups-cutting-diagram)):
the same letter the same colour in every group, as OpenCutList derives it from the number. Its
hue turns by the golden angle from one letter to the next (A a pale rose), so that neighbours
differ; its lightness and chroma are fixed per mode in OKLCH — a fill pale on the light ground
(L 0.89, C 0.05), muted on the dark one (L 0.40, C 0.05), an outline deeper or lighter —, for
an even softness, the letter in the text's ink read on any of them (a test holds it).

### Fonts

IBM Plex Sans (variable) and IBM Plex Mono (regular), SIL OFL (`apps/skraft/assets/fonts/`),
embedded in the binary (≈ 670 kB): Sans regular for text, semibold for headings, Mono for
monospace; each then the **key symbols**, and monospace last Plex Sans (Plex Mono has no
Greek). Plex has no macOS key symbols (⌘ ⌥ ⌃ ⌫ ⌦ ⏎ ⇥): a subset of DejaVu Sans (Bitstream Vera
licence, `assets/fonts/dejavu-sans/`, ≈ 18 kB), its arrows and technical symbols blocks only
(U+2190–21FF, U+2300–23FF), fills them in. The arrow keys are written ← ↑ → ↓ (Plex's), not
with egui's triangles (⏴), which no font here has.

No other font: eframe's `default_fonts` is off. Its Ubuntu Light and Hack (≈ 670 kB) drew none
of the app's texts, only characters Plex lacks in a typed or imported name (Latin Extended-B,
polytonic Greek, Armenian, Georgian, mathematical symbols), which now show as empty boxes, as
emoji already did. A test holds every family to every character of the catalog, of the
symbols the code writes, and of Greek.

## Palette and materials

- **Three families, a table each** (`Catalog`: `materials`, `coverings`, `finishes`, under
  the file's `catalog`), every item a `Material { name, color, props, spec }` (sRGB;
  properties: [Properties](../model/properties.md); ids unique across the tables) —
  [decision 0057](../decisions/0057-materials-on-the-definition-typed-sources.md). Its `spec`
  is what it is by family then by type
  ([decision 0064](../decisions/0064-material-standards-and-parts-list-groups.md)):
  `Spec::Material { texture, kind: MaterialSpec }`, `Spec::Covering { texture, kind:
  CoveringSpec }`, `Spec::Finish(FinishSpec)` — a texture ([Textures](#textures)) only on a
  material or a covering, each type with its own fields and no other:
  - **materials**, what a part is made of, counted and cut; their type is the form they are
    bought in: « Générique » (`Generic`, a new one's: listed, not cut from a stock), « Bois
    massif » (`Solid`: rough `thicknesses`, `allowances` in length, width and thickness,
    `directed`), « Panneau » (`Sheet`: `thicknesses`, `formats` length × width, `allowances`
    in length and width, `directed`), « Profilé » (`Profile`: `sections` width × thickness,
    `lengths`, an `allowance` in length);
  - **coverings**, what covers a face; their type: « Générique » (`Generic`, a new one's),
    « Placage » (`Veneer`: one `thickness`, `formats`, `allowances`, `directed`), « Chant »
    (`Edge`: one `thickness`, `widths`, `lengths`, `allowances`);
  - **finishes**, what colours a part or a face, never counted; the colours of imports are
    finishes. A **coat** (« Couche », `Coat`, a new one's) has a `blend` — « Couvrant »
    (`Cover`: laid over what is under, its `intensity` its opacity) or « Teintant » (`Tint`:
    multiplying it, its intensity its strength) — and an `intensity` (0 to 1); a **sequence**
    (« Séquence », `Sequence`) lays coats of the catalog, referred to, from the bottom up
    (`coats`; one level, a coat may come twice; `SetCoat`, `SetCoats`).
  Standards (mm) are kept sorted, each once; a standard is positive, an allowance not negative
  (`TypeSpec::normalized`, else `Refusal::BadMaterialSpec`). A type changes only within its
  family (`SetMaterialKind`): what means the same in both types is kept — thicknesses, formats,
  the direction, the allowances they share —, the rest dropped (`TypeSpec::converted`); an
  item never changes family, which the types themselves ensure. In the file, each table's item
  carries its type and fields beside its name (`{"name": …, "type": "sheet", "thicknesses":
  […]}`); one whose type is not its table's family's is refused. A material or a covering also
  has its **prices and densities** beside its type (`rates`: `Rated<Price>`, `Rated<Density>`,
  a default and values at its standards, in OpenCutList's units — per m³, ft³, board foot, m²,
  ft², m, ft, piece; a mass in kg or lb —, brought to a value per mm³ of stock by
  `Per::per_mm3`; `SetMaterialRates`), kept when its type changes; the document's currency
  is its settings' (`Settings::currency`, ISO 4217, « EUR » by default).
- **Where they go** (`Family`), on the part's definition, so every occurrence shows them; a
  module has none:

  | | Counted | Seen |
  |---|---|---|
  | Part | `Part.material` | `Part.finish` over its material |
  | Face | `Part.coverings` | `Part.faces` (its finish), else the part's, over its covering, else the part's material |

  What is seen is a pair, `Seen { under, over }` (`Part::shown`, `Part::faces_shown`,
  `PlacedPart::shown`); under nothing, the theme's default; back faces keep the back colour. An item laid in a slot of another family is
  refused (`Refusal::MaterialLayer`).
- **Operations**: `AddMaterial` (its type: its family; its type's values when given, the
  user's defaults, else empty), `EditMaterial` (name, colour; dragging a colour merges into one
  step), `SetMaterialNotes` (its optional description and URL), `SetMaterialKind`, `SetMaterialSpec` (a type's values; typing in a row merges into one
  step), `DeleteMaterial` (unpaints what used it), `PaintParts`, `PaintFaces` (each
  on a family's layer),
  `SetTexture`, `ImportMaterials`. None calls the kernel. A file painting with an unknown
  material is refused.
- **Rendering**: a **palette** (a storage buffer of linear RGBA), an entry per pair seen (the
  app's `Viewport::colours`): what is under's colour, its texture beside it, and the
  finish's coats composed into one map per channel, `x -> A·x + B` (`compose`: covering
  `(1 − t)·x + t·c`, tinting `x·((1 − t) + t·c)`), two `vec4` per entry in a third buffer
  (`Style::overlays`) that the shader applies over the colour or the texture: a sequence of any
  number of coats costs one; a finish has no texture, its colour alone. Each instance
  carries a palette index (what its part shows), each vertex the index of what its face shows
  (or none).
  Changing a material's colour rewrites only the palette; painting a part only the instances
  (rewritten each frame); painting a face re-uploads that one part's mesh. The app gives each material a
  palette slot for the session, never reused, so baked face indices stay valid. A highlight
  may stand for a single face (`Highlight::face`): only that face's triangles (each part keeps
  its faces' runs of triangles in the index buffer, `PartRange::faces`), without edges, its
  colour forced over the face's own paint (the instance's palette entry flagged `FORCED`).
- **Paint tool** (`tool.paint`, B, as SketchUp's paint bucket and OpenCutList's Smart Paint): a
  click lays the current item (none: it is taken off) where its family goes: a material on
  « la pièce » — the part clicked, every part below a module clicked, or the whole
  selection when it is in it —, a covering on « la face » clicked, on every occurrence of its
  part; a finish on either, as its option « Peindre » says (Tab turns it over), shown only
  then. « Aucune » takes off the family of the card's tab it was chosen in
  (`Editor::set_paint_family`). Under the « Parts » scope ([Selection](../tools/selection.md)), the part under
  the cursor at any depth, in its module (the parts selected when it is one of them), and
  the level chosen in the tree drop-up. Painting parts, a drag draws a rectangle: what it
  encloses (left to right) or touches (right to left) is painted when it is released (one
  step); Esc drops it. `Operation::PaintParts { targets, layer, material, scope }`, the targets
  by their paths from the root.
  - **Scope** (« Portée », painting parts; hidden for a part placed once, as the other tools'):
    « Tous les exemplaires ×n » paints the parts' definitions, so every copy; « Celui-ci »
    paints only the placements aimed at: a part some of whose placements are not painted gets
    a copy for those that are (`Document::paint_parts`) — an occurrence all of whose placements
    are painted is pointed at it where it stands, the modules on the way made their own only
    when their copies differ.
  - **Preview** (OCL's `_preview_instances`): what a click (or the rectangle) would paint is
    drawn in the colour it would take (`Preview::paint`, `Mark::Painted`: no tint, hovered
    edges): each part under the targets as it would then show — every copy of it shown under
    « Tous les exemplaires »; a material under a finish shows the finish —; a face
    alone, on every occurrence of its part, as it would show. Not in an open part.
  - The other modifier held (Command on macOS, Alt elsewhere) holds « Prélever » over it
    ([tool stack](../tools/interaction.md#tool-stack)).
- **« Prélever »** (`tool.sample`, SketchUp's Sample Paint, OCL's `ACTION_PICK`; ribbon
  « Apparence », no key): a click takes what is shown under the cursor — the face's
  finish, else its covering, else the part's finish, else its material, else none — as
  the paint tool's; its
  tooltip names that material, its cursor is OCL's `picker`. Chosen on its own, it then starts
  the paint tool with it; held over the paint tool, each click takes, until the key is released
  (or Esc).
- **Interface**: the **Matières** card ([Catalog cards](../ui/catalog.md#the-materials-card)):
  the materials as tiles or rows; one chosen is what the paint tool paints with and is edited
  in the entity info. A part's material and finish in its entity info (« Matériau »,
  « Finition »: every copy).
  The paint tool or « Prélever » started, whatever started it, shows the panel, unfolded (closed or folded,
  it would hide what the tool paints with); it stays so when the tool ends.

## Textures

A material or a covering may have a **texture**: an image laid on the faces at its real size.
A finish never does (`Refusal::FinishTexture`; a file's is dropped when it is read,
`Catalog::insert`): it only colours what is under,
[decision 0057](../decisions/0057-materials-on-the-definition-typed-sources.md).

- **Model**: `Material.texture: Option<Texture { image, size, rotation }>` — `image` the id of
  one of the document's images (`Document.assets: id → Asset { kind, bytes }`, a PNG or a
  JPEG as it came, its id 128 bits of the BLAKE3 hash of its bytes: the same image, stored
  once), `size` its real width (along the grain) and height in mm, `rotation` in its plane.
  `SetTexture { material, texture, image }` sets it, the image added first when given; the
  images no material uses are dropped (`Document::prune_assets`). Pastes and imports bring the
  images of their materials. **A colour or a texture, not both**: an image picked gives the
  material its mean colour (averaged in linear light on a 64 × 64 copy, `SetTexture`'s
  `color`; `skraft_tools::texture`, for the box and the control protocol's `materials.edit`), which shows until the image is loaded and wherever no image is drawn; it is not
  edited while the texture is there (`EditMaterial` keeps it; the entity info and the material
  box show it locked, « Couleur moyenne »). The texture removed, that colour stays and is edited again. Colour and image together
  are made with a finish over the material
  ([decision 0057](../decisions/0057-materials-on-the-definition-typed-sources.md)). A size
  or a rotation changed keeps the colour.
- **Mapping**: nothing per face nor per vertex — a **box projection in the part's axes**, in
  the shader (`textured`), an open part's bodies included (`Placement::texture`: they keep the
  texture the part shows): a face takes the image on the plane of the two axes it least faces,
  the image's width along the part's **length** (its red axis), across it on the end grain; at its real
  size, turned by its rotation, centred on the part's mesh. Back faces and section caps keep
  their colours.
- **Rendering**: the images decoded off the interface's thread and resized to
  `TEXTURE_SIZE`² (1024) texels (`images::Decoder`: two threads with `image` on desktop, the
  browser's decoders in `web/image-worker.js` on the web, the UI decoding one itself if the
  worker cannot), one layer each of a `texture_2d_array` (`Renderer::set_textures`, uploaded
  again when the images used change), every mip level made on the CPU once per image, one image
  per frame (`render::texture_levels`, means of four texels in linear light through tables). A
  material shows its colour until its image is ready. Each palette entry's texture beside
  its colour (`Style::textures`: layer, inverse size, rotation). The mip level comes from the
  size of a pixel on the face — its distance and slant, as the hatches' pitch — sampled with
  `textureSampleLevel`: no derivatives, which would need a uniform control flow after the
  section's `discard`.
- **Interface**: in the entity info of the material chosen, an « Aspect » row of two boxes side
  by side, each half the field, 64 points high whatever the panel's width (the rows below stay
  put), captioned under: its colour, then its texture. Without a texture, the colour box edits
  the colour and the texture box is a dashed frame, « Ajouter », picking an image (PNG or JPEG:
  600 mm wide, its height as the image's, or the size it had). With one, the texture box shows
  the image's middle filling it, turned as on the parts (a click changes it, the whole image
  under the pointer, a ✕ in its top corner removes it, its mean colour staying, a ↻ in its
  bottom corner turns it a quarter turn anticlockwise — the grain the other way, the only turns
  offered: a texture is turned to lay its grain, not to an angle; the « Matières » tiles show it
  turned too); the colour box shows that mean, locked
  (« Couleur moyenne », a padlock): the texture wins, and nothing is lost by a misplaced click —
  only the ✕ removes the image. An image can also be dropped on the window from the system:
  it goes to the texture box shown, the material box's when it is open, else the entity
  info's (`file::drop_texture`); while images hover, that box is lit in the accent, « Déposer
  l'image », and the box opens its « Apparence » page. **Why** anywhere on the window: winit
  0.30 gives no pointer position while files are dragged over, and only one texture box is
  ever the target. In the material box, under the image of an item that has a grain (« Sens du fil » on
  « Suit la longueur »), an arrow captioned « Sens du fil » points along the box's width: the parts' length, where the image's width goes, turned as
  shown — the grain an image has is laid along it with the ↻. Then the texture's width and height, typed as lengths (the
  image's own, which a turn does not swap). A finish has its « Couleur » box alone, the field's width. Thumbnails: 256 texels, decoded once per image and turned by moving their pixels, a texture per quarter turn shown (`materials::thumbnail`: then drawn as any image, its corners rounded), decoded
  off the interface's thread, two at a time (one per frame in the browser, without threads).

### Why

- **A box projection, not UVs**: the parts are solids from the kernel, whose meshes carry no
  coordinates for an image; a cut-list part's faces are planes along its axes, where a box
  projection in its axes is what a board shows, its grain along its length (as OpenCutList
  sets a part's grain along its length).
- **One layer size**: one array, one binding, every texture in one draw; the images keep their
  real size through `Texture::size`, not through their pixels.

## Silhouettes

**Geometric, in the shader**: when a mesh is uploaded, `render` collects every mesh edge shared
by two triangles (vertices welded by position) that is not a B-rep edge and whose normals
differ, with both normals. The edges' vertex shader draws it only where one triangle faces the
eye and the other does not: the outline of a curved surface (a cylinder's sides). Same wide
lines as edges ([Depth of lines](display.md#depth-of-lines)). Document setting
`display.silhouettes` (on by default).

## Section view

### Plane

**One plane** in the document settings: `display.section: Option<Section { origin, normal }>`
in world coordinates, and `display.section_active`. What lies on the side the normal points to
is cut away. Changing it is a `SetSettings` (undoable). The **cut** is made in the fragment
shader (faces, edges, silhouettes); the plane is passed in camera coordinates (computed in
`f64`). **Picking and inferences** ignore what is cut away.

### Caps

**Colour from the back faces, extent from a stencil.** Our parts are closed B-reps, so through
the cut only their back shows: a back-facing fragment, section on, is painted flat and darker
in its part's colour (a colour per part), at its **true depth** with the faces' usual bias
(edges keep winning). Then, while a section is on:

1. the faces left are drawn again without depth test nor colour, each fragment flipping the
   stencil's low bit — an odd count means the ray meets the plane inside a part;
2. where the bit is set, the **back faces are drawn again** (`fs_cap`, front faces discarded),
   at a depth brought just behind the plane — 1/64 of the way from the plane to the face, so
   their order is kept: the nearest back face, the cut part's, wins, and the cap gets its colour
   and hatch. That depth is written by the shader, then pushed back as the faces are, by its slope
   and a few depth steps ([Depth of lines](display.md#depth-of-lines)), so the cut lines draw
   whole over it.

Any front face behind the plane loses, even one lying on that back face: a part in contact (a
part standing on another), a pin in its hole — whose two meshes cross by their chords, so
the depth test between true depths would settle it facet by facet (stripes). What lies behind
the cap (the part's far edges) is hidden too. Where the count is even (the eye inside a part,
parts overlapping), the back faces keep their first, flat, unhatched colour. The depth buffer is
`Depth32FloatStencil8` when the device has it, else `Depth24PlusStencil8`.

**Why:** the stencil gives the cap its extent and the back faces its depth order, so a part in
contact or a pin in its hole cannot win over the cap, nor the kept parts behind the plane be
painted as caps.

Decision record: [Section caps from back faces and a stencil](../decisions/0034-section-caps-from-back-faces-and-stencil.md).

### Hatches

In the caps' fragment shader, the cap pixel's point on the plane (`on_plane`, along its ray) is
measured across one of **six directions** — lines at 45°, 135°, and about 27°, 63°, 117°,
153° — the part's definition chooses (a hash of its mesh's key, carried by its instances: one
part, one hatch, as on a drawing; two neighbours alike one time in six), so a part keeps its
hatch through a move and under a highlight. The directions are whole combinations of a basis
`u`, `v` of the plane (world Z × the normal, else world X): `u ± v`, `2u ± v`, `u ± 2v`; the
basis anchored at a point of the plane near the eye snapped to 4 m in it (`f32` precision; whole
combinations, so the pattern is unchanged), computed in `f64`.

- **Anchored on the plane** (they do not slide when orbiting or panning), their **pitch follows
  the zoom by powers of two**, **one per placement** (`hatch_pitch`, in the vertex shader): the
  one that puts 8 to 16 points between lines (`HATCH_SPACING`) where the placement's centre
  falls on the plane, its slant there counted. So a cap shows a pattern drawn on the plane,
  closing up with the perspective.
- Every other line comes or goes at once when the zoom crosses a level, no fading in (the user
  wants one ink for all the lines); where lines close up too much to be told apart (far off, at
  a slant), their mean tone instead.
- Antialiased from the pixel's footprint (derivatives of the plane point, taken before any
  branch), 1 point wide, in the edges' ink at `hatch_opacity` (theme) over the cap's colour,
  before the highlight's tint.

**Why** one pitch per placement: a pitch per pixel ends half the lines across a cap seen at a
slant, where the level changes.

### Cut lines

The outline of each cut, bold (`BOLD_WIDTH`) in the edges' ink, depth-tested as the tools'
lines (a bold line lifted towards the eye, [Depth of lines](display.md#depth-of-lines)). Cut on the CPU from the **display meshes**, so they meet the
caps exactly (`tools::section_cut`): each placement drawn opaque (not a ghost) whose part's
bounds straddle the plane has its triangles sliced by the plane taken into its definition's
axes (a vertex on the plane counts with the side kept, so an edge on the plane gives one
segment). Kept by (definition, mesh revision, plane in its axes) from one frame to the next
while used: a still plane costs nothing, a moving one (the Section plane tool) re-cuts only what
it crosses. In `View::section_cuts`, each with its placement's fading, or the mark of the
highlight drawn over it (its cut lines in the highlight's edge colour, after the others). The
app makes them lines. No setting: hatches and cut lines show with every section.

### Section plane tool

`tool.section`: click a face → the plane lies on it, normal outwards; move the cursor to sink it
along the normal, a second click (or a typed depth) places it. *View › Afficher la coupe*
(`view.section`) toggles it, *View › Supprimer la coupe* (`view.section_clear`) removes it.

## X-ray

A display mode (`Editor::xray`, command `view.xray`, a toggle of the view bar,
[View bar](../ui/view-bar.md)), the document's setting `display.xray`: every part is drawn as a
ghost (faces blended at `Style::ghost_opacity`, no depth written, so every edge is seen), its
highlights as a wash of the mark's tint over it (`Highlight::ghost`); a section cuts it without
caps. Inferences see through everything: `DisplayScene::see_through` (already true for an open
part's bodies shown as ghosts) holds for every piece, so a point behind a face is inferred on —
stacked points, the nearest to the eye. A click picks the nearest solid along the ray, as
without X-ray. A ghost's own opacity over the ghosts' rides with its placement
(`render::Placement::opacity`: a machining's).

Not yet: cycling through stacked solids on repeated clicks.

## A body hovered in the navigator

A body row of the navigator hovered while its part is closed — a body, a composition, a node
(rounds, chamfers, tapers), a body of a generator's source — draws what it computes in the view,
where it lies in its part (`Editor::set_navigator_body_hover`, `Editor::navigator_body_now`;
the path of what holds it, a composition or a source as `Document::resolve_container` gives it):

- **Its faces**, see-through over everything, the part around included: the batch drawn
  `render::Batch::over`, its faces as a ghost's (`fs_face_ghost`) with no depth test
  (`faces_over`), after the ghosts' faces and before the lines, which they would wash out. In
  the colour of what it is, the `Look` its part open would give it
  ([Opening a part](../model/opening-a-part.md)): a blank in its part's material, a machining
  red, an intersection blue-green, a failed one its own colour.
- **Its edges**, the B-rep edges of its mesh (`Snaps::edges`), in the hover's ink with the
  drawing tools' pen (`Pen::x_ray`): plain where seen, translucent dashes where hidden, lifted
  over the edges they lie on ([Depth of lines](display.md#depth-of-lines)). No silhouette: a
  cylinder shows its two circles, its faces its shape.
- **Its « Profil » row**: the profile's lines alone, as its part open draws them (`draw_profile`:
  an extrusion's bottom cap, a revolution's half profile and its axis), with the same pen.

Its solid is meshed under a key of its own (`HOVERED_BODY_KEY`, `DisplayScene::set_hovered_body`),
asked of the kernel when it has no mesh yet: a body not drawn before shows once meshed. Not
drawn while its part is hidden, unless the hidden are shown. With its part open, its bodies are
drawn already: a row hovered marks its body as the view's hover does.

*Why*: closed, a part shows its shape alone; a hole inside it, the result of a composition, the
body a node rounds could only be seen by opening it. The faces tell what the body is, the dashed
edges where it lies under the material.
