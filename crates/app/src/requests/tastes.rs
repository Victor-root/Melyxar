//! What goes with one title, and with everything an account likes: asks the
//! provider what tells the liked titles from the others and which works share
//! it, and hands the rest to the calculation in `leading`.

use std::sync::Arc;

use futures_util::future::join_all;
use melyxar_core::id::LibraryId;
use melyxar_core::user::User;
use melyxar_database::taste::{LikedTitle, Part};
use melyxar_metadata::provider::Result as Answered;
use melyxar_metadata::{Candidate, Keyword, MetadataProvider};

use super::answers::Answers;
use super::dismissing::Aside;
use super::leading::{beside_all, beside_one, mingled, shared_keywords, telling, Lead, Liked, Theme};
use super::search::{found_from, standing_of, Found};
use super::suggesting::catalogue_of_kind;
use super::{access, provider_language, Catalogue, Result};
use crate::AppState;

/// How many of the titles liked last make a taste.
const MAKE_A_TASTE: i64 = 40;

/// How many directors are followed to their other films, and in how many
/// titles watched one has to have been met.
const DIRECTORS: i64 = 10;
const MET_AGAIN: i64 = 2;

/// How many titles one page of a longer list holds.
const A_PAGE: usize = 36;

/// What an answer brought, or nothing when the provider would not give it: a
/// sign less still leaves the others, and the reason is said in the journal.
pub(super) fn or_nothing<T>(answer: Answered<T>, what: &str) -> Option<T> {
    answer
        .map_err(|error| tracing::warn!(%error, what, "a part of what is offered could not be read"))
        .ok()
}

/// The works each keyword is put on, in one catalogue.
async fn themes_of<P: MetadataProvider>(
    answers: &Answers,
    provider: &P,
    catalogue: Catalogue,
    keywords: Vec<Keyword>,
    language: &str,
) -> Vec<Theme> {
    let read = join_all(keywords.into_iter().map(|keyword| async move {
        let marked = answers.marked(provider, catalogue, &keyword.id, language).await;
        Some(Theme { marked: or_nothing(marked, "a keyword")?, keyword })
    }))
    .await;
    read.into_iter().flatten().collect()
}

/// The titles that go with one, the closest first.
pub(super) async fn beside<P: MetadataProvider>(
    state: &AppState,
    provider: &P,
    catalogue: Catalogue,
    id: &str,
    language: &str,
) -> Answered<Vec<Candidate>> {
    let answers = state.request_answers();
    let traits = answers.traits(provider, catalogue, id, language).await?;
    let keywords = telling(&traits).cloned().collect();
    let themes = themes_of(answers, provider, catalogue, keywords, language).await;
    Ok(beside_one(&traits, id, &themes))
}

/// What an account likes, and what that leads to, the best first. Each lead
/// names the liked title it goes with best by its place among them.
pub(super) struct Taste {
    pub liked: Vec<LikedTitle>,
    pub leads: Vec<Lead>,
}

pub(super) async fn taste_of<P: MetadataProvider>(
    state: &AppState,
    provider: &P,
    who: &User,
    within: Option<&[LibraryId]>,
    language: &str,
) -> Result<Taste> {
    let database = state.database();
    let answers = state.request_answers();
    let (liked, directors) = tokio::try_join!(
        database.liked_titles(who.id, within, MAKE_A_TASTE),
        database.people_met(who.id, Part::Director, None, within, DIRECTORS),
    )?;

    let read = join_all(liked.into_iter().map(|title| async move {
        let catalogue = catalogue_of_kind(&title.kind);
        let traits = answers.traits(provider, catalogue, &title.tmdb_id, language).await;
        let traits = or_nothing(traits, "a liked title")?;
        Some((Liked { name: (catalogue, title.tmdb_id.clone()), traits }, title))
    }))
    .await;
    let (titles, liked): (Vec<Liked>, Vec<LikedTitle>) = read.into_iter().flatten().unzip();

    let keywords = shared_keywords(&titles);
    let again = directors.into_iter().filter(|who| who.titles >= MET_AGAIN);
    let careers = join_all(again.map(|who| async move {
        let career = or_nothing(answers.career(provider, &who.tmdb_id, language).await, "a career")?;
        let films = career.iter().filter(|work| work.directed).map(|work| work.candidate.clone());
        Some((who.titles, films.collect::<Vec<_>>()))
    }));
    let of = |catalogue| {
        let watched = titles.iter().any(|title| title.name.0 == catalogue);
        let keywords = if watched { keywords.clone() } else { Vec::new() };
        themes_of(answers, provider, catalogue, keywords, language)
    };
    let (directed, films, series) = tokio::join!(careers, of(Catalogue::Films), of(Catalogue::Series));
    let directed: Vec<(i64, Vec<Candidate>)> = directed.into_iter().flatten().collect();

    let of_films = titles.iter().filter(|title| title.name.0 == Catalogue::Films).count();
    let share_of_films = of_films as f64 / titles.len().max(1) as f64;
    let leads = mingled(
        beside_all(Catalogue::Films, &titles, &films, &directed),
        beside_all(Catalogue::Series, &titles, &series, &directed),
        share_of_films,
    );
    Ok(Taste { liked, leads })
}

