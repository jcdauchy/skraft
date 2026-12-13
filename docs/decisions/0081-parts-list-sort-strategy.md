# The parts list is sorted by a strategy kept with the file

- Status: accepted (2026-12-13; built)
- Design: [Parts list](../ui/parts-list.md#sorting)
- Follows [0064](0064-material-standards-and-parts-list-groups.md) (the groups) and
  [0066](0066-cutting-plans-in-the-parts-list.md) (the parts' letters)

## Context

The list sorted its groups in a fixed order (the materials by name then dimension, the bought
items, the parts without material) and its rows by one column, a header's click, for the
session. The parts' letters (A, B, C… on the list and the cutting diagrams) followed the
model's order, whatever the sort shown. OpenCutList sorts both by a strategy: an ordered list
of properties, each ascending or descending, set in its options, with presets, kept in the
model; its letters follow it.

## Decision

- **Two strategies, groups and parts** (`cutlist::PartsSort`): each an ordered list of keys,
  each ascending or descending. The groups' keys: the material's type, its name, the standard
  width, the standard thickness; the parts': thickness, length, width, quantity, name. Keys the
  app does not have yet (edges, badges, layers) come with their features. Equal on every key,
  the model's order stays (a stable sort). The parts without material, then the bought
  items, last, stay after the materials, whatever the strategy.
- **The letters follow the parts' strategy**, as OpenCutList's: a group's rows lettered in the
  strategy's order, the same on the list, its print and the cutting diagrams.
- **Kept per document, beside it** (`FileView::parts_sort`, the file's `view.json`), as the
  workspace shown (decision 0047): changing it neither modifies the document nor is undone. A
  document without one takes the user's defaults.
- **Set in a box with presets** (« Options » of the list, its « Tri » tab, an action box of
  decision 0067): each strategy a list of rows dragged by their grip into their order, each
  row its direction; « Préréglages » and « Mes valeurs par défaut » as the other boxes'.
- **The headers sort nothing**, as OpenCutList's: one order, the strategy's, on the list, its
  print and the diagrams' lists of parts, the letters in it.
- **Lengths compared as shown**: rounded to the document's last decimal, so that a thickness
  measured 18.0004 sorts as 18 and the next key decides.

## Alternatives considered

- **The strategy in the document** (its settings, through an operation): each change an undo
  step, and an undo bringing back an older sort with the shape it undid — a view's choice
  mixed into the model's history.
- **The strategy in the preferences only**: one order for every document, where OpenCutList
  keeps each model's.
- **A header's click sorting what is shown**, for the session: two orders at once, the one
  shown and the letters' (tried, 2026-12-13: the box's strategy then seemed not to follow the
  list).
- **A header's click changing the strategy**: one gesture for both, but the letters would move
  at each click, the cutting diagrams' with them.
- **The letters in the model's order** (as before): stable whatever the sort, but in an order
  nobody chose, far from OpenCutList's sheets, where A is the first part of the strategy.

## Consequences

- `cutlist::groups` keeps building the groups; the app sorts them by the strategy and letters
  their rows before showing, printing or cutting them.
