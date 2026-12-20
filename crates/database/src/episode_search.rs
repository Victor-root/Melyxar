//! The episodes a search finds by their own title.
//!
//! The grid of a search holds what stands on its own: films, series, and what
//! sits loose at the root of a library. An episode inside a series is reached
//! by opening its season there, so a title somebody remembers from one
//! episode found nothing. It is looked for here, apart, for a row of its own
//! beside the grid.

use melyxar_core::id::{LibraryId, UserId};
use melyxar_core::library::LibraryKind;
use sqlx::{AssertSqlSafe, Row};

use crate::browse::{card_from_row, escape_for_like, kept_inside, WorkCard, WHAT_A_CARD_IS};
use crate::convert::parse_id;
use crate::held_back::HeldBack;
use crate::playback::UpNext;
use crate::{Database, Result};

/// What a search asks of the episodes.
#[derive(Debug, Clone, Copy)]
pub struct EpisodeSearch<'a> {
    /// Words to look for in the episode's own title.
    pub words: &'a str,
    /// Only the episodes of one library.
    pub library_id: Option<LibraryId>,
    /// Only the episodes of the libraries of one kind.
    pub library_kind: Option<LibraryKind>,
    /// The libraries this account may read, as a grid is given them: absent
    /// for every library, empty for none.
    pub within: Option<&'a [LibraryId]>,
    pub held: &'a HeldBack,
    /// Whose marks the cards come back wearing.
    pub viewer: UserId,
    pub limit: i64,
}

impl Database {
    /// The episodes whose own title holds the words, with their series and
    /// where they sit in it, by series, season and number.
    pub async fn episodes_titled(&self, search: &EpisodeSearch<'_>) -> Result<Vec<UpNext>> {
        let Some(inside) = kept_inside(search.within, "w.library_id") else {
            return Ok(Vec::new());
        };
        let mut sql = format!(
            "SELECT {WHAT_A_CARD_IS},
                    s.parent_id AS series_id,
                    series.title AS series_title,
                    s.ordinal AS season_number,
                    w.ordinal AS episode_number
               FROM works w
               JOIN works s ON s.id = w.parent_id AND s.kind = 'season'
               JOIN works series ON series.id = s.parent_id
              WHERE w.kind = 'episode'"
        );
        if search.library_id.is_some() {
            sql.push_str(" AND w.library_id = ?");
        }
        sql.push_str(&inside);
        sql.push_str(&search.held.work_shown("w"));
        if search.library_kind.is_some() {
            sql.push_str(
                " AND EXISTS (SELECT 1 FROM libraries lib
                               WHERE lib.id = w.library_id AND lib.kind = ?)",
            );
        }
        // Both columns, for the reason the grid's search gives: the sort
        // title is what finds a title typed without its accents.
        sql.push_str(
            " AND (w.title LIKE ? ESCAPE '\\' OR w.sort_title LIKE ? ESCAPE '\\')
              ORDER BY series.sort_title, s.ordinal, w.ordinal, w.id
              LIMIT ?",
        );

        // Every piece of the statement above is a constant of this file;
        // what a caller sends goes in as bound values.
        let mut query = sqlx::query(AssertSqlSafe(sql));
        if let Some(library_id) = search.library_id {
            query = query.bind(library_id.to_db_string());
        }
        for granted in search.within.into_iter().flatten() {
            query = query.bind(granted.to_db_string());
        }
        if let Some(held) = search.held.bound() {
            query = query.bind(held);
        }
        if let Some(kind) = search.library_kind {
            query = query.bind(kind.as_str());
        }
        let pattern = format!("%{}%", escape_for_like(search.words.trim()));
        let rows = query
            .bind(pattern.clone())
            .bind(pattern)
            .bind(search.limit)
            .fetch_all(self.reader())
            .await?;

