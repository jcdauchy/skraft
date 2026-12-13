//! How a part's drawing at scale is cut into sheets (docs/io/printing.md#parts-at-scale): the
//! sheet's printable area, the drawing's size on paper, the columns and rows of a mosaic, their
//! overlap. Millimetres on paper.

use glam::DVec2;

/// What the layout depends on: the paper (portrait, mm), how it is turned, the margin, the
/// mosaic and its overlap, the scale.
#[derive(Clone, Copy, Debug)]
pub struct Setup {
    pub paper: DVec2,
    /// Landscape or portrait; none for the one taking fewer sheets.
    pub landscape: Option<bool>,
    pub margin: f64,
    pub tile: bool,
    pub overlap: f64,
    /// Paper over real; none for « on one sheet ».
    pub ratio: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub landscape: bool,
    /// The sheet, turned.
    pub page: DVec2,
    pub margin: f64,
    /// The printable area.
    pub area: DVec2,
    pub ratio: f64,
    /// The drawing's size on paper.
    pub size: DVec2,
    pub overlap: f64,
    pub cols: u32,
    pub rows: u32,
    /// From a sheet's printable area to the next one's.
    pub step: DVec2,
    /// The room left around the drawing in the mosaic, on its low side.
    pub offset: DVec2,
    /// The mosaic's printable areas together.
    pub total: DVec2,
    /// It does not fit one sheet and the mosaic is off: it is cut off.
    pub overflow: bool,
    /// The overlap was too large for the area, and was reduced.
    pub overlap_cut: bool,
    /// The margin leaves no room on this paper: it is not kept.
    pub margin_bad: bool,
}

/// The share of the printable area a drawing « on one sheet » takes.
const FIT: f64 = 0.98;
/// The most columns or rows of a mosaic: past it, nobody prints.
const MOST: f64 = 10_000.0;
/// The smallest printable side a margin may leave (mm).
const LEAST_AREA: f64 = 20.0;

impl Layout {
    pub fn pages(&self) -> u64 {
        u64::from(self.cols) * u64::from(self.rows)
    }

    /// Where the sheet `(c, r)`'s printable area starts, in the drawing's millimetres on paper
    /// (from the drawing's top left, y down).
    pub fn tile(&self, c: u32, r: u32) -> DVec2 {
        DVec2::new(f64::from(c) * self.step.x, f64::from(r) * self.step.y) - self.offset
    }
}

/// A sheet's name in its mosaic: its row's letter, its column's number (« B3 »).
pub fn tile_id(c: u32, r: u32) -> String {
    format!("{}{}", skraft_model::cutlist::letter(r as usize), c + 1)
}

fn turned(size: DVec2, s: &Setup, landscape: bool) -> Layout {
    let page = if landscape { DVec2::new(s.paper.y, s.paper.x) } else { s.paper };
    let mut margin = s.margin.max(0.0);
    let mut area = page - DVec2::splat(2.0 * margin);
    let margin_bad = area.min_element() < LEAST_AREA;
    if margin_bad {
        margin = 0.0;
        area = page;
    }
    let ratio = s.ratio.unwrap_or_else(|| (area / size.max(DVec2::splat(1e-6))).min_element() * FIT).max(1e-9);
    let on_paper = size * ratio;
    let mut overlap = s.overlap.max(0.0);
    let overlap_cut = s.tile && overlap > area.min_element() / 2.0;
    if overlap_cut {
        overlap = (area.min_element() / 2.0).floor();
    }
    let count = |length: f64, area: f64| {
        if length <= area + 1e-6 { 1 } else { ((length - overlap) / (area - overlap) - 1e-9).ceil().min(MOST) as u32 }
    };
    let (cols, rows) = if s.tile { (count(on_paper.x, area.x), count(on_paper.y, area.y)) } else { (1, 1) };
    let overflow = !s.tile && (on_paper.x > area.x + 1e-6 || on_paper.y > area.y + 1e-6);
    let step = area - DVec2::splat(overlap);
    let total = DVec2::new(f64::from(cols - 1), f64::from(rows - 1)) * step + area;
    Layout {
        landscape,
        page,
        margin,
        area,
        ratio,
        size: on_paper,
        overlap,
        cols,
        rows,
        step,
        offset: (total - on_paper) / 2.0,
        total,
        overflow,
        overlap_cut,
        margin_bad,
    }
}

/// The layout of a drawing `size` large (mm, real): turned as asked, else the way taking fewer
/// sheets, then as the drawing is longer.
pub fn layout(size: DVec2, s: &Setup) -> Layout {
    if let Some(landscape) = s.landscape {
        return turned(size, s, landscape);
    }
    let (land, port) = (turned(size, s, true), turned(size, s, false));
    match land.pages().cmp(&port.pages()) {
        std::cmp::Ordering::Less => land,
        std::cmp::Ordering::Greater => port,
        std::cmp::Ordering::Equal if size.x >= size.y => land,
        std::cmp::Ordering::Equal => port,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A4: DVec2 = DVec2::new(210.0, 297.0);

    fn setup() -> Setup {
        Setup { paper: A4, landscape: None, margin: 10.0, tile: true, overlap: 10.0, ratio: Some(1.0) }
    }

    #[test]
    fn a_small_part_stands_on_one_sheet_turned_as_it_is_long() {
        let l = layout(DVec2::new(150.0, 80.0), &setup());
        assert_eq!((l.pages(), l.landscape), (1, true));
        assert_eq!(l.offset, (l.area - l.size) / 2.0, "centred");
        assert!(!layout(DVec2::new(80.0, 150.0), &setup()).landscape);
    }

    #[test]
    fn a_long_part_takes_a_row_of_sheets_overlapping() {
        // 1000 mm in areas of 277 mm (A4 landscape) advancing by 267: 4 sheets.
        let l = layout(DVec2::new(1000.0, 90.0), &setup());
        assert_eq!((l.cols, l.rows, l.landscape), (4, 1, true));
        assert_eq!(l.total.x, 3.0 * 267.0 + 277.0);
        assert!(l.total.x >= l.size.x);
        assert_eq!(l.tile(1, 0).x, 267.0 - l.offset.x);
    }

    #[test]
    fn on_one_sheet_the_scale_is_what_fits() {
        let l = layout(DVec2::new(1000.0, 200.0), &Setup { ratio: None, ..setup() });
        assert_eq!(l.pages(), 1);
        assert!((l.ratio - 277.0 / 1000.0 * FIT).abs() < 1e-9);
    }

    #[test]
    fn without_the_mosaic_a_large_part_is_said_cut_off() {
        let l = layout(DVec2::new(500.0, 90.0), &Setup { tile: false, ..setup() });
        assert!(l.overflow && l.pages() == 1);
    }

    #[test]
    fn a_margin_or_overlap_too_large_is_said_and_reduced() {
        let l = layout(DVec2::new(1000.0, 90.0), &Setup { overlap: 500.0, ..setup() });
        assert!(l.overlap_cut && l.overlap <= l.area.min_element() / 2.0);
        let l = layout(DVec2::new(10.0, 10.0), &Setup { margin: 100.0, ..setup() });
        assert!(l.margin_bad && l.margin == 0.0);
    }

    #[test]
    fn sheets_are_named_by_row_and_column() {
        assert_eq!(tile_id(2, 1), "B3");
    }
}
