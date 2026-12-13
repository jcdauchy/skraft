//! The parts list on paper (docs/io/printing.md#the-parts-list): what the screen shows — the
//! selection's parts when it holds some, the groups not hidden, sorted as shown —, its summary
//! first, then each group's table under its title; the groups one after the other, a group
//! kept whole on a page when it fits, or each on a page of its own. Every page headed by the
//! list's title, the document and the date, numbered at its foot.

use egui::{Color32, FontId, Rect, Stroke, Vec2, pos2, vec2};
use skraft_i18n::t;
use skraft_model::Units;
use skraft_model::cutlist::{Group, GroupKind};
use skraft_tools::Editor;

use super::{Column, band, columns, summary_columns, title, total_kind, total_value};
use crate::kit::paper::{Canvas, Inks, PdfDocument, TABLE_ROW, Table, TableCell, text};

/// The room around the page, its heading's and its foot's height (points), as a diagram's.
const MARGIN: f32 = 32.0;
const HEAD: f32 = 40.0;
const FOOT: f32 = 18.0;
/// A group's title, the room after a table.
const SECTION: f32 = 22.0;
const GAP: f32 = 12.0;

/// What a page shows, from its top.
enum Item {
    /// A title, the group's band before it when it has one.
    Section(String, Option<Color32>),
    /// Rows of a table.
    Table(usize, std::ops::Range<usize>),
}

/// The groups `groups` (as the list shows them) on pages `page` large, as a PDF: `document`, the
/// document's name, `date` today's, in the heading; `colours`, the letters on their colours and
/// the groups' bands; `per_group`, each group on a page of its own; `summary`, the summary first
/// (not when it is hidden).
#[allow(clippy::too_many_arguments)]
pub fn pdf(
    egui_ctx: &egui::Context,
    editor: &Editor,
    groups: &[Group],
    document: &str,
    date: &str,
    page: Vec2,
    colours: bool,
    per_group: bool,
    summary: bool,
) -> Result<Vec<u8>, String> {
    if groups.is_empty() {
        return Err(t!("parts_list.empty"));
    }
    let units = editor.document().settings().units.clone();
    let content = Rect::from_min_max(pos2(MARGIN, MARGIN + HEAD), pos2(page.x - MARGIN, page.y - MARGIN - FOOT));
    let mut tables = vec![summary_table(editor, groups, &units)];
    tables.extend(groups.iter().map(|g| group_table(g, &units, colours)));

    // Laid out page by page: a table under its title, broken across pages, the title kept with
    // its first rows.
    let mut pages: Vec<Vec<(f32, Item)>> = vec![Vec::new()];
    let mut y = content.top();
    let new_page = |pages: &mut Vec<Vec<(f32, Item)>>, y: &mut f32| {
        if !pages.last().is_some_and(Vec::is_empty) {
            pages.push(Vec::new());
        }
        *y = content.top();
    };
    let put = |pages: &mut Vec<Vec<(f32, Item)>>, y: &mut f32, title: (String, Option<Color32>), i: usize, whole: bool| {
        let table = &tables[i];
        let n = table.rows.len();
        // A group kept whole when it fits on a page; else its title with its first rows.
        let fits_a_page = SECTION + table.height(n) <= content.height();
        let least = if whole && fits_a_page { n } else { n.min(3) };
        if *y + SECTION + table.height(least) > content.bottom() {
            new_page(pages, y);
        }
        pages.last_mut().expect("a page").push((*y, Item::Section(title.0, title.1)));
        *y += SECTION;
        let mut from = 0;
        while from < n {
            let room = ((content.bottom() - *y) / TABLE_ROW).floor() as usize;
            let mut fit = room.saturating_sub(1).min(n - from);
            if fit == 0 {
                if pages.last().is_some_and(|p| p.len() <= 1) {
                    // A page too short for a row: one anyway, never an endless break.
                    fit = 1;
                } else {
                    new_page(pages, y);
                    continue;
                }
            }
            pages.last_mut().expect("a page").push((*y, Item::Table(i, from..from + fit)));
            *y += table.height(fit);
            from += fit;
        }
        *y += GAP;
    };
    if summary {
        put(&mut pages, &mut y, (t!("parts_list.summary"), None), 0, true);
    }
    for (k, g) in groups.iter().enumerate() {
        if per_group {
            new_page(&mut pages, &mut y);
        }
        let (name, dim) = title(g, &units);
        let heading = dim.map_or(name.clone(), |d| t!("parts_list.group.title", material = name, dim = d));
        put(&mut pages, &mut y, (heading, colours.then(|| band(g.category))), k + 1, true);
    }
    pages.retain(|p| !p.is_empty());

    let mut doc = PdfDocument::new(egui_ctx)?;
    let count = pages.len();
    for (n, items) in pages.iter().enumerate() {
        doc.page(page, |c| {
            head(c, document, date, page, n + 1, count);
            for (y, item) in items {
                match item {
                    Item::Section(title, band) => {
                        let mut x = content.left();
                        if let Some(color) = band {
                            c.rect(Rect::from_min_size(pos2(x, *y + 4.0), vec2(4.0, 14.0)), *color, Stroke::NONE);
                            x += 9.0;
                        }
                        text(c, pos2(x, *y + 4.0), egui::Align2::LEFT_TOP, title, crate::kit::style::semibold(11.0), Inks::PAPER.ink);
                    }
                    Item::Table(i, rows) => {
                        let widths = tables[*i].layout(c, content.width());
                        tables[*i].draw(c, pos2(content.left(), *y), &widths, rows.clone(), Inks::PAPER);
                    }
                }
            }
        })?;
    }
    doc.finish()
}

