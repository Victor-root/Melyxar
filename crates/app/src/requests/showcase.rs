//! The page of requests as an account opens it: what to watch next that the
//! server does not hold, chosen from what this account watched and likes,
//! each title with why it is there. Everything comes from the marks this
//! server keeps already and from the lists of the provider; what an account
//! watched is told to nobody.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::future::join_all;
use melyxar_core::id::{LibraryId, WorkId};
use melyxar_core::user::User;
use melyxar_database::images::StoredImage;
use melyxar_database::taste::{BegunSaga, BegunSeries, LikedTitle, MetPerson, Part};
use melyxar_metadata::{Candidate, Details, Listing, MetadataProvider, PersonDetails, Stage, Whose};

use super::answers::Answers;
use super::dismissing::Aside;
use super::leading::{around, has_a_real_part, name_of, turned, worth_of, worth_offering, Lead, Name};
use super::search::{found_from, standing_of, Found, Standing, POSTER_WIDTH};
use super::suggesting::{catalogue_of_kind, favourite_genres};
use super::tastes::{self, or_nothing, Taste};
use super::{access, provider_language, Catalogue, Result};
use crate::AppState;

/// How many titles the banner holds, and how many good ones it takes turns
/// from.
const BANNER: usize = 5;
const BANNER_POOL: usize = 12;

/// The most titles a row holds, and the fewest worth a row.
const ROW: usize = 18;
const SHORTEST_ROW: usize = 5;

/// How many favourites are tried for a row of their own: some go with hardly
/// anything, and a short row of true ones is not worth a long one of others.
const FAVOURITES_TRIED: usize = 3;

const THIS_WEEK: usize = 10;

/// How many sagas and series begun are looked into, and how many are shown.
const BEGUN_LOOKED_AT: i64 = 6;
const UNFINISHED: usize = 2;

/// How many years after a film its rating can be believed when few gave one.
const SETTLED_AFTER_YEARS: i32 = 2;

/// In how many titles watched somebody has to have been met to be a face
/// one follows, and how many titles of theirs are shown, at the least and at
/// the most.
const MET_OFTEN: i64 = 3;
const FACES_LOOKED_AT: usize = 3;
const FEWEST_OF_A_FACE: usize = 3;
const MOST_OF_A_FACE: usize = 12;

/// A title this account liked, that others are offered for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seed {
    pub work_id: WorkId,
    pub catalogue: Catalogue,
    pub tmdb_id: String,
    pub title: String,
}

/// Why a title is offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Because {
    Watched(Seed),
    Favourite(Seed),
    /// Everything it likes, and no title of it more than the others.
    Taste,
    /// Nothing this account did says more.
    Popular,
}

/// One title put forward on its own, described whole.
#[derive(Debug, Clone, PartialEq)]
pub struct PutForward {
    pub found: Found,
    pub details: Arc<Details>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub because: Because,
    /// The catalogue its titles are of, for what is popular.
    pub catalogue: Catalogue,
    pub found: Vec<Found>,
}

/// One film of a saga, or one season of a series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Nothing for a season, which goes by its number.
    pub title: Option<String>,
    pub season: Option<i32>,
    pub poster: Option<String>,
    pub seen: bool,
    pub missing: bool,
}

/// A saga or a series this account is in the middle of, and what comes next
/// of it that is not here.
#[derive(Debug, Clone, PartialEq)]
pub struct Unfinished {
    pub name: String,
    /// The film missing, or the series a season is missing of.
    pub missing: Found,
    pub missing_season: Option<i32>,
    pub steps: Vec<Step>,
}

/// Somebody met in many of the titles watched, and what the server does not
/// hold of theirs.
#[derive(Debug, Clone, PartialEq)]
pub struct FamiliarFace {
    pub met: MetPerson,
    pub person: Arc<PersonDetails>,
    pub found: Vec<Found>,
}

