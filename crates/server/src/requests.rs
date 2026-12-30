//! Title requests: whether this account may ask, looking a title up, its own
//! requests, and for the administrator the switch, who may ask and the
//! decisions.
//!
//! Translation only: what may be asked and what becomes of a request is the
//! app's to decide.

use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use melyxar_app::metadata::{Credit, Details, Listing, MetadataProvider, Release, Whose};
use melyxar_app::picture::StoredImage;
use melyxar_app::requests::access::Asker;
use melyxar_app::requests::asking::Asking;
use melyxar_app::requests::deciding::Waiting;
use melyxar_app::requests::search::{Found, SeasonChoice, POSTER_WIDTH};
use melyxar_app::requests::showcase::{Because, PutForward, Step, Unfinished};
use melyxar_app::requests::why::{MetPerson, Reason};
use melyxar_app::requests::{catalogue_of, word_of, Catalogue, Decision, TitleRequest};
use melyxar_app::AppState;
use melyxar_core::id::WorkId;
use serde::{Deserialize, Serialize};

use crate::account::{Administrator, Viewer};
use crate::catalogue::{image_view, ImageView};
use crate::error::{Result, ServerError};
use crate::identifiers::{parse_account, parse_request};
use crate::jobs::provider_of;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/requests", get(mine).post(ask))
        .route("/api/v1/requests/{id}", axum::routing::delete(withdraw))
        .route("/api/v1/requests/access", get(access))
        .route("/api/v1/requests/search", get(search))
        .route("/api/v1/requests/showcase", get(showcase))
        .route("/api/v1/requests/recommended", get(recommended))
        .route("/api/v1/requests/cinemas", get(cinemas))
        .route("/api/v1/requests/week", get(week))
        .route("/api/v1/requests/alike/{catalogue}/{id}", get(alike))
        .route("/api/v1/requests/releases", get(releases))
        .route("/api/v1/requests/aside/{catalogue}/{id}", put(put_aside).delete(take_back))
        .route("/api/v1/requests/suggestions", get(suggestions))
        .route("/api/v1/requests/popular", get(popular))
        .route("/api/v1/requests/series/{id}/seasons", get(seasons))
        .route("/api/v1/requests/series/{id}/guests", get(guests))
        .route("/api/v1/requests/title/{catalogue}/{id}", get(title))
        .route("/api/v1/requests/person/{id}", get(person))
        .route("/api/v1/requests/studio/{id}", get(studio))
        .route("/api/v1/requests/saga/{id}", get(saga))
        .route("/api/v1/system/requests", get(for_the_administrator))
        .route("/api/v1/system/requests/enabled", put(switch))
        .route("/api/v1/system/requests/askers/{id}", put(allow))
        .route("/api/v1/system/requests/decisions", post(decide))
}

fn parse_catalogue(word: &str) -> Result<Catalogue> {
    catalogue_of(word).ok_or_else(|| ServerError::invalid_input("no such catalogue"))
}

/// The full address of a poster the provider named, when there is a
/// provider to say it.
fn poster_of(state: &AppState, path: Option<&str>) -> Option<String> {
    let provider = state.metadata_provider()?;
    path.map(|path| provider.image_url_at(path, POSTER_WIDTH))
}

#[derive(Debug, Serialize)]
struct AccessView {
    enabled: bool,
    may_ask: bool,
}

#[derive(Debug, Deserialize)]
struct AccessAsked {
    /// The language the interface reads in, by one that has the page of
    /// requests composed for the account.
    language: Option<String>,
}

async fn access(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Query(asked): Query<AccessAsked>,
) -> Result<Json<AccessView>> {
    let access = melyxar_app::requests::access::of(&state, &who).await?;
    if let (true, Some(language), Some(provider)) = (access.may_ask, asked.language, state.metadata_provider()) {
        melyxar_app::requests::showcase::prepare(&state, &provider, &who, &language);
    }
    Ok(Json(AccessView {
        enabled: access.enabled,
        may_ask: access.may_ask,
    }))
}

