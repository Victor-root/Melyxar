//! An account putting a title aside, so the page of requests offers it no
//! more, and taking it back.

use std::collections::HashSet;

use melyxar_core::user::User;
use melyxar_metadata::Candidate;

use super::{access, word_of, Catalogue, Result};
use crate::AppState;

/// The titles an account put aside.
pub(super) struct Aside(HashSet<(String, String)>);

impl Aside {
    pub async fn of(state: &AppState, who: &User) -> Result<Self> {
        Ok(Self(state.database().dismissed_titles(who.id).await?))
    }

    pub fn holds(&self, title: &Candidate) -> bool {
        self.0.contains(&(word_of(title.catalogue).to_string(), title.external_id.clone()))
    }
}

/// Puts a title aside for this account, or takes it back.
pub async fn put_aside(
    state: &AppState,
    who: &User,
    catalogue: Catalogue,
    tmdb_id: &str,
    aside: bool,
) -> Result<()> {
    access::require(state, who).await?;
    let database = state.database();
    match aside {
        true => {
            database
                .dismiss_title(who.id, word_of(catalogue), tmdb_id, melyxar_core::time::now())
                .await?
        }
        false => database.bring_title_back(who.id, word_of(catalogue), tmdb_id).await?,
    }
    Ok(())
}
