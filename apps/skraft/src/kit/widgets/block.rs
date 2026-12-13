//! A block of a list of groups (docs/ui/interface.md#widgets): the parts list's groups, each
//! its own table under its title (docs/ui/parts-list.md).

/// The band's width down a block's left edge (points).
const BAND: f32 = 3.0;

/// How a [`band_block`] looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockLook {
    /// Its title row on a fainter ground.
    Plain,
    /// A group hidden: half opaque, its title alone.
    Dimmed,
    /// Its title row on the theme's dark, the title bar's ground and text: the block heading the
    /// others (the parts list's summary, OpenCutList's dark summary).
    Strong,
    /// A [`Self::Strong`] block hidden: half opaque, its title alone (the parts list's summary).
    StrongDimmed,
}

/// A block as wide as `ui`: square cornered, framed on the cards' ground, a band of `band` (if
/// any) down its left edge (a group's category), its title row — a line in the outline's colour
/// under it —, then its body, as wide as the frame (no margin: a table's cells keep theirs), as
/// `look` says. The block's response, for scrolling to it.
pub(crate) fn band_block(
    ui: &mut egui::Ui,
    band: Option<egui::Color32>,
    look: BlockLook,
    title: impl FnOnce(&mut egui::Ui),
    body: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    ui.scope(|ui| {
        let dimmed = matches!(look, BlockLook::Dimmed | BlockLook::StrongDimmed);
        if dimmed {
            ui.multiply_opacity(0.5);
        }
        let visuals = ui.visuals().clone();
        let (title_fill, title_ink) = match look {
            // The theme's dark, the title bar's; else the text's and the ground's swapped.
            BlockLook::Strong | BlockLook::StrongDimmed => match crate::kit::style::title_bar_colors(ui.ctx()) {
                Some((ground, text)) => (ground, Some(text)),
                None => (visuals.strong_text_color(), Some(visuals.extreme_bg_color)),
            },
            _ => (visuals.faint_bg_color, None),
        };
        let frame = egui::Frame::new()
            .fill(visuals.extreme_bg_color)
            .stroke(visuals.widgets.noninteractive.bg_stroke)
            .inner_margin(egui::Margin { left: if band.is_some() { BAND as i8 } else { 0 }, ..egui::Margin::ZERO });
        let shown = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            // A button at its right end as far from the edge as from the top and the bottom.
            let margin = egui::Margin { left: 8, right: 4, top: 4, bottom: 4 };
            let head = egui::Frame::new().fill(title_fill).inner_margin(margin).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(ink) = title_ink {
                    ui.visuals_mut().override_text_color = Some(ink);
                } else {
                    crate::kit::style::buttons_on_band(ui);
                }
                ui.horizontal(title);
            });
            if !dimmed {
                // Its title row closed by a line in the outline's colour, above the body.
                let r = head.response.rect;
                let stroke = visuals.widgets.noninteractive.bg_stroke;
                ui.painter().hline(r.x_range(), r.bottom() - stroke.width / 2.0, stroke);
                // No margin: a table's cells keep theirs on its edges too (`edge_margin`), so that
                // its rows' fills reach the frame (`egui_extras` paints none out of the table).
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    body(ui);
                });
            }
        });
        if let Some(band) = band {
            // Over the frame's outline too: the band against the title and the body, no gap.
            let rect = shown.response.rect;
            let width = BAND + visuals.widgets.noninteractive.bg_stroke.width;
            let left = egui::Rect::from_min_max(rect.min, egui::pos2(rect.min.x + width, rect.max.y));
            ui.painter().rect_filled(left, 0.0, band);
        }
        shown.response
    })
    .inner
}

/// A row's band, as a [`band_block`]'s, down the left edge of `row` (its first cell's outer rect,
/// in a block without a band) over the frame's outline: the parts list's summary rows, each its
/// group's category (docs/ui/parts-list.md).
pub(crate) fn row_band(ui: &egui::Ui, row: egui::Rect, band: egui::Color32) {
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke.width;
    let left = egui::Rect::from_min_max(egui::pos2(row.left() - stroke, row.top()), egui::pos2(row.left() + BAND, row.bottom()));
    ui.painter().rect_filled(left, 0.0, band);
}
