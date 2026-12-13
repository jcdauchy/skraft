//! A card's title bar, and a face of a card sliding over another (docs/ui/interface.md#widgets,
//! decision 0068).

/// Room under a card's title before its bar's bottom line, and as much again under the line
/// before the content (points).
pub(crate) const HEAD_PAD: f32 = 4.0;

/// The room between a title and the tools after it (points).
const TOOLS_GAP: f32 = 8.0;

/// A card's title bar (docs/ui/interface.md#layout): a band of its own colour across the top of
/// the card `rect`, around `head` (the title's row), `line` under it parting it from the content
/// (the whole card once `folded`); `tools` laid from the right end of `head` (framed buttons on
/// the cards' ground, as a block's title's: `style::buttons_on_band`), the title
/// semibold at its left, cut with « … » before them. Within what `ui` shows: a face sliding in
/// keeps the card's corners ([`card_slide`]). Gives the band.
pub(crate) fn card_title(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    head: egui::Rect,
    title: &str,
    folded: bool,
    line: bool,
    tools: impl FnOnce(&mut egui::Ui),
) -> egui::Rect {
    let stroke = ui.visuals().window_stroke;
    let card = rect.shrink(stroke.width);
    let bottom = if folded { card.bottom() } else { head.bottom() + HEAD_PAD };
    let band = egui::Rect::from_x_y_ranges(card.x_range(), card.top()..=bottom);
    let shown = band.intersect(ui.clip_rect());
    let r = ui.visuals().window_corner_radius;
    let corners = if folded { r } else { egui::CornerRadius { sw: 0, se: 0, ..r } };
    ui.painter().rect_filled(shown, corners, ui.visuals().faint_bg_color);
    if !folded && line {
        ui.painter().hline(shown.x_range(), band.bottom(), stroke);
    }
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(head).layout(layout));
    crate::kit::style::buttons_on_band(&mut row);
    tools(&mut row);
    let used = row.min_rect();
    let end = if used.width() > 0.0 { used.left() - TOOLS_GAP } else { head.right() };
    let font = crate::kit::style::semibold(egui::TextStyle::Body.resolve(ui.style()).size + 1.0);
    let color = ui.visuals().strong_text_color();
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width((end - head.left() - 4.0).max(0.0));
    let galley = ui.painter().layout_job(job);
    let at = egui::pos2(head.left() + 4.0, head.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, color);
    band
}

/// Which face of a card [`card_slide`] asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Face {
    /// The card's own: its list.
    Under,
    /// The one sliding over it, title bar included: a diagram.
    Over,
}

/// How long a face takes to slide in or out (seconds).
const SLIDE_TIME: f32 = 0.2;

/// The content of the card `rect` (its frame's, the content's `ui` within it), one face over the
/// other as OpenCutList's slides: while `open`, [`Face::Over`] slides in from the right over
/// [`Face::Under`] in 0.2 s, its title bar over the card's, the card's corners kept; then out.
/// Both are drawn meanwhile. `face` draws one in the ui given, the card's rect moved with it
/// (for its [`card_title`]). Whether the face over is still shown: false once it has slid out.
pub(crate) fn card_slide(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    open: bool,
    mut face: impl FnMut(&mut egui::Ui, egui::Rect, Face),
) -> bool {
    let drawn =
        card_slides(ui, id, rect, usize::from(open), |ui, card, level| face(ui, card, if level == 0 { Face::Under } else { Face::Over }));
    drawn > 0
}

/// The content of the card `rect` as a stack of faces, each sliding in from the right over the
/// one under it, as OpenCutList's slides: `depth` faces over the card's own (level 0), the top
/// one's title bar over the card's. A level added slides in in 0.2 s, one taken off slides out;
/// meanwhile both are drawn, the one under still, the one moving cut to the card, its corners
/// kept. `face` draws a level in the ui given, the card's rect moved with it (for its
/// [`card_title`]). The deepest level still drawn: its caller keeps what a level shows until
/// it has slid out.
pub(crate) fn card_slides(
    ui: &mut egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    depth: usize,
    mut face: impl FnMut(&mut egui::Ui, egui::Rect, usize),
) -> usize {
    // Where the stack stands, a level being 1: between two levels, the upper one moving.
    let at = ui.ctx().animate_value_with_time(id, depth as f32, SLIDE_TIME);
    let (under, t) = (at.floor(), at - at.floor());
    let under = under.max(0.0) as usize;
    if t <= f32::EPSILON {
        face(ui, rect, under);
        return under;
    }
    let inner = ui.available_rect_before_wrap();
    let mut below = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    face(&mut below, rect, under);
    // `1 - t` of the width to the right, cut to the card.
    let shift = egui::vec2((1.0 - t) * rect.width(), 0.0);
    let card = rect.shrink(ui.visuals().window_stroke.width).intersect(ui.clip_rect());
    let mut over = ui.new_child(egui::UiBuilder::new().max_rect(inner.translate(shift)));
    over.set_clip_rect(card);
    // Its left corners its own, its right ones the card's: all the window's.
    let ground = rect.translate(shift).intersect(card);
    over.painter().rect_filled(ground, ui.visuals().window_corner_radius, ui.visuals().window_fill);
    face(&mut over, rect.translate(shift), under + 1);
    ui.allocate_rect(inner, egui::Sense::hover());
    under + 1
}
