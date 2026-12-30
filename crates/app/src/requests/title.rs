//! The whole page of one title the server may not hold: everything the
//! provider says of it, with where it stands here and why it should please
//! this account, so it can be read through like a title the server does have
//! before it is asked for.

use std::collections::HashMap;
use std::sync::Arc;

use melyxar_core::id::WorkId;
use melyxar_core::user::User;
use melyxar_database::images::StoredImage;
use melyxar_metadata::{Details, Listing, MetadataProvider, Release};

use super::dismissing::Aside;
use super::search::{found_from, standing_of, Found, SeasonChoice};
use super::why::{self, Reason};
use super::{access, provider_language, Catalogue, Result};
use crate::AppState;

/// One title, as the provider describes it and as this server stands to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Described {
    pub found: Found,
    pub details: Details,
    /// For a series, every season the provider knows and which are here.
    pub seasons: Vec<SeasonChoice>,
    /// Where it is out; nothing when that could not be read.
    pub release: Option<Arc<Release>>,
    pub reasons: Vec<Reason>,
    /// The posters of the titles the reasons name, by work.
    pub posters: HashMap<WorkId, Vec<StoredImage>>,
    /// What goes with it, here or not.
    pub alike: Vec<Found>,
    /// Whether this account asked not to be offered it.
    pub put_aside: bool,
}

/// How many titles that go with it are told.
const ALIKE: usize = 18;

pub async fn describe<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    catalogue: Catalogue,
    tmdb_id: &str,
    language: &str,
) -> Result<Described> {
    access::require_a_look(state, who).await?;
    let language = provider_language(language);
    let answers = state.request_answers();
    let (details, release, alike) = tokio::join!(
        provider.details(catalogue, tmdb_id, language),
        answers.release(provider.as_ref(), catalogue, tmdb_id, language),
        answers.listed(provider.as_ref(), Listing::Alike { catalogue, id: tmdb_id }, 1, language),
    );
    let mut details = details?;
    melyxar_metadata::best_first(&mut details.trailers, language);
    let reasons = why::reasons(state, provider.as_ref(), who, catalogue, &details, language).await?;
    let named: Vec<WorkId> = reasons
        .iter()
        .filter_map(|reason| match reason {
            Reason::Director(who) | Reason::Actor(who) => Some(who.last_work),
            Reason::Genres(_) => None,
        })
        .collect();
    let aside = Aside::of(state, who).await?;

    let candidate = details.as_candidate(catalogue);
    let mut titles = vec![candidate.clone()];
    titles.extend(
        alike
            .iter()
            .flat_map(|alike| alike.iter())
            .filter(|one| one.poster_path.is_some() && !aside.holds(one))
            .take(ALIKE)
            .cloned(),
    );
    let standing = standing_of(state, who, &titles).await?;
    let put_aside = aside.holds(&candidate);
    let found = found_from(candidate, &standing, who, provider.as_ref());
    let held = found.held.as_ref().map(|held| held.seasons.as_slice()).unwrap_or_default();
    let seasons = details
        .season_lengths
        .iter()
        .map(|season| SeasonChoice {
            number: season.season,
            episodes: season.episodes,
            held: held.contains(&season.season),
        })
        .collect();
    Ok(Described {
        found,
        details,
        seasons,
        release: release.ok(),
        posters: state.database().posters_of(&named).await?,
        reasons,
        alike: titles
            .drain(1..)
            .map(|one| found_from(one, &standing, who, provider.as_ref()))
            .collect(),
        put_aside,
    })
}

#[cfg(test)]
mod tests {
    use super::super::testing::{a_film, a_series, requests_on, StandIn};
    use super::*;
    use melyxar_metadata::Trailer;

    fn trailer(key: &str, language: &str) -> Trailer {
        Trailer {
            name: key.to_string(),
            site: "YouTube".to_string(),
            key: key.to_string(),
            is_official: true,
            language: Some(language.to_string()),
        }
    }

    #[tokio::test]
    async fn a_title_comes_with_what_the_provider_says_and_where_it_stands() {
        let (_held, state, viewer) = requests_on().await;
        let provider = Arc::new(StandIn {
            films: vec![Details {
                trailers: vec![trailer("english", "eng"), trailer("french", "fre")],
                ..a_film("1", "Amber Field")
            }],
            series: vec![a_series("7", "Salt Road", &[(1, 8), (2, 10)])],
            ..StandIn::default()
        });

        let film = describe(&state, &provider, &viewer, Catalogue::Films, "1", "fr")
            .await
            .expect("described");
        assert_eq!(film.details.title, "Amber Field");
        assert_eq!(film.details.trailers[0].key, "french", "the reader's language is offered first");
        assert_eq!(film.found.asked_by, 0);
        assert!(film.found.held.is_none());
        assert!(film.seasons.is_empty());

        assert!(film.release.is_some() && !film.put_aside);

        crate::requests::dismissing::put_aside(&state, &viewer, Catalogue::Films, "1", true)
            .await
            .expect("put aside");
        let aside = describe(&state, &provider, &viewer, Catalogue::Films, "1", "fr").await.expect("described");
        assert!(aside.put_aside, "its own page says so, which is where it is taken back");
        crate::requests::dismissing::put_aside(&state, &viewer, Catalogue::Films, "1", false)
            .await
            .expect("taken back");
        let back = describe(&state, &provider, &viewer, Catalogue::Films, "1", "fr").await.expect("described");
        assert!(!back.put_aside);

        let series = describe(&state, &provider, &viewer, Catalogue::Series, "7", "fr")
            .await
            .expect("described");
        assert_eq!(series.seasons.len(), 2);
        assert!(series.seasons.iter().all(|season| !season.held));

        assert!(describe(&state, &provider, &viewer, Catalogue::Films, "404", "fr").await.is_err());
    }
}