#[derive(Debug, Serialize)]
struct RequestView {
    id: String,
    user_name: String,
    catalogue: String,
    tmdb_id: String,
    imdb_id: Option<String>,
    title: String,
    year: Option<i32>,
    poster: Option<String>,
    overview: Option<String>,
    seasons: Vec<i32>,
    note: String,
    /// pending, accepted, refused, added.
    state: String,
    answer: String,
    /// The work it became, once arrived.
    work_id: Option<String>,
    created_at: String,
    decided_at: Option<String>,
}

fn request_view(state: &AppState, request: &TitleRequest) -> RequestView {
    RequestView {
        id: request.id.to_string(),
        user_name: request.user_name.clone(),
        catalogue: request.catalogue.clone(),
        tmdb_id: request.tmdb_id.clone(),
        imdb_id: request.imdb_id.clone(),
        title: request.title.clone(),
        year: request.year,
        poster: poster_of(state, request.poster_path.as_deref()),
        overview: request.overview.clone(),
        seasons: request.seasons.clone(),
        note: request.note.clone(),
        state: request.state.clone(),
        answer: request.answer.clone(),
        work_id: request.work_id.map(|work| work.to_string()),
        created_at: melyxar_core::time::to_text(request.created_at),
        decided_at: request.decided_at.map(melyxar_core::time::to_text),
    }
}

#[derive(Debug, Deserialize)]
struct Looked {
    query: String,
    /// The language the page reads in, which the answers are written in.
    language: String,
}

#[derive(Debug, Serialize)]
struct HeldView {
    /// The work to open.
    work_id: String,
    seasons: Vec<i32>,
}

#[derive(Debug, Serialize)]
struct FoundView {
    catalogue: &'static str,
    tmdb_id: String,
    title: String,
    original_title: Option<String>,
    year: Option<i32>,
    overview: Option<String>,
    poster: Option<String>,
    held: Option<HeldView>,
    asked_by: usize,
    /// This account's own request for it, while it waits.
    mine: Option<String>,
}

fn found_view(found: Found) -> FoundView {
    let candidate = found.candidate;
    FoundView {
        catalogue: word_of(candidate.catalogue),
        tmdb_id: candidate.external_id,
        title: candidate.title,
        original_title: candidate.original_title,
        year: candidate.release_year,
        overview: candidate.overview,
        poster: found.poster,
        held: found.held.map(|held| HeldView {
            work_id: held.work_id.to_string(),
            seasons: held.seasons,
        }),
        asked_by: found.asked_by,
        mine: found.mine.map(|id| id.to_string()),
    }
}

/// How wide the poster and the backdrop of a title's own page are asked for.
const BIG_POSTER_WIDTH: u32 = 780;
const BACKDROP_WIDTH: u32 = 1280;

/// How wide the title drawn as the title itself draws it is asked for.
const LOGO_WIDTH: u32 = 500;

/// Whole minutes, as a page says how long a title runs.
fn minutes_of(details: &Details) -> Option<i64> {
    details.runtime.map(|runtime| runtime.get() / 60_000)
}

fn trailers_of(details: &Details) -> Vec<String> {
    details.trailers.iter().filter_map(|trailer| trailer.watch_url()).collect()
}

/// Where a title is out, in the country it was asked for.
#[derive(Debug, Serialize)]
struct ReleaseView {
    /// Two letters.
    country: &'static str,
    /// out, abroad, cinemas or coming; nothing when nobody can tell.
    stage: Option<&'static str>,
    streaming: Vec<String>,
    on_demand: Vec<String>,
    on_disc: bool,
}

fn release_view(release: &Release) -> ReleaseView {
    ReleaseView {
        country: release.country,
        stage: release.stage.map(|stage| stage.as_str()),
        streaming: release.streaming.clone(),
        on_demand: release.on_demand.clone(),
        on_disc: release.on_disc,
    }
}

fn posters_of(posters: &HashMap<WorkId, Vec<StoredImage>>, work: WorkId) -> Vec<ImageView> {
    posters.get(&work).into_iter().flatten().map(image_view).collect()
}

/// One reason a title should please this account.
#[derive(Debug, Serialize)]
#[serde(tag = "for", rename_all = "snake_case")]
enum ReasonView {
    /// Somebody of it met in titles watched.
    Director(MetView),
    Actor(MetView),
    Genres { names: Vec<String> },
}

