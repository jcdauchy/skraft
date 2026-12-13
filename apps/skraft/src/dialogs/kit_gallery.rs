//! The kit's gallery (docs/ui/interface.md#the-kits-gallery): every widget of the kit, drawn by
//! the kit itself in its states, each under the call that draws it — a tab a family. Opened by
//! « Galerie du kit » (the Débogage menu: a dev build, `SKRAFT_DEBUG`, `?debug` on the web). A widget the kit
//! gains comes here too: a test checks it (`kit/guard.rs`).
//!
//! The captions under the specimens are code (`Look::Framed`, `.lit(true)`), not texts of the
//! interface: they are not translated.

use skraft_i18n::t;
use skraft_model::{Document, FastSet};
use skraft_theme::Theme;

use crate::commands::CommandView;
use crate::kit::style::{self, BAR_BUTTON, BAR_ICON, Tip};
use crate::kit::widgets::color::{Rgb, color_box, paint_swatch};
use crate::kit::widgets::{
    ActionBox, AttrEvent, AttrRow, AttrTexts, BlockLook, BoxAnswer, ChoiceList, Corners, Face, Field, FieldLook, Fold, FormField,
    FormValue, IconButton, Keycaps, LabelButton, Look, MenuEntry, MenuFace, ModalBox, PinEvent, PinItem, PinMenu, PinTexts, PresetMenu,
    RENAMING, Segment, SizeEvent, SizeRow, SizeTexts, SortEvent, SortRow, SortTexts, StdKey, TabStrip, TabsAlign, TabsGround, TextButton,
    Tick, TreeLine, badge, badge_button, band_block, bar_menu, card_slide, card_slides, card_title, choice_bar, choice_field, choice_item,
    command_item, confirm_buttons, count_badge, cut_label, drop_up, form, form_columns, framed_field, info_mark, info_separator,
    key_toggle, keycaps, keypad, linked_badge, linked_mark, live_area, live_field, live_link, option_button, picture_badge, pin_list,
    pin_menu, rename_field, segmented, segmented_sized, size_input, size_list, sort_list, start_rename, std_attributes, tick, tile_outline,
    tree_line, tree_row, unpin_menu, warning, warning_box, warning_flag,
};
use crate::kit::{icons, overlay, search};

/// The gallery's families, a tab each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Buttons,
    Choices,
    Fields,
    Menus,
    Rows,
    Marks,
    Colors,
    Frames,
    Overlays,
}

impl Tab {
    const ALL: [Tab; 9] =
        [Tab::Buttons, Tab::Choices, Tab::Fields, Tab::Menus, Tab::Rows, Tab::Marks, Tab::Colors, Tab::Frames, Tab::Overlays];

    fn label(self) -> String {
        match self {
            Tab::Buttons => t!("gallery.tab.buttons"),
            Tab::Choices => t!("gallery.tab.choices"),
            Tab::Fields => t!("gallery.tab.fields"),
            Tab::Menus => t!("gallery.tab.menus"),
            Tab::Rows => t!("gallery.tab.rows"),
            Tab::Marks => t!("gallery.tab.marks"),
            Tab::Colors => t!("gallery.tab.colors"),
            Tab::Frames => t!("gallery.tab.frames"),
            Tab::Overlays => t!("gallery.tab.overlays"),
        }
    }

    /// Its tab's handle (docs/control-protocol.md).
    fn handle(self) -> &'static str {
        match self {
            Tab::Buttons => "gallery:tab:buttons",
            Tab::Choices => "gallery:tab:choices",
            Tab::Fields => "gallery:tab:fields",
            Tab::Menus => "gallery:tab:menus",
            Tab::Rows => "gallery:tab:rows",
            Tab::Marks => "gallery:tab:marks",
            Tab::Colors => "gallery:tab:colors",
            Tab::Frames => "gallery:tab:frames",
            Tab::Overlays => "gallery:tab:overlays",
        }
    }
}

/// The gallery's state while it is open: what its specimens were set to.
#[derive(Clone, Debug)]
pub struct KitGallery {
    tab: Tab,
    toggle: bool,
    segment: usize,
    segment_icon: usize,
    choice: usize,
    checks: [bool; 2],
    picked: Option<String>,
    framed: String,
    live: String,
    /// The lines and the link of `live_area` and `live_link`.
    area: String,
    link: String,
    form: [String; 2],
    form_choice: usize,
    form_list: usize,
    form_rows: Vec<[String; 2]>,
    /// The values at standards: each row's standard (none: the default), amount, unit.
    attributes: Vec<(Option<usize>, String, usize)>,
    /// A sort's keys, each its name (one, two, three) and its direction.
    sort_keys: Vec<(usize, bool)>,
    search: String,
    keypad: String,
    color: Rgb,
    folds: FastSet<egui::Id>,
    selected: usize,
    names: [String; 4],
    pinned: [bool; 3],
    strip: usize,
    /// The modifier keys of `key_toggle` (⇧ on).
    keys: [bool; 4],
    /// The presets' specimens: their own presets (not the user's), the settings they fill.
    presets: crate::presets::Presets,
    preset_menu: PresetMenu,
    box_menu: PresetMenu,
    sample: Sample,
    box_open: bool,
    /// The `drop_up` specimen's menu, open at this point.
    drop_up: Option<egui::Pos2>,
    question_open: bool,
}

/// The settings of the presets' specimens.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Sample {
    kerf: f64,
    stages: usize,
}

impl crate::presets::Preset for Sample {
    const DICTIONARY: &'static str = "gallery";
    fn origin(units: &skraft_model::Units) -> Self {
        Sample { kerf: if crate::presets::imperial(units) { 3.175 } else { 3.2 }, stages: 1 }
    }
}

impl Default for KitGallery {
    fn default() -> Self {
        let mut folds = FastSet::default();
        folds.insert(fold_key(0));
        folds.insert(fold_key(1));
        KitGallery {
            tab: Tab::Buttons,
            toggle: true,
            segment: 0,
            segment_icon: 1,
            choice: 0,
            checks: [true, false],
            picked: None,
            framed: "120".to_owned(),
            live: t!("gallery.sample.name"),
            area: "Chêne blanc, quartier\nséché à 12 %".to_owned(),
            link: "https://skraft.app".to_owned(),
            form: ["600".to_owned(), "18".to_owned()],
            form_choice: 0,
            form_list: 0,
            form_rows: vec![["2500".to_owned(), "4".to_owned()], ["1200".to_owned(), String::new()]],
            attributes: vec![(None, "12".to_owned(), 0), (Some(1), "15,5".to_owned(), 1)],
            sort_keys: vec![(0, true), (1, false), (2, true)],
            search: String::new(),
            keypad: String::new(),
            color: [196, 152, 98],
            folds,
            selected: 1,
            names: [t!("gallery.sample.module"), t!("gallery.sample.part"), t!("gallery.sample.body"), t!("gallery.sample.hidden")],
            pinned: [true, false, true],
            strip: 0,
            keys: [true, false, false, false],
            presets: crate::presets::Presets::default(),
            preset_menu: PresetMenu::default(),
            box_menu: PresetMenu::default(),
            sample: <Sample as crate::presets::Preset>::origin(&skraft_model::Units::default()),
            box_open: false,
            drop_up: None,
            question_open: false,
        }
    }
}

pub fn window_id() -> egui::Id {
    egui::Id::unique("kit_gallery")
}

/// The window, while `state` is: `views` the commands as they show now (the menus' rows),
/// `theme` the 3D view's (the selection rectangle), `doc` the document shown (its materials).
pub fn show(ctx: &egui::Context, state: &mut Option<KitGallery>, views: &[CommandView], theme: &Theme, doc: Option<&Document>) {
    let Some(g) = state else { return };
    let mut open = true;
    // One width, its content's: a window egui may resize grows with a content taking the width
    // it is given, a little more at each frame.
    let width = style::window_width(ctx, WINDOW);
    style::app_window(ctx, t!("gallery.title"), window_id(), &mut open, WINDOW, style::WindowPlace::Top)
        .resizable([false, true])
        .min_width(width)
        .max_width(width)
        .default_size([width, 720.0])
        .min_height(300.0)
        .show(ctx, |ui| {
            let labels: Vec<String> = Tab::ALL.iter().map(|t| t.label()).collect();
            let ids: Vec<egui::Id> = Tab::ALL.iter().map(|t| window_id().with(t.handle())).collect();
            let handles: Vec<&'static str> = Tab::ALL.iter().map(|t| t.handle()).collect();
            let shown = Tab::ALL.iter().position(|t| *t == g.tab);
            // Up to the title bar's line, as the journal's.
            let m = ui.style().spacing.window_margin;
            let inset = egui::Margin { top: m.top + ui.spacing().item_spacing.y as i8, ..m };
            if let Some(k) = TabStrip::new(&labels, &ids, shown).inset(inset).corners(Corners::Square).handles(&handles).show(ui) {
                g.tab = Tab::ALL[k];
            }
            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                ui.set_width(NAME + BODY);
                match g.tab {
                    Tab::Buttons => buttons(ui, g),
                    Tab::Choices => choices(ui, g),
                    Tab::Fields => fields(ui, g),
                    Tab::Menus => menus(ui, g, views),
                    Tab::Rows => rows(ui, g),
                    Tab::Marks => marks(ui, doc),
                    Tab::Colors => colors(ui, g),
                    Tab::Frames => frames(ui),
                    Tab::Overlays => overlays(ui, theme),
                }
            });
        });
    if !open {
        *state = None;
        crate::kit::style::app_window_closed(ctx, window_id());
    }
}

