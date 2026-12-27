//! The models that listen to personal videos and those that translate what was
//! heard: which ones are in use, which are on the disk, the buttons that fetch
//! and forget them, and the language subtitles are translated into.
//!
//! Administrators only. The address a model is fetched from is never part of a
//! request: a request names a model among the few the server offers, and the
//! address is fixed in the code that fetches it.

use axum::extract::{Path, State};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use melyxar_app::AppState;
use melyxar_app::models::{self, ModelStatus, Purpose};
use serde::{Deserialize, Serialize};

use crate::account::Administrator;
use crate::error::Result;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/system/speech", get(status).put(choose))
        .route("/api/v1/system/speech/effort", put(set_effort))
        .route("/api/v1/system/speech/models/{id}", delete(forget))
        .route("/api/v1/system/speech/models/{id}/download", post(download))
        .route("/api/v1/system/speech/translation", put(choose_translation))
        .route("/api/v1/system/speech/translation/language", put(set_language))
        .route("/api/v1/system/speech/translation/models/{id}", delete(forget_translation))
        .route("/api/v1/system/speech/translation/models/{id}/download", post(download_translation))
}

#[derive(Debug, Serialize)]
struct StatusView {
    /// Whether the tool that listens is on this machine.
    tool_found: bool,
    /// The model in use, once one is chosen and on the disk.
    chosen: Option<&'static str>,
    /// How much of the processor listening takes: quiet, balanced, maximum.
    effort: &'static str,
    models: Vec<ModelView>,
    /// The translation of the subtitles written by listening.
    translation: TranslationView,
}

#[derive(Debug, Serialize)]
struct TranslationView {
    /// Whether the program that translates is on this machine.
    tool_found: bool,
    /// The language subtitles are translated into, in two letters, or nothing
    /// for no translation.
    language: Option<&'static str>,
    /// The model in use, once one is chosen and on the disk.
    chosen: Option<&'static str>,
    models: Vec<ModelView>,
}

#[derive(Debug, Serialize)]
struct ModelView {
    id: &'static str,
    bytes: u64,
    downloaded: bool,
    downloading: bool,
}

fn models_view(models: Vec<ModelStatus>) -> Vec<ModelView> {
    models
        .into_iter()
        .map(|model| ModelView {
            id: model.id,
            bytes: model.bytes,
            downloaded: model.downloaded,
            downloading: model.downloading,
        })
        .collect()
}

/// What the page shows: listening, and the translation of what it writes.
async fn shown(state: &AppState) -> Result<Json<StatusView>> {
    let listening = melyxar_app::speech::status(state).await?;
    let translation = melyxar_app::translation::status(state).await?;
    Ok(Json(StatusView {
        tool_found: listening.tool_found,
        chosen: listening.chosen,
        effort: listening.effort.as_str(),
        models: models_view(listening.models),
        translation: TranslationView {
            tool_found: translation.tool_found,
            language: translation.language,
            chosen: translation.chosen,
            models: models_view(translation.models),
        },
    }))
}

async fn status(_: Administrator, State(state): State<AppState>) -> Result<Json<StatusView>> {
    shown(&state).await
}

#[derive(Debug, Deserialize)]
struct Chosen {
    /// Nothing to use none.
    model: Option<String>,
}

async fn choose(
    _: Administrator,
    State(state): State<AppState>,
    Json(chosen): Json<Chosen>,
) -> Result<Json<StatusView>> {
    models::choose(&state, Purpose::Listening, chosen.model.as_deref()).await?;
    shown(&state).await
}

#[derive(Debug, Deserialize)]
struct EffortAsked {
    effort: String,
}

async fn set_effort(
    _: Administrator,
    State(state): State<AppState>,
    Json(asked): Json<EffortAsked>,
) -> Result<Json<StatusView>> {
    melyxar_app::speech::set_effort(&state, &asked.effort).await?;
    shown(&state).await
}

async fn forget(
    _: Administrator,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<StatusView>> {
    models::forget(&state, Purpose::Listening, &id).await?;
    shown(&state).await
}

#[derive(Debug, Serialize)]
struct StartedView {
    job_id: String,
}

async fn download(
    _: Administrator,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<StartedView>> {
    let job = models::download(&state, Purpose::Listening, &id).await?;
    Ok(Json(StartedView {
        job_id: job.id.to_string(),
    }))
}

async fn choose_translation(
    _: Administrator,
    State(state): State<AppState>,
    Json(chosen): Json<Chosen>,
) -> Result<Json<StatusView>> {
    models::choose(&state, Purpose::Translating, chosen.model.as_deref()).await?;
    shown(&state).await
}

#[derive(Debug, Deserialize)]
struct LanguageAsked {
    /// Two letters, or nothing for no translation.
    language: Option<String>,
}

async fn set_language(
    _: Administrator,
    State(state): State<AppState>,
    Json(asked): Json<LanguageAsked>,
) -> Result<Json<StatusView>> {
    melyxar_app::translation::set_language(&state, asked.language.as_deref()).await?;
    shown(&state).await
}

async fn forget_translation(
    _: Administrator,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<StatusView>> {
    models::forget(&state, Purpose::Translating, &id).await?;
    shown(&state).await
}

async fn download_translation(
    _: Administrator,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<StartedView>> {
    let job = models::download(&state, Purpose::Translating, &id).await?;
    Ok(Json(StartedView {
        job_id: job.id.to_string(),
    }))
}
