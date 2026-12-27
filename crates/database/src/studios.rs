//! The page of one studio: its name, and what of its making this server holds.

use melyxar_core::id::{LibraryId, NameId, UserId};

use crate::browse::WorkCard;
use crate::held_back::HeldBack;
use crate::{Database, Result};

impl Database {
    /// The name of a studio, or nothing when there is none by that identifier.
    pub async fn studio_name(&self, id: NameId) -> Result<Option<String>> {
        Ok(sqlx::query_scalar("SELECT name FROM studios WHERE id = ?")
            .bind(id.to_db_string())
            .fetch_optional(self.reader())
            .await?)
    }

    /// Every work of this server a studio had a hand in, newest first, as
    /// cards for the one looking.
    pub async fn works_of_studio(
        &self,
        viewer: UserId,
        studio: NameId,
        within: Option<&[LibraryId]>,
        held: &HeldBack,
    ) -> Result<Vec<WorkCard>> {
        self.everything_that(
            "w.id IN (SELECT work_id FROM work_studios WHERE studio_id = ?)",
            &[studio.to_db_string()],
            viewer,
            within,
            held,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::IdentifiedWork;
    use melyxar_core::library::LibraryKind;
    use melyxar_core::user::Permissions;
    use melyxar_core::work::WorkKind;
    use std::path::PathBuf;

    async fn a_library(database: &Database, name: &str) -> LibraryId {
        database
            .create_library(
                name,
                LibraryKind::Movies,
                "fr",
                &[(format!("disk-{name}"), PathBuf::from(format!("/mnt/{name}")))],
            )
            .await
            .expect("library created")
            .id
    }

    async fn a_film(
        database: &Database,
        library: LibraryId,
        title: &str,
        year: i32,
        studios: &[&str],
    ) -> melyxar_core::id::WorkId {
        let work = database
            .create_work(library, WorkKind::Movie, title, &title.to_lowercase(), Some(year))
            .await
            .expect("work created")
            .id;
        database
            .apply_identification(
                work,
                &IdentifiedWork {
                    provider: "tmdb".to_string(),
                    external_id: format!("film-{title}"),
                    imdb_id: None,
                    language: "fr".to_string(),
                    title: title.to_string(),
                    sort_title: title.to_lowercase(),
                    tagline: None,
                    overview: None,
                    release_year: Some(year),
                    release_date: None,
                    end_date: None,
                    runtime: None,
                    community_rating: None,
                    age_rating_label: None,
                    genres: Vec::new(),
                    studios: studios.iter().map(|studio| studio.to_string()).collect(),
                    credits: Vec::new(),
                    collection: None,
                    trailers: Vec::new(),
                },
                false,
            )
            .await
            .expect("identified");
        work
    }

    #[tokio::test]
    async fn a_studio_opens_on_what_it_made_newest_first_and_inside_what_was_granted() {
        let database = Database::open_in_memory().await.expect("database opens");
        let films = a_library(&database, "films").await;
        let more = a_library(&database, "more").await;
        let old = a_film(&database, films, "Salt Road", 2011, &["Atelier Nord", "Quay Pictures"]).await;
        let recent = a_film(&database, films, "Night Ferry", 2015, &["Atelier Nord"]).await;
        let elsewhere = a_film(&database, more, "Glass Orchard", 2021, &["Atelier Nord"]).await;
        a_film(&database, films, "Paper Moon Harbour", 2019, &["Quay Pictures"]).await;
        let viewer = database
            .create_user("vera", None, &Permissions::viewer())
            .await
            .expect("account created")
            .id;

        let studio = database
            .work_studios(recent)
            .await
            .expect("read")
            .remove(0);
        assert_eq!(
            database.studio_name(studio.id).await.expect("read").as_deref(),
            Some("Atelier Nord")
        );
        assert_eq!(database.studio_name(NameId::new()).await.expect("read"), None);

        for (within, expected) in [
            (None, vec![elsewhere, recent, old]),
            (Some(vec![films]), vec![recent, old]),
            (Some(Vec::new()), Vec::new()),
        ] {
            let works = database
                .works_of_studio(viewer, studio.id, within.as_deref(), &Default::default())
                .await
                .expect("read");
            assert_eq!(works.iter().map(|card| card.id).collect::<Vec<_>>(), expected);
        }
    }
}