/// A page's heading — « Liste des pièces », the document and the date — and its number at its
/// foot.
fn head(c: &mut dyn Canvas, document: &str, date: &str, page: Vec2, n: usize, count: usize) {
    let ink = Inks::PAPER;
    text(c, pos2(MARGIN, MARGIN), egui::Align2::LEFT_TOP, t!("parts_list.title"), crate::kit::style::semibold(13.0), ink.ink);
    text(c, pos2(MARGIN, MARGIN + 18.0), egui::Align2::LEFT_TOP, format!("{document} · {date}"), FontId::proportional(9.0), ink.weak);
    let rule = MARGIN + HEAD - 10.0;
    c.line(&[pos2(MARGIN, rule), pos2(page.x - MARGIN, rule)], Stroke::new(0.8, ink.rule));
    text(
        c,
        pos2(page.x - MARGIN, page.y - MARGIN),
        egui::Align2::RIGHT_BOTTOM,
        format!("{n} / {count}"),
        FontId::proportional(8.0),
        ink.weak,
    );
}

/// The summary: a row per group, its count, its total in its column, its mass and cost; their
/// sums in a last row when there are some.
fn summary_table(editor: &Editor, groups: &[Group], units: &Units) -> Table {
    let (kinds, extra) = summary_columns(editor, groups, units);
    let has_mass = groups.iter().any(|g| g.mass.is_some());
    let has_cost = groups.iter().any(|g| g.cost.is_some());
    let money = |x: f64| skraft_i18n::number(&format!("{x:.2}"));
    let mut headers = vec![t!("parts_list.summary_column.group"), t!("parts_list.column.quantity")];
    headers.extend(kinds.iter().map(|(_, h)| h.clone()));
    headers.extend(extra.iter().cloned());
    let mut rows: Vec<Vec<TableCell>> = groups
        .iter()
        .map(|g| {
            let (name, dim) = title(g, units);
            let name = dim.map_or(name.clone(), |d| t!("parts_list.group.title", material = name, dim = d));
            let mut cells = vec![TableCell::new(name), TableCell::new(g.quantity().to_string())];
            cells.extend(kinds.iter().map(|(kind, _)| {
                TableCell::new(g.total.filter(|t| total_kind(*t) == *kind).map_or(String::new(), |t| total_value(t, units).0))
            }));
            if has_mass {
                cells.push(TableCell::new(g.mass.map_or(String::new(), money)));
            }
            if has_cost {
                cells.push(TableCell::new(g.cost.map_or(String::new(), money)));
            }
            cells
        })
        .collect();
    if has_mass || has_cost {
        let total = |f: fn(&Group) -> Option<f64>| groups.iter().filter_map(f).sum::<f64>();
        let mut cells = vec![TableCell::strong(t!("parts_list.summary_total")), TableCell::new("")];
        cells.extend(kinds.iter().map(|_| TableCell::new("")));
        if has_mass {
            cells.push(TableCell::strong(money(total(|g| g.mass))));
        }
        if has_cost {
            cells.push(TableCell::strong(money(total(|g| g.cost))));
        }
        rows.push(cells);
    }
    let n = headers.len();
    Table { headers, rows, right: (0..n).map(|i| i > 0).collect(), fill: 0 }
}

