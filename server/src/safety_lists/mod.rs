//! Official air safety lists: the airlines each one bans that have an IATA
//! code. Each list lives in the database (`safety_lists`), seeded from the
//! bundled `data/safety-lists/<id>.tsv` and kept current by a background
//! task that reads the official file (`refresh`). Nothing from it is used
//! before `validate` accepts it. An account leaves out the airlines of the
//! lists it turns on, besides its own block list.

mod page;
mod refresh;
mod seed;
mod sheet;
mod store;
mod validate;

#[cfg(test)]
mod tests;

pub use refresh::{spawn, write_seed};
pub use store::{Stored, codes, load, seed};

use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;

/// An official air safety list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum SafetyListId {
    /// The EU Air Safety List, Annex A: airlines banned in the EU.
    Eu,
}

impl SafetyListId {
    /// Every list, in the order Settings shows them.
    pub const ALL: [Self; 1] = [Self::Eu];

    /// As stored and in the API.
    pub fn key(self) -> &'static str {
        match self {
            Self::Eu => "eu",
        }
    }

    pub fn official(self) -> &'static Official {
        match self {
            Self::Eu => &EU,
        }
    }
}

/// Where an official list is published and what its file looks like.
pub struct Official {
    pub title: &'static str,
    /// The official page, which links the Excel file.
    pub page: &'static str,
    /// The bundled copy: the list until the first refresh that is used.
    seed: &'static str,
    sheet: &'static str,
    /// Text in the headers of the name, certificate, ICAO designator and
    /// state columns, lower case, in this order.
    columns: [&'static str; 4],
    /// ICAO designators on the list for years: a sheet without one of them
    /// is misread, not changed. If one really leaves the list, drop it here.
    landmarks: &'static [&'static str],
}

const EU: Official = Official {
    title: "EU Air Safety List, Annex A: air carriers banned in the EU",
    page: "https://transport.ec.europa.eu/transport-themes/eu-air-safety-list_en",
    seed: include_str!("../../../data/safety-lists/eu.tsv"),
    sheet: "Annex A",
    columns: [
        "name of the legal entity",
        "certificate",
        "icao",
        "state of the operator",
    ],
    landmarks: &["AFL", "IAW", "RNA"],
};

/// An airline on a list: its IATA code, and its name and state as the list
/// prints them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub code: String,
    pub name: String,
    pub state: String,
}

/// A list as read from its official file, or bundled, and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    /// The date the official page gives the file.
    pub date: Date,
    /// Airline rows on the sheet, and how many of them have an ICAO
    /// designator: what the next refresh is held against.
    pub rows: u32,
    pub designated: u32,
    /// Sorted by code, each code once.
    pub airlines: Vec<Listed>,
}

/// Lists as stored for an account: keys joined by commas, or none. A key no
/// longer known (a list a release dropped) is skipped.
pub fn stored(joined: Option<&str>) -> Vec<SafetyListId> {
    let keys: Vec<&str> = joined
        .map(|joined| joined.split(',').collect())
        .unwrap_or_default();
    SafetyListId::ALL
        .into_iter()
        .filter(|id| keys.contains(&id.key()))
        .collect()
}

/// Lists as stored for an account; NULL for none.
pub fn joined(ids: &[SafetyListId]) -> Option<String> {
    let keys: Vec<&str> = ids.iter().map(|id| id.key()).collect();
    (!keys.is_empty()).then(|| keys.join(","))
}

/// What an account leaves out: its own blocked airlines and the airlines
/// of the lists it turned on, sorted, each once.
pub fn left_out(own: &[String], listed: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut codes: Vec<String> = own.iter().cloned().chain(listed).collect();
    codes.sort();
    codes.dedup();
    codes
}
