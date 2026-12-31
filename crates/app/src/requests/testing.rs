//! What the tests of requests are set up with: a server with requests on and
//! an account allowed to ask, and a provider that knows a few titles.

use melyxar_core::id::{LibraryId, WorkId};
use melyxar_core::library::LibraryKind;
use melyxar_core::user::{Permissions, User};
use melyxar_core::time::Millis;
use melyxar_core::work::{PlaybackState, SeasonLength, WorkKind};
use melyxar_database::metadata::{CollectionRecord, CreditRecord, IdentifiedWork};
use melyxar_metadata::provider::Result;
use melyxar_metadata::{
    Candidate, Catalogue, Credit, Credited, Details, Genre, Keyword, Listing, Marked, MetadataProvider, OfferedPicture,
    PersonDetails, ProviderError, Release, SeasonDetails, Stage, Traits, Whose,
};

use crate::AppState;

/// A server with requests on, and a viewer given the right to ask.
pub(super) async fn requests_on() -> (tempfile::TempDir, AppState, User) {
    let (directory, state) = crate::an_empty_server().await;
    let database = state.database();
    database.set_requests_enabled(true).await.expect("switched on");
    let viewer = database
        .create_user("viewer", None, &Permissions::viewer())
        .await
        .expect("account");
    database.set_request_right(viewer.id, true).await.expect("allowed");
    (directory, state, viewer)
}

/// An account kept from a library holding the film "5" and the first season
/// of the series "7".
pub(super) struct KeptAway {
    /// Granted to the account below, and empty.
    pub open: LibraryId,
    /// Sees the open library alone, and may ask.
    pub kept_from: User,
}

pub(super) async fn kept_away(state: &AppState) -> KeptAway {
    let database = state.database();
    let hidden = database
        .create_library("Hidden", LibraryKind::Movies, "en", &[])
        .await
        .expect("library")
        .id;
    let open = database
        .create_library("Open", LibraryKind::Movies, "en", &[])
        .await
        .expect("library")
        .id;
    held(state, hidden, WorkKind::Movie, "5").await;
    let series = held(state, hidden, WorkKind::Series, "7").await;
    let season = database
        .create_child_work(hidden, series, 1, WorkKind::Season, "Season", "season")
        .await
        .expect("season");
    database
        .create_child_work(hidden, season.id, 1, WorkKind::Episode, "Episode", "episode")
        .await
        .expect("episode");
    let kept_from = database
        .create_user(
            "kept from it",
            None,
            &Permissions {
                sees_every_library: false,
                allowed_libraries: vec![open],
                ..Permissions::viewer()
            },
        )
        .await
        .expect("account");
    database.set_request_right(kept_from.id, true).await.expect("allowed");
    KeptAway { open, kept_from }
}

/// A title identified in a library, as a scan leaves it.
pub(super) async fn held(state: &AppState, library: LibraryId, kind: WorkKind, tmdb_id: &str) -> WorkId {
    let database = state.database();
    let work = database
        .create_work(library, kind, "Held", "held", None)
        .await
        .expect("work");
    database.set_work_external_id(work.id, "tmdb", tmdb_id).await.expect("named");
    sqlx::query("UPDATE works SET identification = 'identified' WHERE id = ?")
        .bind(work.id.to_db_string())
        .execute(database.writer())
        .await
        .expect("identified");
    work.id
}

/// A film this account watched to the end, in a saga or not, with these
/// people credited on it, as identifying it leaves it.
pub(super) async fn watched_film(
    state: &AppState,
    library: LibraryId,
    who: &User,
    tmdb_id: &str,
    saga: Option<&str>,
    people: &[(&str, &str)],
) -> WorkId {
    let work = held(state, library, WorkKind::Movie, tmdb_id).await;
    let title = format!("Seen {tmdb_id}");
    let credits = people
        .iter()
        .map(|(id, role)| CreditRecord {
            external_id: id.to_string(),
            name: format!("Person {id}"),
            sort_name: format!("person {id}"),
            role: role.to_string(),
            character: None,
            ordinal: 0,
            photo_path: None,
        })
        .collect();
    let database = state.database();
    database
        .apply_identification(
            work,
            &IdentifiedWork {
                provider: "tmdb".to_string(),
                external_id: tmdb_id.to_string(),
                imdb_id: None,
                language: "en".to_string(),
                sort_title: title.to_lowercase(),
                title,
                tagline: None,
                overview: None,
                release_year: None,
                release_date: None,
                end_date: None,
                runtime: None,
                community_rating: None,
                age_rating_label: None,
                genres: vec!["Horror".to_string()],
                studios: Vec::new(),
                credits,
                collection: saga.map(|id| CollectionRecord {
                    external_id: id.to_string(),
                    name: format!("Saga {id}"),
                    sort_name: format!("saga {id}"),
                }),
                trailers: Vec::new(),
            },
            false,
        )
        .await
        .expect("identified");
    watch(state, who, work).await;
    work
}