/// The column of the widgets' names (points).
const NAME: f32 = 170.0;
/// The specimens' grid: a cell's width, the gap ending it, how many in a row (points).
const CELL: f32 = 100.0;
const GAP: f32 = 12.0;
const COLUMNS: f32 = 6.0;
/// The specimens' column.
const BODY: f32 = COLUMNS * CELL;
/// The window's width: its two columns and the room of a scroll bar.
const WINDOW: f32 = NAME + BODY + 18.0;

/// The width of what fills `span` cells of the grid.
fn width(span: usize) -> f32 {
    span as f32 * CELL - GAP
}

/// One widget, a row of the gallery: its names (split at « · », one a line) in the left column,
/// what `add` lays in the right one, a line under them.
fn entry(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(8.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let size = egui::TextStyle::Body.resolve(ui.style()).size;
        let ink = ui.visuals().strong_text_color();
        ui.allocate_ui_with_layout(egui::vec2(NAME, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(NAME - GAP);
            for part in name.split(" · ") {
                ui.add(egui::Label::new(egui::RichText::new(part).font(egui::FontId::monospace(size)).color(ink)).wrap());
            }
        });
        ui.allocate_ui_with_layout(egui::vec2(BODY, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(BODY);
            ui.spacing_mut().item_spacing.x = GAP;
            add(ui);
        });
    });
    ui.add_space(8.0);
    ui.separator();
}

/// Specimens side by side in the grid's cells, their tops lined up, wrapped to the column.
fn row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true), |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(GAP, 12.0);
        add(ui);
    });
}

/// A specimen in `span` cells, centred in them: what `add` draws, the call drawing it under it.
fn specimen<R>(ui: &mut egui::Ui, span: usize, call: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    cells(ui, span, egui::Align::Center, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let r = add(ui);
        ui.add(egui::Label::new(egui::RichText::new(call).monospace().small().weak()).wrap());
        r
    })
}

/// An empty cell: the cells after it stay in their columns.
fn blank(ui: &mut egui::Ui) {
    ui.allocate_exact_size(egui::vec2(width(1), 0.0), egui::Sense::hover());
}

/// What `add` lays top-down in `span` cells, as wide, from their left.
fn block<R>(ui: &mut egui::Ui, span: usize, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    cells(ui, span, egui::Align::Min, add)
}

/// What `add` lays top-down in `span` cells, as wide, aligned by `align`.
fn cells<R>(ui: &mut egui::Ui, span: usize, align: egui::Align, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(egui::vec2(width(span), 0.0), egui::Layout::top_down(align), |ui| {
        ui.set_width(width(span));
        add(ui)
    })
    .inner
}

/// A rect of `size` laid out for a painter's specimen.
fn space(ui: &mut egui::Ui, size: egui::Vec2) -> egui::Rect {
    ui.allocate_exact_size(size, egui::Sense::hover()).0
}

fn buttons(ui: &mut egui::Ui, g: &mut KitGallery) {
    entry(ui, "IconButton", |ui| {
        for (look, name, lights) in
            [(Look::Plain, "Plain", false), (Look::Framed, "Framed", true), (Look::Veil, "Veil", true), (Look::Bar, "Bar", true)]
        {
            row(ui, |ui| {
                let button = || IconButton::new(icons::CUBOID, BAR_BUTTON, BAR_ICON).look(look);
                specimen(ui, 1, &format!("Look::{name}"), |ui| button().show(ui));
                if lights {
                    specimen(ui, 1, ".lit(true)", |ui| button().lit(true).show(ui));
                } else {
                    blank(ui);
                }
                specimen(ui, 1, ".enabled(false)", |ui| button().enabled(false).show(ui));
                match name {
                    "Plain" => drop(specimen(ui, 1, ".inert(true)", |ui| button().inert(true).show(ui).tip(t!("gallery.sample.tip")))),
                    "Veil" => drop(specimen(ui, 1, ".natural()", |ui| {
                        IconButton::new(icons::APP, BAR_BUTTON, BAR_ICON).look(look).natural().show(ui)
                    })),
                    _ => {}
                }
            });
        }
        row(ui, |ui| {
            specimen(ui, 1, ".show_at(rect, id)", |ui| {
                let rect = space(ui, egui::Vec2::splat(BAR_BUTTON));
                IconButton::new(icons::CLOSE, BAR_BUTTON, 12.0).show_at(ui, rect, window_id().with("show_at"))
            });
        });
    });
    entry(ui, "TextButton", |ui| {
        row(ui, |ui| {
            let label = t!("gallery.sample.label");
            specimen(ui, 1, "new(label)", |ui| TextButton::new(&label).show(ui));
            specimen(ui, 1, ".icon(icons::ADD)", |ui| TextButton::new(&label).icon(icons::ADD).show(ui));
            specimen(ui, 1, ".lit(true)", |ui| TextButton::new(&label).lit(true).show(ui));
            specimen(ui, 1, ".enabled(false)", |ui| TextButton::new(&label).enabled(false).show(ui));
            specimen(ui, 1, ".small()", |ui| TextButton::new(&label).small().show(ui));
            specimen(ui, 1, ".small().icon(…)", |ui| TextButton::new(&label).small().icon(icons::ADD).show(ui));
        });
        row(ui, |ui| {
            let label = t!("gallery.sample.label");
            specimen(ui, 2, ".min_size(…)", |ui| TextButton::new(&label).min_size(egui::vec2(120.0, 0.0)).show(ui));
            specimen(ui, 2, ".size(…)", |ui| TextButton::new(t!("gallery.sample.long")).size(egui::vec2(120.0, 22.0)).show(ui));
            specimen(ui, 1, ".small().plain()", |ui| TextButton::new(&label).small().plain().icon(icons::ADD).show(ui));
        });
    });
    entry(ui, "warning_flag", |ui| {
        row(ui, |ui| {
            let label = t!("gallery.sample.label");
            specimen(ui, 2, "warning_flag(text, None)", |ui| warning_flag(ui, &label, None));
            specimen(ui, 2, "warning_flag(text, Some(action))", |ui| {
                warning_flag(ui, &label, Some((icons::ADD, t!("gallery.sample.tip"))))
            });
        });
    });
    entry(ui, "LabelButton", |ui| {
        row(ui, |ui| {
            for (main, call) in [(true, "new(…, main: true)"), (false, "new(…, main: false)")] {
                specimen(ui, 2, call, |ui| {
                    let b = LabelButton::new(ui, icons::CUBOID, t!("gallery.sample.label"), main);
                    let rect = space(ui, egui::vec2(b.width(), 40.0));
                    b.show_at(ui, rect, if main { "gallery:label_button:main" } else { "gallery:label_button" })
                });
            }
        });
    });
    entry(ui, "confirm_buttons", |ui| {
        row(ui, |ui| {
            for (enabled, call) in [(true, "enabled: true"), (false, "enabled: false")] {
                specimen(ui, 3, call, |ui| {
                    ui.allocate_ui(egui::vec2(width(3), 26.0), |ui| {
                        confirm_buttons(ui, "gallery:confirm", t!("gallery.sample.ok"), enabled, t!("gallery.sample.cancel"))
                    })
                });
            }
        });
    });
    entry(ui, "bar_menu", |ui| {
        row(ui, |ui| {
            let items = |ui: &mut egui::Ui| {
                MenuEntry::new(t!("gallery.sample.item")).show(ui);
                MenuEntry::new(t!("gallery.sample.item")).shortcut("⌘E").show(ui);
            };
            specimen(ui, 1, "MenuFace::Text", |ui| {
                bar_menu(ui, MenuFace::Text { label: t!("gallery.sample.menu"), padding: 8.0 }, BAR_BUTTON, items)
            });
            specimen(ui, 1, "MenuFace::Image", |ui| {
                let image = egui::Image::new(icons::REMOTE).fit_to_exact_size(egui::Vec2::splat(16.0)).tint(ui.visuals().text_color());
                bar_menu(ui, MenuFace::Image(image), BAR_BUTTON, items)
            });
        });
    });
    entry(ui, "option_button", |ui| {
        row(ui, |ui| {
            let (label, tip) = (t!("gallery.sample.label"), t!("gallery.sample.tip"));
            specimen(ui, 1, "icon: None", |ui| {
                if option_button(ui, "gallery:option", g.toggle, &label, &tip, None, None) {
                    g.toggle = !g.toggle;
                }
            });
            specimen(ui, 1, "icon: Some(\"mirror\")", |ui| {
                if option_button(ui, "gallery:option_icon", g.toggle, &label, &tip, Some("mirror"), None) {
                    g.toggle = !g.toggle;
                }
            });
            specimen(ui, 1, "selected: false", |ui| option_button(ui, "gallery:option_off", false, &label, &tip, Some("mirror"), None));
            specimen(ui, 1, "swatch: Some(rgb)", |ui| {
                option_button(ui, "gallery:option_swatch", true, &label, &tip, Some("pick_material"), Some(g.color))
            });
        });
    });
}

