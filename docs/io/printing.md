---
status: built
code: [apps/skraft/src/system/print.rs, apps/skraft/src/kit/paper.rs, apps/skraft/src/workspaces/parts/diagram/print.rs, apps/skraft/src/workspaces/parts/table/print.rs, apps/skraft/src/workspaces/parts/table.rs, apps/skraft/src/workspaces/parts/diagram/draw.rs, apps/skraft/src/workspaces/parts/diagram.rs, apps/skraft/src/workspaces/parts/dialogs/print.rs, apps/skraft/src/app/dialogs.rs, apps/skraft/src/app/documents.rs, apps/skraft/src/workspaces/drawing/pdf.rs]
---

# Printing

What the app shows for paper — a drawing's presentation, a group's cutting diagram, the parts
list — is
**printed through a PDF**: the same file « Exporter en PDF » writes, handed to the system's
printing, whose dialog chooses the printer, the copies and the pages. Decision record:
[Printing through a PDF, on one canvas](../decisions/0080-printing-through-pdf-one-canvas.md).

## Printing a PDF

`system::print::print_pdf` takes the PDF's bytes and its file name:

- **macOS**: PDFKit's print operation (`PDFDocument::printOperationForPrintInfo`, the shared
  print info), its dialog a sheet over the window — it does not block the event loop. A page
  larger than the printer's paper is shrunk to fit, the others printed at their size
  (`PageScaleDownToFit`): a drawing printed on its paper keeps its scale. The document and its
  operation are kept until the next print (`LAST`): the sheet runs after the call returns, and
  the operation does not keep its document — freed, it crashes the app.
- **Windows**: the PDF written to `Skraft` in the temporary folder, then the shell's `print`
  verb (`ShellExecuteW`), carried out by the application registered for PDFs; none: an error.
- **Linux**: no print dialog common to the desktops: the PDF, written the same way, opened in
  the system's viewer (`app::open_file`), which prints.
- **Web**: the PDF in a hidden frame of the page (`skraft-print`, out of sight but laid out),
  whose `print()` opens the browser's dialog once it has loaded; the previous print's frame
  and its blob URL given up.

`App::deliver_pdf` sends a PDF made by the app to the printer or, else, to a file (a download on
the web); a failure is a toast (« L'impression n'a pas pu être lancée »).

**Why** no print dialog of our own: the system's knows the printers, their papers and margins,
and shows its own preview; Skraft lays out the pages, the system sends them.

## The canvas

What is printed is drawn once (`kit::paper`): a `Canvas` takes rectangles (a fill, an outline
centred on their edges), polylines, dashed ones, and texts laid out in a font, turned about their
top left; in points, y down. Two implement it:

- **egui's `Painter`**, for the screen;
- **`PdfCanvas`**, a page of a `PdfDocument` (`krilla`): colours and their opacity as the PDF's,
  each text row drawn as real text (selectable, searchable) at its glyphs' baseline, in runs of
  one font — IBM Plex Sans at the weight egui laid it in (400, or 600 for the kit's semibold),
  the key symbols' font for the characters Plex lacks (`↻`), as egui falls back. The fonts
  are embedded, subset.

**Texts are laid out by egui's fonts on both** (`Canvas::layout`, the context's fonts for the
PDF): what is placed by a text's ink (`paper::ink_of`, a diagram's dimensions) stands at the
same spot on paper as on the screen.

