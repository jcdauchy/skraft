//! The segmented control (docs/ui/interface.md#widgets).

use super::button::{Face, OPTION_HEIGHT, OPTION_ICON, face_tip, faded};
use crate::kit::icons;
use crate::kit::style::Tip;

/// How long a segmented control's mark takes to slide to the value chosen, in seconds.
const SLIDE_TIME: f64 = 0.18;

/// A value of a choice in its segmented control.
pub struct Segment {
    label: String,
    tip: String,
    icon: Option<egui::ImageSource<'static>>,
    selected: bool,
    enabled: bool,
}

impl Segment {
    /// `icon`: an option's icon by its name (`icons::option`).
    pub(crate) fn new(label: &str, tip: &str, icon: Option<&'static str>, selected: bool) -> Self {
        Segment { label: label.to_owned(), tip: tip.to_owned(), icon: icon.and_then(icons::option), selected, enabled: true }
    }

    /// A value shown by `icon`, `label` in its tip.
    pub fn image(label: &str, tip: &str, icon: egui::ImageSource<'static>, selected: bool) -> Self {
        Segment { label: label.to_owned(), tip: tip.to_owned(), icon: Some(icon), selected, enabled: true }
    }

    /// Whether it can be chosen: disabled, it is dimmed and its tip says why.
    pub(crate) fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// A choice as a segmented control: its values side by side, drawn like ribbon buttons, the
/// chosen one's mark (a selected ribbon button's fill and outline) sliding to the value chosen.
/// The index of a value clicked other than the chosen one.
/// Each segment is published as the handle `handle(index)` (docs/control-protocol.md).
pub(crate) fn segmented(ui: &mut egui::Ui, id: egui::Id, segments: &[Segment], handle: impl Fn(usize) -> String) -> Option<usize> {
    segmented_sized(ui, id, segments, (OPTION_HEIGHT, OPTION_ICON), handle)
}

/// A [`segmented`] control `size.0` points high, its icons `size.1` wide (an icon's segment a
/// square): the option bar's elsewhere (the library's grid / list toggle).
pub fn segmented_sized(
    ui: &mut egui::Ui,
    id: egui::Id,
    segments: &[Segment],
    (height, icon): (f32, f32),
    handle: impl Fn(usize) -> String,
) -> Option<usize> {
    let faces: Vec<Face> = segments.iter().map(|s| Face::new(ui, &s.label, s.icon.clone())).collect();
    let widths: Vec<f32> = faces.iter().map(|f| f.width(height)).collect();
    let (row, _) = ui.allocate_exact_size(egui::vec2(widths.iter().sum(), height), egui::Sense::hover());
    let radius = ui.visuals().widgets.inactive.corner_radius;
    // The marks faded with their card while it is translucent (docs/ui/interface.md#look).
    let alpha = crate::kit::style::fill_alpha(ui);

    // The segments' places along the row, from its left.
    let lefts: Vec<f32> = widths.iter().scan(0.0, |x, w| Some(std::mem::replace(x, *x + w))).collect();
    let place = |i: usize| egui::Rect::from_min_size(row.min + egui::vec2(lefts[i], 0.0), egui::vec2(widths[i], height));

    let responses: Vec<egui::Response> = segments
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let sense = if s.enabled { egui::Sense::click() } else { egui::Sense::hover() };
            let response = ui.interact(place(i), id.with(i), sense);
            crate::kit::handles::publish_enabled(|| handle(i), place(i), s.enabled);
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, s.enabled, s.selected, &s.label));
            if response.hovered() && !s.selected && s.enabled {
                let visuals = ui.style().interact(&response);
                ui.painter().rect_filled(place(i), radius, visuals.weak_bg_fill.gamma_multiply(alpha));
            }
            response
        })
        .collect();

    if let Some(c) = segments.iter().position(|s| s.selected) {
        let (left, right) = slide(ui, id.with("slide"), (lefts[c], lefts[c] + widths[c]));
        let mark = egui::Rect::from_x_y_ranges(row.left() + left..=row.left() + right, row.y_range());
        let selected = ui.style().interact_selectable(&responses[c], true);
        ui.painter().rect(
            mark,
            radius,
            selected.weak_bg_fill.gamma_multiply(alpha),
            faded(selected.bg_stroke, alpha),
            egui::StrokeKind::Inside,
        );
    }

    let mut clicked = None;
    for (i, (s, response)) in segments.iter().zip(responses).enumerate() {
        let ink = if s.selected { ui.visuals().selection.stroke.color } else { ui.visuals().text_color() };
        let ink = if s.enabled { ink } else { ink.gamma_multiply(0.35) };
        faces[i].paint(ui, place(i), icon, ink);
        let (text, more) = face_tip(&faces[i], &s.label, &s.tip);
        if response.tip_more(text, more).clicked() && !s.selected && s.enabled {
            clicked = Some(i);
        }
    }
    clicked
}

