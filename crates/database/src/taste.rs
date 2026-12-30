//! What an account watches, as a taste: the genres of the titles it has
//! watched or begun, the titles it liked lately, the sagas and series it is
//! in the middle of, and the people it keeps meeting. A title is a film or a
//! whole series, and counts once.

use melyxar_core::id::{LibraryId, UserId, WorkId};
use sqlx::{AssertSqlSafe, Row};

use crate::browse::kept_inside;
use crate::convert::parse_id;
use crate::{Database, DatabaseError, Result};

/// The film or series a work `w` belongs to: an episode counts for its
/// series, and so does a season.
const TITLE_OF: &str = "CASE w.kind
         WHEN 'episode' THEN (SELECT s.parent_id FROM works s WHERE s.id = w.parent_id)
         WHEN 'season' THEN w.parent_id
         ELSE w.id
     END";

const OF_A_TITLE: &str = "w.kind IN ('movie', 'series', 'season', 'episode')";

/// The titles an account, the first value bound, watched something of, and
/// when it last did, as a table `watched` to select from.
///
/// What follows it is joined to it by CROSS JOIN, which SQLite reads in the
/// order it is written. Left to choose, it began with every work the provider
/// knows and looked for each among the few watched: two thirds of a second on
/// six thousand works, against a few milliseconds this way round.
fn watched_titles() -> String {
    format!(
        "watched AS (
             SELECT {TITLE_OF} AS title_id,
                    MAX(coalesce(p.last_played_at, p.reported_at, '')) AS seen_at
               FROM playback_progress p
               JOIN works w ON w.id = p.work_id
              WHERE p.user_id = ? AND p.state = 'watched' AND {OF_A_TITLE}
              GROUP BY title_id
         )"
    )
}

/// A title an account watched or keeps among its favourites, that the
/// provider knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LikedTitle {
    pub work_id: WorkId,
    /// movie or series.
    pub kind: String,
    pub title: String,
    pub tmdb_id: String,
    pub watched: bool,
    pub favourite: bool,
}

/// A saga an account watched some films of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BegunSaga {
    pub name: String,
    pub tmdb_id: String,
    /// The films of it watched, as the provider names them.
    pub seen: Vec<String>,
}

/// A series an account watched some episodes of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BegunSeries {
    pub title: String,
    pub tmdb_id: String,
    /// The seasons whose every episode here was watched.
    pub seen: Vec<i32>,
}

/// Somebody credited on titles an account watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetPerson {
    pub tmdb_id: String,
    pub name: String,
    /// How many of the titles watched credit them.
    pub titles: i64,
    /// The one of those watched last.
    pub last_title: String,
    pub last_work: WorkId,
}

/// Who is looked for among the credits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Whoever plays, among the first billed only: past them nobody would
    /// know who is meant.
    Actor,
    Director,
}

impl Part {
    fn as_str(self) -> &'static str {
        match self {
            Self::Actor => "actor",
            Self::Director => "director",
        }
    }
}

/// How far down the billing an actor is still somebody one knows.
const FIRST_BILLED: i64 = 8;

/// One genre of what an account watches, and how many titles of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchedGenre {
    /// movie or series.
    pub kind: String,
    /// The language the genre is written in: the one its library is
    /// described in.
    pub language: String,
    pub name: String,
    pub titles: i64,
}

