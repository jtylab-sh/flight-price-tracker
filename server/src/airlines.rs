//! Airline names by IATA code from `data/airlines.tsv`, embedded at compile
//! time, with the ICAO designator of each code's holder. Refresh it with
//! `scripts/update-airlines.ts`. The file is sorted by code, so a lookup is
//! a binary search.

use std::sync::LazyLock;

const DATA: &str = include_str!("../../data/airlines.tsv");

/// An airline in service: the holder of an IATA code today.
pub struct Airline {
    pub code: &'static str,
    pub name: &'static str,
    /// Empty when the holder has none.
    pub icao: &'static str,
}

/// Sorted by code. `#` lines are the file's header.
static AIRLINES: LazyLock<Vec<Airline>> = LazyLock::new(|| {
    DATA.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut cells = line.split('\t');
            let (code, name) = (cells.next()?, cells.next()?);
            let icao = cells.next().unwrap_or_default();
            Some(Airline { code, name, icao })
        })
        .collect()
});

/// Every airline in service, sorted by code.
pub fn all() -> &'static [Airline] {
    &AIRLINES
}

/// The name of the airline with this two character IATA code (upper case),
/// if it is in service.
pub fn name(code: &str) -> Option<&'static str> {
    let airlines = &*AIRLINES;
    airlines
        .binary_search_by(|airline| airline.code.cmp(code))
        .ok()
        .map(|index| airlines[index].name)
}

/// The IATA codes whose holder today has this ICAO designator.
pub fn codes_of(icao: &str) -> impl Iterator<Item = &'static str> {
    AIRLINES
        .iter()
        .filter(move |airline| !icao.is_empty() && airline.icao == icao)
        .map(|airline| airline.code)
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
    fn icao_designators_lead_to_their_current_holder() {
        assert_eq!(codes_of("RYR").collect::<Vec<_>>(), ["FR"]);
        assert_eq!(codes_of("AFL").collect::<Vec<_>>(), ["SU"]);
        assert_eq!(codes_of("").count(), 0);
    }

    #[test]
    fn the_table_is_sorted_by_code() {
        assert!(AIRLINES.len() > 500);
        assert!(AIRLINES.windows(2).all(|pair| pair[0].code < pair[1].code));
    }
}
