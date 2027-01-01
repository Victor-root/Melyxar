//! Describing the seasons and the episodes of a series already named.
//!
//! A provider describes a series one season at a time, in an order of its
//! own, and the files carry the numbers of whoever named them. What is told
//! apart here is which episode of the provider each file holds: the one of the
//! same number, or, when the files plainly follow another order the provider
//! knows of, the one that order names, and above all the one whose title the
//! file carries.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use melyxar_core::id::WorkId;
use melyxar_core::library::LibraryKind;
use melyxar_core::work::IdentificationState;
use melyxar_database::numbering::SeriesPart;
use melyxar_library::naming::{how_alike, matchable_title, LibrarySigns};
use melyxar_metadata::orders::{fits_whole, place_in, recounted, the_one_followed, without_a_gap, worth_reading, Place};
use melyxar_metadata::{Details, EpisodeDetails, MetadataProvider, OrderPart, ProviderError, SeasonDetails};

use crate::identify::to_record;
use crate::{AppState, Result};

/// The season the specials of a series are kept in.
const SPECIALS: i32 = 0;

/// How many orders are read for one series before giving up on finding the
/// one its files follow.
const ORDERS_READ: usize = 6;

/// How much longer than the others the last episode of a season runs when the
/// provider counts two as one.
const AS_LONG_AS_TWO: f64 = 1.75;

/// How alike a title has to be to the one an episode was given by its number
/// for the two to be one title written by two hands.
const THE_SAME_TITLE: f64 = 0.5;

/// How many episodes a line of the log names before it only counts them.
const EPISODES_NAMED: usize = 40;

/// Which parts of a series are written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wanted {
    /// Every one, the series having just been named.
    Everything,
    /// The ones nobody has described, and those described as another episode
    /// than the one their number turns out to be.
    WhatIsMissing,
}

/// A series as the provider knows it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NamedSeries<'a> {
    pub id: WorkId,
    pub title: &'a str,
    /// What the provider calls it.
    pub external_id: &'a str,
    /// What its library holds, which decides how its files are read.
    pub kind: LibraryKind,
}

/// What the provider answered about one of its seasons.
enum Season {
    Described(SeasonDetails),
    NotThere,
    /// It did not answer, which says nothing of the season.
    Unread,
}

/// The seasons of the provider read so far, each asked for once.
struct Seasons<'a, P> {
    provider: &'a P,
    series: &'a str,
    language: &'a str,
    read: HashMap<i32, Season>,
}