impl Database {
    /// The genres of the films and series this account has watched or begun,
    /// most watched first. An episode counts for its series, and a series
    /// counts once however many of its episodes were watched: a taste is
    /// told by how many titles, not by how long one of them ran.
    pub async fn watched_genres(&self, user: UserId) -> Result<Vec<WatchedGenre>> {
        // Assembled from the fixed words above only.
        let rows = sqlx::query(AssertSqlSafe(format!(
            "WITH watched AS (
                 SELECT DISTINCT {TITLE_OF} AS title_id
                   FROM playback_progress p
                   JOIN works w ON w.id = p.work_id
                  WHERE p.user_id = ?
                    AND p.state IN ('in_progress', 'watched')
                    AND {OF_A_TITLE}
             )
             SELECT t.kind, l.metadata_language, g.name, COUNT(*) AS titles
               FROM watched
              CROSS JOIN works t ON t.id = watched.title_id
               JOIN libraries l ON l.id = t.library_id
               JOIN work_genres wg ON wg.work_id = t.id
               JOIN genres g ON g.id = wg.genre_id
              WHERE t.kind IN ('movie', 'series')
              GROUP BY t.kind, l.metadata_language, g.name
              ORDER BY titles DESC, g.name, t.kind"
        )))
        .bind(user.to_db_string())
        .fetch_all(self.reader())
        .await?;
        rows.iter()
            .map(|row| {
                Ok(WatchedGenre {
                    kind: row.try_get("kind")?,
                    language: row.try_get("metadata_language")?,
                    name: row.try_get("name")?,
                    titles: row.try_get("titles")?,
                })
            })
            .collect()
    }

    /// The titles this account watched or keeps among its favourites, the
    /// latest first by either.
    pub async fn liked_titles(
        &self,
        user: UserId,
        within: Option<&[LibraryId]>,
        limit: i64,
    ) -> Result<Vec<LikedTitle>> {
        let Some(inside) = kept_inside(within, "t.library_id") else {
            return Ok(Vec::new());
        };
        // Assembled from fixed words and question marks only.
        let mut query = sqlx::query(AssertSqlSafe(format!(
            "WITH {},
             favourite AS (
                 SELECT {TITLE_OF} AS title_id, MAX(f.created_at) AS since
                   FROM favorites f
                   JOIN works w ON w.id = f.work_id
                  WHERE f.user_id = ? AND {OF_A_TITLE}
                  GROUP BY title_id
             ),
             liked AS (SELECT title_id FROM watched UNION SELECT title_id FROM favourite)
             SELECT t.id, t.kind, t.title, x.external_id,
                    watched.title_id IS NOT NULL AS watched,
                    favourite.title_id IS NOT NULL AS favourite
               FROM liked
              CROSS JOIN works t ON t.id = liked.title_id AND t.kind IN ('movie', 'series')
               JOIN work_external_ids x ON x.work_id = t.id AND x.provider = 'tmdb'
               LEFT JOIN watched ON watched.title_id = t.id
               LEFT JOIN favourite ON favourite.title_id = t.id
              WHERE true{inside}
              ORDER BY max(coalesce(watched.seen_at, ''), coalesce(favourite.since, '')) DESC, t.id
              LIMIT ?",
            watched_titles()
        )))
        .bind(user.to_db_string())
        .bind(user.to_db_string());
        for library in within.unwrap_or_default() {
            query = query.bind(library.to_db_string());
        }
        let rows = query.bind(limit).fetch_all(self.reader()).await?;
        rows.iter()
            .map(|row| {
                Ok(LikedTitle {
                    work_id: parse_id(&row.try_get::<String, _>("id")?)?,
                    kind: row.try_get("kind")?,
                    title: row.try_get("title")?,
                    tmdb_id: row.try_get("external_id")?,
                    watched: row.try_get("watched")?,
                    favourite: row.try_get("favourite")?,
                })
            })
            .collect()
    }

    /// The sagas of the provider this account watched some films of, the one
    /// watched last first.
    pub async fn sagas_begun(
        &self,
        user: UserId,
        within: Option<&[LibraryId]>,
        limit: i64,
    ) -> Result<Vec<BegunSaga>> {
        let Some(inside) = kept_inside(within, "t.library_id") else {
            return Ok(Vec::new());
        };
        // Assembled from fixed words and question marks only.
        let mut query = sqlx::query(AssertSqlSafe(format!(
            "WITH {}
             SELECT c.name, cx.external_id, json_group_array(x.external_id) AS seen
               FROM watched
              CROSS JOIN works t ON t.id = watched.title_id AND t.kind = 'movie'
               JOIN work_external_ids x ON x.work_id = t.id AND x.provider = 'tmdb'
               JOIN collection_items ci ON ci.work_id = t.id
               JOIN collections c ON c.id = ci.collection_id AND c.origin = 'provider'
               JOIN collection_external_ids cx ON cx.collection_id = c.id AND cx.provider = 'tmdb'
              WHERE true{inside}
              GROUP BY c.id
              ORDER BY MAX(watched.seen_at) DESC, c.id
              LIMIT ?",
            watched_titles()
        )))
        .bind(user.to_db_string());
        for library in within.unwrap_or_default() {
            query = query.bind(library.to_db_string());
        }
        let rows = query.bind(limit).fetch_all(self.reader()).await?;
        rows.iter()
            .map(|row| {
                Ok(BegunSaga {
                    name: row.try_get("name")?,
                    tmdb_id: row.try_get("external_id")?,
                    seen: list_in(row, "seen")?,
                })
            })
            .collect()
    }

    /// The series this account watched some episodes of, the one watched
    /// last first.
    pub async fn series_begun(
        &self,
        user: UserId,
        within: Option<&[LibraryId]>,
        limit: i64,
    ) -> Result<Vec<BegunSeries>> {
        let Some(inside) = kept_inside(within, "t.library_id") else {
            return Ok(Vec::new());
        };
        // Assembled from fixed words and question marks only.
        let mut query = sqlx::query(AssertSqlSafe(format!(
            "WITH {}
             SELECT t.title, x.external_id,
                    (SELECT json_group_array(season.ordinal)
                       FROM works season
                      WHERE season.parent_id = t.id AND season.kind = 'season'
                        AND season.ordinal IS NOT NULL
                        AND EXISTS (SELECT 1 FROM works e WHERE e.parent_id = season.id)
                        AND NOT EXISTS (
                            SELECT 1 FROM works e
                              LEFT JOIN playback_progress p ON p.work_id = e.id AND p.user_id = ?
                             WHERE e.parent_id = season.id
                               AND coalesce(p.state, 'not_started') <> 'watched')) AS seen
               FROM watched
              CROSS JOIN works t ON t.id = watched.title_id AND t.kind = 'series'
               JOIN work_external_ids x ON x.work_id = t.id AND x.provider = 'tmdb'
              WHERE true{inside}
              ORDER BY watched.seen_at DESC, t.id
              LIMIT ?",
            watched_titles()
        )))
        .bind(user.to_db_string())
        .bind(user.to_db_string());
        for library in within.unwrap_or_default() {
            query = query.bind(library.to_db_string());
        }
        let rows = query.bind(limit).fetch_all(self.reader()).await?;
        rows.iter()
            .map(|row| {
                Ok(BegunSeries {
                    title: row.try_get("title")?,
                    tmdb_id: row.try_get("external_id")?,
                    seen: list_in(row, "seen")?,
                })
            })
            .collect()
    }

    /// The people credited on the titles this account watched, the most often
    /// met first: anybody, or only some of them, by what the provider calls
    /// them.
    pub async fn people_met(
        &self,
        user: UserId,
        part: Part,
        among: Option<&[String]>,
        within: Option<&[LibraryId]>,
        limit: i64,
    ) -> Result<Vec<MetPerson>> {
        let Some(inside) = kept_inside(within, "t.library_id") else {
            return Ok(Vec::new());
        };
        let among = among.map(|people| (people, vec!["?"; people.len()].join(", ")));
        let only = among
            .as_ref()
            .map(|(_, places)| format!(" AND x.external_id IN ({places})"))
            .unwrap_or_default();
        // The title told is the one of the row the latest time was found on,
        // which SQLite promises beside a lone MAX. Assembled from fixed words and
        // question marks only.
        let mut query = sqlx::query(AssertSqlSafe(format!(
            "WITH {}
             SELECT x.external_id, who.name, COUNT(DISTINCT t.id) AS titles,
                    MAX(watched.seen_at), t.title AS last_title, t.id AS last_work
               FROM watched
              CROSS JOIN works t ON t.id = watched.title_id AND t.kind IN ('movie', 'series')
               JOIN credits c ON c.work_id = t.id AND c.role = ? AND c.ordinal < ?
               JOIN people who ON who.id = c.person_id
               JOIN person_external_ids x ON x.person_id = who.id AND x.provider = 'tmdb'
              WHERE true{only}{inside}
              GROUP BY who.id
              ORDER BY titles DESC, who.sort_name, who.id
              LIMIT ?",
            watched_titles()
        )))
        .bind(user.to_db_string())
        .bind(part.as_str())
        .bind(FIRST_BILLED);
        for person in among.map(|(people, _)| people).unwrap_or_default() {
            query = query.bind(person);
        }
        for library in within.unwrap_or_default() {
            query = query.bind(library.to_db_string());
        }
        let rows = query.bind(limit).fetch_all(self.reader()).await?;
        rows.iter()
            .map(|row| {
                Ok(MetPerson {
                    tmdb_id: row.try_get("external_id")?,
                    name: row.try_get("name")?,
                    titles: row.try_get("titles")?,
                    last_title: row.try_get("last_title")?,
                    last_work: parse_id(&row.try_get::<String, _>("last_work")?)?,
                })
            })
            .collect()
    }
}

