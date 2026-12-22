//! Currencies and amounts. Amounts are integers in the currency's minor
//! unit (cents for EUR), never floats.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// ISO 4217 code of a currency trips can be priced in.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type, clap::ValueEnum,
)]
#[serde(rename_all = "UPPERCASE")]
#[sqlx(rename_all = "UPPERCASE")]
#[value(rename_all = "UPPER")]
pub enum Currency {
    Aud,
    Brl,
    Cad,
    Chf,
    Cny,
    Czk,
    Dkk,
    Eur,
    Gbp,
    Hkd,
    Huf,
    Ils,
    Inr,
    Jpy,
    Krw,
    Mxn,
    Nok,
    Nzd,
    Pln,
    Ron,
    Sek,
    Sgd,
    Thb,
    Try,
    Usd,
    Zar,
}

impl Currency {
    /// The ISO 4217 code, upper case.
    pub fn code(self) -> String {
        format!("{self:?}").to_uppercase()
    }

    /// Digits after the decimal point (ISO 4217): 0 for yen and won, 2 for the rest here.
    pub fn minor_digits(self) -> i32 {
        match self {
            Self::Jpy | Self::Krw => 0,
            _ => 2,
        }
    }

    /// A price in whole units (as sources send it) in minor units. None
    /// unless it is a positive, plausible amount.
    pub fn minor_units(self, major: f64) -> Option<i64> {
        let minor = (major * 10_f64.powi(self.minor_digits())).round();
        // Far beyond any fare, and well inside i64.
        (1.0..1e15).contains(&minor).then_some(minor as i64)
    }
}

/// An amount of money.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
pub struct Money {
    /// In the currency's minor unit, for example cents: 14200 is 142.00 EUR.
    pub amount: i64,
    pub currency: Currency,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_units_become_minor_units() {
        assert_eq!(Currency::Eur.minor_units(145.0), Some(14_500));
        assert_eq!(Currency::Eur.minor_units(99.99), Some(9_999));
        assert_eq!(Currency::Jpy.minor_units(12_000.0), Some(12_000));
        assert_eq!(Currency::Eur.minor_units(0.0), None);
        assert_eq!(Currency::Eur.minor_units(f64::NAN), None);
        assert_eq!(Currency::Eur.code(), "EUR");
    }
}