/// A title loved by the few who know it, and the genre it was looked for in.
#[derive(Debug, Clone, PartialEq)]
pub struct Gem {
    pub title: PutForward,
    pub genre: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Showcase {
    pub banner: Vec<(PutForward, Because)>,
    pub rows: Vec<Row>,
    pub unfinished: Vec<Unfinished>,
    /// What everybody looks at this week, whether it is here or not.
    pub week: Vec<Found>,
    pub face: Option<FamiliarFace>,
    pub gem: Option<Gem>,
    /// The posters of the liked titles named, by work.
    pub posters: HashMap<WorkId, Vec<StoredImage>>,
}

/// The one asking, and what decides what may be offered to them.
struct Visit<'a, P> {
    state: &'a AppState,
    provider: &'a P,
    who: &'a User,
    language: &'a str,
    /// The libraries whose marks count.
    within: Option<Vec<LibraryId>>,
    aside: Aside,
    day: i32,
}

impl<P: MetadataProvider> Visit<'_, P> {
    fn answers(&self) -> &Answers {
        self.state.request_answers()
    }

    async fn listed(&self, what: Listing<'_>) -> Option<Arc<Vec<Candidate>>> {
        or_nothing(
            self.answers().listed(self.provider, what, 1, self.language).await,
            "a list",
        )
    }

    async fn described(&self, candidate: &Candidate) -> Option<Arc<Details>> {
        or_nothing(
            self.answers()
                .details(self.provider, candidate.catalogue, &candidate.external_id, self.language)
                .await,
            "a title",
        )
    }

    fn poster(&self, path: Option<&str>) -> Option<String> {
        path.map(|path| self.provider.image_url_at(path, POSTER_WIDTH))
    }

    /// The titles that may be offered: neither here, nor asked for by this
    /// account already, nor put aside by it. Each keeps its place.
    fn offered<'c>(
        &self,
        titles: impl Iterator<Item = &'c Candidate>,
        standing: &Standing,
    ) -> Vec<Found> {
        titles
            .filter(|candidate| !self.aside.holds(candidate))
            .map(|candidate| found_from(candidate.clone(), standing, self.who, self.provider))
            .filter(|found| found.held.is_none() && found.mine.is_none())
            .collect()
    }

    /// The first of these titles that have a wide picture to be shown on,
    /// described whole, each with what came along with it.
    async fn put_forward<T>(&self, titles: Vec<(Found, T)>, at_most: usize) -> Vec<(PutForward, T)> {
        // A few more than wanted, for those without a picture.
        let looked_at = titles.into_iter().take(at_most + 3);
        let described = join_all(looked_at.map(|(found, along)| async move {
            let details = self.described(&found.candidate).await?;
            Some((PutForward { found, details }, along))
        }))
        .await;
        described
            .into_iter()
            .flatten()
            .filter(|(title, _)| title.details.backdrop_path.is_some())
            .take(at_most)
            .collect()
    }

    async fn unfinished_sagas(&self, begun: Vec<BegunSaga>) -> Result<Vec<Unfinished>> {
        let films = join_all(begun.iter().map(|saga| async {
            or_nothing(
                self.answers().works_of(self.provider, Whose::Saga(&saga.tmdb_id), self.language).await,
                "a saga",
            )
        }))
        .await;
        let every: Vec<Candidate> =
            films.iter().flatten().flat_map(|films| films.iter().cloned()).collect();
        let standing = standing_of(self.state, self.who, &every).await?;
        let mut unfinished = Vec::new();
        for (saga, films) in begun.into_iter().zip(films) {
            let Some(films) = films else { continue };
            if let Some(one) = self.next_of_a_saga(saga, &films, &standing).await {
                unfinished.push(one);
            }
        }
        Ok(unfinished)
    }

    /// The next film of a saga that is not here, once it is out: after the
    /// last one watched first, before it otherwise.
    async fn next_of_a_saga(
        &self,
        saga: BegunSaga,
        films: &[Candidate],
        standing: &Standing,
    ) -> Option<Unfinished> {
        let seen = |film: &Candidate| saga.seen.contains(&film.external_id);
        let after = films.iter().rposition(seen).map_or(0, |last| last + 1);
        let mut missing = None;
        for place in (after..films.len()).chain(0..after) {
            // One with no year is only announced.
            if seen(&films[place]) || films[place].release_year.is_none() {
                continue;
            }
            let Some(found) = self.offered(films[place..=place].iter(), standing).pop() else {
                continue;
            };
            let release = self
                .answers()
                .release(self.provider, Catalogue::Films, &films[place].external_id, self.language)
                .await;
            if or_nothing(release, "a release")?.stage != Some(Stage::Coming) {
                missing = Some((place, found));
                break;
            }
        }
        let (place, found) = missing?;
        Some(Unfinished {
            name: saga.name.clone(),
            missing: found,
            missing_season: None,
            steps: around(place, films.len())
                .map(|at| Step {
                    title: Some(films[at].title.clone()),
                    season: None,
                    poster: self.poster(films[at].poster_path.as_deref()),
                    seen: seen(&films[at]),
                    missing: at == place,
                })
                .collect(),
        })
    }

    async fn unfinished_series(&self, begun: Vec<BegunSeries>) -> Result<Vec<Unfinished>> {
        let described = join_all(begun.iter().map(|series| async {
            or_nothing(
                self.answers()
                    .details(self.provider, Catalogue::Series, &series.tmdb_id, self.language)
                    .await,
                "a series",
            )
        }))
        .await;
        let every: Vec<Candidate> =
            described.iter().flatten().map(|details| details.as_candidate(Catalogue::Series)).collect();
        let standing = standing_of(self.state, self.who, &every).await?;
        let mut unfinished = Vec::new();
        for (series, details) in begun.into_iter().zip(described) {
            let Some(details) = details else { continue };
            if let Some(one) = self.next_of_a_series(series, &details, &standing).await {
                unfinished.push(one);
            }
        }
        Ok(unfinished)
    }

    /// The next season of a series that is not here, once it has begun to
    /// air. The specials are no season to go on with.
    async fn next_of_a_series(
        &self,
        series: BegunSeries,
        details: &Details,
        standing: &Standing,
    ) -> Option<Unfinished> {
        let candidate = details.as_candidate(Catalogue::Series);
        if self.aside.holds(&candidate) {
            return None;
        }
        let missing = found_from(candidate, standing, self.who, self.provider);
        let held = missing.held.as_ref().filter(|_| missing.mine.is_none())?;
        let mut numbers: Vec<i32> = details
            .season_lengths
            .iter()
            .filter(|season| season.season > 0 && season.episodes > 0)
            .map(|season| season.season)
            .collect();
        numbers.sort_unstable();
        let last_here = held.seasons.iter().max()?;
        let place = numbers.iter().position(|number| number > last_here)?;

        let shown = around(place, numbers.len());
        let seasons = join_all(numbers[shown.clone()].iter().map(|number| async {
            or_nothing(
                self.answers().season(self.provider, &series.tmdb_id, *number, self.language).await,
                "a season",
            )
        }))
        .await;
        let today = melyxar_core::time::now().date().to_string();
        let aired = seasons.get(place - shown.start)?.as_ref()?.release_date.clone()?;
        if aired > today {
            return None;
        }
        let steps = shown
            .zip(seasons)
            .map(|(at, season)| Step {
                title: None,
                season: Some(numbers[at]),
                poster: self.poster(
                    season
                        .as_ref()
                        .and_then(|season| season.poster_path.as_deref())
                        .or(details.poster_path.as_deref()),
                ),
                seen: series.seen.contains(&numbers[at]),
                missing: at == place,
            })
            .collect();
        Some(Unfinished {
            name: details.title.clone(),
            missing,
            missing_season: Some(numbers[place]),
            steps,
        })
    }

    async fn unfinished(&self) -> Result<Vec<Unfinished>> {
        let database = self.state.database();
        let within = self.within.as_deref();
        let (sagas, series) = tokio::join!(
            async { self.unfinished_sagas(database.sagas_begun(self.who.id, within, BEGUN_LOOKED_AT).await?).await },
            async { self.unfinished_series(database.series_begun(self.who.id, within, BEGUN_LOOKED_AT).await?).await },
        );
        // One of each before a second of either.
        let (mut sagas, mut series) = (sagas?.into_iter(), series?.into_iter());
        let mut shown = Vec::new();
        while shown.len() < UNFINISHED {
            let two = [sagas.next(), series.next()];
            if two.iter().all(Option::is_none) {
                break;
            }
            shown.extend(two.into_iter().flatten());
        }
        shown.truncate(UNFINISHED);
        Ok(shown)
    }

    /// Somebody else each day, among those met most, with the works they had a
    /// real part in or directed, as they were met.
    async fn familiar_face(&self) -> Result<Option<FamiliarFace>> {
        let database = self.state.database();
        let within = self.within.as_deref();
        let (actors, directors) = tokio::try_join!(
            database.people_met(self.who.id, Part::Actor, None, within, 8),
            database.people_met(self.who.id, Part::Director, None, within, 4),
        )?;
        let mut met: Vec<(MetPerson, Part)> = actors.into_iter().map(|one| (one, Part::Actor)).collect();
        for director in directors {
            if !met.iter().any(|(one, _)| one.tmdb_id == director.tmdb_id) {
                met.push((director, Part::Director));
            }
        }
        met.retain(|(one, _)| one.titles >= MET_OFTEN);
        for (one, part) in turned(met, self.day, 1).into_iter().take(FACES_LOOKED_AT) {
            let (person, career) = tokio::join!(
                self.answers().person(self.provider, &one.tmdb_id, self.language),
                self.answers().career(self.provider, &one.tmdb_id, self.language),
            );
            let (Some(person), Some(career)) = (or_nothing(person, "a person"), or_nothing(career, "a career")) else {
                continue;
            };
            let mut best: Vec<Candidate> = career
                .iter()
                .filter(|work| match part {
                    Part::Actor => has_a_real_part(work),
                    Part::Director => work.directed,
                })
                .map(|work| work.candidate.clone())
                .filter(worth_offering)
                .collect();
            best.sort_by(|one, other| worth_of(other).total_cmp(&worth_of(one)));
            let standing = standing_of(self.state, self.who, &best).await?;
            let mut found = self.offered(best.iter(), &standing);
            found.truncate(MOST_OF_A_FACE);
            if found.len() >= FEWEST_OF_A_FACE {
                return Ok(Some(FamiliarFace { met: one, person, found }));
            }
        }
        Ok(None)
    }

    /// Another one each day, in the genre of films this account watches most.
    async fn gem(&self) -> Result<Option<Gem>> {
        let genre = favourite_genres(self.state, self.provider, self.who, self.language)
            .await?
            .into_iter()
            .find(|genre| genre.catalogue == Catalogue::Films);
        let listing = Listing::LittleKnown {
            catalogue: Catalogue::Films,
            genre: genre.as_ref().map(|genre| genre.genre_id.as_str()),
        };
        let Some(known) = self.listed(listing).await else {
            return Ok(None);
        };
        let standing = standing_of(self.state, self.who, &known).await?;
        // The first to rate a film are those who waited for it: it takes a
        // year or two for the others to say what it is worth.
        let settled = melyxar_core::time::current_year() - SETTLED_AFTER_YEARS;
        let told = known.iter().filter(|title| {
            title.poster_path.is_some()
                && title.overview.is_some()
                && title.release_year.is_some_and(|year| year <= settled)
        });
        let titles = self.offered(told, &standing).into_iter().map(|found| (found, ())).collect();
        Ok(self.put_forward(turned(titles, self.day, 1), 1).await.pop().map(|(title, ())| Gem {
            title,
            genre: genre.map(|genre| genre.name),
        }))
    }

    /// What goes with one favourite, another each day, without what the page
    /// offers already.
    async fn beside_a_favourite(&self, liked: &[LikedTitle], shown: &HashSet<Name>) -> Result<Option<Row>> {
        let favourites = liked.iter().filter(|title| title.favourite).collect();
        for favourite in turned(favourites, self.day, 1).into_iter().take(FAVOURITES_TRIED) {
            let catalogue = catalogue_of_kind(&favourite.kind);
            let titles = tastes::beside(self.state, self.provider, catalogue, &favourite.tmdb_id, self.language);
            let Some(titles) = or_nothing(titles.await, "what goes with a favourite") else {
                continue;
            };
            let standing = standing_of(self.state, self.who, &titles).await?;
            let others = titles.iter().filter(|title| !shown.contains(&name_of(title)));
            let mut found = self.offered(others, &standing);
            found.truncate(ROW);
            if found.len() >= SHORTEST_ROW {
                return Ok(Some(Row { because: because(favourite, true), catalogue, found }));
            }
        }
        Ok(None)
    }

    /// What is popular, for an account whose own taste leads nowhere yet.
    async fn popular_rows(&self) -> Result<Vec<Row>> {
        let mut rows = Vec::new();
        for catalogue in [Catalogue::Films, Catalogue::Series] {
            let Some(popular) = self.listed(Listing::Popular { catalogue, genre: None }).await else {
                continue;
            };
            let standing = standing_of(self.state, self.who, &popular).await?;
            let mut found = self.offered(popular.iter(), &standing);
            found.truncate(ROW);
            if !found.is_empty() {
                rows.push(Row { because: Because::Popular, catalogue, found });
            }
        }
        Ok(rows)
    }
}

