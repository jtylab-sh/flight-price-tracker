//! A change to a list that several devices, people's scripts and agents may
//! be changing at once.

use serde::Deserialize;
use utoipa::ToSchema;

/// A change to a list: the whole new list, or only the items to add and to
/// remove, which keeps what was changed elsewhere meanwhile.
#[derive(Debug, PartialEq, Deserialize, ToSchema)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "expected a list, or an object with `add` and `remove`"
)]
pub enum ListChange<T> {
    /// The whole new list.
    All(Vec<T>),
    Items {
        /// Added to the list, unless already in it.
        #[serde(default = "Vec::new")]
        add: Vec<T>,
        /// Removed from the list, if still in it.
        #[serde(default = "Vec::new")]
        remove: Vec<T>,
    },
}

impl<T: Clone> ListChange<T> {
    /// The list once changed. An added item that was already there is in it
    /// twice: the rules every list goes through keep each item once.
    pub fn apply(self, stored: &[T], same: impl Fn(&T, &T) -> bool) -> Vec<T> {
        match self {
            Self::All(list) => list,
            Self::Items { add, remove } => stored
                .iter()
                .filter(|item| !remove.iter().any(|gone| same(item, gone)))
                .cloned()
                .chain(add)
                .collect(),
        }
    }
}

/// A list of codes with a change made, if there is one; any case.
pub fn codes(change: Option<ListChange<String>>, stored: &[String]) -> Vec<String> {
    change.map_or_else(
        || stored.to_vec(),
        |change| change.apply(stored, |code, gone| code.eq_ignore_ascii_case(gone.trim())),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn changed(change: Value) -> Vec<String> {
        let change = serde_json::from_value(change).unwrap();
        codes(Some(change), &["FR".to_owned(), "W6".to_owned()])
    }

    #[test]
    fn items_change_only_themselves_and_a_list_replaces_all() {
        assert_eq!(changed(json!({ "add": ["U2"] })), ["FR", "W6", "U2"]);
        // Gone already, or in another case.
        assert_eq!(changed(json!({ "remove": [" fr", "VY"] })), ["W6"]);
        let both = json!({ "add": ["VY"], "remove": ["W6"] });
        assert_eq!(changed(both), ["FR", "VY"]);
        assert_eq!(changed(json!({})), ["FR", "W6"]);
        assert_eq!(changed(json!(["U2"])), ["U2"]);
        assert!(changed(json!([])).is_empty());
    }

    #[test]
    fn typos_and_nulls_are_refused() {
        for bad in [
            json!({ "added": ["U2"] }),
            json!({ "add": null }),
            json!("FR"),
        ] {
            let refused = serde_json::from_value::<ListChange<String>>(bad).unwrap_err();
            assert!(
                refused.to_string().contains("`add` and `remove`"),
                "{refused}"
            );
        }
    }
}
