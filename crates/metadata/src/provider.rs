//! What a metadata provider is, said once so nothing else has to care which
//! one is in use.
//!
//! Everything a provider gives back is plain data. Deciding what to do with it
//! belongs to the layer that assembles the server, which is what lets a test
//! swap the real provider for one that answers from memory.

use std::future::Future;

use melyxar_core::time::Millis;
use melyxar_core::work::{SeasonLength, SeriesStatus};

use crate::orders::{OfferedOrder, OrderPart};
use crate::releases::Release;

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    /// The provider could not be reached, or did not answer in time. Worth
    /// trying again later, so it is kept apart from the others.
    #[error("the provider could not be reached: {0}")]
    Unreachable(String),
    /// The provider refused the key. Trying again changes nothing until
    /// someone fixes the configuration.
    #[error("the provider refused the key")]
    Unauthorised,
    /// Too many requests. The provider says when to come back, when it can.
    #[error("the provider asked to be left alone for a while")]
    TooManyRequests { retry_after_seconds: Option<u64> },
    /// The provider answered that it holds nothing there.
    #[error("the provider holds nothing under this identifier")]
    NotFound,
    /// The provider answered something that could not be read.
    #[error("the provider answered something unexpected: {0}")]
    Unexpected(String),
}

impl ProviderError {
    /// Whether asking again later stands a chance.
    pub fn is_worth_retrying(&self) -> bool {
        matches!(self, Self::Unreachable(_) | Self::TooManyRequests { .. })
    }
}

pub type Result<T> = std::result::Result<T, ProviderError>;

/// Which of a provider's catalogues a question is about.
///
/// A provider keeps films and series apart and answers a different road for
/// each. Everything above this line is the same question asked twice, which is
/// why the rules that read an answer never learn which one it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Catalogue {
    Films,
    Series,
}

impl Catalogue {
    /// What a work of this kind is looked up in.
    ///
    /// A season and an episode are never looked up on their own: they are
    /// named by the series they hang under, which is what carries the
    /// identifier the provider answers to.
    pub fn of(kind: melyxar_core::work::WorkKind) -> Option<Self> {
        match kind {
            melyxar_core::work::WorkKind::Movie => Some(Self::Films),
            melyxar_core::work::WorkKind::Series => Some(Self::Series),
            _ => None,
        }
    }
}

/// Whose works are asked for: somebody's, a studio's, or a saga's, each by
/// what the provider calls them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose<'a> {
    Person(&'a str),
    Studio(&'a str),
    Saga(&'a str),
}

/// A list the provider keeps of its works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listing<'a> {
    /// The most popular of a catalogue.
    Popular(Catalogue),
    /// Well thought of by the few who rated them, in one genre when one is
    /// named.
    LittleKnown {
        catalogue: Catalogue,
        genre: Option<&'a str>,
    },
    /// What is looked at most this week, films and series together.
    ThisWeek,
    /// The films cinemas show, in the country that goes with the language.
    InCinemas,
}

/// A mark the provider puts on works: what they are about, where they happen,
/// the mood they are in.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Keyword {
    pub id: String,
    /// In English, whatever the language read.
    pub name: String,
}

/// What tells one work from the others, to look for some that go with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Traits {
    pub keywords: Vec<Keyword>,
    /// What the provider calls each genre, in its own numbers.
    pub genres: Vec<i64>,
    /// As the provider writes it.
    pub original_language: Option<String>,
    pub release_year: Option<i32>,
    /// What the provider puts beside it, the closest first by its own reckoning.
    pub beside: Vec<Candidate>,
}

/// The works a keyword is put on.
#[derive(Debug, Clone, PartialEq)]
pub struct Marked {
    /// How many there are, of those enough people rated: a keyword few works
    /// carry says more of them than one put everywhere.
    pub total: u32,
    /// The best known of them.
    pub best_known: Vec<Candidate>,
}

/// What somebody did on one work.
#[derive(Debug, Clone, PartialEq)]
pub struct Credited {
    pub candidate: Candidate,
    /// Their place in the billing of a film they play in, nought first.
    pub billed: Option<i32>,
    /// How many episodes of a series they play in.
    pub episodes: i32,
    /// There as themselves and playing nobody: the guest of a show, the
    /// subject of a documentary, pictures taken from elsewhere.
    pub as_themselves: bool,
    pub directed: bool,
}

/// One studio, and what the provider calls it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Studio {
    pub external_id: String,
    pub name: String,
}

/// One genre the provider sorts works into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Genre {
    pub id: String,
    pub name: String,
}