/// Why a liked title leads somewhere, in the words of how it was liked.
fn because(liked: &LikedTitle, as_a_favourite: bool) -> Because {
    let seed = Seed {
        work_id: liked.work_id,
        catalogue: catalogue_of_kind(&liked.kind),
        tmdb_id: liked.tmdb_id.clone(),
        title: liked.title.clone(),
    };
    match as_a_favourite {
        true => Because::Favourite(seed),
        false => Because::Watched(seed),
    }
}

/// How long the pages an account opens first are left alone before what it may
/// be offered is read ahead.
const AFTER_ARRIVING: Duration = Duration::from_secs(4);

/// Reads ahead what the page of this account is composed from, while it is
/// elsewhere: the first time, that is a hundred questions to the provider,
/// seconds it would otherwise wait on the page itself. What fails is asked
/// again by the page.
pub fn prepare<P: MetadataProvider + 'static>(state: &AppState, provider: &Arc<P>, who: &User, language: &str) {
    if !state.request_answers().to_prepare(who.id, Instant::now()) {
        return;
    }
    let (state, provider, who, language) = (state.clone(), provider.clone(), who.clone(), language.to_string());
    tokio::spawn(async move {
        tokio::time::sleep(AFTER_ARRIVING).await;
        if let Err(error) = composed(&state, &provider, &who, &language).await {
            tracing::warn!(%error, "what an account may be offered could not be read ahead");
        }
    });
}