/// A [`choice_bar`]'s blocks' width and height, the room after its label, between its blocks, its ends' corners, its icons' width
/// and the room after them (points).
const BAR_HEIGHT: f32 = 30.0;
const BAR_BLOCK: f32 = 132.0;
/// The room each side of a value's icon and label in its block (points).
const BAR_PAD: f32 = 12.0;
const BAR_LABEL_GAP: f32 = 16.0;
const BAR_GAP: f32 = 2.0;
const BAR_CORNERS: u8 = 8;
const BAR_ICON: f32 = 14.0;
const BAR_ICON_GAP: f32 = 6.0;

/// The choice that commands a whole box (a cutting diagram's type), as OpenCutList's: `label`
/// faint, then blocks of one width (the widest value's, at least 132 points), each its icon and
/// its label, the ends rounded, the chosen one on the theme's dark; the blocks centred across `ui`, the label before them, the blocks
/// narrower when they do not fit beside it. The index of one clicked other than the chosen one, each published as
/// `handle(index)`.
pub(crate) fn choice_bar(
    ui: &mut egui::Ui,
    id: egui::Id,
    label: &str,
    segments: &[Segment],
    handle: impl Fn(usize) -> String,
) -> Option<usize> {
    let (across, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), BAR_HEIGHT), egui::Sense::hover());
    let v = ui.visuals().clone();
    let font = egui::TextStyle::Body.resolve(ui.style());
    let label = ui.painter().layout_no_wrap(label.to_owned(), font, v.weak_text_color());
    let lead = label.size().x + BAR_LABEL_GAP;
    let n = segments.len().max(1);
    let gaps = BAR_GAP * (n - 1) as f32;
    // As wide as the widest value (its icon and label, a margin each side), at least
    // `BAR_BLOCK`; centred, the label's room kept on both sides.
    let button = egui::TextStyle::Button.resolve(ui.style());
    let widest = segments
        .iter()
        .map(|s| {
            let text = ui.painter().layout_no_wrap(s.label.clone(), button.clone(), v.text_color()).size().x;
            text + if s.icon.is_some() { BAR_ICON + BAR_ICON_GAP } else { 0.0 } + 2.0 * BAR_PAD
        })
        .fold(BAR_BLOCK, f32::max);
    let each = ((across.width() - 2.0 * lead - gaps) / n as f32).clamp(0.0, widest);
    let width = each * n as f32 + gaps;
    let left = across.center().x - width / 2.0;
    ui.painter().galley(egui::pos2(left - lead, across.center().y - label.size().y / 2.0), label, v.weak_text_color());
    let row = egui::Rect::from_min_size(egui::pos2(left, across.top()), egui::vec2(width, BAR_HEIGHT));
    // In the dark theme that dark would not tell from the band: the text's and the ground's
    // swapped.
    let (dark, light) = match crate::kit::style::title_bar_colors(ui.ctx()) {
        Some(colors) if !v.dark_mode => colors,
        _ => (v.text_color(), v.extreme_bg_color),
    };
    let (rest, hovered) = crate::kit::style::on_band(&v);
    let mut clicked = None;
    for (i, s) in segments.iter().enumerate() {
        let at = egui::pos2(row.left() + i as f32 * (each + BAR_GAP), row.top());
        let rect = egui::Rect::from_min_size(at, egui::vec2(each, row.height()));
        let sense = if s.enabled { egui::Sense::click() } else { egui::Sense::hover() };
        let response = ui.interact(rect, id.with(i), sense);
        crate::kit::handles::publish_enabled(|| handle(i), rect, s.enabled);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, s.enabled, s.selected, &s.label));
        let (left, right) = (if i == 0 { BAR_CORNERS } else { 0 }, if i + 1 == n { BAR_CORNERS } else { 0 });
        let corners = egui::CornerRadius { nw: left, sw: left, ne: right, se: right };
        let (fill, ink) = match (s.selected, s.enabled) {
            (true, _) => (dark, light),
            (_, false) => (rest, v.text_color().gamma_multiply(0.35)),
            _ if response.hovered() => (hovered, v.text_color()),
            _ => (rest, v.text_color()),
        };
        ui.painter().rect_filled(rect, corners, fill);
        let font = egui::TextStyle::Button.resolve(ui.style());
        let label = ui.painter().layout_no_wrap(s.label.clone(), font, ink);
        let lead = if s.icon.is_some() { BAR_ICON + BAR_ICON_GAP } else { 0.0 };
        let mut x = rect.center().x - (lead + label.size().x) / 2.0;
        if let Some(icon) = &s.icon {
            let at = egui::pos2(x + BAR_ICON / 2.0, rect.center().y);
            egui::Image::new(icon.clone()).tint(ink).paint_at(ui, egui::Rect::from_center_size(at, egui::Vec2::splat(BAR_ICON)));
            x += lead;
        }
        let y = rect.center().y - label.size().y / 2.0 - super::button::TEXT_RISE;
        ui.painter_at(rect).galley(egui::pos2(x, y), label, ink);
        if response.tip(s.tip.as_str()).clicked() && !s.selected && s.enabled {
            clicked = Some(i);
        }
    }
    clicked
}