/// A work the provider thinks the name might be about.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub external_id: String,
    /// Which catalogue it came out of, so an answer found by an identifier
    /// rather than by a name still says what it is.
    pub catalogue: Catalogue,
    pub title: String,
    /// Title in its own country, which is often how a file is named.
    pub original_title: Option<String>,
    pub release_year: Option<i32>,
    pub overview: Option<String>,
    /// Path of the poster at the provider, not a full address: what the
    /// address looks like is the provider's business, not the caller's.
    pub poster_path: Option<String>,
    /// How sure the provider is, on its own scale. Only ever used to order
    /// candidates against each other, never as a threshold.
    pub popularity: f64,
    /// What people thought of it, out of ten, and how many said so.
    pub rating: f64,
    pub votes: i64,
    /// Its genres, in the provider's own numbers, and the language it was made
    /// in, as the provider writes it. Known of what a list answers only.
    pub genres: Vec<i64>,
    pub original_language: Option<String>,
}

/// What a picture is for.
///
/// The four a work wears, and the four the interface serves. Anything else a
/// provider holds is not asked for: there is nowhere to draw it, and a panel
/// offering a kind nothing shows is a panel that lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureKind {
    /// Standing, two thirds as wide as it is tall.
    Poster,
    /// Wide, drawn behind the work across a whole screen. No words on it.
    Backdrop,
    /// The work's title drawn as it draws itself.
    Logo,
    /// Wide too, with the title written on it: what a card lying on its side
    /// shows, where the title is not written under the picture.
    Thumb,
}

impl PictureKind {
    /// Every kind, in the order a panel shows them.
    pub const fn every() -> [Self; 4] {
        [Self::Poster, Self::Backdrop, Self::Thumb, Self::Logo]
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Poster => "poster",
            Self::Backdrop => "backdrop",
            Self::Logo => "logo",
            Self::Thumb => "thumb",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "poster" => Some(Self::Poster),
            "backdrop" => Some(Self::Backdrop),
            "logo" => Some(Self::Logo),
            "thumb" => Some(Self::Thumb),
            _ => None,
        }
    }
}

/// One picture a provider holds for a work, as it offers it.
///
/// Its size is what the panel that shows these is for: choosing between them
/// is choosing which one is large enough and which one looks right, and
/// neither can be judged without the other.
#[derive(Debug, Clone, PartialEq)]
pub struct OfferedPicture {
    pub kind: PictureKind,
    /// Path at the provider, not a full address, like every other picture
    /// here: what an address looks like is the provider's business.
    pub path: String,
    pub width: Option<i64>,
    pub height: Option<i64>,
    /// The language written on it, where words are written on it at all. A
    /// backdrop carries none, a title image and a thumb always do.
    pub language: Option<String>,
    pub vote_average: f64,
    pub vote_count: i64,
}

/// Everything the provider knows about one work.
///
/// One shape for a film and for a series, because a page shows the same things
/// about both and the rules that fill it never ask which it is. What a series
/// has and a film has not is its seasons, and those are asked for separately:
/// a series of nine seasons is nine more answers, and a page that only lists
/// them needs none of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    pub external_id: String,
    pub imdb_id: Option<String>,
    pub title: String,
    pub original_title: Option<String>,
    pub original_language: Option<String>,
    pub tagline: Option<String>,
    pub overview: Option<String>,
    pub release_year: Option<i32>,
    /// The day it came out, and for a series the day its last episode did,
    /// each written year, month, day.
    pub release_date: Option<String>,
    pub end_date: Option<String>,
    /// Whether a series is still made. Nothing for a film, and for a series
    /// the provider says nothing about.
    pub status: Option<SeriesStatus>,
    pub runtime: Option<Millis>,
    pub community_rating: Option<f64>,
    /// Age rating as the country writes it, and the country it came from.
    pub age_rating_label: Option<String>,
    pub genres: Vec<String>,
    pub studios: Vec<Studio>,
    pub credits: Vec<Credit>,
    pub collection: Option<Collection>,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    /// The film's title drawn as the film itself draws it, a picture rather
    /// than a line of text. A kind of its own: it is neither the poster nor
    /// the backdrop, and plenty of films have none.
    pub logo_path: Option<String>,
    /// A wide picture with the title written on it, for a card lying on its
    /// side.
    pub thumb_path: Option<String>,
    pub trailers: Vec<Trailer>,
    /// How many episodes each season of a series holds, as the provider
    /// counts them. Empty for a film, which holds none.
    pub season_lengths: Vec<SeasonLength>,
}

impl Details {
    /// The work as a search would have answered it, for an identifier asked
    /// about rather than a name. Nothing to rank it against: it is the only
    /// answer.
    pub fn as_candidate(&self, catalogue: Catalogue) -> Candidate {
        Candidate {
            external_id: self.external_id.clone(),
            catalogue,
            title: self.title.clone(),
            original_title: self.original_title.clone(),
            release_year: self.release_year,
            overview: self.overview.clone(),
            poster_path: self.poster_path.clone(),
            popularity: 0.0,
            rating: self.community_rating.unwrap_or_default(),
            votes: 0,
            genres: Vec::new(),
            original_language: None,
        }
    }
}