/// The page, composed for this account.
pub async fn showcase<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    language: &str,
) -> Result<Showcase> {
    access::require_a_look(state, who).await?;
    composed(state, provider, who, language).await
}

async fn composed<P: MetadataProvider>(
    state: &AppState,
    provider: &Arc<P>,
    who: &User,
    language: &str,
) -> Result<Showcase> {
    let database = state.database();
    let visit = Visit {
        state,
        provider: provider.as_ref(),
        who,
        language: provider_language(language),
        within: crate::reach::browsing(state, who).await?,
        aside: Aside::of(state, who).await?,
        day: melyxar_core::time::now().date().to_julian_day(),
    };

    // What everybody looks at is the one list the page never does without:
    // the provider that would not even give that one is out of reach.
    let week = visit
        .answers()
        .listed(visit.provider, Listing::ThisWeek, 1, visit.language)
        .await?;

    let (taste, unfinished, face, gem) = tokio::join!(
        tastes::taste_of(state, visit.provider, who, visit.within.as_deref(), visit.language),
        visit.unfinished(),
        visit.familiar_face(),
        visit.gem(),
    );
    let (Taste { liked, leads }, unfinished, face, gem) = (taste?, unfinished?, face?, gem?);

    let mut asked_about: Vec<Candidate> = leads.iter().map(|lead| lead.candidate.clone()).collect();
    asked_about.extend(week.iter().cloned());
    let standing = standing_of(state, who, &asked_about).await?;
    // Named already among what is unfinished.
    let mut shown: HashSet<Name> = unfinished.iter().map(|one| name_of(&one.missing.candidate)).collect();
    let offered: Vec<(Lead, Found)> = leads
        .into_iter()
        .filter(|lead| !shown.contains(&name_of(&lead.candidate)))
        .filter_map(|lead| {
            let found = visit.offered(std::iter::once(&lead.candidate), &standing).pop()?;
            Some((lead, found))
        })
        .collect();

    let popular = match offered.len() < BANNER + SHORTEST_ROW {
        true => visit.popular_rows().await?,
        false => Vec::new(),
    };
    let mut pool: Vec<(Found, Because)> = offered
        .iter()
        .take(BANNER_POOL)
        .map(|(lead, found)| {
            let why = lead.from.map_or(Because::Taste, |place| because(&liked[place], !liked[place].watched));
            (found.clone(), why)
        })
        .collect();
    if !popular.is_empty() {
        let others = popular.iter().flat_map(|row| &row.found).filter(|found| worth_offering(&found.candidate));
        pool = others.take(BANNER_POOL).map(|found| (found.clone(), Because::Popular)).collect();
    }
    let banner = visit.put_forward(turned(pool, visit.day, BANNER), BANNER).await;
    shown.extend(banner.iter().map(|(title, _)| name_of(&title.found.candidate)));

    let mut rows = popular;
    if rows.is_empty() {
        let found: Vec<Found> = offered
            .into_iter()
            .map(|(_, found)| found)
            .filter(|found| !shown.contains(&name_of(&found.candidate)))
            .take(ROW)
            .collect();
        shown.extend(found.iter().map(|one| name_of(&one.candidate)));
        rows.push(Row { because: Because::Taste, catalogue: Catalogue::Films, found });
        rows.extend(visit.beside_a_favourite(&liked, &shown).await?);
    }

    let seeds: Vec<WorkId> = banner
        .iter()
        .map(|(_, because)| because)
        .chain(rows.iter().map(|row| &row.because))
        .filter_map(|because| match because {
            Because::Watched(seed) | Because::Favourite(seed) => Some(seed.work_id),
            Because::Taste | Because::Popular => None,
        })
        .collect();
    let posters = database.posters_of(&seeds).await?;

    Ok(Showcase {
        banner,
        rows,
        unfinished,
        week: week
            .iter()
            .filter(|title| title.poster_path.is_some())
            .take(THIS_WEEK)
            .map(|title| found_from(title.clone(), &standing, who, visit.provider))
            .collect(),
        face,
        gem,
        posters,
    })
}

