//! The tool icons: original white SVGs (assets/icons), tinted by the theme at display.

use egui::ImageSource;

macro_rules! icon {
    ($name:ident, $file:literal) => {
        pub const $name: ImageSource<'static> = egui::include_image!(concat!("../../assets/icons/", $file, ".svg"));
    };
}

icon!(SELECT, "select");
icon!(CUBOID, "cuboid");
icon!(CYLINDER, "cylinder");
icon!(PRISM, "prism");
icon!(TURN, "turn");
icon!(EXTRUSION, "extrusion");
icon!(REVOLUTION, "revolution");
icon!(SOLID, "solid");
icon!(PART, "part");
// A generator's source part (docs/decisions/0078-generators-parts-made-from-a-source.md).
icon!(PART_SOURCE, "part_source");
icon!(PROFILE, "profile");
icon!(MOVE, "move");
icon!(ROTATE, "rotate");
// The copy tools' mirror option's icon: the same gesture (docs/tools/flip.md).
icon!(FLIP, "options/mirror");
icon!(IMPRINT, "imprint");
icon!(LINKED, "linked");
icon!(UNION, "union");
icon!(SUBTRACT, "subtract");
icon!(INTERSECT, "intersect");
icon!(UNDO, "undo");
icon!(REDO, "redo");
icon!(COMPONENT, "component");
icon!(MODEL, "model");
icon!(BODY_COMPOSITION, "body_composition");
icon!(COMPOSITION, "composition");
icon!(MOVE_OUT, "move_out");
icon!(MAKE_GROUP, "make_group");
icon!(UNGROUP, "ungroup");
icon!(UNIQUE, "unique");
icon!(EXTENTS, "extents");
icon!(EXTENTS_SELECTION, "extents_selection");
icon!(PERSPECTIVE, "perspective");
icon!(ERASE, "erase");
icon!(PAINT, "paint");
icon!(SAMPLE, "sample");
icon!(SECTION, "section");
icon!(MEASURE, "measure");
icon!(CAPTURE, "capture");
icon!(STRETCH, "stretch");
icon!(REORIENT, "reorient");
icon!(SLICE, "slice");
icon!(TENON, "tenon");
icon!(PEG, "peg");
icon!(LOOSE, "loose");
icon!(GROOVE, "groove");
icon!(TRIM, "trim");
icon!(PANELING, "paneling");
icon!(ROUND, "round");
icon!(CHAMFER, "chamfer");
icon!(TAPER, "taper");
icon!(COPY_LINE, "copy_line");
icon!(COPY_GRID, "copy_grid");
icon!(DISTRIBUTE, "distribute");
icon!(GRID, "grid");
icon!(GUIDES, "guides");
icon!(AXES, "axes");
icon!(SILHOUETTES, "silhouettes");
icon!(XRAY, "xray");
icon!(VIEWS, "views");
icon!(VIEW_TOP, "view_top");
icon!(VIEW_FRONT, "view_front");
icon!(VIEW_RIGHT, "view_right");
icon!(VIEW_BACK, "view_back");
icon!(VIEW_LEFT, "view_left");
icon!(VIEW_ISO, "view_iso");
icon!(SEARCH, "search");
icon!(SETTINGS, "settings");
icon!(REMOTE, "remote");
icon!(MATERIALS, "materials");
icon!(EYE, "eye");
icon!(EYE_OFF, "eye_off");
icon!(EDIT, "edit");
// A part's material's type, before its swatch in a list (OpenCutList's type icons).
icon!(KIND_GENERIC, "kind_generic");
icon!(KIND_SOLID, "kind_solid");
icon!(KIND_SHEET, "kind_sheet");
icon!(KIND_PROFILE, "kind_profile");
icon!(LOCK, "lock");
icon!(UNLOCK, "unlock");
icon!(ARROW_UP, "arrow_up");
icon!(ARROW_DOWN, "arrow_down");
icon!(MODELLING, "modelling");
icon!(PARTS_LIST, "parts_list");
icon!(DRAWING, "drawing");
icon!(SHEET, "sheet");
icon!(SHEET_ADD, "sheet_add");
icon!(PRESENTATION_ADD, "presentation_add");
icon!(VIEW_ADD, "view_add");
icon!(VIEW_PROJECT, "view_project");
icon!(SHEET_TEXT, "sheet_text");
icon!(SHEET_RECT, "sheet_rect");
icon!(SHEET_CIRCLE, "sheet_circle");
icon!(SHEET_LINE, "sheet_line");
icon!(DIM_LINEAR, "dim_linear");
icon!(DIM_RADIUS, "dim_radius");
icon!(DIM_DIAMETER, "dim_diameter");
icon!(DIM_ANGLE, "dim_angle");
icon!(DIM_CHAMFER, "dim_chamfer");
icon!(STYLE_LINES, "style_lines");
icon!(STYLE_RENDERED, "style_rendered");
icon!(STYLE_HYBRID, "style_hybrid");
icon!(PIN, "pin");
icon!(PIN_FILLED, "pin_filled");
icon!(SECTION_CLEAR, "section_clear");
icon!(GUIDES_DELETE, "guides_delete");
icon!(CLOSE, "close");
icon!(ADD, "add");
icon!(MINUS, "minus");
icon!(CUTTING_BARS, "cutting_bars");
icon!(CUTTING_GUILLOTINE, "cutting_guillotine");
icon!(CUTTING_RECTANGLE, "cutting_rectangle");
icon!(TEXTURE, "texture");
icon!(IMAGE, "image");
icon!(EXPORT, "export");
icon!(PRINT, "print");
icon!(IMPORT, "import");
icon!(OPEN, "open");
// A link opened in the browser: a box, an arrow leaving it.
icon!(LINK_OUT, "link_out");
icon!(MORE, "more");
icon!(MENU, "menu");
icon!(WARNING, "warning");
icon!(CHEVRON_DOWN, "chevron_down");
icon!(TILES, "tiles");
icon!(LIST, "list");
icon!(SORT_NAME, "sort_name");
icon!(HIDE_REST, "hide_rest");
icon!(BOUGHT, "bought");
icon!(EXISTING, "existing");
icon!(HELP, "help");
icon!(PRESETS, "presets");

