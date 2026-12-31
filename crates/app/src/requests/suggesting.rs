//! The genres an account watches most, and the long lists of the provider read
//! a page at a time, what the libraries hold already left out.

use std::collections::HashMap;
use std::sync::Arc;

use futures_util::future::join_all;
use melyxar_core::user::User;
use melyxar_database::taste::WatchedGenre;
use melyxar_metadata::{Candidate, Genre, Listing, MetadataProvider};

use super::dismissing::Aside;
use super::search::{found_from, standing_of, Found};
use super::{access, provider_language, Catalogue, Result};
use crate::AppState;

/// A genre an account watches, as the provider knows it, and how much it is
/// watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Pick {
    pub catalogue: Catalogue,
    pub genre_id: String,
    pub name: String,
    titles: i64,
}

/// The catalogue a kind of work is looked up in.
pub(super) fn catalogue_of_kind(kind: &str) -> Catalogue {
    match kind {
        "series" => Catalogue::Series,
        _ => Catalogue::Films,
    }
}

/// The genres watched, the most watched first. What an account watched is told in the words
/// of the library it was watched in, so each name is looked up in the genres
/// of that language to find which genre of the provider it is; the same genre
/// watched under two languages counts once, added up. The name shown is the
/// one in the language asked for.
fn picks(
    taste: &[WatchedGenre],
    lists: &HashMap<(Catalogue, String), Arc<Vec<Genre>>>,
    shown_in: &str,
) -> Vec<Pick> {
    let mut found: HashMap<(Catalogue, String), Pick> = HashMap::new();
    for watched in taste {
        let catalogue = catalogue_of_kind(&watched.kind);
        let Some(genre) = lists
            .get(&(catalogue, watched.language.clone()))
            .and_then(|list| list.iter().find(|one| one.name.eq_ignore_ascii_case(&watched.name)))
        else {
            continue;
        };
        let name = lists
            .get(&(catalogue, shown_in.to_string()))
            .and_then(|list| list.iter().find(|one| one.id == genre.id))
            .map_or_else(|| watched.name.clone(), |one| one.name.clone());
        found
            .entry((catalogue, genre.id.clone()))
            .and_modify(|pick| pick.titles += watched.titles)
            .or_insert(Pick {
                catalogue,
                genre_id: genre.id.clone(),
                name,
                titles: watched.titles,
            });
    }
    let mut picks: Vec<Pick> = found.into_values().collect();
    picks.sort_by(|one, other| {
        other
            .titles
            .cmp(&one.titles)
            .then_with(|| one.name.cmp(&other.name))
            .then_with(|| (one.catalogue as u8).cmp(&(other.catalogue as u8)))
    });
    picks
}

/// The genres this account watches, the most watched first, named in the
/// language asked for.
pub(super) async fn favourite_genres<P: MetadataProvider>(
    state: &AppState,
    provider: &P,
    who: &User,
    shown_in: &str,
) -> Result<Vec<Pick>> {
    let taste = state.database().watched_genres(who.id).await?;
    let mut needed: Vec<(Catalogue, String)> = Vec::new();
    for watched in &taste {
        let catalogue = catalogue_of_kind(&watched.kind);
        for language in [watched.language.as_str(), shown_in] {
            let key = (catalogue, language.to_string());
            if !needed.contains(&key) {
                needed.push(key);
            }
        }
    }
    let answers = join_all(
        needed
            .iter()
            .map(|(catalogue, language)| state.request_answers().genres(provider, *catalogue, language)),
    )
    .await;
    // A genre list the provider would not give leaves the genres written in
    // that language unmatched, and what is left still says a taste.
    let lists: HashMap<(Catalogue, String), Arc<Vec<Genre>>> = needed
        .into_iter()
        .zip(answers)
        .filter_map(|(key, list)| Some((key, list.ok()?)))
        .collect();
    Ok(picks(&taste, &lists, shown_in))
}

/// The titles of an answer the libraries do not hold, each with where it
/// stands.
fn not_held<P: MetadataProvider>(
    candidates: &[Candidate],
    standing: &super::search::Standing,
    who: &User,
    provider: &P,
) -> Vec<Found> {
    candidates
        .iter()
        .map(|candidate| found_from(candidate.clone(), standing, who, provider))
        .filter(|found| found.held.is_none())
        .collect()
}