#[derive(Debug, Serialize)]
struct MetView {
    name: String,
    titles: i64,
    /// The title of theirs watched last.
    last_title: String,
    poster: Vec<ImageView>,
}

fn reason_view(reason: Reason, posters: &HashMap<WorkId, Vec<StoredImage>>) -> ReasonView {
    let met = |who: MetPerson| MetView {
        poster: posters_of(posters, who.last_work),
        name: who.name,
        titles: who.titles,
        last_title: who.last_title,
    };
    match reason {
        Reason::Director(who) => ReasonView::Director(met(who)),
        Reason::Actor(who) => ReasonView::Actor(met(who)),
        Reason::Genres(names) => ReasonView::Genres { names },
    }
}

/// Somebody, a studio or a saga, and what the provider calls them, which their
/// own page is asked by.
#[derive(Debug, Serialize)]
struct NamedView {
    id: String,
    name: String,
}

#[derive(Debug, Serialize)]
struct CastView {
    id: String,
    name: String,
    /// Who they played, for an actor.
    character: Option<String>,
    photo: Option<String>,
}

#[derive(Debug, Serialize)]
struct CrewView {
    id: String,
    name: String,
    role: String,
}

#[derive(Debug, Serialize)]
struct TitleView {
    /// The same answer a search gives, which is what asking for it starts from.
    found: FoundView,
    tagline: Option<String>,
    imdb_id: Option<String>,
    release_date: Option<String>,
    end_date: Option<String>,
    runtime_minutes: Option<i64>,
    rating: Option<f64>,
    age_rating: Option<String>,
    genres: Vec<String>,
    studios: Vec<NamedView>,
    collection: Option<NamedView>,
    big_poster: Option<String>,
    backdrop: Option<String>,
    /// Where each trailer can be watched, the one to offer first.
    trailers: Vec<String>,
    cast: Vec<CastView>,
    crew: Vec<CrewView>,
    /// For a series, every season the provider knows.
    seasons: Vec<SeasonView>,
    release: Option<ReleaseView>,
    /// Why it should please this account, the most telling first.
    reasons: Vec<ReasonView>,
    /// Whether this account asked not to be offered it.
    put_aside: bool,
}

fn cast_view(credit: &Credit, provider: &impl MetadataProvider) -> CastView {
    CastView {
        id: credit.external_id.clone(),
        name: credit.name.clone(),
        character: credit.character.clone(),
        photo: credit
            .photo_path
            .as_deref()
            .map(|path| provider.image_url_at(path, POSTER_WIDTH)),
    }
}

async fn guests(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(asked): Query<Language>,
) -> Result<Json<Vec<CastView>>> {
    let provider = provider_of(&state)?;
    let guests =
        melyxar_app::requests::title::guests(&state, &provider, &who, &id, &asked.language).await?;
    Ok(Json(
        guests
            .iter()
            .map(|credit| cast_view(credit, provider.as_ref()))
            .collect(),
    ))
}