#[cfg(test)]
mod tests {
    use melyxar_core::work::WorkKind;

    use super::super::testing::{a_film, a_library, a_series, held, requests_on, watch, watched_film, StandIn};
    use super::*;

    fn films(numbers: std::ops::RangeInclusive<u32>) -> Vec<Details> {
        numbers.map(|number| a_film(&number.to_string(), &format!("Film {number}"))).collect()
    }

    fn numbers(found: &[Found]) -> Vec<&str> {
        let mut told: Vec<&str> = found.iter().map(|one| one.candidate.external_id.as_str()).collect();
        told.sort_unstable();
        told
    }

    #[tokio::test]
    async fn an_account_is_offered_what_goes_with_all_it_likes_then_with_a_favourite() {
        let (_held, state, viewer) = requests_on().await;
        let library = a_library(&state).await;
        let kept = watched_film(&state, library, &viewer, "90", None, &[]).await;
        watched_film(&state, library, &viewer, "91", None, &[]).await;
        held(&state, library, WorkKind::Movie, "16").await;
        let database = state.database();
        database.set_favourite(viewer.id, kept, true).await.expect("kept");
        database
            .dismiss_title(viewer.id, "films", "17", melyxar_core::time::now())
            .await
            .expect("dismissed");
        let told = |numbers: std::ops::RangeInclusive<u32>| numbers.map(|one| one.to_string()).collect::<Vec<_>>();
        let (watched, favourite) = (told(10..=29), told(30..=49));
        let provider = Arc::new(
            StandIn::knowing(films(10..=70), Vec::new())
                .leading("91", &watched.iter().map(String::as_str).collect::<Vec<_>>())
                .leading("90", &favourite.iter().map(String::as_str).collect::<Vec<_>>()),
        );

        let page = showcase(&state, &provider, &viewer, "en").await.expect("composed");
        assert_eq!(page.rows.len(), 2);
        assert_eq!(page.rows[0].because, Because::Taste, "no title of the taste more than the others");
        assert!(matches!(&page.rows[1].because, Because::Favourite(seed) if seed.work_id == kept));
        assert!(
            page.rows[1].found.iter().all(|one| favourite.contains(&one.candidate.external_id)),
            "the row of a favourite holds what goes with it and nothing else"
        );

        let banner: Vec<&str> =
            page.banner.iter().map(|(title, _)| title.found.candidate.external_id.as_str()).collect();
        assert_eq!(banner.len(), BANNER);
        let rows: Vec<&str> = page.rows.iter().flat_map(|row| numbers(&row.found)).collect();
        assert!(!rows.contains(&"16"), "what is here is not offered");
        assert!(!rows.contains(&"17"), "nor what was put aside");
        let every: Vec<&str> = banner.into_iter().chain(rows).collect();
        assert_eq!(every.iter().collect::<HashSet<_>>().len(), every.len(), "a title is offered once");
        assert_eq!(page.week.len(), THIS_WEEK);
        for (title, because) in &page.banner {
            let from = match because {
                Because::Watched(seed) | Because::Favourite(seed) => seed.tmdb_id.as_str(),
                other => panic!("each of them goes with one title: {other:?}"),
            };
            let id = &title.found.candidate.external_id;
            assert_eq!(from == "91", watched.contains(id), "the reason is the title it really goes with");
        }
    }