fn choices(ui: &mut egui::Ui, g: &mut KitGallery) {
    let values = [t!("gallery.sample.one"), t!("gallery.sample.two"), t!("gallery.sample.three")];
    let tip = t!("gallery.sample.tip");
    entry(ui, "segmented", |ui| {
        row(ui, |ui| {
            specimen(ui, 2, "Segment::new(label, …)", |ui| {
                let segments: Vec<Segment> = values.iter().enumerate().map(|(k, v)| Segment::new(v, &tip, None, k == g.segment)).collect();
                if let Some(k) = segmented(ui, window_id().with("text"), &segments, |k| format!("gallery:segment:{k}")) {
                    g.segment = k;
                }
            });
            specimen(ui, 2, "Segment::new(…, Some(icon), …)", |ui| {
                let names = ["copy_measure_outside", "copy_measure_centered", "copy_measure_inside"];
                let segments: Vec<Segment> =
                    names.iter().zip(&values).enumerate().map(|(k, (n, v))| Segment::new(v, &tip, Some(n), k == g.segment_icon)).collect();
                if let Some(k) = segmented(ui, window_id().with("icons"), &segments, |k| format!("gallery:segment_icon:{k}")) {
                    g.segment_icon = k;
                }
            });
            specimen(ui, 2, ".enabled(false)", |ui| {
                let segments: Vec<Segment> =
                    values.iter().enumerate().map(|(k, v)| Segment::new(v, &tip, None, k == 0).enabled(k != 2)).collect();
                segmented(ui, window_id().with("disabled"), &segments, |k| format!("gallery:segment_off:{k}"))
            });
            specimen(ui, 2, "segmented_sized(…, (22, 14))", |ui| {
                let segments = [Segment::image(&values[0], &tip, icons::GRID, true), Segment::image(&values[1], &tip, icons::VIEWS, false)];
                segmented_sized(ui, window_id().with("sized"), &segments, (22.0, 14.0), |k| format!("gallery:segment_sized:{k}"))
            });
        });
    });
    entry(ui, "ChoiceList", |ui| {
        row(ui, |ui| {
            specimen(ui, 2, "new(salt, shown)", |ui| {
                ChoiceList::new("gallery_choice", values[g.choice].clone()).width(width(2)).show(ui, |list| {
                    for (k, v) in values.iter().enumerate() {
                        list.value(&mut g.choice, k, v);
                    }
                })
            });
            specimen(ui, 2, "new(salt, \"\")", |ui| ChoiceList::new("gallery_choice_none", "").width(width(2)).show(ui, |_| {}));
            let color = g.color;
            specimen(ui, 2, ".lead(paint)", |ui| {
                ChoiceList::new("gallery_choice_lead", values[0].clone())
                    .width(width(2))
                    .lead(move |ui, r| paint_swatch(ui, r, Some(color), egui::Stroke::new(1.0, ui.visuals().text_color())))
                    .show(ui, |list| {
                        for (k, v) in values.iter().enumerate() {
                            let mark = style::menu_mark(move |ui, r, ink| paint_swatch(ui, r, Some(color), egui::Stroke::new(1.0, ink)));
                            list.item_lead(k == 0, mark, v.clone());
                        }
                        list.separator();
                        list.item(false, t!("gallery.sample.item"));
                    })
            });
            specimen(ui, 2, ".keep_open() + check", |ui| {
                ChoiceList::new("gallery_choice_checks", values[0].clone()).width(width(2)).keep_open().show(ui, |list| {
                    let [a, b] = &mut g.checks;
                    list.check(a, &values[0], None);
                    list.check(b, &values[1], Some(*a));
                })
            });
            specimen(ui, 2, "choice_field", |ui| {
                if let Some(p) = choice_field(ui, window_id().with("field"), g.picked.as_deref(), &values, width(2)) {
                    g.picked = Some(p);
                }
            });
        });
    });
    entry(ui, "choice_item", |ui| {
        row(ui, |ui| {
            specimen(ui, 2, "choice_item(ui, on, label)", |ui| {
                ui.vertical(|ui| {
                    for (k, v) in values.iter().enumerate() {
                        if choice_item(ui, k == g.choice, v).clicked() {
                            g.choice = k;
                        }
                    }
                })
            });
        });
    });
    entry(ui, "tick", |ui| {
        row(ui, |ui| {
            specimen(ui, 1, "Tick::No", |ui| tick(ui, Tick::No));
            specimen(ui, 1, "Tick::Yes", |ui| tick(ui, Tick::Yes));
            specimen(ui, 1, "Tick::Covered", |ui| tick(ui, Tick::Covered));
        });
    });
}

