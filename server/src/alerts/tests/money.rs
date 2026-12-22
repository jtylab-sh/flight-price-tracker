//! Money in every currency trips can use, in both languages, against what
//! `Intl.NumberFormat` gives (Node 24, ICU 78) with
//! `trailingZeroDisplay: "stripIfInteger"`, as the web app shows prices.

use serde_json::json;

use super::super::format::money;
use crate::{auth::Locale, money::Currency};

/// 12,345.50 and 999.05 in the currency (12,345 and 999 yen or won).
const AMOUNTS: [i64; 2] = [1_234_550, 99_905];

/// Per currency: English for both amounts, then Italian.
const EXPECTED: &str = "\
AUD|A$12,345.50|A$999.05|12.345,50\u{a0}A$|999,05\u{a0}A$\n\
BRL|R$12,345.50|R$999.05|12.345,50\u{a0}BRL|999,05\u{a0}BRL\n\
CAD|CA$12,345.50|CA$999.05|12.345,50\u{a0}CA$|999,05\u{a0}CA$\n\
CHF|CHF\u{a0}12,345.50|CHF\u{a0}999.05|12.345,50\u{a0}CHF|999,05\u{a0}CHF\n\
CNY|CN¥12,345.50|CN¥999.05|12.345,50\u{a0}CN¥|999,05\u{a0}CN¥\n\
CZK|CZK\u{a0}12,345.50|CZK\u{a0}999.05|12.345,50\u{a0}CZK|999,05\u{a0}CZK\n\
DKK|DKK\u{a0}12,345.50|DKK\u{a0}999.05|12.345,50\u{a0}DKK|999,05\u{a0}DKK\n\
EUR|€12,345.50|€999.05|12.345,50\u{a0}€|999,05\u{a0}€\n\
GBP|£12,345.50|£999.05|12.345,50\u{a0}£|999,05\u{a0}£\n\
HKD|HK$12,345.50|HK$999.05|12.345,50\u{a0}HKD|999,05\u{a0}HKD\n\
HUF|HUF\u{a0}12,346|HUF\u{a0}999|12.346\u{a0}HUF|999\u{a0}HUF\n\
ILS|₪12,345.50|₪999.05|12.345,50\u{a0}₪|999,05\u{a0}₪\n\
INR|₹12,345.50|₹999.05|12.345,50\u{a0}INR|999,05\u{a0}INR\n\
JPY|¥1,234,550|¥99,905|1.234.550\u{a0}JPY|99.905\u{a0}JPY\n\
KRW|₩1,234,550|₩99,905|1.234.550\u{a0}KRW|99.905\u{a0}KRW\n\
MXN|MX$12,345.50|MX$999.05|12.345,50\u{a0}MXN|999,05\u{a0}MXN\n\
NOK|NOK\u{a0}12,345.50|NOK\u{a0}999.05|12.345,50\u{a0}NOK|999,05\u{a0}NOK\n\
NZD|NZ$12,345.50|NZ$999.05|12.345,50\u{a0}NZ$|999,05\u{a0}NZ$\n\
PLN|PLN\u{a0}12,345.50|PLN\u{a0}999.05|12.345,50\u{a0}PLN|999,05\u{a0}PLN\n\
RON|RON\u{a0}12,345.50|RON\u{a0}999.05|12.345,50\u{a0}RON|999,05\u{a0}RON\n\
SEK|SEK\u{a0}12,345.50|SEK\u{a0}999.05|12.345,50\u{a0}SEK|999,05\u{a0}SEK\n\
SGD|SGD\u{a0}12,345.50|SGD\u{a0}999.05|12.345,50\u{a0}SGD|999,05\u{a0}SGD\n\
THB|THB\u{a0}12,345.50|THB\u{a0}999.05|12.345,50\u{a0}฿|999,05\u{a0}฿\n\
TRY|TRY\u{a0}12,345.50|TRY\u{a0}999.05|12.345,50\u{a0}TRY|999,05\u{a0}TRY\n\
USD|$12,345.50|$999.05|12.345,50\u{a0}USD|999,05\u{a0}USD\n\
ZAR|ZAR\u{a0}12,345.50|ZAR\u{a0}999.05|12.345,50\u{a0}ZAR|999,05\u{a0}ZAR\n\
";

#[test]
fn every_currency_matches_intl_in_both_languages() {
    let locales = [Locale::En, Locale::En, Locale::It, Locale::It];
    assert_eq!(EXPECTED.lines().count(), 26);
    for row in EXPECTED.lines() {
        let mut cells = row.split('|');
        let code = cells.next().unwrap();
        let currency: Currency = serde_json::from_value(json!(code)).unwrap();
        for (index, expected) in cells.enumerate() {
            let amount = AMOUNTS[index % 2];
            assert_eq!(money(locales[index], amount, currency), expected, "{code}");
        }
    }
}
