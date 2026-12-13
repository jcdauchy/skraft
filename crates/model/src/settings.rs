//! The settings a document carries in its file (docs/io/file-format.md): how it is displayed
//! and the units it is measured in. The app's preferences give the values of new documents.
//!
//! Every field has a default, so a file written before a setting existed still loads.

use glam::DVec3;
use serde::{Deserialize, Serialize};
use skraft_i18n::t;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub display: Display,
    pub units: Units,
    /// The currency of the materials' prices (docs/decisions/0064-material-standards-and-parts-list-groups.md):
    /// ISO 4217 (« EUR »); one per document, the prices carry an amount alone.
    pub currency: Currency,
}

/// A document's currency, an ISO 4217 code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Currency(pub String);

impl Default for Currency {
    fn default() -> Self {
        Currency("EUR".to_owned())
    }
}

impl Currency {
    /// The currencies offered, their codes.
    pub const OFFERED: [&'static str; 6] = ["EUR", "USD", "GBP", "CHF", "CAD", "AUD"];

    /// Its symbol as shown after an amount: « € », « $ »…, else its code.
    pub fn symbol(&self) -> &str {
        match self.0.as_str() {
            "EUR" => "€",
            "USD" | "CAD" | "AUD" => "$",
            "GBP" => "£",
            other => other,
        }
    }
}

/// The display style.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Display {
    pub grid: bool,
    pub axes: bool,
    /// The outline of curved faces (docs/render/look.md).
    pub silhouettes: bool,
    /// The section plane, if one was placed; shown while `section_active`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<Section>,
    pub section_active: bool,
    /// The construction guides (docs/tools/tape-measure.md): drawn, inferred on and picked only when shown.
    pub guides: bool,
    /// While a part is open or a module edited, the rest of the model is hidden (neither
    /// drawn, picked nor inferred on) instead of faded.
    pub hide_rest_of_model: bool,
    /// While a composition of bodies or a body (its profile) is open, the rest of the part is
    /// hidden (neither drawn, inferred on nor framed) instead of faded.
    pub hide_rest_of_part: bool,
    /// The occurrences hidden by the user are drawn faded, picked and inferred on, as if
    /// shown (to find them, show them again).
    pub show_hidden: bool,
    /// X-ray (docs/render/look.md#x-ray): every part drawn see-through, its edges all seen, and points behind
    /// faces inferred on.
    pub xray: bool,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            grid: false,
            axes: true,
            silhouettes: true,
            section: None,
            section_active: false,
            guides: true,
            hide_rest_of_model: false,
            hide_rest_of_part: false,
            show_hidden: false,
            xray: false,
        }
    }
}

impl Display {
    /// The section plane, when it is shown.
    pub fn active_section(&self) -> Option<Section> {
        self.section.filter(|_| self.section_active)
    }
}

/// A section plane, in the model's (root) axes: what lies on the side `normal` points to is
/// cut away from the view (docs/render/look.md).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub origin: DVec3,
    /// Unit.
    pub normal: DVec3,
}

impl Section {
    /// Is the world point `p` cut away?
    pub fn cuts(&self, p: DVec3) -> bool {
        (p - self.origin).dot(self.normal) > 0.0
    }
}

/// How lengths are typed and shown. Lengths are always stored in millimetres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Units {
    /// The unit of a bare number and of displayed lengths.
    pub length: LengthUnit,
    /// Decimals shown (trailing zeros dropped).
    pub decimals: u8,
    /// The lengths shown are followed by the unit's symbol (`12,5 mm`, else `12,5`).
    pub symbol: bool,
}

impl Default for Units {
    fn default() -> Self {
        Units { length: LengthUnit::Millimeter, decimals: 0, symbol: false }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LengthUnit {
    #[default]
    Millimeter,
    Centimeter,
    Meter,
    Inch,
    Foot,
}

impl LengthUnit {
    pub const ALL: [LengthUnit; 5] =
        [LengthUnit::Millimeter, LengthUnit::Centimeter, LengthUnit::Meter, LengthUnit::Inch, LengthUnit::Foot];

    /// Millimetres in one unit.
    pub fn mm(self) -> f64 {
        match self {
            LengthUnit::Millimeter => 1.0,
            LengthUnit::Centimeter => 10.0,
            LengthUnit::Meter => 1000.0,
            LengthUnit::Inch => 25.4,
            LengthUnit::Foot => 304.8,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            LengthUnit::Millimeter => "mm",
            LengthUnit::Centimeter => "cm",
            LengthUnit::Meter => "m",
            LengthUnit::Inch => "in",
            LengthUnit::Foot => "ft",
        }
    }

    pub fn name(self) -> String {
        match self {
            LengthUnit::Millimeter => t!("unit.millimeter"),
            LengthUnit::Centimeter => t!("unit.centimeter"),
            LengthUnit::Meter => t!("unit.meter"),
            LengthUnit::Inch => t!("unit.inch"),
            LengthUnit::Foot => t!("unit.foot"),
        }
    }
}

/// What a shown value rounded away from the real one starts with: `~ 12`, as SketchUp does.
pub const APPROX: &str = "~ ";

/// The precision (mm) of the lengths shown: a micron. A rounded length closer than that to the
/// real one is not marked rounded, and the real one is edited to it — what is closer is float
/// noise (a point picked by a ray is off by about 1e-8 of its distance), not a measure.
const PRECISION: f64 = 1e-3;
const PRECISION_DIGITS: i32 = 3;

impl Units {
    /// A length in mm, for display in these units, as the locale writes it: `12,5 cm`
    /// (`12,5` when the symbol is not shown), `~ 12,5 cm` when rounded.
    pub fn format(&self, mm: f64) -> String {
        format!("{}{}", self.number(mm), self.suffix())
    }

    /// Does showing `mm` with these decimals round it?
    pub fn is_rounded(&self, mm: f64) -> bool {
        (self.rounded(mm) * self.length.mm() - mm).abs() > PRECISION
    }

    /// What follows a number shown in these units: ` cm`, or nothing when the symbol is not
    /// shown.
    pub fn suffix(&self) -> String {
        if self.symbol { format!(" {}", self.length.symbol()) } else { String::new() }
    }

    /// The number alone, in these units, without needless decimals: `12,5`, `~ 12,5` when
    /// rounded.
    pub fn number(&self, mm: f64) -> String {
        let approx = if self.is_rounded(mm) { APPROX } else { "" };
        skraft_i18n::number(&format!("{approx}{}", self.rounded(mm)))
    }

    /// The number to the precision of the lengths shown (for editing it), never marked
    /// rounded: `12,346`.
    pub fn exact_number(&self, mm: f64) -> String {
        // As many decimals as tell the precision in this unit.
        let p = 10f64.powi(PRECISION_DIGITS + self.length.mm().log10().ceil() as i32);
        let r = (mm / self.length.mm() * p).round() / p;
        let r = if r == 0.0 { 0.0 } else { r }; // no "-0"
        skraft_i18n::number(&r.to_string())
    }

    /// `mm` in these units, to these decimals.
    fn rounded(&self, mm: f64) -> f64 {
        let p = 10f64.powi(self.decimals.min(9) as i32);
        let r = (mm / self.length.mm() * p).round() / p;
        if r == 0.0 { 0.0 } else { r } // no "-0"
    }
}