fn fields(ui: &mut egui::Ui, g: &mut KitGallery) {
    let field = |align, lit, addon| Field {
        hint: None,
        tip: None,
        width: width(2),
        align,
        lit,
        bad: false,
        addon,
        blur_applies: true,
        empty_applies: false,
        handle: None,
        reset: None,
    };
    entry(ui, "framed_field", |ui| {
        row(ui, |ui| {
            let right = egui::Align2::RIGHT_CENTER;
            let x = ("X", crate::workspaces::common::viewport::color(skraft_theme::AXIS_X));
            let value = g.framed.clone();
            let a = specimen(ui, 2, "align: RIGHT_CENTER", |ui| {
                framed_field(ui, window_id().with(1), &value, &value, field(right, false, None))
            });
            let b = specimen(ui, 2, "align: LEFT_CENTER", |ui| {
                let name = g.live.clone();
                framed_field(ui, window_id().with(2), &name, &name, field(egui::Align2::LEFT_CENTER, false, None))
            });
            let c = specimen(ui, 2, "lit: true", |ui| framed_field(ui, window_id().with(3), &value, &value, field(right, true, None)));
            let d = specimen(ui, 2, "addon: Some((\"X\", red))", |ui| {
                framed_field(ui, window_id().with(4), &value, &value, field(right, false, Some(x)))
            });
            specimen(ui, 2, "hint: Some(…)", |ui| {
                framed_field(ui, window_id().with(5), "", "", Field { hint: Some("18"), ..field(right, false, None) })
            });
            if let Some(v) = b {
                g.live = v;
            }
            if let Some(v) = a.or(c).or(d) {
                g.framed = v;
            }
        });
    });
    entry(ui, "live_field", |ui| {
        row(ui, |ui| {
            let look = |bad| FieldLook {
                hint: None,
                tip: None,
                width: width(2),
                align: egui::Align2::LEFT_CENTER,
                lit: false,
                bad,
                addon: None,
                unit: "",
                handle: None,
                reset: None,
            };
            specimen(ui, 2, "bad: false", |ui| live_field(ui, window_id().with("live"), &mut g.live, look(false)));
            let mut bad = "12,,5".to_owned();
            specimen(ui, 2, "bad: true (FieldLook::bad)", |ui| live_field(ui, window_id().with("bad"), &mut bad, look(true)));
        });
    });
    entry(ui, "live_area · live_link", |ui| {
        row(ui, |ui| {
            let look = |align| FieldLook {
                hint: None,
                tip: None,
                width: width(2),
                align,
                lit: false,
                bad: false,
                addon: None,
                unit: "",
                handle: None,
                reset: None,
            };
            specimen(ui, 2, "live_area(…, 3)", |ui| {
                live_area(ui, window_id().with("area"), &mut g.area, look(egui::Align2::LEFT_TOP), 3)
            });
            specimen(ui, 2, "live_link", |ui| live_link(ui, window_id().with("link"), &mut g.link, look(egui::Align2::LEFT_CENTER)));
        });
    });
    entry(ui, "cut_label", |ui| {
        row(ui, |ui| {
            specimen(ui, 2, "cut_label(ui, text, 140.0)", |ui| cut_label(ui, t!("gallery.sample.long"), width(2)));
        });
    });
    entry(ui, "form · FormField · FormValue", |ui| {
        block(ui, 4, |ui| form_specimen(ui, g));
    });
    entry(ui, "size_list", |ui| {
        block(ui, 4, |ui| {
            let (length, across, add, remove) =
                (t!("gallery.sample.length"), t!("gallery.sample.width"), t!("gallery.sample.item"), t!("gallery.sample.unpin"));
            let none = t!("gallery.sample.hidden");
            let texts = SizeTexts {
                unit: "mm",
                quantity: "×",
                hints: [&length, &across, "∞"],
                none: &none,
                add: &add,
                remove: &remove,
                help: &none,
            };
            let mut rows: Vec<SizeRow> = g
                .form_rows
                .iter_mut()
                .map(|[l, q]| {
                    let bad = (l.trim().parse::<f64>().is_err() && !l.is_empty(), false);
                    SizeRow { dims: vec![l], quantity: Some(q), bad }
                })
                .collect();
            match size_list(ui, "gallery:sizes", &texts, None, true, &mut rows) {
                Some(SizeEvent::Add) => g.form_rows.push(Default::default()),
                Some(SizeEvent::Remove(k)) => {
                    g.form_rows.remove(k);
                }
                Some(SizeEvent::Move(from, to)) => crate::kit::widgets::move_row(&mut g.form_rows, from, to),
                _ => {}
            }
        });
    });
    entry(ui, "sort_list · SortRow · SortTexts · SortEvent", |ui| {
        block(ui, 4, |ui| {
            let names = [t!("gallery.sample.one"), t!("gallery.sample.two"), t!("gallery.sample.three")];
            let labels: Vec<&String> = g.sort_keys.iter().map(|(k, _)| &names[*k]).collect();
            let rows: Vec<SortRow> =
                g.sort_keys.iter().zip(&labels).map(|((_, ascending), label)| SortRow { label, ascending: *ascending }).collect();
            let (up, down) = (t!("gallery.sample.tip"), t!("gallery.sample.long"));
            match sort_list(ui, "gallery:sort", &SortTexts { ascending: &up, descending: &down }, &rows) {
                Some(SortEvent::Move(from, to)) => crate::kit::widgets::move_row(&mut g.sort_keys, from, to),
                Some(SortEvent::Flip(k)) => g.sort_keys[k].1 = !g.sort_keys[k].1,
                None => {}
            }
        });
    });
    entry(ui, "std_attributes · AttrRow · AttrTexts · AttrEvent", |ui| {
        block(ui, 4, |ui| {
            let key = |first: &str, then: Option<&str>| StdKey { first: first.to_owned(), then: then.map(str::to_owned) };
            let keys = [key("18 mm", None), key("18 mm", Some("2800 mm x 2070 mm")), key("22 mm", None)];
            let units = ["€/m²".to_owned(), "€/m³".to_owned(), "€/ft²".to_owned()];
            let (label, add, remove) = (t!("gallery.sample.one"), t!("gallery.sample.item"), t!("gallery.sample.unpin"));
            let texts = AttrTexts { label: &label, add: &add, remove: &remove, help: &add };
            let mut rows: Vec<AttrRow> = g
                .attributes
                .iter_mut()
                .map(|(key, amount, unit)| {
                    let bad = !amount.is_empty() && amount.replace(',', ".").parse::<f64>().is_err();
                    AttrRow { key: *key, amount, unit: *unit, units: &units, imperial_from: 2, bad }
                })
                .collect();
            // In a form of 6 columns of labels (`form_columns`), as values at standards are.
            let event =
                form_columns(ui, 6.0, |f| f.wide(|ui, labels| std_attributes(ui, "gallery:attributes", &texts, labels, &keys, &mut rows)));
            match event {
                Some(AttrEvent::Add) => {
                    let used: Vec<usize> = g.attributes.iter().filter_map(|a| a.0).collect();
                    if let Some(free) = (0..keys.len()).find(|k| !used.contains(k)) {
                        g.attributes.push((Some(free), String::new(), 0));
                    }
                }
                Some(AttrEvent::Remove(k)) => {
                    g.attributes.remove(k);
                }
                Some(AttrEvent::Key(k, i)) => g.attributes[k].0 = Some(i),
                Some(AttrEvent::Unit(k, i)) => g.attributes[k].2 = i,
                Some(AttrEvent::Move(from, to)) => crate::kit::widgets::move_row(&mut g.attributes, from, to),
                None => {}
            }
        });
    });
    entry(ui, "size_input", |ui| {
        block(ui, 3, |ui| {
            let (length, across) = (t!("gallery.sample.length"), t!("gallery.sample.width"));
            let [l, w] = &mut g.form;
            size_input(ui, "gallery:size", "mm", [&length, &across], vec![l, w], false);
        });
    });
    entry(ui, "choice_bar", |ui| {
        block(ui, 4, |ui| {
            let icons = [icons::CUTTING_BARS, icons::CUTTING_GUILLOTINE, icons::SOLID];
            let names = [t!("gallery.sample.one"), t!("gallery.sample.two"), t!("gallery.sample.three")];
            let segments: Vec<Segment> = names
                .iter()
                .zip(icons)
                .enumerate()
                .map(|(i, (n, icon))| Segment::image(n, "", icon, i == g.form_choice).enabled(i != 2))
                .collect();
            let id = window_id().with("choice_bar");
            if let Some(i) = choice_bar(ui, id, &t!("gallery.sample.label"), &segments, |i| format!("gallery:choice_bar:{i}")) {
                g.form_choice = i;
            }
        });
    });
    entry(ui, "warning_box", |ui| {
        block(ui, 4, |ui| warning_box(ui, &t!("gallery.sample.warning")));
    });
    entry(ui, "search::field", |ui| {
        block(ui, 4, |ui| {
            search::field(ui, window_id().with("search"), "gallery", &mut g.search, |ui, side| {
                IconButton::new(icons::SETTINGS, side, 14.0).show(ui);
            });
        });
    });
    entry(ui, "keypad", |ui| {
        row(ui, |ui| {
            specimen(ui, 3, "keypad(ui, &mut text)", |ui| {
                ui.label(if g.keypad.is_empty() { "—".to_owned() } else { g.keypad.clone() });
                if keypad(ui, &mut g.keypad).is_some_and(|a| a == crate::kit::widgets::KeypadAct::Enter) {
                    g.keypad.clear();
                }
            });
        });
    });
}

/// A whole form: two sections, a list and what depends on its value.
fn form_specimen(ui: &mut egui::Ui, g: &mut KitGallery) {
    let names = [t!("gallery.sample.one"), t!("gallery.sample.two"), t!("gallery.sample.three")];
    let KitGallery { form: texts, form_choice: choice, form_list: list, .. } = g;
    let [length, across] = texts;
    let wrong = |text: &str| text.trim().parse::<f64>().is_err();
    form(ui, |f| {
        f.section(&t!("gallery.sample.section"));
        let (l, w) = (t!("gallery.sample.length"), t!("gallery.sample.width"));
        let field = |label, lit, bad, handle| FormField { label, unit: "mm", lit, bad, handle, help: "" };
        f.number(window_id().with("form_length"), length, field(&l, false, wrong(length), "gallery:form2:length"));
        let values = names.clone().map(|label| FormValue { label, help: t!("gallery.sample.tip"), enabled: true });
        if let Some(i) = f.list(&t!("gallery.sample.name"), &values, *list, "gallery:form2:list") {
            *list = i;
        }
        f.note(t!("gallery.sample.note"));
        f.section(&t!("gallery.sample.card"));
        let values = names.clone().map(|label| FormValue { label, help: t!("gallery.sample.tip"), enabled: true });
        if let Some(i) = f.list(&t!("gallery.sample.label"), &values, *choice, "gallery:form2:choice") {
            *choice = i;
        }
        if *choice == 1 {
            f.under(|f| f.number(window_id().with("form_width"), across, field(&w, false, wrong(across), "gallery:form2:width")));
        }
    });
}

