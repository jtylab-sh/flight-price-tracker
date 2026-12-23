//! The airports for what somebody typed.

use icu_normalizer::DecomposingNormalizerBorrowed;

use super::{Airport, read};

const LIMIT: usize = 12;

/// An airport or city code first, then a whole city name ("london" before
/// East London), then the airports with a word that starts with each one
/// typed. Bigger airports first within each.
pub fn search(query: &str) -> serde_json::Result<Vec<Airport>> {
    let typed = words(query);
    if typed.is_empty() {
        return Ok(Vec::new());
    }
    let mut hits: Vec<(u8, Airport)> = read()?
        .into_iter()
        .filter_map(|airport| Some((rank(&airport, &typed)?, airport)))
        .collect();
    hits.sort_by(|(a_rank, a), (b_rank, b)| {
        (a_rank, a.size, &a.code).cmp(&(b_rank, b.size, &b.code))
    });
    hits.truncate(LIMIT);
    Ok(hits.into_iter().map(|(_, airport)| airport).collect())
}

/// Lower is better; `None` is no match.
fn rank(airport: &Airport, typed: &[String]) -> Option<u8> {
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
    let starts_one = |word: &String| known.iter().any(|other| other.starts_with(word));
    typed.iter().all(starts_one).then_some(2)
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
    }
}