/// One page of a list of the provider, which "see all" opens. What is here or
/// was put aside is left out, but of the list that says what everybody looks
/// at. Past the last page there is nothing.
pub async fn more<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    what: Listing<'_>,
    page: u32,
    language: &str,
) -> Result<Vec<Found>> {
    access::require_a_look(state, who).await?;
    let candidates = state
        .request_answers()
        .listed(provider.as_ref(), what, page.max(1), provider_language(language))
        .await?;
    let standing = standing_of(state, who, &candidates).await?;
    if what == Listing::ThisWeek {
        return Ok(candidates
            .iter()
            .map(|candidate| found_from(candidate.clone(), &standing, who, provider.as_ref()))
            .collect());
    }
    let aside = Aside::of(state, who).await?;
    let mut found = not_held(&candidates, &standing, who, provider.as_ref());
    found.retain(|one| !aside.holds(&one.candidate));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::requests::testing::{a_film, requests_on, StandIn};

    fn watched(kind: &str, language: &str, name: &str, titles: i64) -> WatchedGenre {
        WatchedGenre {
            kind: kind.to_string(),
            language: language.to_string(),
            name: name.to_string(),
            titles,
        }
    }

    fn list(entries: &[(&str, &str)]) -> Arc<Vec<Genre>> {
        Arc::new(
            entries
                .iter()
                .map(|(id, name)| Genre { id: id.to_string(), name: name.to_string() })
                .collect(),
        )
    }

    #[test]
    fn the_most_watched_genres_are_picked_by_their_names_in_the_language_of_the_library() {
        let mut lists = HashMap::new();
        lists.insert(
            (Catalogue::Films, "fr".to_string()),
            list(&[("27", "Horreur"), ("35", "Comédie"), ("53", "Thriller")]),
        );
        lists.insert(
            (Catalogue::Films, "en".to_string()),
            list(&[("27", "Horror"), ("35", "Comedy"), ("53", "Thriller")]),
        );
        let taste = vec![
            watched("movie", "fr", "Horreur", 5),
            watched("movie", "fr", "Comédie", 2),
            watched("movie", "fr", "Un genre fait main", 9),
            watched("movie", "fr", "thriller", 3),
        ];
        let picked = picks(&taste, &lists, "en");
        assert_eq!(
            picked.iter().map(|pick| (pick.genre_id.as_str(), pick.name.as_str())).collect::<Vec<_>>(),
            vec![("27", "Horror"), ("53", "Thriller"), ("35", "Comedy")],
            "ordered by how much is watched, a name nobody knows left out, shown in the language asked for"
        );
    }

    #[test]
    fn a_genre_watched_in_two_languages_counts_once_added_up() {
        let mut lists = HashMap::new();
        lists.insert((Catalogue::Films, "fr".to_string()), list(&[("27", "Horreur")]));
        lists.insert((Catalogue::Films, "en".to_string()), list(&[("27", "Horror")]));
        let taste = vec![watched("movie", "fr", "Horreur", 2), watched("movie", "en", "Horror", 4)];
        let picked = picks(&taste, &lists, "en");
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].titles, 6);
    }

    #[test]
    fn films_and_series_of_one_genre_name_stay_apart() {
        let mut lists = HashMap::new();
        lists.insert((Catalogue::Films, "en".to_string()), list(&[("10", "Drama")]));
        lists.insert((Catalogue::Series, "en".to_string()), list(&[("18", "Drama")]));
        let taste = vec![watched("movie", "en", "Drama", 2), watched("series", "en", "Drama", 3)];
        let picked = picks(&taste, &lists, "en");
        assert_eq!(picked.len(), 2);
        assert_eq!(picked[0].catalogue, Catalogue::Series);
    }

    #[tokio::test]
    async fn seeing_more_gives_a_page_of_a_catalogue_and_nothing_past_the_last() {
        let (_held, state, viewer) = requests_on().await;
        let provider = Arc::new(StandIn::knowing(vec![a_film("1", "Scary"), a_film("2", "Funny")], Vec::new()));

        let popular = Listing::Popular(Catalogue::Films);
        let first = more(&state, &provider, &viewer, popular, 1, "en").await.expect("read");
        assert_eq!(first.iter().map(|one| one.candidate.title.as_str()).collect::<Vec<_>>(), vec!["Scary", "Funny"]);
        assert!(more(&state, &provider, &viewer, popular, 2, "en").await.expect("read").is_empty());

        state
            .database()
            .dismiss_title(viewer.id, "films", "1", melyxar_core::time::now())
            .await
            .expect("dismissed");
        let left = more(&state, &provider, &viewer, popular, 1, "en").await.expect("read");
        assert_eq!(left.iter().map(|one| one.candidate.title.as_str()).collect::<Vec<_>>(), vec!["Funny"], "one was put aside");
        let week = more(&state, &provider, &viewer, Listing::ThisWeek, 1, "en").await.expect("read");
        assert_eq!(week.len(), 2, "what everybody looks at is told whole");
    }
}
