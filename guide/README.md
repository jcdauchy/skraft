# The user guide

How to use Skraft, for its users — not how it is built (that is [docs/](../docs/README.md)).
Read here, or on the web: [try.skraft.app/guide](https://try.skraft.app/guide/).
French is the reference (`fr/`); the other languages are translated from it, segment by
segment, with `/translate-guide <language>` (`en/`). How the guide is checked and its images
made: [docs/guide.md](../docs/guide.md).

```
guide/
  fr/<page>.md            a page, plain Markdown, readable as it is
  en/<page>.md            its translation, each segment under its French one's mark
  scenarios/<name>.json   what a page shows, played over the control protocol
  images/<lang>/<shot>.png  the images, made from the scenarios, never by hand
  undocumented.txt        the commands still waiting for their page
```

## Writing a page

- **File names in English**, whatever the language of the text: a page (`fr/box.md`, the same
  name in every language), a scenario (`scenarios/shelf.json`), a shot (`shelf-01-cuboid-tool`).
- **For anyone**: no prior 3D software assumed, no words of the code (no « B-rep », no
  « record »). Say what the user does and what it gives them.
- **The interface's words, exactly**: a button, tool, option or field is named as the app
  shows it, between « », taken from `locales/fr.yml`; a test checks each one. « » are for
  the interface's words only: other quotes are "…".
- **Every image comes from a scenario**: a `shot` step names it; the page shows it as
  `![…](../images/fr/<shot>.png)`. A test checks every image is a shot, made, and every shot
  shown.
- **What the page tells the user to do is a scenario**: the same clicks, the same values, so
  that `cargo test --workspace` fails when the page no longer holds.

## A feature brings its page

Every command (a tool, an action, a panel, a view) is quoted by its label between « » in a
page, or listed in `undocumented.txt` — a list that only goes down. A new command fails the
tests until a page quotes it: write its page, with its scenario and images, in its branch.

## Writing a scenario

A JSON file of `scenarios/`, played from an empty document:

```json
{
  "summary": "What it makes, in a sentence (English).",
  "steps": [
    { "note": "Why this step.",
      "call": "tool.input", "params": { "inputs": [{ "tool": "cuboid" }, { "click": { "at": [0, 0, 0] } }] },
      "expect": { "/tool": "cuboid" } },
    { "call": "app.wait", "params": { "idle": true } },
    { "shot": "cuboid-01-made" }
  ]
}
```

- `call` + `params`: a method of the [control protocol](../docs/control-protocol.md), one
  an editor answers alone (`tool.*`, `model.*`, `view.*`, `context.*`, `components.*`) or
  `app.wait`, `app.state` (the editor's part of it: tool, selection, level open).
- `expect`: JSON pointers into the answer and their values; numbers to 1e-6 near, objects by
  the keys given, `null` also for a value not there (an empty list is left out).
- `shot`: an image of the view as it is, named `<scenario>-<nn>-<what>` (lowercase, digits, -),
  unique across the guide. With `around`, a part of the window instead — where to click:
  `around` the handles framed (a ribbon group: its `ribbon_label:…` and one of its buttons;
  `window`: all of it), `mark` the handles ringed, `number` the handles numbered. The handles:
  `ui.handles` of a running app ([docs/guide.md](../docs/guide.md#interface-images)).
  `pointer: true`: an image of the view with the pointer left where the last input put it, for
  what follows it (a line being drawn, a tool's hover); else it is moved off.
  `around: "view"`: the 3D view's free part as on screen, with what is drawn over the scene —
  grips, markers, labels, a part moved being previewed —, which the image of the view leaves out.
- `window: true` on a call: played against the app only, left out by the headless tests —
  for what only the window answers (`app.run`, `ui.click` on a handle) and the checks of what
  it did.
- `note`: free, for whoever reads the file.

Traps met so far:
- A click is aimed through the camera: a solid in front of the point takes it. Frame the view
  (`view.camera` `fit`) after drawing aside, and aim at points nothing hides.
- In an open part, `view.camera` is in the part's axes and its up is the part's blue axis:
  set the camera before opening it.
- A typed height with no gesture goes along the face's normal: `-60` pushes into the part.
  After a hover, it keeps the cursor's way: hovered into the part, `60` goes on in.
- Wait for the kernel (`app.wait` `idle`) before Esc: Esc gives up a part still computed.
- In the app, the kernel computes in the background: wait for it between two parts made (one
  `tool.input` each, then `app.wait`), or the second is lost. Headless, it computes at once.
- Frame the work area (`view.camera` `eye`, `target`) before drawing: in the start camera,
  corners a few centimetres apart are a few pixels apart, and the inferences merge them.
- An image of a change of size: one fixed camera before and after; zoom extents on each
  would make them look alike.
- Debug a scenario in the app: `scripts/guide-shots.sh <scenario> --show`.
- Check what does not change with the language: ids and signs, not names (`Groupe#1` is
  `Group#1` in English).
- A button with an icon only (`+`) has no label to quote: write it as code.

Play them: `cargo run --bin skraft-guide -- check [scenario…]` (the tests do the same); see
each call's answer while writing one: `cargo run --bin skraft-guide -- show <scenario>`. Make
their images again: `scripts/guide-shots.sh [scenario…]` (launches the app, French, light
theme, your preferences untouched); commit them with the page.

## Translating

Change the French only: the translations catch up before a version's tag, when
`/translate-guide en` translates what changed since (the tests hold them then only,
`scripts/check.sh --release`). Never edit a translation's `<!-- src: … -->` marks by hand.

## Pages

In parts, the ribbon's: the workspaces, then a tab and its group. A part's heading gives its
words in French, then the catalog keys they come from (`·`, keys joined by `›`): the site shows
each language's words, in its contents and in the menu beside each page. A test checks every
page is in a part and every heading's French is its keys'.

### Premiers pas · `guide_site.part.start`

- [Installer Skraft](fr/install.md) · [Installing Skraft](en/install.md)
- [L'écran de Skraft](fr/screen.md) · [The Skraft window](en/screen.md)
- [La palette de commandes](fr/palette.md) · [The command palette](en/palette.md)
- [Taper des valeurs](fr/values.md) · [Typing values](en/values.md)
- [Le principe de modélisation](fr/modelling.md) · [How Skraft models](en/modelling.md)
- [Fichiers et documents](fr/files.md) · [Files and documents](en/files.md)

### Modélisation · `ribbon.workspace.modelling`

#### Sélection · `ribbon.group.selection`

- [Sélectionner](fr/select.md) · [Select](en/select.md)
- [Effacer](fr/erase.md) · [Erase](en/erase.md)

#### Construire › Dessiner · `ribbon.tab.build` › `ribbon.group.draw`

- [Cuboïde](fr/cuboid.md) · [Cuboid](en/cuboid.md)
- [Cylindre](fr/cylinder.md) · [Cylinder](en/cylinder.md)
- [Prisme](fr/prism.md) · [Prism](en/prism.md)
- [Tournage](fr/turn.md) · [Lathe](en/turn.md)
- [Modifier un profil](fr/profile.md) · [Editing a profile](en/profile.md)

#### Construire › Manipuler · `ribbon.tab.build` › `ribbon.group.handle`

- [Déplacer](fr/move.md) · [Move](en/move.md)
- [Faire pivoter](fr/rotate.md) · [Rotate](en/rotate.md)
- [Retourner](fr/flip.md) · [Flip](en/flip.md)
- [Copier en ligne](fr/copy-line.md) · [Copy Along Line](en/copy-line.md)
- [Copier en grille](fr/copy-grid.md) · [Copy on Grid](en/copy-grid.md)
- [Répartir](fr/distribute.md) · [Distribute](en/distribute.md)

#### Construire › Remodeler · `ribbon.tab.build` › `ribbon.group.reshape`

- [Étirer](fr/stretch.md) · [Stretch](en/stretch.md)
- [Réorienter](fr/reorient.md) · [Reorient](en/reorient.md)
- [Trancher](fr/slice.md) · [Slice](en/slice.md)
- [Rogner](fr/trim.md) · [Trim](en/trim.md)
- [Panneauter](fr/paneling.md) · [Paneling](en/paneling.md)
- [Arrondir](fr/round.md) · [Round](en/round.md)
- [Chanfreiner](fr/chamfer.md) · [Chamfer](en/chamfer.md)
- [Effiler](fr/taper.md) · [Taper](en/taper.md)
- [Unir](fr/union.md) · [Unite](en/union.md)
- [Soustraire](fr/difference.md) · [Subtract](en/difference.md)
- [Intersecter](fr/intersection.md) · [Intersect](en/intersection.md)

#### Construire › Apparence · `ribbon.tab.build` › `ribbon.group.appearance`

- [Les matières](fr/materials.md) · [Materials](en/materials.md)
- [Peindre](fr/paint.md) · [Paint](en/paint.md)
- [Prélever](fr/sample.md) · [Sample Paint](en/sample.md)

#### Composer · `ribbon.tab.compose`

- [Grouper les corps](fr/bodies.md) · [Grouping bodies](en/bodies.md)
- [La bibliothèque](fr/library.md) · [The library](en/library.md)
- [Empreindre](fr/imprint.md) · [Imprint](en/imprint.md)
- [Tenon et mortaise](fr/tenon-mortise.md)
- [Faux tenons](fr/loose-tenons.md)
- [Rainure et languette](fr/tongue-groove.md)
- [Cheviller](fr/peg.md)

#### Inspecter · `ribbon.tab.inspect`

- [Mesurer](fr/measure.md) · [Measure](en/measure.md)
- [Plan de coupe](fr/section.md) · [Section Plane](en/section.md)
- [Capturer](fr/capture.md) · [Capture](en/capture.md)

### Liste des pièces · `ribbon.workspace.parts`

- [La liste des pièces](fr/parts.md) · [The parts list](en/parts.md)

### Mise en plan · `ribbon.workspace.drawing`

- [La mise en plan](fr/drawing.md) · [Drawing](en/drawing.md)
- [Coter et annoter une feuille](fr/annotate.md) · [Dimensioning and annotating a sheet](en/annotate.md)

### Dans tous les espaces de travail · `guide_site.part.everywhere`

- [La vue](fr/view.md) · [The view](en/view.md)
- [Éditer](fr/editing.md) · [Editing](en/editing.md)
- [Pour aller plus loin](fr/advanced.md) · [Going further](en/advanced.md)
- [Connecter un assistant d'IA](fr/ai-assistant.md) · [Connecting an AI assistant](en/ai-assistant.md)