/// One page of a list, the first being page one.
fn page_of<T>(titles: impl Iterator<Item = T>, page: u32) -> Vec<T> {
    titles.skip((page.max(1) as usize - 1) * A_PAGE).take(A_PAGE).collect()
}

/// One page of what this account may be offered of a list: what it put aside
/// is left out, and what is here too unless it is asked for.
async fn offered_of<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    titles: Vec<Candidate>,
    page: u32,
    here_too: bool,
) -> Result<Vec<Found>> {
    let standing = standing_of(state, who, &titles).await?;
    let aside = Aside::of(state, who).await?;
    let found = titles
        .into_iter()
        .filter(|title| !aside.holds(title))
        .map(|title| found_from(title, &standing, who, provider.as_ref()))
        .filter(|found| here_too || found.held.is_none());
    Ok(page_of(found, page))
}

/// What goes with everything this account likes, a page at a time.
pub async fn recommended<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    page: u32,
    language: &str,
) -> Result<Vec<Found>> {
    access::require_a_look(state, who).await?;
    let within = crate::reach::browsing(state, who).await?;
    let language = provider_language(language);
    let taste = taste_of(state, provider.as_ref(), who, within.as_deref(), language).await?;
    let titles = taste.leads.into_iter().map(|lead| lead.candidate).collect();
    offered_of(state, provider, who, titles, page, false).await
}

/// The title others are looked for beside.
#[derive(Debug, Clone, Copy)]
pub struct About<'a> {
    pub catalogue: Catalogue,
    pub tmdb_id: &'a str,
}

/// What goes with one title, a page at a time.
pub async fn alike<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    about: About<'_>,
    page: u32,
    here_too: bool,
    language: &str,
) -> Result<Vec<Found>> {
    access::require_a_look(state, who).await?;
    let titles = beside(state, provider.as_ref(), about.catalogue, about.tmdb_id, provider_language(language)).await?;
    offered_of(state, provider, who, titles, page, here_too).await
}

#[cfg(test)]
mod tests {
    use melyxar_core::work::WorkKind;

    use super::super::testing::{a_film, a_library, held, requests_on, watched_film, StandIn};
    use super::*;

    fn told(found: &[Found]) -> Vec<&str> {
        let mut told: Vec<&str> = found.iter().map(|one| one.candidate.external_id.as_str()).collect();
        told.sort_unstable();
        told
    }

    #[tokio::test]
    async fn what_goes_with_a_title_leaves_out_what_is_here_unless_asked() {
        let (_held, state, viewer) = requests_on().await;
        let library = a_library(&state).await;
        held(&state, library, WorkKind::Movie, "2").await;
        let provider = Arc::new(
            StandIn::knowing(vec![a_film("1", "Own"), a_film("2", "Here"), a_film("3", "Not Here")], Vec::new())
                .leading("1", &["2", "3"]),
        );
        let about = About { catalogue: Catalogue::Films, tmdb_id: "1" };
        let away = alike(&state, &provider, &viewer, about, 1, false, "en").await.expect("read");
        assert_eq!(told(&away), ["3"]);
        let every = alike(&state, &provider, &viewer, about, 1, true, "en").await.expect("read");
        assert_eq!(told(&every), ["2", "3"]);
        assert!(alike(&state, &provider, &viewer, about, 2, true, "en").await.expect("read").is_empty());
    }

    #[tokio::test]
    async fn what_is_recommended_is_read_a_page_at_a_time() {
        let (_held, state, viewer) = requests_on().await;
        let library = a_library(&state).await;
        watched_film(&state, library, &viewer, "1", None, &[]).await;
        let films: Vec<_> = (1..=50).map(|one: u32| a_film(&one.to_string(), "Film")).collect();
        let others: Vec<String> = (2..=50).map(|one: u32| one.to_string()).collect();
        let provider = Arc::new(
            StandIn::knowing(films, Vec::new()).leading("1", &others.iter().map(String::as_str).collect::<Vec<_>>()),
        );
        let first = recommended(&state, &provider, &viewer, 1, "en").await.expect("read");
        let second = recommended(&state, &provider, &viewer, 2, "en").await.expect("read");
        assert_eq!((first.len(), second.len()), (A_PAGE, 49 - A_PAGE));
        assert!(!told(&first).contains(&"1"), "what was watched is not offered");
        assert!(told(&first).iter().all(|one| !told(&second).contains(one)));
    }
}
