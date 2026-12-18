//! When the server is used: every playback the journal keeps, as a start and
//! a length, for choosing the moment a maintenance disturbs the fewest.
//!
//! Only the instants are given, in universal time: the page that shows them
//! sorts them by the hours of whoever looks, which only it knows.

use std::collections::HashMap;

use melyxar_core::id::UserId;
use melyxar_core::time::Timestamp;
use serde::Serialize;
use serde_json::Value;
use time::Duration;
use time::format_description::well_known::Rfc3339;

use crate::{AppState, Result};

/// The longest pause still counted as somebody being there: past it, only
/// the time really played counts, so a film left paused all night does not
/// fill the night.
const PAUSE_STILL_THERE: Duration = Duration::hours(1);

/// An account the playbacks are about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub id: UserId,
    pub name: String,
}

/// One playback: whose, when it began, and for how long somebody was there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Playing {
    /// Its account, by its place in `accounts`.
    pub account: usize,
    #[serde(with = "time::serde::rfc3339")]
    pub from: Timestamp,
    pub seconds: i64,
}

/// Every playback the journal keeps, the accounts the most used first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsageHours {
    pub accounts: Vec<Account>,
    pub playbacks: Vec<Playing>,
}

/// What the journal keeps of when the server was used.
pub async fn collect(state: &AppState) -> Result<UsageHours> {
    let lines = state
        .database()
        .activity_of_kind_by_accounts(crate::activity::WATCHED)
        .await?;
    let mut accounts: Vec<Account> = Vec::new();
    let mut place: HashMap<UserId, usize> = HashMap::new();
    let mut playbacks = Vec::new();
    for line in lines {
        let details = line
            .details
            .as_deref()
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null);
        let Some((from, seconds)) = span(line.at, &details) else {
            continue;
        };
        let account = *place.entry(line.user_id).or_insert_with(|| {
            accounts.push(Account {
                id: line.user_id,
                name: line.user_name.clone(),
            });
            accounts.len() - 1
        });
        playbacks.push(Playing {
            account,
            from,
            seconds,
        });
    }
    Ok(most_used_first(accounts, playbacks))
}

/// When somebody was there for a playback that ended at `ended`, from what
/// its line says: from its start to its end, a pause of up to an hour
/// counting as being there; past that, from its start for the time played.
/// Nothing for a playback that played nothing.
fn span(ended: Timestamp, details: &Value) -> Option<(Timestamp, i64)> {
    let played = details
        .get("played_seconds")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    if played <= 0 {
        return None;
    }
    let played = Duration::seconds(played);
    let started = details
        .get("started_at")
        .and_then(Value::as_str)
        .and_then(|text| Timestamp::parse(text, &Rfc3339).ok())
        .filter(|started| *started <= ended)
        .unwrap_or(ended - played);
    let there = ended - started;
    let there = if there > played + PAUSE_STILL_THERE {
        played
    } else {
        there.max(played)
    };
    Some((started, there.whole_seconds()))
}

/// The accounts ordered by how long they used the server, the most first,
/// with every playback pointing at its account's new place.
fn most_used_first(accounts: Vec<Account>, playbacks: Vec<Playing>) -> UsageHours {
    let mut total = vec![0_i64; accounts.len()];
    for playing in &playbacks {
        total[playing.account] += playing.seconds;
    }
    let mut order: Vec<usize> = (0..accounts.len()).collect();
    order.sort_by(|a, b| {
        total[*b]
            .cmp(&total[*a])
            .then_with(|| accounts[*a].name.cmp(&accounts[*b].name))
    });
    let mut moved_to = vec![0; accounts.len()];
    for (now, was) in order.iter().enumerate() {
        moved_to[*was] = now;
    }
    UsageHours {
        accounts: order.iter().map(|was| accounts[*was].clone()).collect(),
        playbacks: playbacks
            .into_iter()
            .map(|playing| Playing {
                account: moved_to[playing.account],
                ..playing
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use time::macros::datetime;

    const ENDED: Timestamp = datetime!(2026-03-10 22:00 UTC);

    #[test]
    fn a_playback_counts_from_its_start_to_its_end_short_pauses_included() {
        let details = json!({ "started_at": "2026-03-10T20:00:00Z", "played_seconds": 6600 });
        assert_eq!(
            span(ENDED, &details),
            Some((datetime!(2026-03-10 20:00 UTC), 7200))
        );
    }

    #[test]
    fn a_pause_of_more_than_an_hour_leaves_only_the_time_played() {
        let details = json!({ "started_at": "2026-03-10T08:00:00Z", "played_seconds": 1800 });
        assert_eq!(
            span(ENDED, &details),
            Some((datetime!(2026-03-10 08:00 UTC), 1800))
        );
    }

    #[test]
    fn a_line_without_its_start_counts_back_from_its_end() {
        let details = json!({ "played_seconds": 600 });
        assert_eq!(
            span(ENDED, &details),
            Some((datetime!(2026-03-10 21:50 UTC), 600))
        );
        let later = json!({ "started_at": "2026-03-11T08:00:00Z", "played_seconds": 600 });
        assert_eq!(
            span(ENDED, &later),
            Some((datetime!(2026-03-10 21:50 UTC), 600)),
            "a start after the end"
        );
    }

    #[test]
    fn a_playback_that_played_nothing_is_not_counted() {
        assert_eq!(
            span(
                ENDED,
                &json!({ "started_at": "2026-03-10T21:00:00Z", "played_seconds": 0 })
            ),
            None
        );
        assert_eq!(span(ENDED, &Value::Null), None);
    }

    #[test]
    fn the_accounts_that_used_it_most_come_first_and_their_playbacks_follow_them() {
        let ada = Account {
            id: UserId::new(),
            name: "ada".to_string(),
        };
        let bert = Account {
            id: UserId::new(),
            name: "bert".to_string(),
        };
        let at = |account, seconds| Playing {
            account,
            from: ENDED,
            seconds,
        };
        let sorted = most_used_first(
            vec![ada.clone(), bert.clone()],
            vec![at(0, 10), at(1, 30), at(0, 5)],
        );
        assert_eq!(sorted.accounts, vec![bert, ada]);
        assert_eq!(sorted.playbacks, vec![at(1, 10), at(0, 30), at(1, 5)]);
    }
}