/// One season of a series, with the episodes under it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeasonDetails {
    /// What the provider calls this season, which is not what it calls the
    /// series: a season is a page of its own there as it is here.
    pub external_id: String,
    pub season_number: i32,
    /// The name this season goes by, when it has one that is not its number.
    pub name: Option<String>,
    pub overview: Option<String>,
    pub poster_path: Option<String>,
    /// The day its first episode went out, and its year.
    pub release_date: Option<String>,
    pub release_year: Option<i32>,
    pub episodes: Vec<EpisodeDetails>,
}

/// One episode, as the provider describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct EpisodeDetails {
    pub external_id: String,
    pub episode_number: i32,
    pub name: Option<String>,
    pub overview: Option<String>,
    /// The picture taken from the episode itself, which is what a list of
    /// episodes shows instead of a poster.
    pub still_path: Option<String>,
    pub release_year: Option<i32>,
    pub runtime: Option<Millis>,
    pub community_rating: Option<f64>,
    /// Who plays in this episode alone, the guest stars, and who directed
    /// and wrote it. The regulars are the series' own credits.
    pub credits: Vec<Credit>,
}

/// One person's part in a film.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credit {
    pub external_id: String,
    pub name: String,
    /// actor, director, writer, producer, composer.
    pub role: String,
    /// Who they played, for an actor.
    pub character: Option<String>,
    /// Position in the billing, which is the order a page shows them in.
    pub ordinal: i32,
    pub photo_path: Option<String>,
}

/// What the provider says of one person's life, for the page about them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonDetails {
    pub name: String,
    pub biography: Option<String>,
    /// Year, month and day, as the provider writes them.
    pub born_on: Option<String>,
    pub died_on: Option<String>,
    pub birthplace: Option<String>,
    pub photo_path: Option<String>,
}

/// A series of films the provider groups together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    pub external_id: String,
    pub name: String,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
}

/// A trailer hosted elsewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trailer {
    pub name: String,
    pub site: String,
    pub key: String,
    pub is_official: bool,
    pub language: Option<String>,
}

impl Trailer {
    /// Where the trailer can be watched.
    ///
    /// Playing it leaves this server, which is why the address is built only
    /// when a viewer asks for it and why a setting decides whether they may.
    pub fn watch_url(&self) -> Option<String> {
        match self.site.to_lowercase().as_str() {
            "youtube" => Some(format!("https://www.youtube.com/watch?v={}", self.key)),
            "vimeo" => Some(format!("https://vimeo.com/{}", self.key)),
            _ => None,
        }
    }
}

/// The trailers in the order a viewer would want them: the ones in their
/// language first, and an official one before a fan edit.
///
/// Without this a page would offer whichever the provider happened to list
/// first, which is often neither.
pub fn best_first(trailers: &mut [Trailer], language: &str) {
    let wanted = melyxar_core::media::normalise_language(language);
    trailers.sort_by_key(|trailer| {
        // Ascending, so false comes first.
        let speaks_the_language = trailer.language.as_deref() == Some(wanted.as_str());
        (!speaks_the_language, !trailer.is_official)
    });
}

/// Where a metadata provider is asked for what it knows.
pub trait MetadataProvider: Send + Sync {
    /// A name the provider goes by, stored alongside every field it supplied.
    fn name(&self) -> &'static str;

    /// Works whose name could be the one asked about, best first.
    fn search(
        &self,
        catalogue: Catalogue,
        title: &str,
        year: Option<i32>,
        language: &str,
    ) -> impl Future<Output = Result<Vec<Candidate>>> + Send;

    /// Everything about one work.
    fn details(
        &self,
        catalogue: Catalogue,
        external_id: &str,
        language: &str,
    ) -> impl Future<Output = Result<Details>> + Send;

    /// What the provider says of one person, in the language asked for when
    /// it has their life written in it.
    fn person(
        &self,
        external_id: &str,
        language: &str,
    ) -> impl Future<Output = Result<PersonDetails>> + Send;

    /// The works somebody or something has at the provider, films and series
    /// together: newest first for a person, most popular first for a studio,
    /// in the order they came out for a saga. Only a studio takes more than
    /// one page, the first being page one; past the last there is nothing.
    fn works_of(
        &self,
        whose: Whose<'_>,
        page: u32,
        language: &str,
    ) -> impl Future<Output = Result<Vec<Candidate>>> + Send;

    /// One season of a series, with its episodes.
    fn season(
        &self,
        series_id: &str,
        season_number: i32,
        language: &str,
    ) -> impl Future<Output = Result<SeasonDetails>> + Send;

