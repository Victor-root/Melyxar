//! What somebody, a studio or a saga has at the provider, each title with
//! where it stands here: what the names on the page of a title lead to, so
//! the rest of what they made can be read through and asked for.

use std::sync::Arc;

use melyxar_core::user::User;
use melyxar_metadata::{MetadataProvider, PersonDetails, Whose};

use super::search::{found_from, standing_of, Found};
use super::{access, provider_language, Result};
use crate::AppState;

/// One person as the provider describes them, and everything they made.
#[derive(Debug, Clone, PartialEq)]
pub struct Somebody {
    pub person: PersonDetails,
    pub works: Vec<Found>,
}

/// One person and their whole career, newest first.
pub async fn somebody<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    tmdb_id: &str,
    language: &str,
) -> Result<Somebody> {
    access::require_a_look(state, who).await?;
    let (person, works) = tokio::join!(
        provider.person(tmdb_id, provider_language(language)),
        works_of(state, provider, who, Whose::Person(tmdb_id), 1, language),
    );
    Ok(Somebody {
        person: person?,
        works: works?,
    })
}

/// One page of the titles of a studio, a saga or somebody, the ones here
/// already included. Past the last page there is nothing.
pub async fn works_of<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    whose: Whose<'_>,
    page: u32,
    language: &str,
) -> Result<Vec<Found>> {
    access::require_a_look(state, who).await?;
    let candidates = provider
        .works_of(whose, page.max(1), provider_language(language))
        .await?;
    let standing = standing_of(state, who, &candidates).await?;
    Ok(candidates
        .into_iter()
        .map(|candidate| found_from(candidate, &standing, who, provider.as_ref()))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::super::testing::{a_film, a_series, held, requests_on, StandIn};
    use super::*;
    use melyxar_core::library::LibraryKind;
    use melyxar_core::user::Permissions;
    use melyxar_core::work::WorkKind;

    #[tokio::test]
    async fn a_career_says_of_each_title_whether_it_is_here() {
        let (_held, state, viewer) = requests_on().await;
        let library = state
            .database()
            .create_library("Films", LibraryKind::Movies, "en", &[])
            .await
            .expect("library")
            .id;
        let here = held(&state, library, WorkKind::Movie, "5").await;
        let provider = Arc::new(StandIn {
            films: vec![a_film("5", "Salt Road"), a_film("6", "Night Ferry")],
            series: vec![a_series("5", "Distant Signal", &[(1, 8)])],
            ..StandIn::default()
        });

        let ada = somebody(&state, &provider, &viewer, "42", "fr").await.expect("read");
        assert_eq!(ada.person.name, "Ada Moss");
        assert_eq!(
            ada.works
                .iter()
                .map(|found| (found.candidate.title.as_str(), found.held.as_ref().map(|held| held.work_id)))
                .collect::<Vec<_>>(),
            vec![("Salt Road", Some(here)), ("Night Ferry", None), ("Distant Signal", None)],
            "a series is not taken for the film of the same number"
        );

        let studio = Whose::Studio("9");
        assert_eq!(works_of(&state, &provider, &viewer, studio, 1, "fr").await.expect("read").len(), 3);
        assert!(works_of(&state, &provider, &viewer, studio, 2, "fr").await.expect("read").is_empty());
    }

    #[tokio::test]
    async fn an_account_that_may_not_ask_reads_nothing() {
        let (_held, state, _) = requests_on().await;
        let provider = Arc::new(StandIn::knowing(vec![a_film("5", "Salt Road")], Vec::new()));
        let other = state
            .database()
            .create_user("other", None, &Permissions::viewer())
            .await
            .expect("account");
        assert!(somebody(&state, &provider, &other, "42", "fr").await.is_err());
        assert!(works_of(&state, &provider, &other, Whose::Saga("7"), 1, "fr").await.is_err());
    }
}