        let mut found = rows
            .iter()
            .map(|row| {
                Ok(UpNext {
                    card: card_from_row(row)?,
                    series_id: parse_id(&row.try_get::<String, _>("series_id")?)?,
                    series_title: row.try_get("series_title")?,
                    season_number: row.try_get("season_number")?,
                    episode_number: row.try_get("episode_number")?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let mut cards: Vec<WorkCard> = found.iter().map(|entry| entry.card.clone()).collect();
        self.attach_posters(&mut cards).await?;
        self.attach_wide_pictures(&mut cards).await?;
        self.attach_viewer_state(search.viewer, &mut cards, search.held)
            .await?;
        for (entry, card) in found.iter_mut().zip(cards) {
            entry.card = card;
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use melyxar_core::id::WorkId;
    use melyxar_core::user::Permissions;
    use melyxar_core::work::WorkKind;
    use std::path::PathBuf;

    /// Two series in a library of series, with made-up episode titles, and a
    /// film beside them in a library of its own.
    struct Shelf {
        database: Database,
        viewer: UserId,
        series_library: LibraryId,
        films: LibraryId,
        /// The episodes by title.
        episodes: Vec<(String, WorkId)>,
    }

    async fn library(database: &Database, name: &str, kind: LibraryKind) -> LibraryId {
        database
            .create_library(
                name,
                kind,
                "fr",
                &[(
                    format!("disk-{name}"),
                    PathBuf::from(format!("/mnt/{name}")),
                )],
            )
            .await
            .expect("library created")
            .id
    }

    async fn series(
        database: &Database,
        library: LibraryId,
        title: &str,
        seasons: &[&[(&str, &str)]],
    ) -> Vec<(String, WorkId)> {
        let series = database
            .create_work(
                library,
                WorkKind::Series,
                title,
                &title.to_lowercase(),
                Some(2021),
            )
            .await
            .expect("series created");
        let mut episodes = Vec::new();
        for (number, titles) in (1..).zip(seasons) {
            let season = database
                .create_child_work(
                    library,
                    series.id,
                    number,
                    WorkKind::Season,
                    &format!("Season {number}"),
                    &format!("season {number}"),
                )
                .await
                .expect("season created");
            for (episode, (title, sort)) in (1..).zip(titles.iter()) {
                let work = database
                    .create_child_work(library, season.id, episode, WorkKind::Episode, title, sort)
                    .await
                    .expect("episode created");
                episodes.push((title.to_string(), work.id));
            }
        }
        episodes
    }

    async fn shelf() -> Shelf {
        let database = Database::open_in_memory().await.expect("database opens");
        let series_library = library(&database, "Series", LibraryKind::Series).await;
        let films = library(&database, "Films", LibraryKind::Movies).await;
        let mut episodes = series(
            &database,
            series_library,
            "Amber Field",
            &[
                &[
                    ("The Lighthouse Keeper", "lighthouse keeper"),
                    ("Night Ferry", "night ferry"),
                ],
                &[("Return of the Lighthouse", "return of the lighthouse")],
            ],
        )
        .await;
        episodes.extend(
            series(
                &database,
                series_library,
                "Brass Valley",
                &[&[
                    ("Été indien", "ete indien"),
                    ("A Lighthouse Too Far", "lighthouse too far"),
                ]],
            )
            .await,
        );
        database
            .create_work(
                films,
                WorkKind::Movie,
                "The Lighthouse",
                "lighthouse",
                Some(2019),
            )
            .await
            .expect("film created");
        let viewer = database
            .create_user("virgil", None, &Permissions::administrator())
            .await
            .expect("account created")
            .id;
        Shelf {
            database,
            viewer,
            series_library,
            films,
            episodes,
        }
    }

    fn asking<'a>(shelf: &Shelf, words: &'a str, held: &'a HeldBack) -> EpisodeSearch<'a> {
        EpisodeSearch {
            words,
            library_id: None,
            library_kind: None,
            within: None,
            held,
            viewer: shelf.viewer,
            limit: 30,
        }
    }

    async fn count(database: &Database, search: &EpisodeSearch<'_>) -> usize {
        database.episodes_titled(search).await.expect("read").len()
    }

    fn titles(found: &[UpNext]) -> Vec<&str> {
        found
            .iter()
            .map(|entry| entry.card.title.as_str())
            .collect()
    }

    #[tokio::test]
    async fn an_episode_is_found_by_its_own_title_with_its_series_and_place() {
        let shelf = shelf().await;
        let held = HeldBack::nothing();
        let found = shelf
            .database
            .episodes_titled(&asking(&shelf, "lighthouse", &held))
            .await
            .expect("read");

        // Episodes only, the film of the same name being the grid's, and in
        // the order of their series, seasons and numbers.
        assert_eq!(
            titles(&found),
            [
                "The Lighthouse Keeper",
                "Return of the Lighthouse",
                "A Lighthouse Too Far"
            ]
        );
        let second = &found[1];
        assert_eq!(second.series_title, "Amber Field");
        assert_eq!(
            (second.season_number, second.episode_number),
            (Some(2), Some(1))
        );
    }

    #[tokio::test]
    async fn a_title_typed_without_its_accents_still_finds_the_episode() {
        let shelf = shelf().await;
        let held = HeldBack::nothing();
        let found = shelf
            .database
            .episodes_titled(&asking(&shelf, "ete ind", &held))
            .await
            .expect("read");
        assert_eq!(titles(&found), ["Été indien"]);
        assert_eq!(found[0].card.id, shelf.episodes[3].1);
    }

    #[tokio::test]
    async fn the_words_are_words_and_never_a_pattern() {
        let shelf = shelf().await;
        let held = HeldBack::nothing();
        let found = shelf
            .database
            .episodes_titled(&asking(&shelf, "%", &held))
            .await
            .expect("read");
        assert!(found.is_empty());
    }

    #[tokio::test]
    async fn the_search_keeps_to_its_library_its_kind_and_what_the_account_may_read() {
        let shelf = shelf().await;
        let held = HeldBack::nothing();

        assert_eq!(
            count(
                &shelf.database,
                &EpisodeSearch {
                    library_id: Some(shelf.series_library),
                    ..asking(&shelf, "lighthouse", &held)
                }
            )
            .await,
            3
        );
        assert_eq!(
            count(
                &shelf.database,
                &EpisodeSearch {
                    library_id: Some(shelf.films),
                    ..asking(&shelf, "lighthouse", &held)
                }
            )
            .await,
            0
        );
        assert_eq!(
            count(
                &shelf.database,
                &EpisodeSearch {
                    library_kind: Some(LibraryKind::Series),
                    ..asking(&shelf, "lighthouse", &held)
                }
            )
            .await,
            3
        );
        assert_eq!(
            count(
                &shelf.database,
                &EpisodeSearch {
                    library_kind: Some(LibraryKind::Movies),
                    ..asking(&shelf, "lighthouse", &held)
                }
            )
            .await,
            0
        );

        let only_films = [shelf.films];
        assert_eq!(
            count(
                &shelf.database,
                &EpisodeSearch {
                    within: Some(&only_films),
                    ..asking(&shelf, "lighthouse", &held)
                }
            )
            .await,
            0
        );
        let the_series = [shelf.series_library];
        assert_eq!(
            count(
                &shelf.database,
                &EpisodeSearch {
                    within: Some(&the_series),
                    ..asking(&shelf, "lighthouse", &held)
                }
            )
            .await,
            3
        );
        assert_eq!(
            count(
                &shelf.database,
                &EpisodeSearch {
                    within: Some(&[]),
                    ..asking(&shelf, "lighthouse", &held)
                }
            )
            .await,
            0
        );
    }

    #[tokio::test]
    async fn an_episode_held_back_by_its_library_is_not_found() {
        let shelf = shelf().await;
        let held = HeldBack::by(vec![shelf.series_library], false);
        let found = shelf
            .database
            .episodes_titled(&asking(&shelf, "lighthouse", &held))
            .await
            .expect("read");
        assert!(
            found.is_empty(),
            "nothing of a library taking in is ready yet: {:?}",
            titles(&found)
        );
    }

    #[tokio::test]
    async fn an_episode_loose_at_the_root_is_left_to_the_grid() {
        let shelf = shelf().await;
        shelf
            .database
            .create_work(
                shelf.series_library,
                WorkKind::Episode,
                "Lighthouse Special",
                "lighthouse special",
                None,
            )
            .await
            .expect("loose episode created");
        let held = HeldBack::nothing();
        let found = shelf
            .database
            .episodes_titled(&asking(&shelf, "special", &held))
            .await
            .expect("read");
        assert!(found.is_empty());
    }

    #[tokio::test]
    async fn no_more_than_asked_for_come_back() {
        let shelf = shelf().await;
        let held = HeldBack::nothing();
        let found = shelf
            .database
            .episodes_titled(&EpisodeSearch {
                limit: 2,
                ..asking(&shelf, "lighthouse", &held)
            })
            .await
            .expect("read");
        assert_eq!(
            titles(&found),
            ["The Lighthouse Keeper", "Return of the Lighthouse"]
        );
    }
}