/// Watches a work to the end, later than everything watched before it.
pub(super) async fn watch(state: &AppState, who: &User, work: WorkId) {
    state
        .database()
        .record_playback_progress(who.id, work, Millis::new(0), PlaybackState::Watched, melyxar_core::time::now())
        .await
        .expect("watched");
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
}

/// A library of the server, empty.
pub(super) async fn a_library(state: &AppState) -> LibraryId {
    state
        .database()
        .create_library("Films", LibraryKind::Movies, "en", &[])
        .await
        .expect("library")
        .id
}

fn described(id: &str, title: &str, seasons: &[(i32, i32)]) -> Details {
    Details {
        external_id: id.to_string(),
        imdb_id: Some(format!("tt{id}")),
        title: title.to_string(),
        original_title: None,
        original_language: None,
        tagline: None,
        overview: Some(format!("All about {title}.")),
        release_year: Some(2020),
        release_date: None,
        end_date: None,
        status: None,
        runtime: None,
        community_rating: Some(7.5),
        age_rating_label: None,
        genres: Vec::new(),
        studios: Vec::new(),
        credits: Vec::new(),
        collection: None,
        poster_path: Some(format!("/{id}.jpg")),
        backdrop_path: Some(format!("/wide-{id}.jpg")),
        logo_path: None,
        thumb_path: None,
        trailers: Vec::new(),
        season_lengths: seasons
            .iter()
            .map(|&(season, episodes)| SeasonLength { season, episodes })
            .collect(),
    }
}

pub(super) fn a_film(id: &str, title: &str) -> Details {
    described(id, title, &[])
}

pub(super) fn a_series(id: &str, title: &str, seasons: &[(i32, i32)]) -> Details {
    described(id, title, seasons)
}

/// The one genre every title it knows is of.
const A_GENRE: i64 = 27;

/// What tells the second keyword of a title from its first.
const AGAIN: &str = "-again";

/// A provider that knows these films and series, and answers every one of
/// them to any search.
#[derive(Default)]
pub(super) struct StandIn {
    pub films: Vec<Details>,
    pub series: Vec<Details>,
    /// How far each title has come, by its number: out, for one not said.
    pub stages: std::collections::HashMap<String, Stage>,
    /// What each title leads to, by its number: nothing, for one not said.
    pub alike: std::collections::HashMap<String, Vec<String>>,
    /// Whether people are only ever there as themselves.
    pub only_guests: bool,
}

impl StandIn {
    pub fn knowing(films: Vec<Details>, series: Vec<Details>) -> Self {
        Self { films, series, ..Self::default() }
    }

    pub fn out(mut self, id: &str, stage: Stage) -> Self {
        self.stages.insert(id.to_string(), stage);
        self
    }

    pub fn leading(mut self, from: &str, to: &[&str]) -> Self {
        self.alike.insert(from.to_string(), to.iter().map(|id| id.to_string()).collect());
        self
    }

    /// A title as a list answers it: liked by many.
    fn listed_as(details: &Details, catalogue: Catalogue) -> Candidate {
        Candidate {
            votes: 5000,
            genres: vec![A_GENRE],
            original_language: Some("en".to_string()),
            ..details.as_candidate(catalogue)
        }
    }

    fn of(&self, catalogue: Catalogue) -> &[Details] {
        match catalogue {
            Catalogue::Films => &self.films,
            Catalogue::Series => &self.series,
        }
    }
}

