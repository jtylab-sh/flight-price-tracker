//! Airline names by IATA code from `data/airlines.tsv`, embedded at compile
//! time. Refresh it with `scripts/update-airlines.mjs`. The file is sorted by
//! code, so a lookup is a binary search.

use std::sync::LazyLock;

const DATA: &str = include_str!("../../data/airlines.tsv");

/// `(code, name)` pairs, sorted by code. `#` lines are the file's header.
static AIRLINES: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| {
    DATA.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .collect()
});

/// Every airline in service, `(code, name)`, sorted by code.
pub fn all() -> &'static [(&'static str, &'static str)] {
    &AIRLINES
}

/// The name of the airline with this two character IATA code (upper case),
/// if it is in service.
pub fn name(code: &str) -> Option<&'static str> {
    let airlines = &*AIRLINES;
    airlines
        .binary_search_by(|&(known, _)| known.cmp(code))
        .ok()
        .map(|index| airlines[index].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn well_known_codes_have_their_current_holder() {
        assert_eq!(name("FR"), Some("Ryanair"));
        assert_eq!(name("W4"), Some("Wizz Air Malta"));
        assert_eq!(name("U2"), Some("easyJet"));
        assert_eq!(name("TP"), Some("TAP Air Portugal"));
        assert_eq!(name("AZ"), Some("ITA Airways"));
        assert_eq!(name("LH"), Some("Lufthansa"));
        assert_eq!(name("DY"), Some("Norwegian"));
        assert_eq!(name("VL"), Some("Lufthansa City Airlines"));
        assert_eq!(name("XX"), None);
        assert_eq!(name("fr"), None);
    }

    #[test]
    fn the_table_is_sorted_by_code() {
        assert!(AIRLINES.len() > 500);
        assert!(AIRLINES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}