/// The chevron (pointing down, turned by `angle` clockwise) `side` wide centered on `at`: the
/// one fold and drop-down mark of the app (panels' title bars, navigator rows, menus, combo boxes).
pub fn chevron(ui: &egui::Ui, at: egui::Pos2, side: f32, ink: egui::Color32, angle: f32) {
    let rect = egui::Rect::from_center_size(at, egui::Vec2::splat(side));
    egui::Image::new(CHEVRON_DOWN).tint(ink).rotate(angle, egui::Vec2::splat(0.5)).paint_at(ui, rect);
}

/// A command's icon on the ribbon (docs/ui/ribbon.md); none for a command the
/// ribbon does not show.
pub fn command(id: &str) -> Option<ImageSource<'static>> {
    Some(match id {
        "tool.select" => SELECT,
        "tool.erase" => ERASE,
        "tool.cuboid" => CUBOID,
        "tool.cylinder" => CYLINDER,
        "tool.prism" => PRISM,
        "tool.turn" => TURN,
        "tool.move" => MOVE,
        "tool.rotate" => ROTATE,
        "tool.flip" => FLIP,
        "tool.stretch" => STRETCH,
        "tool.reorient" => REORIENT,
        "tool.slice" => SLICE,
        "tool.trim" => TRIM,
        "tool.paneling" => PANELING,
        "tool.tenon_mortise" => TENON,
        "tool.peg" => PEG,
        "tool.loose_tenons" => LOOSE,
        "tool.tongue_groove" => GROOVE,
        "tool.round" => ROUND,
        "tool.chamfer" => CHAMFER,
        "tool.taper" => TAPER,
        "tool.copy_line" => COPY_LINE,
        "tool.copy_grid" => COPY_GRID,
        "tool.distribute" => DISTRIBUTE,
        "tool.paint" => PAINT,
        "tool.sample" => SAMPLE,
        "tool.section" => SECTION,
        "tool.capture" => CAPTURE,
        "tool.measure" => MEASURE,
        "tool.union" => UNION,
        "tool.difference" => SUBTRACT,
        "tool.intersection" => INTERSECT,
        "edit.erase" => ERASE,
        "edit.group" => MAKE_GROUP,
        "edit.ungroup" => UNGROUP,
        "edit.make_unique" => UNIQUE,
        "edit.imprint" => IMPRINT,
        "edit.move_out" => MOVE_OUT,
        "edit.delete_guides" => GUIDES_DELETE,
        "workspace.modelling" => MODELLING,
        "workspace.parts" => PARTS_LIST,
        "workspace.drawing" => DRAWING,
        "view.section_clear" => SECTION_CLEAR,
        "view.parallel" => PERSPECTIVE,
        "view.grid" => GRID,
        "view.axes" => AXES,
        "view.guides" => GUIDES,
        "view.silhouettes" => SILHOUETTES,
        "view.xray" => XRAY,
        "view.hide_rest_of_model" => HIDE_REST,
        "view.show_hidden" => EYE,
        "view.materials" => MATERIALS,
        "view.section" => SECTION,
        "view.zoom_extents" => EXTENTS,
        "view.zoom_selection" => EXTENTS_SELECTION,
        "drawing.new_presentation" => PRESENTATION_ADD,
        "drawing.new_sheet" => SHEET_ADD,
        "drawing.group" => MAKE_GROUP,
        "drawing.ungroup" => UNGROUP,
        "drawing.make_unique" => UNIQUE,
        "drawing.add_view" => VIEW_ADD,
        "drawing.project_view" => VIEW_PROJECT,
        "drawing.frame_view" => VIEW_ISO,
        "drawing.export_pdf" => EXPORT,
        "drawing.print" => PRINT,
        "drawing.tool_text" => SHEET_TEXT,
        "drawing.tool_rect" => SHEET_RECT,
        "drawing.tool_circle" => SHEET_CIRCLE,
        "drawing.tool_line" => SHEET_LINE,
        "drawing.dim_linear" => DIM_LINEAR,
        "drawing.dim_radius" => DIM_RADIUS,
        "drawing.dim_diameter" => DIM_DIAMETER,
        "drawing.dim_angle" => DIM_ANGLE,
        "drawing.dim_chamfer" => DIM_CHAMFER,
        "drawing.style_lines" => STYLE_LINES,
        "drawing.style_rendered" => STYLE_RENDERED,
        "drawing.style_hybrid" => STYLE_HYBRID,
        "view.top" => VIEW_TOP,
        "view.front" => VIEW_FRONT,
        "view.right" => VIEW_RIGHT,
        "view.back" => VIEW_BACK,
        "view.left" => VIEW_LEFT,
        "view.iso" => VIEW_ISO,
        _ => return None,
    })
}