impl MetadataProvider for StandIn {
    fn name(&self) -> &'static str {
        "tmdb"
    }

    async fn search(
        &self,
        catalogue: Catalogue,
        _title: &str,
        _year: Option<i32>,
        _language: &str,
    ) -> Result<Vec<Candidate>> {
        Ok(self
            .of(catalogue)
            .iter()
            .map(|details| details.as_candidate(catalogue))
            .collect())
    }

    async fn details(&self, catalogue: Catalogue, external_id: &str, _language: &str) -> Result<Details> {
        self.of(catalogue)
            .iter()
            .find(|details| details.external_id == external_id)
            .cloned()
            .ok_or_else(|| ProviderError::Unexpected("not known".into()))
    }

    async fn person(&self, _external_id: &str, _language: &str) -> Result<PersonDetails> {
        Ok(PersonDetails {
            name: "Ada Moss".to_string(),
            photo_path: Some("/ada.jpg".to_string()),
            ..Default::default()
        })
    }

    /// Everything it knows, on one page, whoever is asked about.
    async fn works_of(&self, _whose: Whose<'_>, page: u32, _language: &str) -> Result<Vec<Candidate>> {
        let every = [Catalogue::Films, Catalogue::Series]
            .into_iter()
            .flat_map(|catalogue| self.of(catalogue).iter().map(move |details| details.as_candidate(catalogue)));
        Ok(match page {
            1 => every.collect(),
            _ => Vec::new(),
        })
    }

    /// A season aired long ago, but for the tenth, which nobody has seen yet.
    async fn season(&self, series_id: &str, season_number: i32, _language: &str) -> Result<SeasonDetails> {
        Ok(SeasonDetails {
            external_id: format!("{series_id}-{season_number}"),
            season_number,
            name: None,
            overview: None,
            poster_path: Some(format!("/season-{season_number}.jpg")),
            release_date: Some(match season_number {
                10 => "2999-01-01".to_string(),
                _ => "2015-01-01".to_string(),
            }),
            release_year: None,
            episodes: Vec::new(),
        })
    }

    async fn guests_of(&self, series_id: &str, _language: &str) -> Result<Vec<Credit>> {
        Ok(vec![Credit {
            external_id: "9".to_string(),
            name: format!("Guest of {series_id}"),
            role: "actor".to_string(),
            character: Some("Visitor".to_string()),
            ordinal: 0,
            photo_path: None,
        }])
    }

    fn image_url(&self, path: &str) -> String {
        format!("https://pictures.invalid{path}")
    }

    async fn fetch_image(&self, _path: &str) -> Result<Vec<u8>> {
        Err(ProviderError::Unexpected("not asked".into()))
    }

    async fn pictures(&self, _catalogue: Catalogue, _external_id: &str, _language: &str) -> Result<Vec<OfferedPicture>> {
        Ok(Vec::new())
    }

    async fn imdb_id(&self, catalogue: Catalogue, external_id: &str) -> Result<Option<String>> {
        let known = match catalogue {
            Catalogue::Films => &self.films,
            Catalogue::Series => &self.series,
        };
        Ok(known
            .iter()
            .find(|title| title.external_id == external_id)
            .and_then(|title| title.imdb_id.clone()))
    }

    async fn by_imdb_id(&self, _imdb_id: &str, _language: &str) -> Result<Option<Candidate>> {
        Ok(None)
    }

    /// The genres its titles carry, each known by its own name.
    async fn genres(&self, catalogue: Catalogue, _language: &str) -> Result<Vec<Genre>> {
        let mut names: Vec<&String> = self.of(catalogue).iter().flat_map(|details| &details.genres).collect();
        names.sort();
        names.dedup();
        Ok(names
            .into_iter()
            .map(|name| Genre { id: name.clone(), name: name.clone() })
            .collect())
    }

    async fn listed(&self, what: Listing<'_>, page: u32, _language: &str) -> Result<Vec<Candidate>> {
        if page > 1 {
            return Ok(Vec::new());
        }
        let every = |catalogue| self.of(catalogue).iter().map(move |details| Self::listed_as(details, catalogue));
        Ok(match what {
            Listing::Popular(catalogue) => every(catalogue).collect(),
            Listing::LittleKnown { catalogue, genre } => self
                .of(catalogue)
                .iter()
                .filter(|details| genre.is_none_or(|genre| details.genres.iter().any(|one| one == genre)))
                .map(|details| Self::listed_as(details, catalogue))
                .collect(),
            Listing::ThisWeek => every(Catalogue::Films).chain(every(Catalogue::Series)).collect(),
            Listing::InCinemas => every(Catalogue::Films).collect(),
        })
    }

    /// Each title is marked with two keywords of its own number, both put on
    /// what it leads to.
    async fn traits(&self, catalogue: Catalogue, external_id: &str, _language: &str) -> Result<Traits> {
        let known = self.of(catalogue).iter().any(|title| title.external_id == external_id);
        match known || self.alike.contains_key(external_id) {
            true => Ok(Traits {
                keywords: ["", AGAIN]
                    .map(|again| Keyword { id: format!("{external_id}{again}"), name: format!("like {external_id}{again}") })
                    .to_vec(),
                genres: vec![A_GENRE],
                original_language: Some("en".to_string()),
                release_year: Some(2020),
                beside: Vec::new(),
            }),
            false => Err(ProviderError::Unexpected("not known".into())),
        }
    }

    async fn marked(&self, catalogue: Catalogue, keyword: &str, _language: &str) -> Result<Marked> {
        let to = self.alike.get(keyword.trim_end_matches(AGAIN)).map(Vec::as_slice).unwrap_or_default();
        let titles = self.of(catalogue).iter().filter(|title| to.contains(&title.external_id));
        Ok(Marked {
            total: 50,
            best_known: titles.map(|title| Self::listed_as(title, catalogue)).collect(),
        })
    }

    /// Everybody plays the lead of the films and directed the series.
    async fn career(&self, _person: &str, _language: &str) -> Result<Vec<Credited>> {
        let films = self.films.iter().map(|title| Credited {
            candidate: Self::listed_as(title, Catalogue::Films),
            billed: Some(0),
            episodes: 0,
            as_themselves: self.only_guests,
            directed: false,
        });
        let series = self.series.iter().map(|title| Credited {
            candidate: Self::listed_as(title, Catalogue::Series),
            billed: None,
            episodes: 0,
            as_themselves: false,
            directed: true,
        });
        Ok(films.chain(series).collect())
    }

    async fn release(&self, catalogue: Catalogue, external_id: &str, language: &str) -> Result<Release> {
        self.details(catalogue, external_id, language).await?;
        Ok(Release {
            country: "FR",
            streaming: Vec::new(),
            on_demand: Vec::new(),
            on_disc: false,
            stage: Some(self.stages.get(external_id).copied().unwrap_or(Stage::Out)),
        })
    }
}