impl<P: MetadataProvider> Seasons<'_, P> {
    async fn read(&mut self, number: i32) {
        if self.read.contains_key(&number) {
            return;
        }
        let season = match self.provider.season(self.series, number, self.language).await {
            Ok(described) => Season::Described(described),
            Err(ProviderError::NotFound) => Season::NotThere,
            Err(error) => {
                // One season nobody could describe leaves the rest alone: the
                // series already has its name, and a run that stops here would
                // have to start over from the top.
                tracing::warn!(reason = %error, season = number, "a season went undescribed");
                Season::Unread
            }
        };
        self.read.insert(number, season);
    }

    fn season(&self, number: i32) -> Option<&SeasonDetails> {
        match self.read.get(&number)? {
            Season::Described(season) => Some(season),
            Season::NotThere | Season::Unread => None,
        }
    }

    fn episode(&self, (season, number): Place) -> Option<&EpisodeDetails> {
        self.season(season)?.episodes.iter().find(|episode| episode.episode_number == number)
    }

    /// Every episode read so far, with the words of its title.
    fn titles(&self) -> Vec<(Place, Vec<String>)> {
        self.read
            .values()
            .filter_map(|season| match season {
                Season::Described(season) => Some(season),
                Season::NotThere | Season::Unread => None,
            })
            .flat_map(|season| {
                season.episodes.iter().filter_map(|episode| {
                    let words = matchable_title(episode.name.as_deref()?);
                    Some(((season.season_number, episode.episode_number), words))
                })
            })
            .collect()
    }

    /// The last episode of a season the provider counts once where the files
    /// count two: the one before `held`, running as long as two of the others.
    ///
    /// Only one of a year gone by: a season still coming out may simply have
    /// an episode more than the provider has heard of.
    fn told_in_one_with(&self, held: Place) -> Option<Place> {
        let before = (held.0, held.1 - 1);
        let last = self.episode(before)?;
        let others = &self.season(held.0)?.episodes;
        let mut lengths: Vec<i64> = others
            .iter()
            .filter(|other| other.episode_number != last.episode_number)
            .filter_map(|other| Some(other.runtime?.get()))
            .collect();
        lengths.sort_unstable();
        let usual = *lengths.get(lengths.len() / 2)?;
        let is_the_last = others.iter().all(|other| other.episode_number <= before.1);
        let is_long = last.runtime?.get() as f64 >= usual as f64 * AS_LONG_AS_TWO;
        let is_over = last.release_year? < melyxar_core::time::current_year();
        (is_the_last && is_long && is_over).then_some(before)
    }

    /// Every season of the provider counted from one, or nothing when one of
    /// them cannot be.
    async fn all_counted_from_one(&mut self) -> Option<Vec<OrderPart>> {
        let mut last = 0;
        loop {
            self.read(last + 1).await;
            if self.season(last + 1).is_none_or(|season| season.episodes.is_empty()) {
                break;
            }
            last += 1;
        }
        let mut counted = self.counted_from_one();
        counted.retain(|part| part.number <= last);
        counted.sort_by_key(|part| part.number);
        (!self.one_went_unread() && i32::try_from(counted.len()) == Ok(last)).then_some(counted)
    }

    fn one_went_unread(&self) -> bool {
        self.read.values().any(|season| matches!(season, Season::Unread))
    }

    /// The provider's own seasons counted from one, where it numbers the
    /// episodes of a later one on from the season before.
    fn counted_from_one(&self) -> Vec<OrderPart> {
        self.read
            .values()
            .filter_map(|season| match season {
                Season::Described(season) if season.season_number != SPECIALS => Some(season),
                _ => None,
            })
            .filter_map(|season| {
                let mut numbers: Vec<i32> = season.episodes.iter().map(|episode| episode.episode_number).collect();
                numbers.sort_unstable();
                let first = *numbers.first()?;
                // A number missing in the middle would shift every one after.
                let without_a_hole = numbers.iter().copied().eq(first..first + numbers.len() as i32);
                without_a_hole.then(|| OrderPart {
                    external_id: season.external_id.clone(),
                    number: season.season_number,
                    places: numbers.into_iter().map(|number| (season.season_number, number)).collect(),
                })
            })
            .collect()
    }
}

/// The orders the files of a series follow, where that is not the provider's
/// own.
#[derive(Default)]
struct Followed {
    seasons: Option<Vec<OrderPart>>,
    specials: Option<Vec<OrderPart>>,
    /// The provider could not be asked, so nothing can be said of an episode
    /// nothing was found for.
    unsure: bool,
}

impl Followed {
    fn of(&self, season: i32) -> Option<&Vec<OrderPart>> {
        match season {
            SPECIALS => self.specials.as_ref(),
            _ => self.seasons.as_ref(),
        }
    }
}