/// A tool option's icon (assets/icons/options), by the name the tool gives it
/// ([`skraft_tools::OptionChoice::icon`]); none for an unknown name (its label is shown).
pub fn option(name: &str) -> Option<ImageSource<'static>> {
    // The booleans' icons, shared with the open part's « Solide » (docs/model/bodies.md).
    match name {
        "union" => return Some(UNION),
        "subtract" => return Some(SUBTRACT),
        "intersect" => return Some(INTERSECT),
        // « Capturer »'s toggles keeping the selection, the guides, the axes (docs/ui/capture.md).
        "select" => return Some(SELECT),
        "guides" => return Some(GUIDES),
        "axes" => return Some(AXES),
        _ => {}
    }
    macro_rules! options {
        ($($file:literal),* $(,)?) => {
            match name {
                $($file => Some(egui::include_image!(concat!("../../assets/icons/options/", $file, ".svg"))),)*
                _ => None,
            }
        };
    }
    options!(
        "measure_overall",
        "measure_offset",
        "axes_active",
        "axes_context",
        "axes_entity",
        "centered",
        "scope_all",
        "scope_this",
        "select_context",
        "select_parts",
        "rectangle_centered",
        "measure_radius",
        "measure_diameter",
        "from_corner",
        "measure_reversed",
        "copy_measure_outside",
        "copy_measure_centered",
        "copy_measure_inside",
        "mirror",
        "ask_name",
        "draw_in",
        "pick_material",
        "drop_unused",
        "reference_face",
        "reference_points",
        "paneling_inward",
        "paneling_outward",
        "joint_flat",
        "joint_miter",
        "reuse_parts",
        "mirror_layout",
    )
}

/// The app's icon, in its colours (not tinted): the title bar's mark.
pub const APP: ImageSource<'static> = egui::include_image!("../../assets/app-icon.svg");