fn menus(ui: &mut egui::Ui, g: &mut KitGallery, views: &[CommandView]) {
    // A menu's frame and style, as the popups draw theirs: the rows below as in a menu.
    let menu_frame = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui)| {
        ui.scope(|ui| {
            style::menu(ui.style_mut());
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| add(ui));
            });
        });
    };
    let item = t!("gallery.sample.item");
    entry(ui, "MenuEntry", |ui| {
        row(ui, |ui| {
            specimen(ui, 3, "new · .icon · .shortcut · .enabled(false) · .tip", |ui| {
                menu_frame(ui, &mut |ui| {
                    MenuEntry::new(&item).show(ui);
                    MenuEntry::new(&item).icon(icons::VIEW_TOP).show(ui);
                    MenuEntry::new(&item).shortcut("⌘E").show(ui);
                    MenuEntry::new(&item).enabled(false).show(ui);
                    MenuEntry::new(&item).tip(t!("gallery.sample.tip")).handle("gallery:menu_entry").show(ui);
                })
            });
            specimen(ui, 3, "style::menu_item(…, check, column) · menu_item_lead", |ui| {
                let color = g.color;
                menu_frame(ui, &mut |ui| {
                    ui.add(style::menu_item(&item, Some(true), true));
                    ui.add(style::menu_item(&item, Some(false), true));
                    ui.add(style::menu_item(&item, None, true));
                    let mark = style::menu_mark(move |ui, r, ink| paint_swatch(ui, r, Some(color), egui::Stroke::new(1.0, ink)));
                    ui.add(style::menu_item_lead(mark, &item));
                })
            });
        });
    });
    entry(ui, "drop_up", |ui| {
        row(ui, |ui| {
            specimen(ui, 3, "drop_up(ctx, id, (view, at, pivot), title, rows)", |ui| {
                let open = TextButton::new(t!("gallery.sample.drop_up_open")).show(ui);
                crate::kit::handles::publish(|| "gallery:drop_up".to_owned(), open.rect);
                if open.clicked() {
                    g.drop_up = Some(open.rect.left_top());
                }
                if let Some(at) = g.drop_up {
                    let view = ui.ctx().content_rect();
                    let title = t!("gallery.sample.menu");
                    let shown = drop_up(ui.ctx(), "gallery_drop_up", (view, at, egui::Align2::LEFT_BOTTOM), Some(&title), |ui| {
                        let a = MenuEntry::new(&item).icon(icons::VIEW_TOP).show(ui);
                        let b = MenuEntry::new(&item).icon(icons::SOLID).show(ui);
                        a || b
                    });
                    if shown.inner || shown.pressed_off {
                        g.drop_up = None;
                    }
                }
            });
        });
    });
    entry(ui, "command_item", |ui| {
        row(ui, |ui| {
            specimen(ui, 3, "command_item(ui, view, column: true)", |ui| {
                menu_frame(ui, &mut |ui| {
                    for id in ["view.grid", "view.axes", "edit.undo", "app.preferences"] {
                        if let Some(v) = views.iter().find(|v| v.id == id) {
                            command_item(ui, v, true);
                        }
                    }
                })
            });
        });
    });
    let texts =
        PinTexts { tip: |on| if on { t!("gallery.sample.unpin") } else { t!("gallery.sample.pin") }, note: || t!("gallery.sample.note") };
    let ids = ["view.grid", "view.axes", "view.guides"];
    let pin_items = |pinned: [bool; 3]| -> Vec<PinItem<'_>> {
        ids.iter().zip(pinned).filter_map(|(id, p)| views.iter().find(|v| v.id == *id).map(|v| PinItem::command(v, p))).collect()
    };
    entry(ui, "pin_list · pin_menu · unpin_menu", |ui| {
        row(ui, |ui| {
            for (checks, call) in [(false, "pin_list(…, checks: false)"), (true, "pin_list(…, checks: true)")] {
                specimen(ui, 4, call, |ui| {
                    menu_frame(ui, &mut |ui| {
                        if let Some(PinEvent::Pin(id)) = pin_list(ui, &pin_items(g.pinned), checks, &texts)
                            && let Some(k) = ids.iter().position(|i| *i == id)
                        {
                            g.pinned[k] = !g.pinned[k];
                        }
                    })
                });
            }
            specimen(ui, 2, "pin_menu (click) · unpin_menu (right click)", |ui| {
                let r = IconButton::new(icons::GRID, BAR_BUTTON, BAR_ICON).look(Look::Bar).show(ui);
                let menu = PinMenu { id: window_id().with("pin_menu"), align: None, checks: false, texts: PinTexts { ..texts } };
                if let Some(PinEvent::Pin(id)) = pin_menu(&r, &menu, || pin_items(g.pinned))
                    && let Some(k) = ids.iter().position(|i| *i == id)
                {
                    g.pinned[k] = !g.pinned[k];
                }
                unpin_menu(&r, &texts, None);
            });
        });
    });
    entry(ui, "style::caption", |ui| {
        ui.label(style::caption(t!("gallery.sample.note")));
    });
    presets(ui, g);
}

/// The presets' menu and the action box, on the gallery's own presets.
fn presets(ui: &mut egui::Ui, g: &mut KitGallery) {
    use crate::presets::Handled;
    let units = skraft_model::Units::default();
    let names = g.presets.names::<Sample>();
    let stages = ["1", "2", "3"];
    let handle = |g: &mut KitGallery, event| {
        if let Handled::Fill(s) = g.presets.handle(event, &g.sample, &units) {
            g.sample = s;
        }
    };
    entry(ui, "PresetMenu · ActionBox · ModalBox", |ui| {
        row(ui, |ui| {
            let event = specimen(ui, 2, "PresetMenu::show(ui, id, names)", |ui| g.preset_menu.show(ui, "gallery", &names));
            if let Some(event) = event {
                handle(g, event);
            }
            specimen(ui, 2, "ActionBox::new(…).tabs.side.guide.show", |ui| {
                let open = TextButton::new(t!("gallery.sample.action_open")).show(ui);
                crate::kit::handles::publish(|| "gallery:action_box".to_owned(), open.rect);
                if open.clicked() {
                    // On the last run's settings, as an export's box opens.
                    g.sample = g.presets.last(&units);
                    g.box_open = true;
                }
            });
            specimen(ui, 2, "ModalBox::question(…).show", |ui| {
                let open = TextButton::new(t!("gallery.sample.action_open")).show(ui);
                crate::kit::handles::publish(|| "gallery:question".to_owned(), open.rect);
                g.question_open |= open.clicked();
            });
            block(ui, 2, |ui| {
                ui.label(style::caption(format!(
                    "{} {} · {} {}",
                    t!("gallery.sample.kerf"),
                    g.sample.kerf,
                    t!("gallery.sample.stages"),
                    g.sample.stages
                )));
            });
        });
    });
    if g.question_open {
        let title = t!("gallery.sample.action_title");
        let modal = ModalBox::question(window_id().with("question"), 340.0, title).show(ui.ctx(), |m| {
            m.body(|ui| ui.label(t!("gallery.sample.label")));
            m.foot(|ui| {
                let answer = confirm_buttons(ui, "gallery:question", t!("gallery.sample.ok"), true, t!("gallery.sample.cancel"));
                g.question_open = answer.is_none();
            });
        });
        g.question_open &= !modal.entered() && !modal.cancelled();
    }
    if !g.box_open {
        return;
    }
    let mut sample = g.sample.clone();
    let tabs = vec![t!("gallery.sample.tab_cut"), t!("gallery.sample.tab_stock")];
    let (answer, event) = ActionBox::new("gallery_box", t!("gallery.sample.action_title"), t!("gallery.sample.action_run"))
        .subject(t!("gallery.sample.item"))
        .side(t!("gallery.sample.action_side"))
        .guide("home")
        .tabs(tabs)
        .width(420.0)
        .wrong(vec![false, sample.kerf <= 0.0])
        .run_enabled(sample.kerf > 0.0)
        .message((sample.kerf <= 0.0).then(|| t!("gallery.sample.unreadable")))
        .show(ui.ctx(), Some((&mut g.box_menu, &names)), |ui, part| {
            let crate::kit::widgets::BoxPart::Tab(tab) = part else { return };
            if tab == 0 {
                let segments: Vec<Segment> =
                    stages.iter().enumerate().map(|(k, l)| Segment::new(l, "", None, k == sample.stages)).collect();
                ui.label(t!("gallery.sample.stages"));
                if let Some(k) = segmented(ui, window_id().with("box_stages"), &segments, |k| format!("gallery_box:stages:{k}")) {
                    sample.stages = k;
                }
            } else {
                ui.label(format!("{} {}", t!("gallery.sample.kerf"), sample.kerf));
            }
        });
    g.sample = sample;
    if let Some(event) = event {
        handle(g, event);
    }
    match answer {
        BoxAnswer::Open | BoxAnswer::Side => {}
        BoxAnswer::Cancel => g.box_open = false,
        BoxAnswer::Run => {
            g.presets.set_last(&g.sample);
            g.box_open = false;
        }
    }
}

/// The fold of the tree's row `k`.
fn fold_key(k: usize) -> egui::Id {
    egui::Id::unique("kit_gallery_fold").with(k)
}