/// Describes the seasons a series holds, and the episodes under them, and says
/// how many were written down.
///
/// Only the seasons that are really here: a provider knows about nine and the
/// disk holds two, and asking about the seven nobody can watch is seven
/// requests for nothing. One request per season covers every episode of it.
///
/// A season keeps the name drawn from its number rather than the one the
/// provider gives it. That name is almost always the number written out, in
/// whichever language was asked for, and a page that draws the number itself
/// would then show it twice. What a season really gains here is its synopsis
/// and its picture.
pub(crate) async fn describe_parts<P>(
    state: &AppState,
    provider: &Arc<P>,
    series: NamedSeries<'_>,
    language: &str,
    wanted: Wanted,
) -> Result<usize>
where
    P: MetadataProvider + 'static,
{
    let parts = state.database().parts_of_series(series.id, provider.name()).await?;
    let mut seasons = Seasons {
        provider: provider.as_ref(),
        series: series.external_id,
        language,
        read: HashMap::new(),
    };
    for part in &parts {
        seasons.read(part.season).await;
    }

    let followed = orders_followed(&mut seasons, series, &parts).await;
    // Where each part is kept by the provider, whose seasons have to be read
    // before any of it can be written down.
    let counted = seasons.counted_from_one();
    let mut places: Vec<Option<Place>> =
        parts.iter().map(|part| place_of(part, &seasons, &followed, &counted)).collect();
    for (season, _) in places.iter().flatten() {
        seasons.read(*season).await;
    }
    let titles: Vec<Option<Vec<String>>> = parts.iter().map(|part| title_on_disk(part, series.kind)).collect();
    // An episode shown between two seasons is numbered after one of them on
    // the disk, and kept among the specials by the provider.
    if places.iter().zip(&titles).any(|(place, title)| {
        title.is_some() && place.is_none_or(|place| seasons.episode(place).is_none())
    }) {
        seasons.read(SPECIALS).await;
    }
    let known = seasons.titles();
    for (place, title) in places.iter_mut().zip(&titles) {
        if let Some(titled) = title.as_ref().and_then(|title| place_by_title(title, *place, &known)) {
            *place = Some(titled);
        }
    }
    for part in &parts {
        if let Some((season, _)) = followed.of(part.season).and_then(|order| place_in(order, (part.season, 1))) {
            seasons.read(season).await;
        }
    }

    let mut written = 0;
    // A provider illustrates the parts of a series unevenly, and a long run it
    // never illustrated at all is one line per episode. Counted here and said
    // once, which is what somebody wondering why a season page is grey needs.
    let mut without_a_picture = 0;
    let mut unknown = Vec::new();
    for (part, place) in parts.iter().zip(places) {
        let found = match part.episode {
            None => season_as_details(part, &parts, &seasons, &followed),
            Some(_) => place.and_then(|place| seasons.episode(place)).map(|found| episode_as_details(part, found)),
        };
        let nameless = part.identification.may_be_looked_up_again();
        let Some(found) = found else {
            if nameless && !followed.unsure && !seasons.one_went_unread() {
                unknown.push(part);
            }
            continue;
        };
        let stands = part.identification == IdentificationState::Manual
            || !nameless && part.external_id.as_deref() == Some(found.external_id.as_str());
        if wanted == Wanted::WhatIsMissing && stands {
            continue;
        }
        written += 1;
        without_a_picture += usize::from(found.poster_path.is_none());
        write_down(state, provider, part.id, &found, language).await?;
    }

    for part in &unknown {
        if part.identification == IdentificationState::Pending {
            state.database().mark_work_unidentified(part.id).await?;
        }
    }
    if !unknown.is_empty() {
        tracing::info!(
            series = series.title,
            external_id = series.external_id,
            count = unknown.len(),
            parts = %said(&unknown),
            "the provider knows nothing of these parts of the series, under the numbers their files carry"
        );
    }
    if without_a_picture > 0 {
        tracing::info!(
            series = series.title,
            without_a_picture,
            parts = written,
            "the provider had no picture for some parts of this series"
        );
    }
    Ok(written)
}