async fn title(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Path((catalogue, id)): Path<(String, String)>,
    Query(asked): Query<Language>,
) -> Result<Json<TitleView>> {
    let provider = provider_of(&state)?;
    let described = melyxar_app::requests::title::describe(
        &state,
        &provider,
        &who,
        parse_catalogue(&catalogue)?,
        &id,
        &asked.language,
    )
    .await?;
    let details = described.details;
    let picture = |path: &Option<String>, width: u32| {
        path.as_deref().map(|path| provider.image_url_at(path, width))
    };
    let (actors, crew): (Vec<_>, Vec<_>) = details
        .credits
        .iter()
        .partition(|credit| credit.role == "actor");
    Ok(Json(TitleView {
        found: found_view(described.found),
        tagline: details.tagline.clone(),
        imdb_id: details.imdb_id.clone(),
        release_date: details.release_date.clone(),
        end_date: details.end_date.clone(),
        runtime_minutes: minutes_of(&details),
        rating: details.community_rating,
        age_rating: details.age_rating_label.clone(),
        genres: details.genres.clone(),
        studios: details
            .studios
            .iter()
            .map(|studio| NamedView {
                id: studio.external_id.clone(),
                name: studio.name.clone(),
            })
            .collect(),
        collection: details.collection.as_ref().map(|collection| NamedView {
            id: collection.external_id.clone(),
            name: collection.name.clone(),
        }),
        big_poster: picture(&details.poster_path, BIG_POSTER_WIDTH),
        backdrop: picture(&details.backdrop_path, BACKDROP_WIDTH),
        trailers: trailers_of(&details),
        cast: actors
            .into_iter()
            .map(|credit| cast_view(credit, provider.as_ref()))
            .collect(),
        crew: crew
            .iter()
            .map(|credit| CrewView {
                id: credit.external_id.clone(),
                name: credit.name.clone(),
                role: credit.role.clone(),
            })
            .collect(),
        seasons: described
            .seasons
            .into_iter()
            .map(|season| SeasonView {
                number: season.number,
                episodes: season.episodes,
                held: season.held,
            })
            .collect(),
        release: described.release.as_deref().map(release_view),
        reasons: described
            .reasons
            .into_iter()
            .map(|reason| reason_view(reason, &described.posters))
            .collect(),
        put_aside: described.put_aside,
    }))
}

/// Why a title is offered: something watched or kept among the favourites,
/// named, everything liked at once, or nothing but what everybody likes.
#[derive(Debug, Serialize)]
struct BecauseView {
    /// watched, favourite, taste or popular.
    of: &'static str,
    title: Option<String>,
    /// The liked title at the provider, which "see all" is asked by.
    catalogue: Option<&'static str>,
    tmdb_id: Option<String>,
    poster: Vec<ImageView>,
}

fn because_view(because: Because, posters: &HashMap<WorkId, Vec<StoredImage>>) -> BecauseView {
    let (of, seed) = match because {
        Because::Watched(seed) => ("watched", Some(seed)),
        Because::Favourite(seed) => ("favourite", Some(seed)),
        Because::Taste => ("taste", None),
        Because::Popular => ("popular", None),
    };
    BecauseView {
        of,
        poster: seed.as_ref().map(|seed| posters_of(posters, seed.work_id)).unwrap_or_default(),
        catalogue: seed.as_ref().map(|seed| word_of(seed.catalogue)),
        title: seed.as_ref().map(|seed| seed.title.clone()),
        tmdb_id: seed.map(|seed| seed.tmdb_id),
    }
}

/// One title put forward on its own.
#[derive(Debug, Serialize)]
struct ForwardView {
    found: FoundView,
    tagline: Option<String>,
    backdrop: Option<String>,
    logo: Option<String>,
    runtime_minutes: Option<i64>,
    rating: Option<f64>,
    genres: Vec<String>,
    trailers: Vec<String>,
}

fn forward_view<P: MetadataProvider>(title: PutForward, provider: &P) -> ForwardView {
    let details = &title.details;
    let picture = |path: &Option<String>, width: u32| {
        path.as_deref().map(|path| provider.image_url_at(path, width))
    };
    ForwardView {
        backdrop: picture(&details.backdrop_path, BACKDROP_WIDTH),
        logo: picture(&details.logo_path, LOGO_WIDTH),
        runtime_minutes: minutes_of(details),
        rating: details.community_rating,
        trailers: trailers_of(details),
        tagline: details.tagline.clone(),
        genres: details.genres.clone(),
        found: found_view(title.found),
    }
}

#[derive(Debug, Serialize)]
struct LeadingView {
    because: BecauseView,
    #[serde(flatten)]
    title: ForwardView,
}

#[derive(Debug, Serialize)]
struct RowView {
    because: BecauseView,
    catalogue: &'static str,
    items: Vec<FoundView>,
}

#[derive(Debug, Serialize)]
struct StepView {
    title: Option<String>,
    season: Option<i32>,
    poster: Option<String>,
    seen: bool,
    missing: bool,
}

#[derive(Debug, Serialize)]
struct UnfinishedView {
    name: String,
    missing: FoundView,
    missing_season: Option<i32>,
    steps: Vec<StepView>,
}

