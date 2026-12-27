//! The page of one studio: what of its making this server holds.

use melyxar_core::id::NameId;
use melyxar_core::user::User;
use melyxar_database::browse::WorkCard;

use crate::{AppState, Result};

/// Everything the page of one studio shows.
#[derive(Debug, Clone, PartialEq)]
pub struct StudioPage {
    pub id: NameId,
    pub name: String,
    /// What of its making this account can open, newest first.
    pub works: Vec<WorkCard>,
}

/// Reads the page of one studio.
///
/// Nothing at all for one this account meets in no work it may open, for the
/// same reason as a person: telling it apart from one that is not there would
/// say what the libraries it was not given hold.
pub async fn studio_page(state: &AppState, who: &User, id: NameId) -> Result<Option<StudioPage>> {
    let database = state.database();
    let Some(name) = database.studio_name(id).await? else {
        return Ok(None);
    };
    let within = crate::reach::browsing(state, who).await?;
    let held = crate::held_back::now(state).await?;
    let works = database
        .works_of_studio(who.id, id, within.as_deref(), &held)
        .await?;
    Ok((!works.is_empty()).then_some(StudioPage { id, name, works }))
}