    #[tokio::test]
    async fn an_account_that_watched_nothing_is_offered_what_is_popular() {
        let (_held, state, viewer) = requests_on().await;
        let provider = Arc::new(StandIn::knowing(films(1..=7), vec![a_series("8", "Long", &[])]));
        let page = showcase(&state, &provider, &viewer, "en").await.expect("composed");
        assert_eq!(
            page.rows.iter().map(|row| (row.because.clone(), row.catalogue)).collect::<Vec<_>>(),
            [(Because::Popular, Catalogue::Films), (Because::Popular, Catalogue::Series)]
        );
        assert_eq!(page.banner.len(), BANNER);
        assert!(page.unfinished.is_empty() && page.face.is_none());
        assert!(page.gem.is_some(), "without a genre to look in, one of any");
    }

    #[tokio::test]
    async fn a_saga_begun_shows_the_next_film_that_is_out() {
        let (_held, state, viewer) = requests_on().await;
        let library = a_library(&state).await;
        watched_film(&state, library, &viewer, "1", Some("80"), &[]).await;
        watched_film(&state, library, &viewer, "2", Some("80"), &[]).await;
        let provider = || StandIn::knowing(films(1..=4), Vec::new());

        let page = showcase(&state, &Arc::new(provider()), &viewer, "en").await.expect("composed");
        let saga = &page.unfinished[0];
        assert_eq!((saga.name.as_str(), saga.missing.candidate.external_id.as_str()), ("Saga 80", "3"));
        assert_eq!(
            saga.steps.iter().map(|step| (step.seen, step.missing)).collect::<Vec<_>>(),
            [(true, false), (true, false), (false, true)]
        );
    }