/// A list a query gathered, read back.
fn list_in<T: serde::de::DeserializeOwned>(row: &sqlx::sqlite::SqliteRow, column: &str) -> Result<Vec<T>> {
    serde_json::from_str(&row.try_get::<String, _>(column)?)
        .map_err(|error| DatabaseError::Corrupt(format!("a gathered list: {error}")))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use melyxar_core::id::WorkId;
    use melyxar_core::library::LibraryKind;
    use melyxar_core::time::Millis;
    use melyxar_core::user::Permissions;
    use melyxar_core::work::{PlaybackState, WorkKind};

    use super::*;
    use crate::metadata::{CollectionRecord, CreditRecord, IdentifiedWork};

    async fn with_genres(database: &Database, work: WorkId, names: &[&str]) {
        for name in names {
            let id = format!("genre-{name}");
            sqlx::query("INSERT OR IGNORE INTO genres (id, name) VALUES (?, ?)")
                .bind(&id)
                .bind(name)
                .execute(database.writer())
                .await
                .expect("genre");
            sqlx::query("INSERT INTO work_genres (work_id, genre_id) VALUES (?, ?)")
                .bind(work.to_db_string())
                .bind(&id)
                .execute(database.writer())
                .await
                .expect("linked");
        }
    }

    async fn saw(database: &Database, user: UserId, work: WorkId, state: PlaybackState) {
        database
            .record_playback_progress(user, work, Millis::new(0), state, melyxar_core::time::now())
            .await
            .expect("marked");
    }

    #[tokio::test]
    async fn a_taste_counts_each_title_once_and_follows_an_episode_to_its_series() {
        let database = Database::open_in_memory().await.expect("opens");
        let me = database
            .create_user("me", Some("a stored form"), &Permissions::viewer())
            .await
            .expect("account")
            .id;
        let other = database
            .create_user("other", Some("a stored form"), &Permissions::viewer())
            .await
            .expect("account")
            .id;
        let library = database
            .create_library("Mixed", LibraryKind::Movies, "fr", &[("disk".to_string(), PathBuf::from("/m"))])
            .await
            .expect("library")
            .id;

        let scary = database
            .create_work(library, WorkKind::Movie, "Scary", "scary", None)
            .await
            .expect("film");
        let ghosts = database
            .create_work(library, WorkKind::Movie, "Ghosts", "ghosts", None)
            .await
            .expect("film");
        let funny = database
            .create_work(library, WorkKind::Movie, "Funny", "funny", None)
            .await
            .expect("film");
        let unseen = database
            .create_work(library, WorkKind::Movie, "Unseen", "unseen", None)
            .await
            .expect("film");
        let series = database
            .create_work(library, WorkKind::Series, "Long", "long", None)
            .await
            .expect("series");
        let season = database
            .create_child_work(library, series.id, 1, WorkKind::Season, "Season", "season")
            .await
            .expect("season");
        let first = database
            .create_child_work(library, season.id, 1, WorkKind::Episode, "One", "one")
            .await
            .expect("episode");
        let second = database
            .create_child_work(library, season.id, 2, WorkKind::Episode, "Two", "two")
            .await
            .expect("episode");

        with_genres(&database, scary.id, &["Horreur"]).await;
        with_genres(&database, ghosts.id, &["Horreur", "Thriller"]).await;
        with_genres(&database, funny.id, &["Comédie"]).await;
        with_genres(&database, unseen.id, &["Western"]).await;
        with_genres(&database, series.id, &["Thriller"]).await;

        saw(&database, me, scary.id, PlaybackState::Watched).await;
        saw(&database, me, ghosts.id, PlaybackState::InProgress).await;
        saw(&database, me, funny.id, PlaybackState::NotStarted).await;
        saw(&database, me, first.id, PlaybackState::Watched).await;
        saw(&database, me, second.id, PlaybackState::Watched).await;
        saw(&database, other, unseen.id, PlaybackState::Watched).await;

        let taste = database.watched_genres(me).await.expect("read");
        let said: Vec<(&str, &str, i64)> = taste
            .iter()
            .map(|genre| (genre.kind.as_str(), genre.name.as_str(), genre.titles))
            .collect();
        assert_eq!(
            said,
            vec![
                ("movie", "Horreur", 2),
                ("movie", "Thriller", 1),
                ("series", "Thriller", 1),
            ],
            "two episodes of a series are one title, a film not begun and another account's films count for nothing"
        );
        assert!(taste.iter().all(|genre| genre.language == "fr"));
        assert!(database.watched_genres(other).await.expect("read").iter().all(|genre| genre.name == "Western"));
    }

    /// One account and one library, for what is told of its titles.
    async fn a_library() -> (Database, UserId, LibraryId) {
        let database = Database::open_in_memory().await.expect("database opens");
        let user = database
            .create_user("me", Some("a stored form"), &Permissions::viewer())
            .await
            .expect("account")
            .id;
        let library = database
            .create_library("Mixed", LibraryKind::Movies, "fr", &[("disk".to_string(), PathBuf::from("/m"))])
            .await
            .expect("library")
            .id;
        (database, user, library)
    }

    /// A film or a series as identifying it leaves it: named, in a saga or
    /// not, with these people credited, the first billed first.
    async fn described(
        database: &Database,
        library: LibraryId,
        kind: WorkKind,
        tmdb_id: &str,
        saga: Option<&str>,
        people: &[(&str, &str)],
    ) -> WorkId {
        let title = format!("Title {tmdb_id}");
        let work = database
            .create_work(library, kind, &title, &title.to_lowercase(), None)
            .await
            .expect("work");
        let credits = people
            .iter()
            .enumerate()
            .map(|(place, (id, role))| CreditRecord {
                external_id: id.to_string(),
                name: format!("Person {id}"),
                sort_name: format!("person {id}"),
                role: role.to_string(),
                character: None,
                ordinal: place as i32,
                photo_path: None,
            })
            .collect();
        database
            .apply_identification(
                work.id,
                &IdentifiedWork {
                    provider: "tmdb".to_string(),
                    external_id: tmdb_id.to_string(),
                    imdb_id: None,
                    language: "fr".to_string(),
                    title: title.clone(),
                    sort_title: title.to_lowercase(),
                    tagline: None,
                    overview: None,
                    release_year: None,
                    release_date: None,
                    end_date: None,
                    runtime: None,
                    community_rating: None,
                    age_rating_label: None,
                    genres: Vec::new(),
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
        work.id
    }

    /// A season holding this many episodes, whose identifiers come back.
    async fn a_season(database: &Database, library: LibraryId, series: WorkId, number: i32, episodes: i32) -> Vec<WorkId> {
        let season = database
            .create_child_work(library, series, number, WorkKind::Season, "Season", "season")
            .await
            .expect("season");
        let mut made = Vec::new();
        for episode in 1..=episodes {
            made.push(
                database
                    .create_child_work(library, season.id, episode, WorkKind::Episode, "Episode", "episode")
                    .await
                    .expect("episode")
                    .id,
            );
        }
        made
    }

    /// Watches one work, later than everything watched before it.
    async fn watched(database: &Database, user: UserId, work: WorkId) {
        saw(database, user, work, PlaybackState::Watched).await;
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    }

    #[tokio::test]
    async fn the_titles_liked_are_told_latest_first_with_how_they_were() {
        let (database, me, library) = a_library().await;
        let first = described(&database, library, WorkKind::Movie, "1", None, &[]).await;
        let series = described(&database, library, WorkKind::Series, "2", None, &[]).await;
        let kept = described(&database, library, WorkKind::Movie, "3", None, &[]).await;
        let begun = described(&database, library, WorkKind::Movie, "4", None, &[]).await;
        let nameless = database
            .create_work(library, WorkKind::Movie, "Nameless", "nameless", None)
            .await
            .expect("work")
            .id;
        let episodes = a_season(&database, library, series, 1, 2).await;

        watched(&database, me, first).await;
        watched(&database, me, nameless).await;
        saw(&database, me, begun, PlaybackState::InProgress).await;
        watched(&database, me, episodes[0]).await;
        database.set_favourite(me, first, true).await.expect("kept");
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        database.set_favourite(me, kept, true).await.expect("kept");

        let told = |titles: Vec<LikedTitle>| -> Vec<(String, bool, bool)> {
            titles.into_iter().map(|one| (one.tmdb_id, one.watched, one.favourite)).collect()
        };
        assert_eq!(
            told(database.liked_titles(me, None, 10).await.expect("read")),
            [
                ("3".to_string(), false, true),
                ("1".to_string(), true, true),
                ("2".to_string(), true, false),
            ],
            "an episode counts for its series; a film begun, or one the provider does not know, for nothing"
        );
        assert_eq!(told(database.liked_titles(me, None, 1).await.expect("read")).len(), 1);
        assert!(database.liked_titles(me, Some(&[]), 10).await.expect("read").is_empty());
        assert_eq!(database.liked_titles(me, Some(&[library]), 10).await.expect("read").len(), 3);
        assert!(
            database.liked_titles(me, Some(&[LibraryId::new()]), 10).await.expect("read").is_empty(),
            "a library taken away takes its titles with it"
        );
    }

    #[tokio::test]
    async fn a_saga_begun_names_the_films_of_it_watched() {
        let (database, me, library) = a_library().await;
        let one = described(&database, library, WorkKind::Movie, "1", Some("80"), &[]).await;
        let two = described(&database, library, WorkKind::Movie, "2", Some("80"), &[]).await;
        described(&database, library, WorkKind::Movie, "3", Some("80"), &[]).await;
        described(&database, library, WorkKind::Movie, "4", Some("90"), &[]).await;
        let later = described(&database, library, WorkKind::Movie, "5", Some("70"), &[]).await;
        for work in [one, two, later] {
            watched(&database, me, work).await;
        }

        let mut sagas = database.sagas_begun(me, None, 5).await.expect("read");
        sagas[1].seen.sort();
        assert_eq!(
            sagas,
            [
                BegunSaga { name: "Saga 70".into(), tmdb_id: "70".into(), seen: vec!["5".into()] },
                BegunSaga { name: "Saga 80".into(), tmdb_id: "80".into(), seen: vec!["1".into(), "2".into()] },
            ],
            "a saga nothing was watched of is not begun"
        );
        assert_eq!(database.sagas_begun(me, Some(&[library]), 1).await.expect("read").len(), 1);
        assert!(database.sagas_begun(me, Some(&[]), 5).await.expect("read").is_empty());
    }

    #[tokio::test]
    async fn a_series_begun_names_the_seasons_watched_to_the_end() {
        let (database, me, library) = a_library().await;
        let series = described(&database, library, WorkKind::Series, "7", None, &[]).await;
        let first = a_season(&database, library, series, 1, 2).await;
        let second = a_season(&database, library, series, 2, 2).await;
        a_season(&database, library, series, 3, 0).await;
        described(&database, library, WorkKind::Series, "8", None, &[]).await;
        for episode in [first[0], first[1], second[0]] {
            watched(&database, me, episode).await;
        }

        assert_eq!(
            database.series_begun(me, None, 5).await.expect("read"),
            [BegunSeries { title: "Title 7".into(), tmdb_id: "7".into(), seen: vec![1] }],
            "a season with an episode left, or with none here, was not watched to the end"
        );
        assert_eq!(database.series_begun(me, Some(&[library]), 5).await.expect("read").len(), 1);
        assert!(database.series_begun(me, Some(&[]), 5).await.expect("read").is_empty());
    }

    #[tokio::test]
    async fn the_people_met_are_counted_by_title_with_the_last_one_watched() {
        let (database, me, library) = a_library().await;
        let crowd: Vec<(&str, &str)> = vec![
            ("10", "actor"), ("11", "director"), ("e2", "actor"), ("e3", "actor"), ("e4", "actor"),
            ("e5", "actor"), ("e6", "actor"), ("e7", "actor"), ("12", "actor"),
        ];
        let one = described(&database, library, WorkKind::Movie, "1", None, &crowd).await;
        let two = described(&database, library, WorkKind::Series, "2", None, &[("10", "actor")]).await;
        let three = described(&database, library, WorkKind::Movie, "3", None, &[("10", "director"), ("11", "director")]).await;
        described(&database, library, WorkKind::Movie, "4", None, &[("10", "actor")]).await;
        let episodes = a_season(&database, library, two, 1, 2).await;
        for work in [three, episodes[0], episodes[1], one] {
            watched(&database, me, work).await;
        }

        let actors = database.people_met(me, Part::Actor, None, None, 1).await.expect("read");
        assert_eq!(
            actors,
            [MetPerson {
                tmdb_id: "10".into(),
                name: "Person 10".into(),
                titles: 2,
                last_title: "Title 1".into(),
                last_work: one,
            }],
            "two episodes are one title, and a film not watched is none"
        );
        let directors = database.people_met(me, Part::Director, None, Some(&[library]), 5).await.expect("read");
        assert_eq!(
            directors.iter().map(|who| (who.tmdb_id.as_str(), who.titles)).collect::<Vec<_>>(),
            [("11", 2), ("10", 1)]
        );
        let among = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        let some = database
            .people_met(me, Part::Actor, Some(&among(&["10", "12", "99"])), None, 5)
            .await
            .expect("read");
        assert_eq!(
            some.iter().map(|who| who.tmdb_id.as_str()).collect::<Vec<_>>(),
            ["10"],
            "somebody billed far down is nobody one knows"
        );
        assert!(database.people_met(me, Part::Actor, Some(&[]), None, 5).await.expect("read").is_empty());
        assert!(database.people_met(me, Part::Actor, None, Some(&[]), 5).await.expect("read").is_empty());
    }
}