fn rows(ui: &mut egui::Ui, g: &mut KitGallery) {
    entry(ui, "tree_line · start_rename · rename_field · info_mark · path_rail", |ui| {
        block(ui, 4, |ui| {
            // A module, its part, the part's two bodies (the band), the second hidden; the module
            // and the part on the path (the part open), their rail at the left edge.
            let lines = [(0, true, icons::BODY_COMPOSITION), (1, true, icons::PART), (2, false, icons::SOLID), (2, false, icons::SOLID)];
            let salt = window_id().with("tree");
            let KitGallery { folds, selected, names, .. } = g;
            let mut shown = true;
            for (k, (depth, folds_open, icon)) in lines.into_iter().enumerate() {
                if !shown {
                    break;
                }
                let band = depth == 2;
                let hidden = k == 3;
                let is_selected = *selected == k;
                let v = ui.visuals();
                let on_path = k < 2;
                let ink = if is_selected {
                    v.selection.stroke.color
                } else if hidden {
                    crate::kit::widgets::hidden_color(v, band)
                } else {
                    v.text_color()
                };
                let fold = folds_open.then(|| Fold { key: fold_key(k), open: folds.contains(&fold_key(k)) });
                let image = egui::Image::new(icon).fit_to_exact_size(egui::Vec2::splat(14.0)).tint(ink);
                let line = TreeLine { height: 22.0, selected: is_selected, lit: false, band, depth, fold, icon: image };
                let rename = salt.with(("rename", k));
                let renaming = ui.data(|d| d.get_temp::<egui::Id>(egui::Id::unique(RENAMING))) == Some(rename);
                let name = names[k].clone();
                let top = ui.cursor().top();
                let (r, (_, renamed)) = tree_line(
                    ui,
                    line,
                    (salt, folds),
                    |ui, over| {
                        if over || hidden {
                            IconButton::new(if hidden { icons::EYE_OFF } else { icons::EYE }, 18.0, 14.0).ink(ink).show(ui);
                        }
                        if k == 1 {
                            info_separator(ui);
                            info_mark(ui, icons::LINKED, t!("gallery.sample.tip"));
                        }
                    },
                    |ui| {
                        if renaming {
                            rename_field(ui, rename, &name)
                        } else {
                            ui.add(egui::Label::new(egui::RichText::new(&name).color(ink)).selectable(false).truncate());
                            None
                        }
                    },
                );
                if on_path {
                    crate::kit::widgets::path_rail(ui, egui::Rangef::new(top, top + 22.0));
                }
                if r.clicked() {
                    *selected = k;
                }
                if let Some(Some(new)) = start_rename(ui, &r, renaming, is_selected, rename, renamed) {
                    names[k] = new;
                }
                if let Some(f) = fold {
                    shown = f.open;
                }
            }
            ui.label(
                egui::RichText::new("band: true (bodies) · selected · hidden_color · double-click / F2: rename").monospace().small().weak(),
            );
        });
    });
    entry(ui, "tree_row", |ui| {
        block(ui, 4, |ui| {
            for (selected, lit, band, call) in [
                (false, false, false, "tree_row(…)"),
                (true, false, false, "selected: true"),
                (false, true, false, "lit: true"),
                (false, false, true, "band: true"),
            ] {
                tree_row(ui, 22.0, selected, lit, band, |ui| {
                    ui.label(egui::RichText::new(call).monospace());
                });
            }
        });
    });
    entry(ui, "band_block", |ui| {
        block(ui, 4, |ui| {
            for (band, look, call) in [
                (
                    Some(egui::Color32::from_rgb(0xed, 0xa2, 0x00)),
                    BlockLook::Plain,
                    "band_block(ui, Some(band), BlockLook::Plain, title, body)",
                ),
                (Some(egui::Color32::from_rgb(0x4c, 0xaf, 0x50)), BlockLook::Dimmed, "BlockLook::Dimmed"),
                (None, BlockLook::Strong, "band: None, BlockLook::Strong"),
                (None, BlockLook::StrongDimmed, "BlockLook::StrongDimmed"),
            ] {
                band_block(
                    ui,
                    band,
                    look,
                    |ui| {
                        ui.label(egui::RichText::new(t!("gallery.sample.one")).strong());
                    },
                    |ui| {
                        ui.label(egui::RichText::new(call).monospace());
                    },
                );
                ui.add_space(6.0);
            }
        });
    });
    entry(ui, "TabStrip · Corners · TabsAlign · TabsGround", |ui| {
        block(ui, 4, |ui| {
            let labels = [t!("gallery.sample.one"), t!("gallery.sample.two"), t!("gallery.sample.three")];
            let ids: Vec<egui::Id> = (0..3).map(|k| window_id().with(("strip", k))).collect();
            if let Some(k) = TabStrip::new(&labels, &ids, Some(g.strip)).width(width(4)).corners(Corners::Round).show(ui) {
                g.strip = k;
            }
            ui.label(egui::RichText::new("Corners::Round").monospace().small().weak());
            ui.add_space(8.0);
            let ids: Vec<egui::Id> = (0..3).map(|k| window_id().with(("strip_left", k))).collect();
            let strip = TabStrip::new(&labels, &ids, Some(g.strip))
                .width(width(4))
                .align(TabsAlign::Left)
                .ground(TabsGround::Clear)
                .height(28.0)
                .tools(8.0, |ui| {
                    TextButton::new(t!("gallery.sample.item")).small().show(ui);
                });
            if let Some(k) = strip.show(ui) {
                g.strip = k;
            }
            ui.label(egui::RichText::new("TabsAlign::Left · TabsGround::Clear · height(28) · tools(…)").monospace().small().weak());
        });
    });
    entry(ui, "keycaps", |ui| {
        row(ui, |ui| {
            let keys = ["⇧".to_owned(), "⌘".to_owned(), "S".to_owned()];
            for (look, call) in [(Keycaps::Plain, "Keycaps::Plain"), (Keycaps::Lit, "Keycaps::Lit"), (Keycaps::Fixed, "Keycaps::Fixed")] {
                specimen(ui, 2, call, |ui| {
                    let rect = space(ui, egui::vec2(width(2), 24.0));
                    keycaps(ui, &keys, rect.right_center(), look);
                });
            }
        });
    });
    entry(ui, "key_toggle", |ui| {
        row(ui, |ui| {
            for (k, key) in ["⇧", "⌃", "⌥", "⌘"].iter().enumerate() {
                specimen(ui, 1, if g.keys[k] { "on" } else { "off" }, |ui| {
                    key_toggle(ui, key, &mut g.keys[k], 24.0);
                });
            }
        });
    });
}

fn marks(ui: &mut egui::Ui, doc: Option<&Document>) {
    entry(ui, "warning · linked_mark · info_mark · info_separator · linked_badge · badge", |ui| {
        row(ui, |ui| {
            specimen(ui, 1, "warning", |ui| ui.add(warning(ui)));
            specimen(ui, 1, "linked_mark", |ui| ui.add(linked_mark(ui, ui.visuals().text_color())));
            specimen(ui, 1, "info_mark", |ui| info_mark(ui, icons::LINKED, t!("gallery.sample.tip")));
            specimen(ui, 1, "info_separator", |ui| {
                ui.horizontal(|ui| {
                    info_mark(ui, icons::BOUGHT, t!("gallery.sample.tip"));
                    info_separator(ui);
                    IconButton::new(icons::EYE, 0.0, 14.0).show(ui);
                })
                .response
            });
            specimen(ui, 1, "linked_badge", |ui| {
                let rect = space(ui, egui::Vec2::splat(18.0));
                let ink = ui.visuals().text_color();
                egui::Image::new(icons::SOLID).tint(ink).paint_at(ui, rect);
                linked_badge(ui, rect, ink, ui.visuals().window_fill);
            });
            specimen(ui, 1, "badge", |ui| {
                let rect = space(ui, egui::Vec2::splat(22.0));
                let v = ui.visuals();
                badge(ui, rect, icons::LOCK, 12.0, v.text_color(), v.widgets.inactive.weak_bg_fill);
            });
        });
    });
    entry(ui, "picture_badge · badge_button", |ui| {
        row(ui, |ui| {
            let picture = |ui: &mut egui::Ui| {
                let rect = space(ui, egui::vec2(72.0, 48.0));
                paint_swatch(ui, rect, Some([92, 128, 160]), egui::Stroke::new(1.0, ui.visuals().text_color()));
                rect
            };
            specimen(ui, 1, "picture_badge", |ui| {
                let rect = picture(ui);
                picture_badge(ui, rect, egui::Align2::RIGHT_BOTTOM, icons::LOCK, 10.0);
            });
            specimen(ui, 1, "badge_button", |ui| {
                let rect = picture(ui);
                badge_button(ui, rect, egui::Align2::RIGHT_TOP, icons::CLOSE, 8.0, window_id().with("close"));
                badge_button(ui, rect, egui::Align2::RIGHT_BOTTOM, icons::ROTATE, 10.0, window_id().with("turn"));
            });
        });
    });
    entry(ui, "tile_outline · count_badge", |ui| {
        row(ui, |ui| {
            let tile = |ui: &mut egui::Ui| {
                let (rect, response) = ui.allocate_exact_size(egui::vec2(72.0, 48.0), egui::Sense::click());
                paint_swatch(ui, rect.shrink(6.0), Some([92, 128, 160]), egui::Stroke::NONE);
                (rect, response)
            };
            specimen(ui, 1, "tile_outline", |ui| {
                let (rect, response) = tile(ui);
                tile_outline(ui, rect, false, response.hovered());
            });
            specimen(ui, 1, "tile_outline · chosen", |ui| {
                let (rect, _) = tile(ui);
                tile_outline(ui, rect, true, false);
            });
            specimen(ui, 1, "count_badge", |ui| {
                let (rect, response) = tile(ui);
                tile_outline(ui, rect, false, response.hovered());
                count_badge(ui, rect, 3, ui.visuals().weak_text_color());
            });
        });
    });
    entry(ui, "materials::paint_material · paint_none", |ui| {
        row(ui, |ui| {
            use crate::workspaces::common::cards::materials::{paint_material, paint_none};
            specimen(ui, 1, "paint_none", |ui| {
                let rect = space(ui, egui::Vec2::splat(32.0));
                paint_none(ui, rect, ui.visuals().weak_text_color(), 3.0);
            });
            match doc.map(|d| (d, d.materials().take(12).collect::<Vec<_>>())) {
                Some((d, materials)) if !materials.is_empty() => {
                    for (id, m) in materials {
                        specimen(ui, 1, &m.name, |ui| {
                            let rect = space(ui, egui::Vec2::splat(32.0));
                            paint_material(ui, d, rect, id, 3.0);
                        });
                    }
                }
                _ => drop(ui.label(style::caption(t!("gallery.sample.no_materials")))),
            }
        });
    });
    entry(ui, "icons::chevron", |ui| {
        row(ui, |ui| {
            for (angle, call) in [(0.0, "0"), (-std::f32::consts::FRAC_PI_2, "-π/2"), (std::f32::consts::PI, "π")] {
                specimen(ui, 1, call, |ui| {
                    let rect = space(ui, egui::Vec2::splat(18.0));
                    icons::chevron(ui, rect.center(), 14.0, ui.visuals().text_color(), angle);
                });
            }
        });
    });
}