    #[tokio::test]
    async fn a_saga_whose_next_film_is_only_announced_is_not_unfinished() {
        let (_held, state, viewer) = requests_on().await;
        let library = a_library(&state).await;
        watched_film(&state, library, &viewer, "1", Some("80"), &[]).await;
        let provider = Arc::new(StandIn::knowing(films(1..=2), Vec::new()).out("2", Stage::Coming));
        let page = showcase(&state, &provider, &viewer, "en").await.expect("composed");
        assert!(page.unfinished.is_empty());
    }

    #[tokio::test]
    async fn a_series_begun_shows_its_next_season_once_it_airs() {
        let (_held, state, viewer) = requests_on().await;
        let library = a_library(&state).await;
        let database = state.database();
        // One whose third season is missing, and one whose tenth has not
        // aired yet.
        for (id, seasons) in [("7", 1..=2), ("8", 9..=9)] {
            let series = held(&state, library, WorkKind::Series, id).await;
            for number in seasons {
                let season = database
                    .create_child_work(library, series, number, WorkKind::Season, "Season", "season")
                    .await
                    .expect("season");
                let episode = database
                    .create_child_work(library, season.id, 1, WorkKind::Episode, "Episode", "episode")
                    .await
                    .expect("episode");
                watch(&state, &viewer, episode.id).await;
            }
        }
        let provider = Arc::new(StandIn::knowing(
            films(1..=2),
            vec![
                a_series("7", "Long", &[(0, 4), (1, 8), (2, 8), (3, 8)]),
                a_series("8", "Longer", &[(9, 8), (10, 8)]),
            ],
        ));
        let page = showcase(&state, &provider, &viewer, "en").await.expect("composed");
        assert_eq!(page.unfinished.len(), 1);
        let series = &page.unfinished[0];
        assert_eq!((series.name.as_str(), series.missing_season), ("Long", Some(3)));
        assert_eq!(
            series.steps.iter().map(|step| (step.season, step.seen)).collect::<Vec<_>>(),
            [(Some(1), true), (Some(2), true), (Some(3), false)],
            "the specials are no season to go on with"
        );
    }

