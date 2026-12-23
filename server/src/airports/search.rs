//! The airports for what somebody typed.

use icu_normalizer::DecomposingNormalizerBorrowed;

use super::{Airport, read};

const LIMIT: usize = 12;

/// An airport or city code first, then a whole city name ("london" before
/// East London), then the airports with a word that starts with each one
/// typed. Bigger airports first within each.
pub fn search(query: &str) -> serde_json::Result<Vec<Airport>> {
    let starts = |word: &str, typed: &str| word.starts_with(typed);
    let typed = words(query);
    if typed.is_empty() {
        return Ok(Vec::new());
    }
    let mut hits: Vec<(u8, Airport)> = read()?
        .into_iter()
        .filter_map(|airport| Some((rank(&airport, &typed, starts)?, airport)))
        .collect();
    hits.sort_by(|(a_rank, a), (b_rank, b)| {
        (a_rank, a.size, &a.code).cmp(&(b_rank, b.size, &b.code))
    });
    hits.truncate(LIMIT);
    Ok(hits.into_iter().map(|(_, airport)| airport).collect())
}

/// The airports of a place somebody named, in whole words, or Bali would also
/// be Balikpapan: only those in `country` (two letters) when it is given, then
/// only the best rank, then only the biggest size, so London leaves out East
/// London and its small airports. None when the name does not say one place:
/// it fits no airport, airports in more than one country, or more than
/// `LIMIT`.
pub fn of_place<'a>(airports: &'a [Airport], name: &str, country: Option<&str>) -> Vec<&'a str> {
    let is = |word: &str, named: &str| word == named;
    let typed = words(name);
    if typed.is_empty() {
        return Vec::new();
    }
    let mut best = None;
    let mut found: Vec<&Airport> = Vec::new();
    for airport in airports {
        if country.is_some_and(|code| !airport.country.eq_ignore_ascii_case(code)) {
            continue;
        }
        let Some(rank) = rank(airport, &typed, is) else {
            continue;
        };
        let fit = (rank, airport.size);
        if best.is_none_or(|best| fit < best) {
            best = Some(fit);
            found.clear();
        }
        if best == Some(fit) {
            found.push(airport);
        }
    }
    let one_country = found.windows(2).all(|two| two[0].country == two[1].country);
    if !one_country || found.len() > LIMIT {
        return Vec::new();
    }
    found.iter().map(|airport| airport.code.as_str()).collect()
}

/// Lower is better; `None` is no match. `fits` compares a word of the airport
/// with one that was typed.
fn rank(airport: &Airport, typed: &[String], fits: fn(&str, &str) -> bool) -> Option<u8> {
    let query = typed.join(" ");
    let codes = [&airport.code, &airport.city_code].map(|code| code.to_lowercase());
    let cities = [words(&airport.city), words(&airport.city_it)];
    if codes.contains(&query) {
        return Some(0);
    }
    if cities.iter().any(|city| city.join(" ") == query) {
        return Some(1);
    }
    let known = [
        codes.to_vec(),
        cities.concat(),
        words(&airport.name),
        words(&airport.keywords),
    ]
    .concat();
    let fits_one = |word: &String| known.iter().any(|other| fits(other, word));
    typed.iter().all(fits_one).then_some(2)
}

/// Lower case without accents: "São Paulo" and "sao paulo" are the same.
fn words(text: &str) -> Vec<String> {
    let plain: String = DecomposingNormalizerBorrowed::new_nfd()
        .normalize_iter(text.chars())
        .filter(|letter| !('\u{300}'..='\u{36f}').contains(letter))
        .collect();
    plain
        .to_lowercase()
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(query: &str) -> Vec<String> {
        let found = search(query).unwrap();
        found.into_iter().map(|airport| airport.code).collect()
    }

    #[test]
    fn finds_airports_by_code_city_and_words() {
        assert_eq!(codes("mxp"), ["MXP"]);
        assert_eq!(codes("Milano")[..3], codes("MIL")[..3]);
        assert!(codes("milan").contains(&"BGY".to_owned()));
        assert_eq!(codes("Madeira")[0], "FNC");
        assert_eq!(codes("sao paulo"), codes("São Paulo"));
        assert_eq!(codes("london")[0], "LGW", "East London comes later");
        assert_eq!(codes("Paris CDG"), ["CDG"]);
        assert!(codes("Milan, Italy").is_empty(), "no countries");
        assert!(codes(" - ").is_empty());
        assert!(codes("bali").contains(&"BPN".to_owned()), "still typing");
    }

    #[test]
    fn a_named_place_is_its_main_airports_in_one_country() {
        let airports = read().unwrap();
        for (name, country, expected) in [
            ("Milan", None, "BGY LIN MXP"),
            ("Milano", Some("it"), "BGY LIN MXP"),
            ("London", Some("GB"), "LGW LHR LTN STN"),
            ("Madeira", None, "FNC"),
            ("Santiago", Some("ES"), "SCQ"),
            ("lin", None, "LIN"),
            // In the United States and in Costa Rica.
            ("San José", None, ""),
            ("San José", Some("CR"), "SJO"),
            // GOA is Genoa's code.
            ("Goa", Some("IN"), "GOI"),
            ("Milan", Some("FR"), ""),
            ("Atlantis", None, ""),
            // Not Balikpapan, on Borneo.
            ("Bali", None, "DPS"),
            ("Bali", Some("ID"), "DPS"),
            ("Balikp", None, ""),
            ("rio de janeiro", None, "GIG SDU"),
            ("Rio de Jan", None, ""),
            ("Mallorca", None, "PMI"),
            ("SÃO PAULO", None, "CGH GRU VCP"),
            ("sao paulo", None, "CGH GRU VCP"),
            (" - ", Some("IT"), ""),
            ("International", Some("US"), ""),
        ] {
            let mut found = of_place(&airports, name, country);
            found.sort_unstable();
            assert_eq!(found.join(" "), expected, "{name} {country:?}");
        }
    }
}