fn colors(ui: &mut egui::Ui, g: &mut KitGallery) {
    entry(ui, "color::color_box", |ui| {
        row(ui, |ui| {
            specimen(ui, 1, "enabled: true", |ui| {
                if let (_, Some(c)) = color_box(ui, "gallery_color", g.color, egui::vec2(48.0, 22.0), true) {
                    g.color = c;
                }
            });
            specimen(ui, 1, "enabled: false", |ui| color_box(ui, "gallery_color_off", g.color, egui::vec2(48.0, 22.0), false));
        });
    });
    entry(ui, "color::paint_swatch", |ui| {
        row(ui, |ui| {
            let edge = egui::Stroke::new(1.0, ui.visuals().text_color());
            specimen(ui, 1, "Some(rgb)", |ui| {
                let rect = space(ui, egui::Vec2::splat(20.0));
                paint_swatch(ui, rect, Some(g.color), edge);
            });
            specimen(ui, 1, "None", |ui| {
                let rect = space(ui, egui::Vec2::splat(20.0));
                paint_swatch(ui, rect, None, edge);
            });
        });
    });
}

fn frames(ui: &mut egui::Ui) {
    let card = t!("gallery.sample.card");
    entry(ui, "style::card_frame · option_card · hover_card", |ui| {
        row(ui, |ui| {
            specimen(ui, 1, "card_frame", |ui| style::card_frame(ui.style()).show(ui, |ui| ui.label(&card)));
            specimen(ui, 1, "option_card", |ui| style::option_card(ui.style()).show(ui, |ui| ui.label(&card)));
            specimen(ui, 1, "hover_card", |ui| {
                let frame = style::option_card(ui.style());
                style::hover_card(ui, frame, window_id().with("hover_card"), |ui| ui.label(&card))
            });
        });
    });
    entry(ui, "card_title · card_slide · Face", |ui| {
        let open_id = window_id().with("card_slide");
        let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
        let frame = style::card_frame(ui.style());
        let m = frame.total_margin();
        let inner = egui::vec2(width(3), 96.0) - m.sum();
        let header = ui.spacing().interact_size.y;
        frame.show(ui, |ui| {
            ui.set_min_size(inner);
            ui.set_max_size(inner);
            let content = ui.max_rect();
            let rect = egui::Rect::from_min_max(content.min - egui::vec2(m.left, m.top), content.max + egui::vec2(m.right, m.bottom));
            card_slide(ui, window_id().with("card_slide_t"), rect, open, |ui, card, face| {
                let (head, _) = ui.allocate_exact_size(egui::vec2(inner.x, header), egui::Sense::hover());
                let (title, tool, opens) = match face {
                    Face::Under => (t!("gallery.sample.card"), t!("gallery.sample.slide_open"), true),
                    Face::Over => (t!("gallery.sample.slide"), t!("gallery.sample.slide_back"), false),
                };
                card_title(ui, card, head, &title, false, true, |ui| {
                    let r = TextButton::new(tool).small().show(ui);
                    crate::kit::handles::publish(|| format!("gallery:card_slide:{}", if opens { "open" } else { "back" }), r.rect);
                    if r.clicked() {
                        open = opens;
                    }
                });
            });
        });
        ui.data_mut(|d| d.insert_temp(open_id, open));
    });
    entry(ui, "card_slides", |ui| {
        // A stack of faces, each sliding over the one under it.
        let depth_id = window_id().with("card_slides");
        let mut depth = ui.data(|d| d.get_temp::<usize>(depth_id)).unwrap_or(0);
        let frame = style::card_frame(ui.style());
        let m = frame.total_margin();
        let inner = egui::vec2(width(3), 96.0) - m.sum();
        let header = ui.spacing().interact_size.y;
        frame.show(ui, |ui| {
            ui.set_min_size(inner);
            ui.set_max_size(inner);
            let content = ui.max_rect();
            let rect = egui::Rect::from_min_max(content.min - egui::vec2(m.left, m.top), content.max + egui::vec2(m.right, m.bottom));
            card_slides(ui, window_id().with("card_slides_t"), rect, depth, |ui, card, level| {
                let (head, _) = ui.allocate_exact_size(egui::vec2(inner.x, header), egui::Sense::hover());
                let title = if level == 0 { t!("gallery.sample.card") } else { format!("{} {level}", t!("gallery.sample.slide")) };
                card_title(ui, card, head, &title, false, true, |ui| {
                    if level > 0 {
                        let r = TextButton::new(t!("gallery.sample.slide_back")).small().show(ui);
                        crate::kit::handles::publish(|| format!("gallery:card_slides:back:{level}"), r.rect);
                        if r.clicked() {
                            depth = level - 1;
                        }
                    }
                    if level < 2 {
                        let r = TextButton::new(t!("gallery.sample.slide_open")).small().show(ui);
                        crate::kit::handles::publish(|| format!("gallery:card_slides:open:{level}"), r.rect);
                        if r.clicked() {
                            depth = level + 1;
                        }
                    }
                });
            });
        });
        ui.data_mut(|d| d.insert_temp(depth_id, depth));
    });
    entry(ui, "style::settings_section · settings_grid", |ui| {
        style::settings_section(ui, &t!("gallery.sample.section"));
        style::settings_grid(ui, "gallery_grid", |ui| {
            ui.label(t!("gallery.sample.length"));
            ui.label("600 mm");
            ui.end_row();
            ui.label(t!("gallery.sample.width"));
            ui.label("18 mm");
            ui.end_row();
        });
    });
    entry(ui, "style::section_title · semibold · caption", |ui| {
        row(ui, |ui| {
            specimen(ui, 1, "section_title", |ui| style::section_title(ui, t!("gallery.sample.section")));
            specimen(ui, 1, "semibold(16.0)", |ui| ui.label(egui::RichText::new(t!("gallery.sample.label")).font(style::semibold(16.0))));
            specimen(ui, 1, "caption", |ui| ui.label(style::caption(t!("gallery.sample.label"))));
        });
    });
    entry(ui, "Tip", |ui| {
        row(ui, |ui| {
            let label = t!("gallery.sample.label");
            specimen(ui, 1, ".tip(text)", |ui| TextButton::new(&label).show(ui).tip(t!("gallery.sample.tip")));
            specimen(ui, 1, ".tip_more(text, more)", |ui| {
                TextButton::new(&label).show(ui).tip_more(&t!("gallery.sample.tip"), &t!("gallery.sample.tip_more"))
            });
        });
    });
}

