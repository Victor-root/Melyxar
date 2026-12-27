//! Heavy work standing aside while a film is being converted.
//!
//! Listening and translating take a processor or a graphics card for minutes
//! at a time. A film sent as it is needs neither, but one being converted needs
//! both, and somebody is in front of it: the work stops, gives back the memory
//! it holds, and goes on from where it was once the film is over.

use std::time::Duration;

use melyxar_core::job::JobStep;
use melyxar_jobs::JobHandle;

use crate::AppState;

/// How often it is asked whether the film is over.
const EVERY: Duration = Duration::from_secs(5);

/// Whether a film is being converted for somebody right now.
pub(crate) async fn is_a_film_being_converted(state: &AppState) -> bool {
    match state.sessions() {
        Some(sessions) => sessions.live_count().await > 0,
        None => false,
    }
}

/// Waits until no film is being converted, the page saying that this is what
/// the job is waiting for, then puts the job back at its own step. Answers at
/// once when the job is stopped.
pub(crate) async fn until_the_film_is_over(state: &AppState, handle: &JobHandle, own: JobStep) {
    tracing::debug!(step = own.as_str(), "a film is being converted, so heavy work waits for it to be over");
    handle.shown_at(JobStep::GivingWayToPlayback).await;
    while !handle.is_cancelled() && is_a_film_being_converted(state).await {
        tokio::time::sleep(EVERY).await;
    }
    handle.shown_at(own).await;
}