/// A segmented control's mark on its way to `to` (its left and right, from the row's left: a
/// moving bar does not slide it), easing out over [`SLIDE_TIME`] from wherever it was.
fn slide(ui: &egui::Ui, id: egui::Id, to: (f32, f32)) -> (f32, f32) {
    #[derive(Clone, Copy)]
    struct Slide {
        from: (f32, f32),
        to: (f32, f32),
        start: f64,
    }
    impl Slide {
        fn at(&self, now: f64) -> (f32, f32) {
            let t = ((now - self.start) / SLIDE_TIME).clamp(0.0, 1.0) as f32;
            let e = 1.0 - (1.0 - t).powi(3);
            (egui::lerp(self.from.0..=self.to.0, e), egui::lerp(self.from.1..=self.to.1, e))
        }
    }
    let now = ui.input(|i| i.time);
    let kept = ui.data(|d| d.get_temp::<Slide>(id));
    let s = match kept {
        Some(s) if s.to == to => s,
        // Shown at once the first time, else from where it is now.
        _ => {
            let s = match kept {
                Some(k) => Slide { from: k.at(now), to, start: now },
                None => Slide { from: to, to, start: now - SLIDE_TIME },
            };
            ui.data_mut(|d| d.insert_temp(id, s));
            s
        }
    };
    if now - s.start < SLIDE_TIME {
        ui.ctx().request_repaint();
    }
    s.at(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mark's place at `time` (seconds), heading to `to`.
    fn slide_at(ctx: &egui::Context, time: f64, to: (f32, f32)) -> (f32, f32) {
        let mut at = (f32::NAN, f32::NAN);
        let input = egui::RawInput { time: Some(time), ..Default::default() };
        ctx.run_ui(input, |ui| at = slide(ui, egui::Id::unique("test_slide"), to)).textures_delta.clear();
        at
    }

    #[test]
    fn the_mark_is_shown_at_once_then_slides_to_the_value_chosen() {
        let ctx = egui::Context::default();
        let (a, b) = ((0.0, 26.0), (52.0, 78.0));
        assert_eq!(slide_at(&ctx, 1.0, a), a, "no slide the first time");
        assert_eq!(slide_at(&ctx, 1.1, a), a);
        let start = slide_at(&ctx, 1.1 + SLIDE_TIME / 2.0, b);
        assert_eq!(start, a, "starts where it was");
        let half = slide_at(&ctx, 1.1 + SLIDE_TIME, b);
        assert!(a.0 < half.0 && half.0 < b.0 && half.1 - half.0 == 26.0, "on its way: {half:?}");
        assert_eq!(slide_at(&ctx, 1.1 + 2.0 * SLIDE_TIME, b), b);
    }
}
