//! One video subtitled by listening to it, asked for from the window of its
//! subtitles: where it stands, and starting it. Administrators only.

use axum::extract::{Path, State};
use axum::{Json, Router};
use melyxar_app::AppState;
use melyxar_app::video_listening;
use melyxar_core::id::MediaSourceId;
use melyxar_core::job::JobPriority;
use serde::Serialize;

use crate::account::Administrator;
use crate::error::Result;
use crate::identifiers::parse_source;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/playback/{id}/subtitles/listening", axum::routing::get(standing).post(start))
}

#[derive(Debug, Serialize)]
struct StandingView {
    /// not_set_up, no_sound, to_listen, to_translate, nothing_said or done.
    standing: &'static str,
    /// Whether it is being done, or waits its turn to be.
    under_way: bool,
}

async fn shown(state: &AppState, source_id: MediaSourceId) -> Result<Json<StandingView>> {
    // Asked first: one that ends between the two is said to be under way still,
    // and looked at again, rather than ended with nothing done.
    let under_way = video_listening::is_under_way(state, source_id).await?;
    let standing = video_listening::standing(state, source_id).await?;
    Ok(Json(StandingView { standing: standing.as_str(), under_way }))
}

async fn standing(
    _: Administrator,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<StandingView>> {
    shown(&state, parse_source(&id)?).await
}

async fn start(
    _: Administrator,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<StandingView>> {
    let source_id = parse_source(&id)?;
    video_listening::start(&state, source_id, JobPriority::REQUESTED).await?;
    shown(&state, source_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_this_module_declares_is_one_a_router_accepts() {
        let _ = router();
    }
}
