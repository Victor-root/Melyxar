//! Where titles are out, for the pages that show them: a line under each, the
//! administrator's list included, and the films cinemas show right now.

use std::sync::Arc;

use futures_util::future::join_all;
use melyxar_core::user::User;
use melyxar_metadata::{Candidate, Listing, MetadataProvider, Release, Stage};

use super::dismissing::Aside;
use super::search::{found_from, standing_of, Found};
use super::{access, provider_language, Catalogue, Result};
use crate::AppState;

/// The most titles one question names: a page asks about what is on it.
const TITLES_AT_MOST: usize = 60;

/// How many pages of the provider's list of films in cinemas make one here:
/// most of what is on it came out some other way already, or is an old film
/// shown again.
const PAGES_AS_ONE: u32 = 2;

/// Where each of these titles is out. One the provider would not answer for
/// is left out, and its page says nothing of it.
pub async fn releases_of<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    titles: &[(Catalogue, String)],
    language: &str,
) -> Result<Vec<(Catalogue, String, Arc<Release>)>> {
    access::require_a_look(state, who).await?;
    let language = provider_language(language);
    let read = join_all(titles.iter().take(TITLES_AT_MOST).map(|(catalogue, id)| async move {
        match state.request_answers().release(provider.as_ref(), *catalogue, id, language).await {
            Ok(release) => Some((*catalogue, id.clone(), release)),
            Err(error) => {
                tracing::warn!(%error, tmdb_id = id, "where a title is out could not be read");
                None
            }
        }
    }))
    .await;
    Ok(read.into_iter().flatten().collect())
}

/// The films shown in cinemas and out no other way, which this account may
/// ask for, a page at a time.
pub async fn in_cinemas<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    page: u32,
    language: &str,
) -> Result<Vec<Found>> {
    access::require_a_look(state, who).await?;
    let language = provider_language(language);
    let first = (page.max(1) - 1) * PAGES_AS_ONE + 1;
    let answers = state.request_answers();
    let mut shown: Vec<Candidate> = Vec::new();
    for page in first..first + PAGES_AS_ONE {
        let list = answers.listed(provider.as_ref(), Listing::InCinemas, page, language).await?;
        // One nobody described in this language is shown in a few cinemas for
        // people who read another.
        shown.extend(list.iter().filter(|film| film.poster_path.is_some() && film.overview.is_some()).cloned());
    }

    let standing = standing_of(state, who, &shown).await?;
    let aside = Aside::of(state, who).await?;
    let films = shown
        .into_iter()
        .map(|film| found_from(film, &standing, who, provider.as_ref()))
        .filter(|film| film.held.is_none() && !aside.holds(&film.candidate));
    let read = join_all(films.map(|film| async move {
        let release = answers
            .release(provider.as_ref(), Catalogue::Films, &film.candidate.external_id, language)
            .await
            .ok()?;
        (release.stage == Some(Stage::InCinemas)).then_some(film)
    }))
    .await;
    Ok(read.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{a_film, a_series, requests_on, StandIn};
    use super::*;

    #[tokio::test]
    async fn the_films_in_cinemas_are_those_out_no_other_way() {
        let (_held, state, viewer) = requests_on().await;
        let provider = Arc::new(
            StandIn::knowing(vec![a_film("1", "On Show"), a_film("2", "Streamed"), a_film("3", "Put Aside")], vec![])
                .out("1", Stage::InCinemas)
                .out("2", Stage::Out)
                .out("3", Stage::InCinemas),
        );
        let database = state.database();
        database
            .dismiss_title(viewer.id, "films", "3", melyxar_core::time::now())
            .await
            .expect("dismissed");
        let shown = in_cinemas(&state, &provider, &viewer, 1, "fr").await.expect("read");
        assert_eq!(shown.iter().map(|film| film.candidate.title.as_str()).collect::<Vec<_>>(), ["On Show"]);
        assert!(in_cinemas(&state, &provider, &viewer, 2, "fr").await.expect("read").is_empty());
    }

    #[tokio::test]
    async fn each_title_named_is_told_where_it_is_out_and_an_unknown_one_is_left_out() {
        let (_held, state, viewer) = requests_on().await;
        let provider = Arc::new(
            StandIn::knowing(vec![a_film("1", "Salt Road")], vec![a_series("1", "Distant Signal", &[])])
                .out("1", Stage::Abroad),
        );
        let titles = [
            (Catalogue::Films, "1".to_string()),
            (Catalogue::Series, "1".to_string()),
            (Catalogue::Films, "404".to_string()),
        ];
        let told = releases_of(&state, &provider, &viewer, &titles, "fr").await.expect("read");
        assert_eq!(told.len(), 2);
        assert!(told.iter().all(|(_, _, release)| release.stage == Some(Stage::Abroad)));
        let stranger = state
            .database()
            .create_user("other", None, &melyxar_core::user::Permissions::viewer())
            .await
            .expect("account");
        assert!(releases_of(&state, &provider, &stranger, &titles, "fr").await.is_err());
    }
}
