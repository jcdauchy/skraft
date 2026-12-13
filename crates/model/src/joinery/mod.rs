//! The joints between parts (docs/tools/tenon-mortise.md): each made of bodies and links the
//! model already has, its settings kept on what it made.

pub(crate) mod faces;
pub(crate) mod follow;
pub(crate) mod groove;
pub(crate) mod loose;
pub(crate) mod peg;
pub(crate) mod tenon;

use skraft_kernel::topo::PlanarFace;

use crate::{LengthUnit, Units};

/// How far apart two parts that do not touch are, told in the units of the document
/// (docs/tools/loose-tenons.md#parts-that-do-not-touch).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Apart {
    pub microns: u64,
    pub unit: LengthUnit,
    pub decimals: u8,
}

impl Apart {
    /// Between the flat faces of two parts (in the same axes): none when they meet or overlap.
    pub(crate) fn between(a: &[PlanarFace], b: &[PlanarFace], units: &Units) -> Option<Apart> {
        let mm = faces::apart(a, b)?;
        // Enough decimals to tell a gap of a tenth of a millimetre.
        let least = match units.length {
            LengthUnit::Millimeter => 1,
            LengthUnit::Centimeter => 2,
            LengthUnit::Inch => 3,
            LengthUnit::Meter | LengthUnit::Foot => 4,
        };
        Some(Apart { microns: (mm * 1000.0).round() as u64, unit: units.length, decimals: units.decimals.max(least) })
    }

    /// The gap in mm.
    pub fn mm(&self) -> f64 {
        self.microns as f64 / 1000.0
    }

    /// `12,5 mm`, the symbol always shown.
    pub(crate) fn text(&self) -> String {
        Units { length: self.unit, decimals: self.decimals, symbol: true }.format(self.mm())
    }
}