A **printed table** (`paper::Table`): headers, rows of cells (a text, faint or not, a chip — a
part's letter on its colour), each column as wide as its widest text but one, `fill`, which
takes what is left (a name); 9 pt text, 15 pt rows, a rule under the header and under each row.
`draw` draws a slice of its rows: a long table goes on across pages.

**Papers** (`Paper`): A4, A3, US Letter, landscape or portrait.

## Cutting diagrams

The diagram shown in the parts list ([Parts list](../ui/parts-list.md#a-groups-cutting-diagram))
has, in its title bar, the printer's icon (`parts_list_diagram:print`, « Imprimer le calepinage »)
and the export's (`parts_list_diagram:pdf`, « Exporter le calepinage en PDF »). Each opens **the
print box** (`parts/dialogs/print.rs`, an action box of
[Presets and action boxes](../ui/presets.md), its dictionary `print`): « Papier » (A4, A3,
Letter), « Orientation » (« Paysage », « Portrait »), « Couleurs » (« Couleurs », « Noir et
blanc »); A4 landscape in colours by default, Letter in inches; the last run's choice kept in the
preferences. Its button, « Imprimer » or « Exporter », makes the PDF at once from the solution
shown (`diagram::pdf`: it is cached, never computed again), then prints it or asks where to save
it (`Table - Calepinage · CP Bouleau - 18.pdf`).

The pages (`diagram/print.rs`), 32 pt margins:

- **Every page headed** by the diagram's title (« Calepinage · CP Bouleau / 18 »), the document's
  name and today's date, a rule under them; its number at its foot (« 2 / 4 »).
- **The summary first**: the efficiency large and the sheets or bars used, then « Stock »,
  « Résultat » and, when there are some, « Pièces non placées » (in the error's colour) — the
  screen's summary as printed tables.
- **Then each layout**, identical sheets or bars once with their count (« 2 · Panneau 2440 x
  1220 · × 3 »), its efficiency at the right; its drawing centred, as on the screen
  (`Bins::paint`: offcuts hatched, parts in their colours with their letter and dimensions, the
  saw's cuts, the first cuts lit if the group's settings say so, the origin's cross, its size
  outside it); then « Pièces », its parts in their letters' order, the list's columns.
- **A sheet starts a page; bars follow one another** while a bar, its caption and its table's
  first rows fit. **All at one scale**, the longest across the page's width, a sheet at most 62 %
  of its height: their sizes compare, as on the screen.
- **Black and white** (`Look::paper(false)`): the parts white, outlined in the ink; the
  dimensions changed by an allowance stay red, grey on a black printer.

The diagram's drawing (`diagram/draw.rs` and the bins' `paint`) is the screen's: `draw_bin`
gives a bin's pieces and cuts their hover first, then paints it on egui's painter with what is
lit; the print paints it with nothing lit.

## The parts list

The list's title bar has the same two icons (`parts_list:print`, « Imprimer la liste des
pièces »; `parts_list:pdf`, « Exporter la liste des pièces en PDF », `print::buttons` for both
bars). Its box is the diagram's, its choice apart (`ListChoice`, dictionary `print_list`): A4 —
Letter in inches — **portrait** by default, and « Un groupe par page » (`print:per_group`).

**What the screen shows** (`PartsListState::list_pdf`): the selection's parts when it holds some,
the groups not hidden by their eye, their rows sorted as shown (`table/print.rs`):

- every page headed by « Liste des pièces », the document's name and today's date, numbered at
  its foot, as a diagram's;
- the **summary** first, unless hidden by its eye: a row per group, its count, its total, mass and cost in the screen's
  columns, a « Total » row in bold when there are masses or costs;
- then **each group** under its title (« CP Bouleau / 18 »), its category's band before it in
  colours; its table the screen's columns, a material's letters on their colours (outlined in
  black and white), a mirrored row's name followed by « (miroir) » (the screen's icon has no
  room on paper).

**The groups follow one another**, a group kept whole on a page when it fits one, else broken
across pages, its columns' headers again on each; with « Un groupe par page », the summary alone
on the first page, each group starting a page of its own — to hand out by material or machine.

## Drawings

« Imprimer » (`drawing.print`, Cmd+P, the ribbon's « Présentation » group and the File menu)
prints the presentation shown: the PDF of « Exporter en PDF », made at the same moment, once the
document's textures are ready ([Drawing](../ui/drawing.md#pdf)).