fn unfinished_view(one: Unfinished) -> UnfinishedView {
    UnfinishedView {
        name: one.name,
        missing: found_view(one.missing),
        missing_season: one.missing_season,
        steps: one
            .steps
            .into_iter()
            .map(|step: Step| StepView {
                title: step.title,
                season: step.season,
                poster: step.poster,
                seen: step.seen,
                missing: step.missing,
            })
            .collect(),
    }
}

#[derive(Debug, Serialize)]
struct FaceView {
    id: String,
    name: String,
    photo: Option<String>,
    /// How many titles watched credit them, and the one watched last.
    titles: i64,
    last_title: String,
    items: Vec<FoundView>,
}

#[derive(Debug, Serialize)]
struct GemView {
    /// The genre it was looked for in, nothing for one of any.
    genre: Option<String>,
    #[serde(flatten)]
    title: ForwardView,
}

#[derive(Debug, Serialize)]
struct ShowcaseView {
    banner: Vec<LeadingView>,
    rows: Vec<RowView>,
    unfinished: Vec<UnfinishedView>,
    week: Vec<FoundView>,
    face: Option<FaceView>,
    gem: Option<GemView>,
}

async fn showcase(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Query(asked): Query<Language>,
) -> Result<Json<ShowcaseView>> {
    let provider = provider_of(&state)?;
    let page = melyxar_app::requests::showcase::showcase(&state, &provider, &who, &asked.language).await?;
    let posters = page.posters;
    Ok(Json(ShowcaseView {
        banner: page
            .banner
            .into_iter()
            .map(|(title, because)| LeadingView {
                because: because_view(because, &posters),
                title: forward_view(title, provider.as_ref()),
            })
            .collect(),
        rows: page
            .rows
            .into_iter()
            .map(|row| RowView {
                because: because_view(row.because, &posters),
                catalogue: word_of(row.catalogue),
                items: row.found.into_iter().map(found_view).collect(),
            })
            .collect(),
        unfinished: page.unfinished.into_iter().map(unfinished_view).collect(),
        week: page.week.into_iter().map(found_view).collect(),
        face: page.face.map(|face| FaceView {
            photo: face
                .person
                .photo_path
                .as_deref()
                .map(|path| provider.image_url_at(path, BIG_POSTER_WIDTH)),
            id: face.met.tmdb_id,
            name: face.met.name,
            titles: face.met.titles,
            last_title: face.met.last_title,
            items: face.found.into_iter().map(found_view).collect(),
        }),
        gem: page.gem.map(|gem| GemView {
            genre: gem.genre,
            title: forward_view(gem.title, provider.as_ref()),
        }),
    }))
}

async fn cinemas(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Query(asked): Query<Paged>,
) -> Result<Json<Vec<FoundView>>> {
    let provider = provider_of(&state)?;
    let found =
        melyxar_app::requests::releases::in_cinemas(&state, &provider, &who, asked.page, &asked.language).await?;
    Ok(Json(found.into_iter().map(found_view).collect()))
}

async fn week(
    viewer: Viewer,
    State(state): State<AppState>,
    Query(asked): Query<Paged>,
) -> Result<Json<Vec<FoundView>>> {
    a_page_of(&state, viewer, Listing::ThisWeek, asked.page, &asked.language).await
}

async fn recommended(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Query(asked): Query<Paged>,
) -> Result<Json<Vec<FoundView>>> {
    let provider = provider_of(&state)?;
    let found =
        melyxar_app::requests::tastes::recommended(&state, &provider, &who, asked.page, &asked.language).await?;
    Ok(Json(found.into_iter().map(found_view).collect()))
}

#[derive(Debug, Deserialize)]
struct AlikeAsked {
    page: u32,
    language: String,
    /// Whether what is on the server is told too.
    #[serde(default)]
    here: bool,
}

async fn alike(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Path((catalogue, id)): Path<(String, String)>,
    Query(asked): Query<AlikeAsked>,
) -> Result<Json<Vec<FoundView>>> {
    let provider = provider_of(&state)?;
    let about = melyxar_app::requests::tastes::About { catalogue: parse_catalogue(&catalogue)?, tmdb_id: &id };
    let found = melyxar_app::requests::tastes::alike(
        &state,
        &provider,
        &who,
        about,
        asked.page,
        asked.here,
        &asked.language,
    )
    .await?;
    Ok(Json(found.into_iter().map(found_view).collect()))
}