    #[tokio::test]
    async fn somebody_met_often_is_shown_with_what_is_not_here_of_theirs() {
        let (_held, state, viewer) = requests_on().await;
        let library = a_library(&state).await;
        for id in ["1", "2", "3"] {
            watched_film(&state, library, &viewer, id, None, &[("42", "actor"), (id, "director")]).await;
        }
        let provider = Arc::new(StandIn { only_guests: true, ..StandIn::knowing(films(1..=9), Vec::new()) });
        let page = showcase(&state, &provider, &viewer, "en").await.expect("composed");
        assert!(page.face.is_none(), "works they are only a guest in are none of theirs");

        // Asked again of another server, the answers of the first being kept.
        let (_held, state, viewer) = requests_on().await;
        let library = a_library(&state).await;
        for id in ["1", "2", "3"] {
            watched_film(&state, library, &viewer, id, None, &[("42", "actor"), (id, "director")]).await;
        }
        let provider = Arc::new(StandIn::knowing(films(1..=9), vec![a_series("20", "Theirs", &[])]));
        let page = showcase(&state, &provider, &viewer, "en").await.expect("composed");
        let face = page.face.expect("somebody met three times");
        assert_eq!((face.met.tmdb_id.as_str(), face.met.titles), ("42", 3));
        assert_eq!(
            numbers(&face.found),
            ["4", "5", "6", "7", "8", "9"],
            "somebody met playing is shown by what they play in, not what they directed"
        );
    }

    #[tokio::test]
    async fn an_account_that_may_not_ask_is_offered_nothing() {
        let (_held, state, _) = requests_on().await;
        let stranger = state
            .database()
            .create_user("other", None, &melyxar_core::user::Permissions::viewer())
            .await
            .expect("account");
        let provider = Arc::new(StandIn::knowing(films(1..=2), Vec::new()));
        assert!(showcase(&state, &provider, &stranger, "en").await.is_err());
    }
}