    /// The other ways the provider cuts a series into seasons. None, for a
    /// provider that keeps only its own.
    fn orders(&self, _series_id: &str) -> impl Future<Output = Result<Vec<OfferedOrder>>> + Send {
        async { Ok(Vec::new()) }
    }

    /// The seasons of one of those orders.
    fn order(&self, _order_id: &str) -> impl Future<Output = Result<Vec<OrderPart>>> + Send {
        async { Err(ProviderError::NotFound) }
    }

    /// Everybody who came into an episode of a series without being one of
    /// its regulars, those of the most episodes first.
    fn guests_of(
        &self,
        series_id: &str,
        language: &str,
    ) -> impl Future<Output = Result<Vec<Credit>>> + Send;

    /// The address a picture the provider named can be fetched from.
    ///
    /// The provider owns the shape of its addresses, so the caller passes the
    /// path it was given back rather than assembling one.
    fn image_url(&self, path: &str) -> String;

    /// The address of a copy of a picture scaled to about this width, for a
    /// page showing pictures straight from the provider. The picture itself,
    /// for a provider that keeps no scaled copies.
    fn image_url_at(&self, path: &str, _width: u32) -> String {
        self.image_url(path)
    }

    /// Fetches a picture the provider named.
    fn fetch_image(&self, path: &str) -> impl Future<Output = Result<Vec<u8>>> + Send;

    /// Every picture the provider holds for one work.
    ///
    /// What the identification uses is the one picture of each kind the
    /// provider puts forward, chosen for it. This is the whole set, asked for
    /// only when somebody opens the panel that chooses among them by hand.
    fn pictures(
        &self,
        catalogue: Catalogue,
        external_id: &str,
        language: &str,
    ) -> impl Future<Output = Result<Vec<OfferedPicture>>> + Send;

    /// What IMDb calls one work, which ratings from elsewhere are looked up
    /// by. A series is not described with it, so it is asked for on its own.
    fn imdb_id(
        &self,
        catalogue: Catalogue,
        external_id: &str,
    ) -> impl Future<Output = Result<Option<String>>> + Send;

    /// The work an identifier from another site stands for.
    ///
    /// This is what makes a description file worth reading: an identifier can
    /// be handed straight to the provider instead of guessing from a name.
    fn by_imdb_id(
        &self,
        imdb_id: &str,
        language: &str,
    ) -> impl Future<Output = Result<Option<Candidate>>> + Send;

    /// The genres the provider sorts one catalogue's works into, named in the
    /// language asked for.
    fn genres(
        &self,
        catalogue: Catalogue,
        language: &str,
    ) -> impl Future<Output = Result<Vec<Genre>>> + Send;

    /// One of the lists the provider keeps, a page at a time, the first being
    /// page one. Past the last there is nothing.
    fn listed(
        &self,
        what: Listing<'_>,
        page: u32,
        language: &str,
    ) -> impl Future<Output = Result<Vec<Candidate>>> + Send;

    /// What tells one work from the others.
    fn traits(
        &self,
        catalogue: Catalogue,
        external_id: &str,
        language: &str,
    ) -> impl Future<Output = Result<Traits>> + Send;

    /// The works of a catalogue a keyword is put on.
    fn marked(
        &self,
        catalogue: Catalogue,
        keyword: &str,
        language: &str,
    ) -> impl Future<Output = Result<Marked>> + Send;

    /// Every work somebody is credited on, each once, with what they did.
    fn career(
        &self,
        person: &str,
        language: &str,
    ) -> impl Future<Output = Result<Vec<Credited>>> + Send;

    /// Where one work is out, in the country that goes with the language.
    fn release(
        &self,
        catalogue: Catalogue,
        external_id: &str,
        language: &str,
    ) -> impl Future<Output = Result<Release>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_failure_that_could_pass_is_worth_trying_again() {
        assert!(ProviderError::Unreachable("timed out".into()).is_worth_retrying());
        assert!(ProviderError::TooManyRequests {
            retry_after_seconds: Some(3)
        }
        .is_worth_retrying());

        assert!(
            !ProviderError::Unauthorised.is_worth_retrying(),
            "asking again with the same wrong key wastes everyone's time"
        );
        assert!(!ProviderError::Unexpected("not json".into()).is_worth_retrying());
    }

    #[test]
    fn a_trailer_gives_up_an_address_only_for_a_site_that_is_known() {
        let trailer = Trailer {
            name: "Bande annonce".into(),
            site: "YouTube".into(),
            key: "abc123".into(),
            is_official: true,
            language: Some("fre".into()),
        };
        assert_eq!(
            trailer.watch_url().as_deref(),
            Some("https://www.youtube.com/watch?v=abc123")
        );

        let elsewhere = Trailer {
            site: "SomeSite".into(),
            ..trailer
        };
        assert_eq!(
            elsewhere.watch_url(),
            None,
            "an address built from a site nobody knows is a guess"
        );
    }
}