/// One page of a list of the provider, each title with where it stands.
async fn a_page_of(
    state: &AppState,
    Viewer(who): Viewer,
    what: Listing<'_>,
    page: u32,
    language: &str,
) -> Result<Json<Vec<FoundView>>> {
    let provider = provider_of(state)?;
    let found = melyxar_app::requests::suggesting::more(state, &provider, &who, what, page, language).await?;
    Ok(Json(found.into_iter().map(found_view).collect()))
}

#[derive(Debug, Deserialize)]
struct AskedAbout {
    /// The titles asked about, each a catalogue and a number, "films:12",
    /// with commas between.
    titles: String,
    language: String,
}

#[derive(Debug, Serialize)]
struct TitleReleaseView {
    catalogue: &'static str,
    tmdb_id: String,
    #[serde(flatten)]
    release: ReleaseView,
}

async fn releases(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Query(asked): Query<AskedAbout>,
) -> Result<Json<Vec<TitleReleaseView>>> {
    let titles = asked
        .titles
        .split(',')
        .map(|title| {
            let (catalogue, id) = title
                .split_once(':')
                .ok_or_else(|| ServerError::invalid_input("no such title"))?;
            Ok((parse_catalogue(catalogue)?, id.to_string()))
        })
        .collect::<Result<Vec<_>>>()?;
    let provider = provider_of(&state)?;
    let read =
        melyxar_app::requests::releases::releases_of(&state, &provider, &who, &titles, &asked.language).await?;
    Ok(Json(
        read.into_iter()
            .map(|(catalogue, tmdb_id, release)| TitleReleaseView {
                catalogue: word_of(catalogue),
                tmdb_id,
                release: release_view(&release),
            })
            .collect(),
    ))
}

async fn put_aside(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Path((catalogue, id)): Path<(String, String)>,
) -> Result<Json<()>> {
    melyxar_app::requests::dismissing::put_aside(&state, &who, parse_catalogue(&catalogue)?, &id, true).await?;
    Ok(Json(()))
}

async fn take_back(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Path((catalogue, id)): Path<(String, String)>,
) -> Result<Json<()>> {
    melyxar_app::requests::dismissing::put_aside(&state, &who, parse_catalogue(&catalogue)?, &id, false).await?;
    Ok(Json(()))
}

#[derive(Debug, Serialize)]
struct PersonView {
    name: String,
    biography: Option<String>,
    born_on: Option<String>,
    died_on: Option<String>,
    birthplace: Option<String>,
    photo: Option<String>,
    /// Everything they made, newest first.
    works: Vec<FoundView>,
}

async fn person(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(asked): Query<Language>,
) -> Result<Json<PersonView>> {
    let provider = provider_of(&state)?;
    let somebody =
        melyxar_app::requests::works::somebody(&state, &provider, &who, &id, &asked.language).await?;
    let person = somebody.person;
    Ok(Json(PersonView {
        name: person.name,
        biography: person.biography,
        born_on: person.born_on,
        died_on: person.died_on,
        birthplace: person.birthplace,
        photo: person
            .photo_path
            .map(|path| provider.image_url_at(&path, BIG_POSTER_WIDTH)),
        works: somebody.works.into_iter().map(found_view).collect(),
    }))
}

#[derive(Debug, Deserialize)]
struct Paged {
    page: u32,
    language: String,
}

async fn studio(
    viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(asked): Query<Paged>,
) -> Result<Json<Vec<FoundView>>> {
    works_of(&state, viewer, Whose::Studio(&id), asked).await
}

async fn saga(
    viewer: Viewer,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(asked): Query<Paged>,
) -> Result<Json<Vec<FoundView>>> {
    works_of(&state, viewer, Whose::Saga(&id), asked).await
}