/// A group's table: its columns (the screen's, by its category), a row per part in the list's
/// order, its letter on its colour (outlined only in black and white) for a material's.
fn group_table(g: &Group, units: &Units, colours: bool) -> Table {
    let cols = columns(g);
    let chips = matches!(g.kind, GroupKind::Material { .. });
    Table {
        headers: cols.iter().map(|c| c.header(units)).collect(),
        rows: g
            .rows
            .iter()
            .map(|r| {
                cols.iter()
                    .map(|c| {
                        let mut text = c.cell(r, g.cut, units);
                        if *c == Column::Name && r.mirrored {
                            text = t!("parts_list.mirrored_print", name = text);
                        }
                        let mut cell = TableCell::new(text);
                        if *c == Column::Number && chips {
                            cell.chip = Some(crate::workspaces::parts::diagram::paper_part_colors(r.number, colours));
                        }
                        cell
                    })
                    .collect()
            })
            .collect(),
        right: cols.iter().map(|c| c.numeric()).collect(),
        fill: cols.iter().position(|c| *c == Column::Name).unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use skraft_model::cutlist::{Category, Group, GroupKind, Row, Total};
    use skraft_model::{EntityPath, Fit, Id, StdDim};

    /// A group of `sizes` (length, width, thickness, copies) in `material`, at `dim`.
    fn group(material: &str, dim: f64, category: Category, sizes: &[(f64, f64, f64, usize)]) -> Group {
        let rows = sizes
            .iter()
            .enumerate()
            .map(|(i, &(l, w, t, n))| Row {
                component: Id(i as u64 + 1),
                mirrored: i == 1,
                material: Some(Id(100)),
                name: format!("Pièce {}", i + 1),
                material_name: Some(material.into()),
                article: false,
                dims: Some([l, w, t]),
                paths: (0..n).map(|k| EntityPath::root(Id(1000 + 10 * i as u64 + k as u64))).collect(),
                suspect: false,
                number: i,
            })
            .collect();
        let kind = GroupKind::Material { material: Id(100), name: material.into(), dim: StdDim::Thickness(dim), fit: Fit::Standard };
        Group { kind, category, cut: None, rows, total: Some(Total::Area(1.2e6)), mass: Some(8.5), cost: Some(42.0) }
    }

    /// The list's PDF: its pages counted; written where `SKRAFT_PRINT_SAMPLE` says (a folder).
    fn printed(groups: &[Group], name: &str, per_group: bool) -> usize {
        printed_with(groups, name, per_group, true)
    }

    /// [`printed`], its summary or not.
    fn printed_with(groups: &[Group], name: &str, per_group: bool, summary: bool) -> usize {
        let editor = skraft_tools::Editor::new(skraft_model::Document::new(), Box::new(skraft_kernel::Inline::default()));
        let ctx = crate::kit::paper::tests::context();
        let page = crate::kit::paper::Paper::A4.points(false);
        let bytes = super::pdf(&ctx, &editor, groups, "Buffet.skraft", "11/12/2026", page, true, per_group, summary).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        if let Ok(dir) = std::env::var("SKRAFT_PRINT_SAMPLE") {
            std::fs::write(std::path::Path::new(&dir).join(name), &bytes).unwrap();
        }
        crate::kit::paper::tests::pages(&bytes)
    }

    #[test]
    fn the_list_prints_its_summary_then_its_groups() {
        let sheet =
            group("CP Bouleau", 18.0, Category::Sheet, &[(720.0, 560.0, 18.0, 4), (1200.0, 400.0, 18.0, 3), (560.0, 380.0, 18.0, 6)]);
        let solid = group("Chêne", 27.0, Category::Solid, &[(900.0, 60.0, 27.0, 4), (450.0, 45.0, 27.0, 8)]);
        let groups = [sheet, solid];
        assert_eq!(printed(&groups, "list.pdf", false), 1, "two small groups on one page");
        assert_eq!(printed(&groups, "list-per-group.pdf", true), 3, "the summary, then a page per group");
        assert_eq!(printed_with(&groups, "list-no-summary.pdf", true, false), 2, "the summary hidden: a page per group");
        assert!(
            super::pdf(
                &crate::kit::paper::tests::context(),
                &skraft_tools::Editor::new(skraft_model::Document::new(), Box::new(skraft_kernel::Inline::default())),
                &[],
                "D",
                "",
                crate::kit::paper::Paper::A4.points(false),
                true,
                false,
                true
            )
            .is_err(),
            "nothing to print"
        );
    }

    #[test]
    fn a_long_group_goes_on_across_pages() {
        let sizes: Vec<(f64, f64, f64, usize)> = (0..80).map(|i| (300.0 + i as f64, 200.0, 18.0, 1)).collect();
        let long = group("MDF", 19.0, Category::Sheet, &sizes);
        assert!(printed(&[long], "list-long.pdf", false) >= 2, "80 rows break across pages");
    }
}