fn overlays(ui: &mut egui::Ui, theme: &Theme) {
    let ink = ui.visuals().text_color();
    let stroke = egui::Stroke::new(1.0, ink);
    let caption = |ui: &egui::Ui, at: egui::Pos2, text: &str| {
        let font = egui::TextStyle::Small.resolve(ui.style());
        ui.painter().text(at, egui::Align2::LEFT_CENTER, text, egui::FontId::monospace(font.size), ui.visuals().weak_text_color());
    };
    entry(ui, "overlay::Dash", |ui| {
        let dashes = [
            (overlay::SELECTION, "SELECTION"),
            (overlay::FRAME, "FRAME"),
            (overlay::GHOST, "GHOST"),
            (overlay::ALIGNMENT, "ALIGNMENT"),
            (overlay::TRACKED, "TRACKED"),
            (overlay::LEVEL, "LEVEL"),
        ];
        let rect = space(ui, egui::vec2(320.0, 18.0 * dashes.len() as f32));
        for (k, (dash, name)) in dashes.iter().enumerate() {
            let y = rect.top() + 9.0 + 18.0 * k as f32;
            overlay::dashed(ui.painter(), &[egui::pos2(rect.left(), y), egui::pos2(rect.left() + 180.0, y)], stroke, *dash);
            caption(ui, egui::pos2(rect.left() + 196.0, y), name);
        }
    });
    entry(ui, "overlay::dashed_rect · dashed_quad · marquee", |ui| {
        let rect = space(ui, egui::vec2(480.0, 90.0));
        let cell = |k: f32| egui::Rect::from_min_size(rect.min + egui::vec2(k * 120.0, 0.0), egui::vec2(100.0, 70.0));
        overlay::dashed_rect(ui.painter(), cell(0.0), stroke, overlay::FRAME);
        let c = cell(1.0);
        overlay::dashed_quad(
            ui.painter(),
            [c.left_bottom(), c.center_bottom() + egui::vec2(30.0, 0.0), c.right_top(), c.center_top() - egui::vec2(30.0, 0.0)],
            stroke,
            overlay::LEVEL,
        );
        overlay::marquee(ui.painter(), cell(2.0), false, theme);
        overlay::marquee(ui.painter(), cell(3.0), true, theme);
        for (k, name) in ["dashed_rect", "dashed_quad", "marquee", "marquee crossing"].iter().enumerate() {
            caption(ui, egui::pos2(cell(k as f32).left(), rect.bottom() - 8.0), name);
        }
    });
    entry(ui, "overlay::leader · square_grip · cross · turned_text", |ui| {
        let rect = space(ui, egui::vec2(480.0, 90.0));
        let accent = egui::Stroke::new(1.0, ui.visuals().selection.stroke.color);
        let anchor = rect.min + egui::vec2(10.0, 50.0);
        let end = rect.min + egui::vec2(90.0, 20.0);
        overlay::leader(ui.painter(), anchor, end, 16.0, stroke);
        overlay::leader(ui.painter(), anchor + egui::vec2(0.0, 20.0), end + egui::vec2(0.0, 50.0), 16.0, accent);
        overlay::square_grip(ui.painter(), rect.min + egui::vec2(170.0, 40.0), 8.0, ui.visuals().window_fill, accent);
        overlay::cross(ui.painter(), rect.min + egui::vec2(250.0, 40.0), 6.0, stroke);
        let font = egui::TextStyle::Body.resolve(ui.style());
        overlay::turned_text(ui.painter(), rect.min + egui::vec2(310.0, 70.0), -0.5, t!("gallery.sample.turned"), font, ink);
        for (x, name) in [(10.0, "leader"), (150.0, "square_grip"), (235.0, "cross"), (330.0, "turned_text")] {
            caption(ui, egui::pos2(rect.left() + x, rect.bottom() - 6.0), name);
        }
    });
    entry(ui, "overlay::marker", |ui| {
        use overlay::Marker;
        use skraft_theme::{AXIS_X, AXIS_Y};
        let c = crate::workspaces::common::viewport::color;
        // Each marker at its size, over the window and over a face, as in the 3D view.
        let markers = [
            (Marker::Point(c(theme.endpoint)), "Point endpoint"),
            (Marker::Point(c(theme.midpoint)), "Point midpoint"),
            (Marker::Third(c(theme.third)), "Third"),
            (Marker::Center(c(theme.center)), "Center"),
            (Marker::Point(c(theme.origin)), "Point origin"),
            (Marker::Cross(c(AXIS_X)), "Cross line"),
            (Marker::Cross(c(theme.on_edge)), "Cross edges"),
            (Marker::OnCurve(c(theme.on_edge)), "OnCurve edge"),
            (Marker::OnCurve(c(AXIS_Y)), "OnCurve line"),
            (Marker::OnFace(c(theme.on_face)), "OnFace"),
            (Marker::Tracked, "Tracked"),
            (Marker::TrackedMiddle { aimed: false }, "TrackedMiddle"),
            (Marker::TrackedMiddle { aimed: true }, "TrackedMiddle aimed"),
        ];
        const PER_ROW: usize = 4;
        let (w, h) = (130.0, 64.0);
        let rows = markers.len().div_ceil(PER_ROW);
        let rect = space(ui, egui::vec2(w * PER_ROW as f32, h * rows as f32));
        let face = egui::Color32::from_gray(200);
        for (k, (m, name)) in markers.iter().enumerate() {
            let cell =
                egui::Rect::from_min_size(rect.min + egui::vec2(w * (k % PER_ROW) as f32, h * (k / PER_ROW) as f32), egui::vec2(w, h));
            let swatch = egui::Rect::from_min_size(cell.min + egui::vec2(60.0, 4.0), egui::vec2(40.0, 40.0));
            ui.painter().rect_filled(swatch, 0.0, face);
            overlay::marker(ui.painter(), cell.min + egui::vec2(30.0, 24.0), *m, theme);
            overlay::marker(ui.painter(), swatch.center(), *m, theme);
            caption(ui, egui::pos2(cell.left(), cell.bottom() - 10.0), name);
        }
    });
    entry(ui, "overlay::grip", |ui| {
        use overlay::Grip;
        use skraft_theme::{AXIS_X, FREE_LINE, GUIDE_INK};
        let c = |rgba| crate::workspaces::common::viewport::color(theme.ink(rgba));
        let (white, grey) = (egui::Color32::WHITE, egui::Color32::from_gray(115));
        let ring = |rgba| egui::Stroke::new(1.5, c(rgba));
        // Each grip as a tool draws it: its radius, its fill, its ring.
        let grips = [
            (Grip::Round, 5.0, white, ring(GUIDE_INK), "Round"),
            (Grip::Round, 4.0, white, ring(AXIS_X), "Round axis"),
            (Grip::Round, 3.0, c(AXIS_X), egui::Stroke::NONE, "Round dot"),
            (Grip::Half, 4.0, white, ring(FREE_LINE), "Half"),
            (Grip::Square, 4.0, white, ring(GUIDE_INK), "Square"),
            (Grip::Bar { along: Some(egui::vec2(1.0, 0.0)) }, 2.5, white, ring(GUIDE_INK), "Bar"),
            (Grip::Bar { along: Some(egui::vec2(1.0, -1.0).normalized()) }, 2.5, white, ring(GUIDE_INK), "Bar turned"),
            (Grip::Diamond, 5.0, white, ring(FREE_LINE), "Diamond"),
            (Grip::Padlock, 8.0, grey, egui::Stroke::new(1.5, white), "Padlock"),
            (Grip::Mirror, 11.0, c(AXIS_X), egui::Stroke::new(1.5, white), "Mirror"),
        ];
        const PER_ROW: usize = 4;
        let (w, h) = (130.0, 64.0);
        let rows = grips.len().div_ceil(PER_ROW);
        let rect = space(ui, egui::vec2(w * PER_ROW as f32, h * rows as f32));
        let face = egui::Color32::from_gray(200);
        for (k, (g, r, fill, stroke, name)) in grips.iter().enumerate() {
            let cell =
                egui::Rect::from_min_size(rect.min + egui::vec2(w * (k % PER_ROW) as f32, h * (k / PER_ROW) as f32), egui::vec2(w, h));
            let swatch = egui::Rect::from_min_size(cell.min + egui::vec2(60.0, 4.0), egui::vec2(40.0, 40.0));
            ui.painter().rect_filled(swatch, 0.0, face);
            overlay::grip(ui.painter(), cell.min + egui::vec2(30.0, 24.0), *g, *r, *fill, *stroke);
            overlay::grip(ui.painter(), swatch.center(), *g, *r, *fill, *stroke);
            caption(ui, egui::pos2(cell.left(), cell.bottom() - 10.0), name);
        }
    });
}