async fn works_of(
    state: &AppState,
    Viewer(who): Viewer,
    whose: Whose<'_>,
    asked: Paged,
) -> Result<Json<Vec<FoundView>>> {
    let provider = provider_of(state)?;
    let found = melyxar_app::requests::works::works_of(
        state,
        &provider,
        &who,
        whose,
        asked.page,
        &asked.language,
    )
    .await?;
    Ok(Json(found.into_iter().map(found_view).collect()))
}

async fn search(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Query(looked): Query<Looked>,
) -> Result<Json<Vec<FoundView>>> {
    let provider = provider_of(&state)?;
    let found = melyxar_app::requests::search::look_for(
        &state,
        &provider,
        &who,
        &looked.query,
        &looked.language,
    )
    .await?;
    Ok(Json(found.into_iter().map(found_view).collect()))
}

#[derive(Debug, Deserialize)]
struct Language {
    language: String,
}

#[derive(Debug, Serialize)]
struct ShelfView {
    /// The genre it is taken from, nothing for what is popular whatever it is.
    genre: Option<String>,
    /// That genre at the provider, which "see more" asks the rest of.
    genre_id: Option<String>,
    catalogue: &'static str,
    items: Vec<FoundView>,
}

#[derive(Debug, Deserialize)]
struct Popular {
    catalogue: String,
    genre: Option<String>,
    page: u32,
    language: String,
}

async fn popular(
    viewer: Viewer,
    State(state): State<AppState>,
    Query(asked): Query<Popular>,
) -> Result<Json<Vec<FoundView>>> {
    let what = Listing::Popular {
        catalogue: parse_catalogue(&asked.catalogue)?,
        genre: asked.genre.as_deref(),
    };
    a_page_of(&state, viewer, what, asked.page, &asked.language).await
}

async fn suggestions(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Query(asked): Query<Language>,
) -> Result<Json<Vec<ShelfView>>> {
    let provider = provider_of(&state)?;
    let shelves =
        melyxar_app::requests::suggesting::suggestions(&state, &provider, &who, &asked.language).await?;
    Ok(Json(
        shelves
            .into_iter()
            .map(|shelf| ShelfView {
                genre: shelf.genre,
                genre_id: shelf.genre_id,
                catalogue: word_of(shelf.catalogue),
                items: shelf.found.into_iter().map(found_view).collect(),
            })
            .collect(),
    ))
}

#[derive(Debug, Serialize)]
struct SeasonView {
    number: i32,
    episodes: i32,
    held: bool,
}

async fn seasons(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(asked): Query<Language>,
) -> Result<Json<Vec<SeasonView>>> {
    let provider = provider_of(&state)?;
    let seasons =
        melyxar_app::requests::search::seasons_of(&state, &provider, &who, &id, &asked.language)
            .await?;
    Ok(Json(
        seasons
            .into_iter()
            .map(|season: SeasonChoice| SeasonView {
                number: season.number,
                episodes: season.episodes,
                held: season.held,
            })
            .collect(),
    ))
}

async fn mine(Viewer(who): Viewer, State(state): State<AppState>) -> Result<Json<Vec<RequestView>>> {
    let requests = melyxar_app::requests::asking::mine(&state, &who).await?;
    Ok(Json(requests.iter().map(|request| request_view(&state, request)).collect()))
}

#[derive(Debug, Deserialize)]
struct Asked {
    catalogue: String,
    tmdb_id: String,
    #[serde(default)]
    seasons: Vec<i32>,
    #[serde(default)]
    note: String,
    language: String,
}

async fn ask(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Json(asked): Json<Asked>,
) -> Result<Json<RequestView>> {
    let provider = provider_of(&state)?;
    let asking = Asking {
        catalogue: parse_catalogue(&asked.catalogue)?,
        tmdb_id: asked.tmdb_id,
        seasons: asked.seasons,
        note: asked.note,
    };
    let request =
        melyxar_app::requests::asking::ask(&state, &provider, &who, asking, &asked.language).await?;
    Ok(Json(request_view(&state, &request)))
}

