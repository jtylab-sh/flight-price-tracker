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
    /// unless a flight can cost that.
    pub fn minor_units(self, major: f64) -> Option<i64> {
        let minor = (major * 10_f64.powi(self.minor_digits())).round();
        // Far beyond any fare, and well inside i64.
        let amount = (0.0..1e15).contains(&minor).then_some(minor as i64)?;
        self.is_fare(amount).then_some(amount)
    }

    /// Whether an amount in minor units is not too low for a flight. A
    /// source's mistake of a cent would alert, and as the lowest price ever
    /// seen it would keep every real low after it from alerting.
    pub fn is_fare(self, minor: i64) -> bool {
        minor >= self.lowest_fare()
    }

    /// In minor units: a small round amount in each currency, not converted
    /// from one, well under any real fare.
    fn lowest_fare(self) -> i64 {
        match self {
            Self::Jpy => 100,
            Self::Krw => 1_000,
            Self::Huf => 10_000,
            Self::Czk
            | Self::Dkk
            | Self::Hkd
            | Self::Inr
            | Self::Mxn
            | Self::Nok
            | Self::Sek
            | Self::Thb
            | Self::Try
            | Self::Zar => 1_000,
            _ => 100,
        }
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
    use clap::ValueEnum;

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

    #[test]
    fn only_a_price_a_flight_can_have_is_one() {
        let eur = |major| Currency::Eur.minor_units(major);
        for absurd in [0.01, 0.99, 0.0, -0.01, -145.0, 1e13, f64::INFINITY] {
            assert_eq!(eur(absurd), None, "{absurd}");
        }
        assert_eq!(eur(1.0), Some(100));
        assert_eq!(eur(4.99), Some(499));
        assert_eq!(eur(1e12), Some(100_000_000_000_000));
    }

    #[test]
    fn every_currency_has_its_floor() {
        let floors = [
            (1.0, "AUD BRL CAD CHF CNY EUR GBP ILS NZD PLN RON SGD USD"),
            (10.0, "CZK DKK HKD INR MXN NOK SEK THB TRY ZAR"),
            (100.0, "HUF JPY"),
            (1000.0, "KRW"),
        ];
        let mut tested = 0;
        for (floor, codes) in floors {
            for code in codes.split(' ') {
                let currency = Currency::from_str(code, false).unwrap();
                let just_under = floor - 10_f64.powi(-currency.minor_digits());
                assert_eq!(currency.minor_units(just_under), None, "{code}");
                assert!(currency.minor_units(floor).is_some(), "{code}");
                tested += 1;
            }
        }
        assert_eq!(tested, Currency::value_variants().len());
    }
}