/// Finds the orders the files follow, asking about them only when the
/// provider's own leaves some of the files without an episode.
async fn orders_followed<P: MetadataProvider>(
    seasons: &mut Seasons<'_, P>,
    series: NamedSeries<'_>,
    parts: &[SeriesPart],
) -> Followed {
    // An episode numbered across the series was placed by the provider's own
    // count, and says nothing of any other.
    let (specials, held): (Vec<Place>, Vec<Place>) = parts
        .iter()
        .filter(|part| !part.numbered_across)
        .filter_map(|part| Some((part.season, part.episode?)))
        .partition(|place| place.0 == SPECIALS);
    let strangers = |held: &[Place]| held.iter().filter(|place| seasons.episode(**place).is_none()).count();
    let (unknown, unknown_specials) = (strangers(&held), strangers(&specials));
    if unknown + unknown_specials == 0 || seasons.one_went_unread() {
        return Followed::default();
    }

    let mut read = Vec::new();
    let offered = match seasons.provider.orders(seasons.series).await {
        Ok(offered) => offered,
        Err(error) => {
            tracing::warn!(series = series.title, reason = %error, "the other orders of a series could not be read");
            return Followed { unsure: true, ..Followed::default() };
        }
    };
    for order in worth_reading(offered).into_iter().take(ORDERS_READ) {
        match seasons.provider.order(&order.external_id).await {
            Ok(parts) => read.push((order, parts)),
            Err(error) => {
                tracing::warn!(series = series.title, order = order.name, reason = %error, "an order of a series could not be read");
                return Followed { unsure: true, ..Followed::default() };
            }
        }
    }

    let mut followed = Followed::default();
    if let Some((order, cut)) = the_one_followed(read.clone(), &held, unknown) {
        tracing::info!(
            series = series.title,
            order = order.name,
            "the files of a series are numbered in another order than the provider's own, which it knows of"
        );
        // The specials go with the rest when that order has some.
        followed.specials = cut.iter().any(|part| part.number == SPECIALS).then(|| cut.clone());
        followed.seasons = Some(cut);
    } else if unknown > 0 {
        let counted = seasons.counted_from_one();
        followed.seasons = match fits_whole(&counted, &held) {
            true => Some(counted),
            false if without_a_gap(&held) => {
                seasons.all_counted_from_one().await.and_then(|parts| recounted(&parts, &held))
            }
            false => None,
        };
    }
    if followed.specials.is_none() {
        followed.specials = the_one_followed(read, &specials, unknown_specials).map(|(_, cut)| cut);
    }
    followed
}

/// Where the provider's own order keeps an episode of the disk.
fn place_of<P: MetadataProvider>(
    part: &SeriesPart,
    seasons: &Seasons<'_, P>,
    followed: &Followed,
    counted: &[OrderPart],
) -> Option<Place> {
    let held = (part.season, part.episode?);
    if part.numbered_across {
        // Placed by how many episodes each season counts, so counted from one
        // whatever the provider calls the first of them.
        return place_in(counted, held).or(Some(held));
    }
    match followed.of(part.season) {
        Some(order) => place_in(order, held),
        None => seasons.episode(held).map(|_| held).or_else(|| seasons.told_in_one_with(held)),
    }
}

/// The words of the title the file of an episode carries after its number,
/// for a file holding that episode alone.
fn title_on_disk(part: &SeriesPart, kind: LibraryKind) -> Option<Vec<String>> {
    let path = part.relative_path.as_deref()?;
    let year = melyxar_core::time::current_year();
    let read = melyxar_library::episode::read_path(path, kind, year, &LibrarySigns::default())?.episode;
    if read.holds_several() {
        return None;
    }
    let words = matchable_title(&read.title?);
    // `Episode 12` is the number over again.
    let says_something = words.first().is_some_and(|word| !matches!(word.as_str(), "episode" | "episodes"))
        && words.iter().any(|word| word.chars().any(char::is_alphabetic));
    says_something.then_some(words)
}

/// The one episode of the provider that carries the title of a file, when it
/// is not the one its number gave.
///
/// The number is what two catalogues disagree about, and the title is what
/// whoever named the file was looking at.
fn place_by_title(title: &[String], numbered: Option<Place>, known: &[(Place, Vec<String>)]) -> Option<Place> {
    let by_number = known.iter().find(|(place, _)| Some(*place) == numbered);
    if by_number.is_some_and(|(_, words)| how_alike(words, title) >= THE_SAME_TITLE) {
        return None;
    }
    let mut carrying = known.iter().filter(|(_, words)| how_alike(words, title) >= 1.0);
    // Two of the same name settle nothing.
    carrying.next().filter(|_| carrying.next().is_none()).map(|(place, _)| *place)
}