async fn withdraw(
    Viewer(who): Viewer,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<()>> {
    melyxar_app::requests::asking::withdraw(&state, &who, parse_request(&id)?).await?;
    Ok(Json(()))
}

#[derive(Debug, Serialize)]
struct AskerView {
    id: String,
    name: String,
    /// Where its profile picture is served, when it has one.
    avatar: Option<String>,
    /// Which of Melyxar's pictures it wears without a photo of its own.
    face_picture: &'static str,
    administrator: bool,
    may_ask: bool,
}

#[derive(Debug, Serialize)]
struct WaitingView {
    catalogue: &'static str,
    tmdb_id: String,
    imdb_id: Option<String>,
    accepted: bool,
    /// Every open request for the title, oldest first.
    requests: Vec<RequestView>,
}

#[derive(Debug, Serialize)]
struct AdministrationView {
    enabled: bool,
    askers: Vec<AskerView>,
    waiting: Vec<WaitingView>,
}

async fn for_the_administrator(
    _: Administrator,
    State(state): State<AppState>,
) -> Result<Json<AdministrationView>> {
    let enabled = melyxar_app::requests::access::is_on(&state).await?;
    let askers = melyxar_app::requests::access::askers(&state).await?;
    let waiting = melyxar_app::requests::deciding::waiting(&state).await?;
    Ok(Json(AdministrationView {
        enabled,
        askers: askers
            .into_iter()
            .map(|asker: Asker| AskerView {
                id: asker.id.to_string(),
                name: asker.name,
                avatar: asker.avatar_path.as_deref().map(crate::images::face_url),
                face_picture: asker.face_picture.as_str(),
                administrator: asker.administrator,
                may_ask: asker.may_ask,
            })
            .collect(),
        waiting: waiting
            .iter()
            .map(|title: &Waiting| WaitingView {
                catalogue: word_of(title.catalogue),
                tmdb_id: title.tmdb_id.clone(),
                imdb_id: title.imdb_id().map(str::to_string),
                accepted: title.accepted(),
                requests: title
                    .requests
                    .iter()
                    .map(|request| request_view(&state, request))
                    .collect(),
            })
            .collect(),
    }))
}

#[derive(Debug, Deserialize)]
struct Switched {
    enabled: bool,
}

async fn switch(
    _: Administrator,
    State(state): State<AppState>,
    Json(switched): Json<Switched>,
) -> Result<Json<()>> {
    melyxar_app::requests::access::switch(&state, switched.enabled).await?;
    Ok(Json(()))
}

#[derive(Debug, Deserialize)]
struct Allowed {
    may_ask: bool,
}

async fn allow(
    _: Administrator,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(allowed): Json<Allowed>,
) -> Result<Json<()>> {
    melyxar_app::requests::access::allow(&state, parse_account(&id)?, allowed.may_ask).await?;
    Ok(Json(()))
}

#[derive(Debug, Deserialize)]
struct Decided {
    catalogue: String,
    tmdb_id: String,
    /// accepted, refused or added.
    decision: String,
    #[serde(default)]
    answer: String,
}

async fn decide(
    _: Administrator,
    State(state): State<AppState>,
    Json(decided): Json<Decided>,
) -> Result<Json<()>> {
    let decision = match decided.decision.as_str() {
        "accepted" => Decision::Accepted,
        "refused" => Decision::Refused,
        "added" => Decision::Added,
        _ => return Err(ServerError::invalid_input("no such decision")),
    };
    melyxar_app::requests::deciding::decide(
        &state,
        parse_catalogue(&decided.catalogue)?,
        &decided.tmdb_id,
        decision,
        &decided.answer,
    )
    .await?;
    Ok(Json(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_route_this_module_declares_is_one_a_router_accepts() {
        let _ = router();
    }

    /// A refusal the interface has no words for reaches the screen as its
    /// key.
    #[test]
    fn every_reason_a_request_is_refused_for_has_words_in_both_languages() {
        let words = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src/i18n.ts"),
        )
        .expect("the words of the interface");

        for refused in melyxar_app::requests::Refused::ALL {
            let key = format!("refused.requests.{}", refused.as_str());
            assert_eq!(
                words.matches(&format!("\"{key}\":")).count(),
                2,
                "{key} needs a sentence in English and one in French"
            );
        }
    }
}
