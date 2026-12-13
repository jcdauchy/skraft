# The parts list is filtered by a search, its letters the whole model's

- Status: accepted (2026-12-13; built)
- Design: [Parts list](../ui/parts-list.md#filtering)
- Follows [0069](0069-resource-editors-in-modal-boxes.md) (the 3D selection filters the list)
  and [0081](0081-parts-list-sort-strategy.md) (the letters follow the sort strategy)

## Context

The list showed the selection's parts when the 3D view held some, its letters then given again
to those rows alone: a part B in the whole list could be A in a selection's, and on its cutting
diagram. OpenCutList filters its cut list too (by tags, edges, materials); the app has no tags
nor edges yet, but parts have names and materials, and a long list needs finding a part in it.

## Decision

- **A search field over the list** (`kit::search::field`, the navigator's): the parts whose name
  or material's name holds each word typed, case and accents ignored (`search::Matcher::words`).
  A group none of whose parts is left goes.
- **It drives everything, as the selection does**: the summary, the totals, the print and the
  cutting diagrams see the parts left. With a selection too, both apply. A line above the list
  says what filters it.
- **For the session**, per document (`PartsListState::filter`), never in the file: a document
  opened filtered without knowing it would lie about its parts.
- **A filter is a structure** (`Filter`), the text one of its criteria: edges, badges and
  attributes join it with their features, without another mechanism.
- **The letters are the whole model's**: given by the sort strategy over every part, then kept
  whatever the selection or the search leaves; a part keeps its letter on every list and
  diagram. Not searched by: a letter alone would also find every name holding it.

## Alternatives considered

- **Letters given again to the parts left** (as the selection did): A B C in every list, but a
  part's letter changing with what is selected; a selection's diagram then disagreeing with the
  whole list printed.
- **The filter kept with the file**: found again at the next opening, but unnoticed, a list
  silently short.
- **Filtering the rows shown only**, the totals and diagrams the whole model's: a list saying
  one thing and its totals another.
