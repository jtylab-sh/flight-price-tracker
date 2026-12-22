//! Money and dates in English and Italian, as the web app's `Intl` shows
//! them (CLDR rules): `€1,234.50` and `1234,50 €`, `Sat, Jan 23, 2027` and
//! `sab 23 gen 2027`. Two languages do not need a formatting library; the
//! tests hold the strings `Intl` makes.

use time::Date;

use crate::{auth::Locale, money::Currency};

/// CLDR puts a no-break space between a number and a currency.
const NBSP: char = '\u{a0}';

const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTHS_IT: [&str; 12] = [
    "gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic",
];
const WEEKDAYS_EN: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const WEEKDAYS_IT: [&str; 7] = ["lun", "mar", "mer", "gio", "ven", "sab", "dom"];

/// An amount in minor units, without decimals when it is whole (as the web
/// app shows prices). Amounts here are prices and differences, never
/// negative.
pub fn money(locale: Locale, amount: i64, currency: Currency) -> String {
    let amount = amount.unsigned_abs();
    let (digits, amount) = match currency {
        // Prices keep fillér, but Intl shows forints whole, rounding half up.
        Currency::Huf => (0, (amount + 50) / 100),
        _ => (currency.minor_digits().unsigned_abs(), amount),
    };
    let scale = 10_u64.pow(digits);
    let (whole, fraction) = (amount / scale, amount % scale);
    let (group, decimal, min_grouped) = match locale {
        Locale::En => (',', '.', 1000),
        // Italian groups only from five digits on: 1234 but 12.345.
        Locale::It => ('.', ',', 10_000),
    };
    let mut number = grouped(whole, group, min_grouped);
    if fraction > 0 {
        let width = usize::try_from(digits).unwrap_or(2);
        number.push(decimal);
        number.push_str(&format!("{fraction:0width$}"));
    }
    let symbol = symbol(locale, currency);
    match locale {
        // Letters are kept apart from the number, signs are not: CHF 12, €12.
        Locale::En if symbol.ends_with(|c: char| c.is_ascii_alphabetic()) => {
            format!("{symbol}{NBSP}{number}")
        }
        Locale::En => format!("{symbol}{number}"),
        Locale::It => format!("{number}{NBSP}{symbol}"),
    }
}

fn grouped(whole: u64, separator: char, min_grouped: u64) -> String {
    let digits = whole.to_string();
    if whole < min_grouped {
        return digits;
    }
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(separator);
        }
        out.push(digit);
    }
    out
}

/// The symbol CLDR gives each currency in the locale; the code when it has
/// none of its own there.
fn symbol(locale: Locale, currency: Currency) -> String {
    use Currency::{Aud, Brl, Cad, Cny, Eur, Gbp, Hkd, Ils, Inr, Jpy, Krw, Mxn, Nzd, Thb, Usd};
    let symbol = match (locale, currency) {
        (_, Aud) => "A$",
        (_, Cad) => "CA$",
        (_, Cny) => "CN¥",
        (_, Eur) => "€",
        (_, Gbp) => "£",
        (_, Ils) => "₪",
        (_, Nzd) => "NZ$",
        (Locale::En, Brl) => "R$",
        (Locale::En, Hkd) => "HK$",
        (Locale::En, Inr) => "₹",
        (Locale::En, Jpy) => "¥",
        (Locale::En, Krw) => "₩",
        (Locale::En, Mxn) => "MX$",
        (Locale::En, Usd) => "$",
        (Locale::It, Thb) => "฿",
        _ => return currency.code(),
    };
    symbol.to_owned()
}

/// A calendar date with its weekday and year.
pub fn date(locale: Locale, date: Date) -> String {
    let weekday = usize::from(date.weekday().number_days_from_monday());
    let month = usize::from(u8::from(date.month())) - 1;
    let (day, year) = (date.day(), date.year());
    match locale {
        Locale::En => {
            let (weekday, month) = (WEEKDAYS_EN[weekday], MONTHS_EN[month]);
            format!("{weekday}, {month} {day}, {year}")
        }
        Locale::It => {
            let (weekday, month) = (WEEKDAYS_IT[weekday], MONTHS_IT[month]);
            format!("{weekday} {day} {month} {year}")
        }
    }
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;

    /// What `Intl.NumberFormat` gives, with `trailingZeroDisplay: "stripIfInteger"`.
    #[test]
    fn money_matches_intl() {
        let cases = [
            (Locale::En, 1_234_550, Currency::Eur, "€12,345.50"),
            (Locale::En, 123_400, Currency::Eur, "€1,234"),
            (Locale::En, 99_900, Currency::Usd, "$999"),
            (Locale::En, 1_234_550, Currency::Chf, "CHF\u{a0}12,345.50"),
            (Locale::En, 12_346, Currency::Jpy, "¥12,346"),
            (Locale::En, 100_000_000, Currency::Cad, "CA$1,000,000"),
            (Locale::It, 1_234_550, Currency::Eur, "12.345,50\u{a0}€"),
            (Locale::It, 123_400, Currency::Eur, "1234\u{a0}€"),
            (Locale::It, 99_905, Currency::Usd, "999,05\u{a0}USD"),
            (Locale::It, 12_346, Currency::Jpy, "12.346\u{a0}JPY"),
            (Locale::It, 100_000_000, Currency::Thb, "1.000.000\u{a0}฿"),
            (Locale::It, 1_234_550, Currency::Gbp, "12.345,50\u{a0}£"),
        ];
        for (locale, amount, currency, expected) in cases {
            assert_eq!(money(locale, amount, currency), expected);
        }
    }

    /// What `Intl.DateTimeFormat` gives with weekday and month `short`.
    #[test]
    fn dates_match_intl() {
        assert_eq!(date(Locale::En, date!(2027 - 01 - 23)), "Sat, Jan 23, 2027");
        assert_eq!(date(Locale::En, date!(2027 - 09 - 05)), "Sun, Sep 5, 2027");
        assert_eq!(date(Locale::It, date!(2027 - 01 - 23)), "sab 23 gen 2027");
        assert_eq!(date(Locale::It, date!(2027 - 09 - 05)), "dom 5 set 2027");
    }
}
