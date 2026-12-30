//! Why a title should please an account: whoever made it or plays in it that
//! this account met already, and the genres of it that it watches most.

use melyxar_core::user::User;
use melyxar_database::taste::Part;
use melyxar_metadata::{Details, MetadataProvider};

pub use melyxar_database::taste::MetPerson;

use super::{suggesting, Catalogue, Result};
use crate::AppState;

/// How many reasons of each kind are given.
const DIRECTORS: i64 = 1;
const ACTORS: i64 = 2;

/// How many of the genres an account watches most count as its own.
const OWN_GENRES: usize = 3;

/// One reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    /// Its director made titles this account watched.
    Director(MetPerson),
    /// Somebody of its cast plays in titles this account watched.
    Actor(MetPerson),
    /// Genres of it among those this account watches most.
    Genres(Vec<String>),
}

/// The reasons for one title, the most telling first; none when nothing of
/// it was met before.
pub async fn reasons<P: MetadataProvider>(
    state: &AppState,
    provider: &P,
    who: &User,
    catalogue: Catalogue,
    details: &Details,
    language: &str,
) -> Result<Vec<Reason>> {
    let within = crate::reach::browsing(state, who).await?;
    let credited = |role: &str| -> Vec<String> {
        details
            .credits
            .iter()
            .filter(|credit| credit.role == role)
            .map(|credit| credit.external_id.clone())
            .collect()
    };
    let (directors, actors) = (credited("director"), credited("actor"));
    let database = state.database();
    let (directors, actors, genres) = tokio::join!(
        database.people_met(who.id, Part::Director, Some(&directors), within.as_deref(), DIRECTORS),
        database.people_met(who.id, Part::Actor, Some(&actors), within.as_deref(), ACTORS),
        suggesting::favourite_genres(state, provider, who, language),
    );
    let own: Vec<String> = genres?
        .into_iter()
        .filter(|genre| genre.catalogue == catalogue)
        .take(OWN_GENRES)
        .map(|genre| genre.name)
        .filter(|name| details.genres.contains(name))
        .collect();

    let mut reasons: Vec<Reason> = directors?.into_iter().map(Reason::Director).collect();
    reasons.extend(actors?.into_iter().map(Reason::Actor));
    if !own.is_empty() {
        reasons.push(Reason::Genres(own));
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use melyxar_metadata::Credit;

    use super::super::testing::{a_film, a_library, requests_on, watched_film, StandIn};
    use super::*;

    fn credit(id: &str, role: &str) -> Credit {
        Credit {
            external_id: id.to_string(),
            name: format!("Person {id}"),
            role: role.to_string(),
            character: None,
            ordinal: 0,
            photo_path: None,
        }
    }

    #[tokio::test]
    async fn a_title_should_please_for_who_made_it_who_plays_and_what_it_is() {
        let (_held, state, viewer) = requests_on().await;
        let library = a_library(&state).await;
        watched_film(&state, library, &viewer, "1", None, &[("42", "actor"), ("50", "director")]).await;
        watched_film(&state, library, &viewer, "2", None, &[("42", "actor")]).await;
        let mut film = a_film("9", "Salt Road");
        film.genres = vec!["Horror".to_string(), "Western".to_string()];
        film.credits = vec![credit("42", "actor"), credit("43", "actor"), credit("50", "director")];
        let provider = StandIn::knowing(vec![film.clone()], Vec::new());

        let told = reasons(&state, &provider, &viewer, Catalogue::Films, &film, "en").await.expect("read");
        assert_eq!(told.len(), 3);
        assert!(matches!(&told[0], Reason::Director(who) if who.tmdb_id == "50" && who.last_title == "Seen 1"));
        assert!(matches!(&told[1], Reason::Actor(who) if who.tmdb_id == "42" && who.titles == 2));
        assert_eq!(told[2], Reason::Genres(vec!["Horror".to_string()]));

        let unrelated = a_film("8", "Night Ferry");
        assert!(reasons(&state, &provider, &viewer, Catalogue::Films, &unrelated, "en")
            .await
            .expect("read")
            .is_empty());
    }
}