/// What is written of a season: what the provider says of its own, or, for one
/// it keeps inside another, the day it began and the picture of that other.
fn season_as_details<P: MetadataProvider>(
    part: &SeriesPart,
    parts: &[SeriesPart],
    seasons: &Seasons<'_, P>,
    followed: &Followed,
) -> Option<Details> {
    let numbered_inside = parts
        .iter()
        .any(|other| other.season == part.season && other.episode.is_some() && !other.numbered_across);
    let cut = followed.of(part.season).filter(|_| numbered_inside);
    let (season, entry) = match cut {
        None => (seasons.season(part.season)?, None),
        Some(order) => {
            let cut = order.iter().find(|cut| cut.number == part.season)?;
            let season = seasons.season(cut.places.first()?.0)?;
            let kept: HashSet<Place> =
                season.episodes.iter().map(|episode| (season.season_number, episode.episode_number)).collect();
            let is_the_same = cut.places.iter().copied().collect::<HashSet<_>>() == kept;
            (season, (!is_the_same).then_some(cut))
        }
    };
    let Some(cut) = entry else {
        return Some(Details {
            release_date: season.release_date.clone(),
            ..as_details(
                season.external_id.clone(),
                part.title.clone(),
                season.overview.clone(),
                season.poster_path.clone(),
                season.release_year,
            )
        });
    };
    let began = cut.places.first().and_then(|place| seasons.episode(*place)).and_then(|episode| episode.release_year);
    Some(as_details(cut.external_id.clone(), part.title.clone(), None, season.poster_path.clone(), began))
}

fn episode_as_details(part: &SeriesPart, found: &EpisodeDetails) -> Details {
    Details {
        // Its guest stars and who made it. The regulars stay the series' own,
        // read from there by the episode's page.
        credits: found.credits.clone(),
        runtime: found.runtime,
        community_rating: found.community_rating,
        ..as_details(
            found.external_id.clone(),
            // The name the provider gives, and failing that whatever the file
            // said, which is better than nothing at all.
            found.name.clone().unwrap_or_else(|| part.title.clone()),
            found.overview.clone(),
            // What an episode is shown by is the picture taken from the
            // episode itself, which is where its poster would be.
            found.still_path.clone(),
            found.release_year,
        )
    }
}

/// One season or one episode in the shape everything else is described in.
///
/// Written as a set of details rather than as something of its own, so it goes
/// through the very same writing a film goes through: the same fields, the
/// same locked fields left alone, the same pictures prepared in the same
/// sizes. A second way of writing a work down is a second place to fix
/// anything that turns out to be wrong with the first.
fn as_details(
    external_id: String,
    title: String,
    overview: Option<String>,
    poster_path: Option<String>,
    release_year: Option<i32>,
) -> Details {
    Details {
        external_id,
        imdb_id: None,
        title,
        original_title: None,
        original_language: None,
        tagline: None,
        overview,
        release_year,
        release_date: None,
        end_date: None,
        status: None,
        runtime: None,
        community_rating: None,
        age_rating_label: None,
        genres: Vec::new(),
        studios: Vec::new(),
        credits: Vec::new(),
        collection: None,
        poster_path,
        backdrop_path: None,
        logo_path: None,
        thumb_path: None,
        trailers: Vec::new(),
        season_lengths: Vec::new(),
    }
}

/// Writes one described season or episode down and prepares its picture,
/// and the faces of an episode's guest stars.
async fn write_down<P>(
    state: &AppState,
    provider: &Arc<P>,
    work_id: WorkId,
    details: &Details,
    language: &str,
) -> Result<()>
where
    P: MetadataProvider + 'static,
{
    let people = state
        .database()
        .apply_identification(work_id, &to_record(details, provider.name(), language), false)
        .await?;
    crate::images::store_provider_poster(state, provider.as_ref(), work_id, details).await;
    crate::images::store_person_photos(state, provider, &people).await;
    Ok(())
}

/// Parts of a series as their files are usually named, the first of them
/// when there are many.
fn said(parts: &[&SeriesPart]) -> String {
    let mut named: Vec<String> = parts
        .iter()
        .take(EPISODES_NAMED)
        .map(|part| match part.episode {
            Some(episode) => format!("S{:02}E{episode:02}", part.season),
            None => format!("S{:02}", part.season),
        })
        .collect();
    if parts.len() > EPISODES_NAMED {
        named.push("...".to_string());
    }
    named.join(" ")
}
