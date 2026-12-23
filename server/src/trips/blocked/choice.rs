//! The airlines an account never wants, as chosen and as stored.

use sqlx::{SqliteConnection, SqliteExecutor};

use crate::{
    airlines,
    error::{AppError, Field, Rule, Violation},
    safety_lists::{self, SafetyListId},
    trips::{
        self,
        list_change::{self, ListChange},
        restart,
    },
};

/// The airlines an account never wants: its own block list and the safety
/// lists it turned on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// IATA codes, sorted.
    pub airlines: Vec<String>,
    /// In the order of `SafetyListId::ALL`.
    pub lists: Vec<SafetyListId>,
}

impl Choice {
    /// A new choice: these airlines and these lists; the stored ones for
    /// what is not given.
    pub fn chosen(
        airlines: Option<ListChange<String>>,
        lists: Option<ListChange<SafetyListId>>,
        stored: &Self,
    ) -> Result<Self, AppError> {
        let airlines = list_change::codes(airlines, &stored.airlines);
        let airlines = known(&airlines, &stored.airlines)?;
        let lists = lists.map_or_else(
            || stored.lists.clone(),
            |change| in_order(&change.apply(&stored.lists, PartialEq::eq)),
        );
        Ok(Self { airlines, lists })
    }

    /// Every airline it leaves out, with the lists as stored.
    pub fn left_out(&self, lists: &[safety_lists::Stored]) -> Vec<String> {
        safety_lists::left_out(&self.airlines, safety_lists::codes(lists, &self.lists))
    }
}

pub async fn load(db: impl SqliteExecutor<'_>, user_id: i64) -> Result<Choice, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT blocked_airlines AS "airlines?", safety_lists AS "lists?"
        FROM users WHERE id = ?1"#,
        user_id,
    )
    .fetch_optional(db)
    .await?;
    let (airlines, lists) = row.map(|row| (row.airlines, row.lists)).unwrap_or_default();
    Ok(Choice {
        airlines: trips::airline_codes(airlines.as_deref()),
        lists: safety_lists::stored(lists.as_deref()),
    })
}

/// Saves the choice and, with `restart`, restarts the account's trips that
/// are not over (the checker's `next_due` rule): how many restarted.
/// `connection` is the transaction the stored choice was read in.
pub async fn save(
    connection: &mut SqliteConnection,
    user_id: i64,
    choice: &Choice,
    restart: bool,
) -> Result<usize, sqlx::Error> {
    let airlines = (!choice.airlines.is_empty()).then(|| choice.airlines.join(","));
    let lists = safety_lists::joined(&choice.lists);
    sqlx::query!(
        "UPDATE users SET blocked_airlines = ?2, safety_lists = ?3 WHERE id = ?1",
        user_id,
        airlines,
        lists,
    )
    .execute(&mut *connection)
    .await?;
    let mut restarted = Vec::new();
    if restart {
        restarted = sqlx::query_scalar!(
            r#"UPDATE trips
            SET next_check_at =
                CASE WHEN paused THEN next_check_at ELSE MIN(next_check_at, unixepoch()) END
            WHERE user_id = ?1 AND date(latest_return, -min_stay_days || ' days') >= date('now')
            RETURNING id AS "id!""#,
            user_id,
        )
        .fetch_all(&mut *connection)
        .await?;
    }
    for id in &restarted {
        restart::start_over(connection, *id, true).await?;
    }
    Ok(restarted.len())
}

/// In the order of `SafetyListId::ALL`, each once.
fn in_order(lists: &[SafetyListId]) -> Vec<SafetyListId> {
    SafetyListId::ALL
        .into_iter()
        .filter(|id| lists.contains(id))
        .collect()
}

/// Upper case, sorted, each once; every code must be an airline in service
/// or one already blocked (a release may drop an airline from the table).
fn known(codes: &[String], stored: &[String]) -> Result<Vec<String>, AppError> {
    let mut cleaned: Vec<String> = codes
        .iter()
        .map(|code| code.trim().to_ascii_uppercase())
        .collect();
    let unknown = |code: &String| airlines::name(code).is_none() && !stored.contains(code);
    if cleaned.iter().any(unknown) {
        let violation = Violation {
            field: Field::Airlines,
            code: Rule::UnknownAirline,
        };
        return Err(AppError::Rules(vec![violation]));
    }
    cleaned.sort();
    cleaned.dedup();
    Ok(cleaned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(list: &[&str]) -> Vec<String> {
        list.iter().map(|code| (*code).to_owned()).collect()
    }

    #[test]
    fn codes_are_cleaned_up_and_unknown_ones_refused() {
        let cleaned = known(&codes(&[" w4", "FR", "fr"]), &[]).unwrap();
        assert_eq!(cleaned, ["FR", "W4"]);
        assert!(known(&codes(&["FR", "XX"]), &[]).is_err());
        assert!(known(&[], &[]).unwrap().is_empty());
        // No longer in the table, but already blocked: kept.
        let dropped = codes(&["XX"]);
        assert_eq!(
            known(&codes(&["FR", "xx"]), &dropped).unwrap(),
            ["FR", "XX"]
        );
    }

    #[test]
    fn what_is_not_given_stays_and_lists_are_ordered_once() {
        let stored = Choice {
            airlines: codes(&["FR"]),
            lists: vec![SafetyListId::Eu],
        };
        assert_eq!(Choice::chosen(None, None, &stored).unwrap(), stored);
        let none = || Some(ListChange::All(Vec::new()));
        let twice = Some(ListChange::All(vec![SafetyListId::Eu, SafetyListId::Eu]));
        let chosen = Choice::chosen(none(), twice, &stored).unwrap();
        assert_eq!(chosen.lists, [SafetyListId::Eu]);
        assert!(chosen.airlines.is_empty());
        let off = Some(ListChange::All(Vec::new()));
        let off = Choice::chosen(none(), off, &stored).unwrap();
        assert!(off.lists.is_empty());
        assert_eq!(off.left_out(&[]), Vec::<String>::new());
    }
}
