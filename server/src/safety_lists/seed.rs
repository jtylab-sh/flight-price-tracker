//! The bundled copy of a list, `data/safety-lists/<id>.tsv`: what a new
//! database starts with. `fpt safety-list-seed <id>` writes it from the
//! official file, through the same checks as a refresh.

use std::fmt::Write;

use time::{Date, format_description::well_known::Iso8601};

use super::{List, Listed, Official};

/// The bundled list. A bundled file that does not read is a broken build.
pub fn bundled(official: &Official) -> Result<List, String> {
    parse(official.seed)
}

fn parse(text: &str) -> Result<List, String> {
    let header = |key: &str| {
        let prefix = format!("# {key}: ");
        text.lines()
            .find_map(|line| line.strip_prefix(&prefix))
            .ok_or(format!("no {key} line"))
    };
    let date = Date::parse(header("date")?, &Iso8601::DATE).map_err(|error| error.to_string())?;
    let count = |key: &str| {
        header(key)?
            .parse::<u32>()
            .map_err(|error| error.to_string())
    };
    let airlines = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| match line.split('\t').collect::<Vec<_>>()[..] {
            [code, name, state] => Ok(Listed {
                code: code.to_owned(),
                name: name.to_owned(),
                state: state.to_owned(),
            }),
            _ => Err(format!("not three columns: {line}")),
        })
        .collect::<Result<_, _>>()?;
    let list = List {
        date,
        rows: count("rows")?,
        designated: count("designated")?,
        airlines,
    };
    // A refresh is held against these counts: from zero, none would pass.
    if list.rows == 0 || list.airlines.is_empty() {
        return Err("no airlines".to_owned());
    }
    Ok(list)
}

/// The file for this list.
pub fn render(official: &Official, list: &List) -> String {
    let mut text = format!(
        "# {}\n\
        # The only authentic version is the official one; this copy can be out of date.\n\
        # ICAO designators mapped to IATA codes through data/airlines.tsv (OpenTravelData, \
        CC BY 4.0), by `fpt safety-list-seed`\n\
        # link: {}\n# date: {}\n# rows: {}\n# designated: {}\n\
        # code<TAB>name on the list<TAB>state\n",
        official.title, official.page, list.date, list.rows, list.designated,
    );
    for airline in &list.airlines {
        // Writing to a String cannot fail.
        let _ = writeln!(
            text,
            "{}\t{}\t{}",
            airline.code, airline.name, airline.state
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety_lists::SafetyListId;

    #[test]
    fn a_rendered_list_reads_back_the_same() {
        let official = SafetyListId::Eu.official();
        let list = bundled(official).unwrap();
        assert_eq!(parse(&render(official, &list)).unwrap(), list);
    }

    #[test]
    fn a_broken_file_is_an_error() {
        assert!(parse("# date: 2026-12-11\n# rows: 1\nSU\tAEROFLOT\n").is_err());
        assert!(parse("# rows: 1\n# designated: 1\n").is_err());
        let empty = "# date: 2026-12-11\n# rows: 0\n# designated: 0\n";
        assert_eq!(parse(empty), Err("no airlines".to_owned()));
    }
}
