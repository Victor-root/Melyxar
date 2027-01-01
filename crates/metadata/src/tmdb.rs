//! The film database provider.
//!
//! One client is built and kept, so the connection to the provider stays open
//! instead of being made again for every film. Every request carries a
//! deadline: a provider that stops answering must slow a scan down, never stop
//! it.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use melyxar_core::time::Millis;
use melyxar_core::work::{SeasonLength, SeriesStatus};
use serde::Deserialize;

use crate::orders::{OfferedOrder, OrderPart};
use crate::provider::{
    Candidate, Catalogue, Collection, Credit, Credited, Details, EpisodeDetails, Genre, Keyword, Listing, Marked,
    MetadataProvider, OfferedPicture, PersonDetails, PictureKind, ProviderError, Result, SeasonDetails, Studio,
    Trailer, Traits, Whose,
};
use crate::releases::{release_from, RawWhereOut, Release};

const BASE_URL: &str = "https://api.themoviedb.org/3";

/// Where the provider keeps its pictures.
///
/// Fetched at their full size and shrunk here, so the sizes the interface
/// serves are ours to choose and do not change under us.
const IMAGE_BASE_URL: &str = "https://image.tmdb.org/t/p/original";

/// Where the provider keeps scaled copies of each picture, by width, for a
/// page that shows them straight from the provider.
const SCALED_IMAGE_BASE_URL: &str = "https://image.tmdb.org/t/p";

/// How long fetching one picture may take.
///
/// Longer than a question, since a backdrop is a few hundred kilobytes, but
/// still bounded: a picture that will not come is a picture for another day.
const IMAGE_TIMEOUT: Duration = Duration::from_secs(30);

/// Refuses a picture beyond any plausible size before reading it all.
const LARGEST_IMAGE: u64 = 16 * 1024 * 1024;

/// How long a single request may take.
///
/// Short on purpose. A film that takes ten seconds to identify is a film that
/// will not be identified today, and the job comes back to it later.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Which picture files the pictures asked for are worth reading.
///
/// The provider offers some title images as drawings rather than pixels, and
/// reading those needs a piece the media tool is not always built with. A
/// title image that shows up on one machine and not another is worse than none
/// at all, so only what any build reads is considered.
const READABLE_PICTURES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

pub struct TmdbProvider {
    client: reqwest::Client,
    api_key: String,
    base_url: String,
    image_base_url: String,
    /// Absent once the pictures are pointed elsewhere, which keeps no scaled
    /// copies.
    scaled_image_base_url: Option<String>,
}

impl TmdbProvider {
    /// Builds the provider. Fails only if no client can be built at all, which
    /// means the machine has no usable network stack.
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent(concat!("Melyxar/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| ProviderError::Unreachable(error.to_string()))?;

        Ok(Self {
            client,
            api_key: api_key.into(),
            base_url: BASE_URL.to_string(),
            image_base_url: IMAGE_BASE_URL.to_string(),
            scaled_image_base_url: Some(SCALED_IMAGE_BASE_URL.to_string()),
        })
    }

    /// Points the provider somewhere else, which is what lets a test answer in
    /// place of the real thing.
    pub fn with_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// Points the pictures somewhere else, for the same reason, their scaled
    /// copies with them.
    pub fn with_image_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.image_base_url = base_url.into();
        self.scaled_image_base_url = None;
        self
    }

    async fn get<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T> {
        let url = format!("{}{path}", self.base_url);
        let mut request = self.client.get(&url).query(&[("api_key", &self.api_key)]);
        for (name, value) in query {
            request = request.query(&[(name, value)]);
        }

        let response = request.send().await.map_err(|error| {
            // The address never reaches the log: it carries the key.
            ProviderError::Unreachable(short_reason(&error))
        })?;

        match response.status().as_u16() {
            200 => response
                .json::<T>()
                .await
                .map_err(|error| ProviderError::Unexpected(short_reason(&error))),
            401 | 403 => Err(ProviderError::Unauthorised),
            429 => Err(ProviderError::TooManyRequests {
                retry_after_seconds: response
                    .headers()
                    .get("retry-after")
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse().ok()),
            }),
            404 => Err(ProviderError::NotFound),
            status if (500..600).contains(&status) => Err(ProviderError::Unreachable(format!(
                "the provider answered {status}"
            ))),
            status => Err(ProviderError::Unexpected(format!(
                "the provider answered {status}"
            ))),
        }
    }
}

/// An identifier of this provider, a number, as it goes in the address the
/// key is sent to. Anything else, a path or a question a request slipped in,
/// would send the key elsewhere on the provider: it is answered as a title
/// the provider does not know, without asking.
fn a_number(id: &str) -> Result<&str> {
    match !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()) {
        true => Ok(id),
        false => Err(ProviderError::NotFound),
    }
}

/// The same, for the other catalogue's identifiers: "tt" and a number.
fn an_imdb_number(id: &str) -> Result<&str> {
    id.strip_prefix("tt").map(a_number).transpose()?.map(|_| id).ok_or(ProviderError::NotFound)
}

/// The word this provider puts in an address for one of its catalogues, and
/// the word it names a release date by.
///
/// The two catalogues answer the same shapes under different words, which is
/// why one reader serves both and only these differ.
const fn road_of(catalogue: Catalogue) -> &'static str {
    match catalogue {
        Catalogue::Films => "movie",
        Catalogue::Series => "tv",
    }
}

/// What comes back alongside a work, so one work costs one request rather than
/// five. The two catalogues name their age ratings differently and agree on
/// everything else.
const fn extras_of(catalogue: Catalogue) -> &'static str {
    match catalogue {
        Catalogue::Films => "credits,release_dates,videos,images",
        Catalogue::Series => "credits,content_ratings,videos,images,external_ids",
    }
}

impl MetadataProvider for TmdbProvider {
    fn name(&self) -> &'static str {
        "tmdb"
    }

    async fn search(
        &self,
        catalogue: Catalogue,
        title: &str,
        year: Option<i32>,
        language: &str,
    ) -> Result<Vec<Candidate>> {
        let mut query = vec![
            ("query", title.to_string()),
            ("language", language.to_string()),
            // Works nobody asked for have no business turning up in a search
            // made from a file name.
            ("include_adult", "false".to_string()),
        ];
        if let Some(year) = year {
            // The two catalogues narrow by year under different words, and the
            // wrong one is ignored rather than refused: a search that silently
            // stops narrowing is a search that answers the wrong film.
            query.push(match catalogue {
                Catalogue::Films => ("year", year.to_string()),
                Catalogue::Series => ("first_air_date_year", year.to_string()),
            });
        }

        let found: SearchResponse = self
            .get(&format!("/search/{}", road_of(catalogue)), &query)
            .await?;
        Ok(found
            .results
            .into_iter()
            .map(|raw| candidate_from(raw, catalogue))
            .collect())
    }

    async fn details(
        &self,
        catalogue: Catalogue,
        external_id: &str,
        language: &str,
    ) -> Result<Details> {
        let raw: DetailsResponse = self
            .get(
                &format!("/{}/{}", road_of(catalogue), a_number(external_id)?),
                &[
                    ("language", language.to_string()),
                    ("append_to_response", extras_of(catalogue).to_string()),
                    ("include_image_language", image_languages(language)),
                    ("include_video_language", video_languages(language)),
                ],
            )
            .await?;
        Ok(details_from(raw, language))
    }

    async fn person(&self, external_id: &str, language: &str) -> Result<PersonDetails> {
        let raw: RawPerson = self
            .get(
                &format!("/person/{}", a_number(external_id)?),
                &[
                    ("language", language.to_string()),
                    // Every language the life is written in, in the same
                    // answer: plenty of people have theirs only in English,
                    // and a second request for it would cost a round trip on
                    // the one page that waits for this.
                    ("append_to_response", "translations".to_string()),
                ],
            )
            .await?;
        Ok(person_from(raw))
    }

    async fn works_of(
        &self,
        whose: Whose<'_>,
        page: u32,
        language: &str,
    ) -> Result<Vec<Candidate>> {
        let language_asked = [("language", language.to_string())];
        match whose {
            Whose::Studio(id) => {
                let (films, series) = tokio::join!(
                    self.works_of_studio(Catalogue::Films, id, page, language),
                    self.works_of_studio(Catalogue::Series, id, page, language),
                );
                let mut works = films?;
                works.extend(series?);
                works.sort_by(|one, other| other.popularity.total_cmp(&one.popularity));
                Ok(works)
            }
            Whose::Person(_) | Whose::Saga(_) if page > 1 => Ok(Vec::new()),
            Whose::Person(id) => {
                let raw: RawWorksOfSomebody = self
                    .get(&format!("/person/{}/combined_credits", a_number(id)?), &language_asked)
                    .await?;
                Ok(works_of_somebody(raw))
            }
            Whose::Saga(id) => {
                let raw: RawSaga = self
                    .get(&format!("/collection/{}", a_number(id)?), &language_asked)
                    .await?;
                let mut films: Vec<Candidate> = raw
                    .parts
                    .into_iter()
                    .map(|part| candidate_from(part, Catalogue::Films))
                    .collect();
                // One not out yet carries no year, and comes last.
                films.sort_by_key(|film| (film.release_year.is_none(), film.release_year));
                Ok(films)
            }
        }
    }

    async fn guests_of(&self, series_id: &str, language: &str) -> Result<Vec<Credit>> {
        let raw: RawEverybodyOfSeries = self
            .get(
                &format!("/tv/{}", a_number(series_id)?),
                &[
                    ("language", language.to_string()),
                    ("append_to_response", "credits,aggregate_credits".to_string()),
                ],
            )
            .await?;
        Ok(guests_from(raw))
    }

    async fn season(
        &self,
        series_id: &str,
        season_number: i32,
        language: &str,
    ) -> Result<SeasonDetails> {
        let raw: RawSeason = self
            .get(
                &format!("/tv/{}/season/{season_number}", a_number(series_id)?),
                &[("language", language.to_string())],
            )
            .await?;
        Ok(season_from(raw, season_number))
    }

    async fn orders(&self, series_id: &str) -> Result<Vec<OfferedOrder>> {
        let raw: RawOrders = self.get(&format!("/tv/{}/episode_groups", a_number(series_id)?), &[]).await?;
        Ok(raw
            .results
            .into_iter()
            .map(|order| OfferedOrder { external_id: order.id, name: order.name })
            .collect())
    }

    async fn order(&self, order_id: &str) -> Result<Vec<OrderPart>> {
        // Written in hexadecimal, and nothing else goes in the address the
        // key is sent to.
        if order_id.is_empty() || !order_id.chars().all(|letter| letter.is_ascii_hexdigit()) {
            return Err(ProviderError::NotFound);
        }
        let raw: RawOrder = self.get(&format!("/tv/episode_group/{order_id}"), &[]).await?;
        Ok(raw.groups.into_iter().map(order_part_from).collect())
    }

    fn image_url(&self, path: &str) -> String {
        format!("{}{}", self.image_base_url, path)
    }

    fn image_url_at(&self, path: &str, width: u32) -> String {
        match &self.scaled_image_base_url {
            Some(base) => format!("{base}/w{width}{path}"),
            None => self.image_url(path),
        }
    }

    async fn fetch_image(&self, path: &str) -> Result<Vec<u8>> {
        let response = self
            .client
            .get(self.image_url(path))
            .timeout(IMAGE_TIMEOUT)
            .send()
            .await
            .map_err(|error| ProviderError::Unreachable(short_reason(&error)))?;

        match response.status().as_u16() {
            200 => {}
            401 | 403 => return Err(ProviderError::Unauthorised),
            429 => {
                return Err(ProviderError::TooManyRequests {
                    retry_after_seconds: None,
                })
            }
            status if (500..600).contains(&status) => {
                return Err(ProviderError::Unreachable(format!(
                    "the provider answered {status}"
                )))
            }
            status => {
                return Err(ProviderError::Unexpected(format!(
                    "the provider answered {status}"
                )))
            }
        }

        // A picture announcing an absurd size is refused before a single byte
        // of it is kept, rather than after the disk has filled up.
        if response
            .content_length()
            .is_some_and(|size| size > LARGEST_IMAGE)
        {
            return Err(ProviderError::Unexpected(
                "the picture is larger than any picture has business being".to_string(),
            ));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|error| ProviderError::Unreachable(short_reason(&error)))?;
        if bytes.len() as u64 > LARGEST_IMAGE {
            return Err(ProviderError::Unexpected(
                "the picture is larger than any picture has business being".to_string(),
            ));
        }
        Ok(bytes.to_vec())
    }

    async fn pictures(
        &self,
        catalogue: Catalogue,
        external_id: &str,
        language: &str,
    ) -> Result<Vec<OfferedPicture>> {
        let held: RawImages = self
            .get(
                &format!("/{}/{}/images", road_of(catalogue), a_number(external_id)?),
                &[("include_image_language", image_languages(language))],
            )
            .await?;

        let mut offered = Vec::new();
        // The provider keeps both wide kinds in one list, and tells them apart
        // only by whether words are written on them.
        let (thumbs, backdrops) = held.backdrops.into_iter().partition(carries_words);
        for (kind, set) in [
            (PictureKind::Poster, held.posters),
            (PictureKind::Backdrop, backdrops),
            (PictureKind::Logo, held.logos),
            (PictureKind::Thumb, thumbs),
        ] {
            for picture in set {
                let Some(path) = picture.file_path.filter(|path| is_readable_picture(path)) else {
                    continue;
                };
                offered.push(OfferedPicture {
                    kind,
                    path,
                    width: picture.width,
                    height: picture.height,
                    language: picture.iso_639_1.filter(|tongue| !tongue.is_empty()),
                    vote_average: picture.vote_average,
                    vote_count: picture.vote_count,
                });
            }
        }
        Ok(offered)
    }

    async fn imdb_id(&self, catalogue: Catalogue, external_id: &str) -> Result<Option<String>> {
        let ids: RawExternalIds = self
            .get(
                &format!("/{}/{}/external_ids", road_of(catalogue), a_number(external_id)?),
                &[],
            )
            .await?;
        Ok(ids.imdb_id())
    }

    async fn by_imdb_id(&self, imdb_id: &str, language: &str) -> Result<Option<Candidate>> {
        let found: FindResponse = self
            .get(
                &format!("/find/{}", an_imdb_number(imdb_id)?),
                &[
                    ("external_source", "imdb_id".to_string()),
                    ("language", language.to_string()),
                ],
            )
            .await?;
        // One answer carries both catalogues, and the identifier says which it
        // belongs to by which list it turns up in.
        Ok(found
            .movie_results
            .into_iter()
            .next()
            .map(|raw| candidate_from(raw, Catalogue::Films))
            .or_else(|| {
                found
                    .tv_results
                    .into_iter()
                    .next()
                    .map(|raw| candidate_from(raw, Catalogue::Series))
            }))
    }

    async fn genres(&self, catalogue: Catalogue, language: &str) -> Result<Vec<Genre>> {
        let listed: GenreList = self
            .get(
                &format!("/genre/{}/list", road_of(catalogue)),
                &[("language", language.to_string())],
            )
            .await?;
        Ok(genres_from(listed))
    }

    async fn listed(&self, what: Listing<'_>, page: u32, language: &str) -> Result<Vec<Candidate>> {
        let mut query = vec![("language", language.to_string()), ("page", page.to_string())];
        let (road, catalogue) = match what {
            Listing::Popular(catalogue) => {
                query.extend([
                    ("sort_by", "popularity.desc".to_string()),
                    ("include_adult", "false".to_string()),
                    // A work few people rated is popular only by accident.
                    ("vote_count.gte", MOST_OBSCURE_VOTES.to_string()),
                ]);
                (format!("/discover/{}", road_of(catalogue)), Some(catalogue))
            }
            Listing::LittleKnown { catalogue, genre } => {
                query.extend([
                    ("sort_by", "vote_average.desc".to_string()),
                    ("include_adult", "false".to_string()),
                    ("vote_average.gte", LITTLE_KNOWN_RATING.to_string()),
                    ("vote_count.gte", LITTLE_KNOWN_VOTES.start().to_string()),
                    ("vote_count.lte", LITTLE_KNOWN_VOTES.end().to_string()),
                    ("without_genres", NOT_A_STORY.to_string()),
                ]);
                query.extend(genre.map(|genre| ("with_genres", genre.to_string())));
                (format!("/discover/{}", road_of(catalogue)), Some(catalogue))
            }
            Listing::ThisWeek => ("/trending/all/week".to_string(), None),
            Listing::InCinemas => {
                query.push(("region", country_for_language(language).to_string()));
                ("/movie/now_playing".to_string(), Some(Catalogue::Films))
            }
        };
        let found: MixedResponse = self.get(&road, &query).await?;
        Ok(works_listed(found, catalogue))
    }

    async fn traits(&self, catalogue: Catalogue, external_id: &str, language: &str) -> Result<Traits> {
        let raw: RawTraits = self
            .get(
                &format!("/{}/{}", road_of(catalogue), a_number(external_id)?),
                &[
                    ("language", language.to_string()),
                    ("append_to_response", "keywords,recommendations".to_string()),
                ],
            )
            .await?;
        Ok(traits_from(raw, catalogue))
    }

    async fn marked(&self, catalogue: Catalogue, keyword: &str, language: &str) -> Result<Marked> {
        let found: MixedResponse = self
            .get(
                &format!("/discover/{}", road_of(catalogue)),
                &[
                    ("language", language.to_string()),
                    ("with_keywords", a_number(keyword)?.to_string()),
                    ("sort_by", "vote_count.desc".to_string()),
                    ("vote_count.gte", RATED_BY_ENOUGH.to_string()),
                    ("include_adult", "false".to_string()),
                ],
            )
            .await?;
        Ok(Marked {
            total: found.total_results,
            best_known: works_listed(found, Some(catalogue)),
        })
    }

    async fn career(&self, person: &str, language: &str) -> Result<Vec<Credited>> {
        let raw: RawWorksOfSomebody = self
            .get(
                &format!("/person/{}/combined_credits", a_number(person)?),
                &[("language", language.to_string())],
            )
            .await?;
        Ok(career_from(raw))
    }

    async fn release(&self, catalogue: Catalogue, external_id: &str, language: &str) -> Result<Release> {
        let extras = match catalogue {
            Catalogue::Films => "release_dates,watch/providers",
            Catalogue::Series => "watch/providers",
        };
        let raw: RawWhereOut = self
            .get(
                &format!("/{}/{}", road_of(catalogue), a_number(external_id)?),
                &[("append_to_response", extras.to_string())],
            )
            .await?;
        Ok(release_from(raw, catalogue, country_for_language(language), melyxar_core::time::now()))
    }
}

impl TmdbProvider {
    async fn works_of_studio(
        &self,
        catalogue: Catalogue,
        studio: &str,
        page: u32,
        language: &str,
    ) -> Result<Vec<Candidate>> {
        let found: SearchResponse = self
            .get(
                &format!("/discover/{}", road_of(catalogue)),
                &[
                    ("with_companies", a_number(studio)?.to_string()),
                    ("language", language.to_string()),
                    ("page", page.to_string()),
                    ("sort_by", "popularity.desc".to_string()),
                    ("include_adult", "false".to_string()),
                ],
            )
            .await?;
        Ok(found
            .results
            .into_iter()
            .map(|raw| candidate_from(raw, catalogue))
            .collect())
    }
}

/// The provider's genres of talk shows and of the news.
const GUESTS_ONLY: [i64; 2] = [10767, 10763];

/// The fewest votes a work needs to be suggested.
const MOST_OBSCURE_VOTES: u32 = 200;

/// The fewest a work marked with a keyword needs to be counted among them.
const RATED_BY_ENOUGH: u32 = 40;

/// What a little known work worth telling about is rated at least, and by how
/// many: fewer say too little, more have already told everybody.
const LITTLE_KNOWN_RATING: f64 = 7.4;
const LITTLE_KNOWN_VOTES: std::ops::RangeInclusive<u32> = 150..=1500;

/// Documentaries, concerts and television films, which people rate as fans of
/// what they are about.
const NOT_A_STORY: &str = "99,10402,10770";

/// A failure reduced to something worth logging.
///
/// The whole message of a request failure carries the address, and the address
/// carries the key.
fn short_reason(error: &impl std::error::Error) -> String {
    let message = error.to_string();
    match message.find("http") {
        Some(position) => message[..position].trim_end_matches(": ").to_string(),
        None => message,
    }
}

// ---------------------------------------------------------------------------
// What the provider actually sends
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    results: Vec<RawMovie>,
}

/// An answer whose works may come from either catalogue.
#[derive(Debug, Default, Deserialize)]
struct MixedResponse {
    #[serde(default)]
    results: Vec<RawMixedWork>,
    #[serde(default)]
    total_results: u32,
}

/// One work with what tells it from the others. The two catalogues put their
/// keywords under different words.
#[derive(Debug, Deserialize)]
struct RawTraits {
    #[serde(default)]
    keywords: RawKeywords,
    #[serde(default)]
    genres: Vec<RawGenre>,
    #[serde(default)]
    original_language: Option<String>,
    #[serde(default, alias = "first_air_date")]
    release_date: Option<String>,
    #[serde(default)]
    recommendations: MixedResponse,
}

#[derive(Debug, Default, Deserialize)]
struct RawKeywords {
    #[serde(default, alias = "results")]
    keywords: Vec<RawGenre>,
}

#[derive(Debug, Deserialize)]
struct GenreList {
    #[serde(default)]
    genres: Vec<RawGenre>,
}

#[derive(Debug, Deserialize)]
struct RawGenre {
    id: i64,
    name: String,
}

fn genres_from(listed: GenreList) -> Vec<Genre> {
    listed
        .genres
        .into_iter()
        .map(|raw| Genre {
            id: raw.id.to_string(),
            name: raw.name,
        })
        .collect()
}

/// What a work is called on other sites.
#[derive(Debug, Default, Deserialize)]
struct RawExternalIds {
    #[serde(default)]
    imdb_id: Option<String>,
}

impl RawExternalIds {
    /// The IMDb identifier, when it has the shape of one.
    fn imdb_id(self) -> Option<String> {
        self.imdb_id.filter(|value| value.starts_with("tt"))
    }
}

#[derive(Debug, Deserialize)]
struct FindResponse {
    #[serde(default)]
    movie_results: Vec<RawMovie>,
    #[serde(default)]
    tv_results: Vec<RawMovie>,
}

/// One work as it comes back from either catalogue.
///
/// The words differ and the shapes do not: a film has a title and a release
/// date, a series has a name and a first air date, and every other field is
/// spelled the same. Read under both spellings rather than copied into a
/// second set of structs, because a field added to one copy and forgotten in
/// the other is a series that quietly stops carrying it.
#[derive(Debug, Deserialize)]
struct RawMovie {
    id: i64,
    #[serde(default, alias = "name")]
    title: Option<String>,
    #[serde(default, alias = "original_name")]
    original_title: Option<String>,
    #[serde(default, alias = "first_air_date")]
    release_date: Option<String>,
    #[serde(default)]
    overview: Option<String>,
    #[serde(default)]
    poster_path: Option<String>,
    #[serde(default)]
    popularity: f64,
    #[serde(default)]
    vote_average: f64,
    #[serde(default)]
    vote_count: i64,
    #[serde(default)]
    genre_ids: Vec<i64>,
    #[serde(default)]
    original_language: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DetailsResponse {
    id: i64,
    /// Said by a film itself, and by a series only among its identifiers
    /// elsewhere.
    #[serde(default)]
    imdb_id: Option<String>,
    #[serde(default)]
    external_ids: Option<RawExternalIds>,
    #[serde(default, alias = "name")]
    title: Option<String>,
    #[serde(default, alias = "original_name")]
    original_title: Option<String>,
    #[serde(default)]
    original_language: Option<String>,
    #[serde(default)]
    tagline: Option<String>,
    #[serde(default)]
    overview: Option<String>,
    #[serde(default, alias = "first_air_date")]
    release_date: Option<String>,
    /// When the last episode of a series went out. Absent for a film.
    #[serde(default)]
    last_air_date: Option<String>,
    /// Whether a series is still made, in the provider's words. A film says
    /// whether it is out, which is no question asked of it here.
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    runtime: Option<i64>,
    /// A series says how long its episodes run rather than how long it does,
    /// and says it as a list because the answer has changed over the years.
    #[serde(default)]
    episode_run_time: Vec<i64>,
    /// The seasons of a series, each with how many episodes it holds.
    /// Absent for a film.
    #[serde(default)]
    seasons: Vec<RawSeasonLength>,
    #[serde(default)]
    content_ratings: Option<RawContentRatings>,
    #[serde(default)]
    vote_average: Option<f64>,
    #[serde(default)]
    poster_path: Option<String>,
    #[serde(default)]
    backdrop_path: Option<String>,
    #[serde(default)]
    genres: Vec<Named>,
    #[serde(default)]
    production_companies: Vec<RawStudio>,
    #[serde(default)]
    belongs_to_collection: Option<RawCollection>,
    #[serde(default)]
    credits: Option<RawCredits>,
    #[serde(default)]
    release_dates: Option<RawReleaseDates>,
    #[serde(default)]
    videos: Option<RawVideos>,
    #[serde(default)]
    images: Option<RawImages>,
}

#[derive(Debug, Deserialize)]
struct Named {
    name: String,
}

#[derive(Debug, Deserialize)]
struct RawStudio {
    id: i64,
    name: String,
}

/// The title images and the wide ones. The posters are ignored: a poster is
/// shown small and the one the provider puts forward is the one to show.
///
/// A wide picture is the other way round. It is drawn across the whole top of
/// a screen, so how large it is matters as much as how well thought of it is,
/// and the one put forward is often the smallest of the set.
#[derive(Debug, Default, Deserialize)]
struct RawImages {
    #[serde(default)]
    logos: Vec<RawImage>,
    #[serde(default)]
    backdrops: Vec<RawImage>,
    /// Read only when the whole set is asked for, to be chosen among by hand.
    /// What a work is described with takes the one the provider puts forward.
    #[serde(default)]
    posters: Vec<RawImage>,
}

#[derive(Debug, Deserialize)]
struct RawImage {
    #[serde(default)]
    file_path: Option<String>,
    #[serde(default)]
    iso_639_1: Option<String>,
    #[serde(default)]
    vote_average: f64,
    #[serde(default)]
    vote_count: i64,
    /// How large the picture really is, which is the whole reason the wide
    /// ones are looked through rather than taken as offered.
    #[serde(default)]
    width: Option<i64>,
    #[serde(default)]
    height: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct RawCollection {
    id: i64,
    name: String,
    #[serde(default)]
    poster_path: Option<String>,
    #[serde(default)]
    backdrop_path: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct RawCredits {
    #[serde(default)]
    cast: Vec<RawCast>,
    #[serde(default)]
    crew: Vec<RawCrew>,
}

#[derive(Debug, Deserialize)]
struct RawCast {
    id: i64,
    name: String,
    #[serde(default)]
    character: Option<String>,
    #[serde(default)]
    order: i32,
    #[serde(default)]
    profile_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawCrew {
    id: i64,
    name: String,
    #[serde(default)]
    job: Option<String>,
    #[serde(default)]
    profile_path: Option<String>,
}

/// The regulars of a series, and everybody who ever played in it.
#[derive(Debug, Default, Deserialize)]
struct RawEverybodyOfSeries {
    #[serde(default)]
    credits: RawCredits,
    #[serde(default)]
    aggregate_credits: RawEverybody,
}

#[derive(Debug, Default, Deserialize)]
struct RawEverybody {
    #[serde(default)]
    cast: Vec<RawAcrossEpisodes>,
}

#[derive(Debug, Deserialize)]
struct RawAcrossEpisodes {
    id: i64,
    name: String,
    #[serde(default)]
    profile_path: Option<String>,
    #[serde(default)]
    roles: Vec<RawPart>,
    #[serde(default)]
    total_episode_count: i32,
}

#[derive(Debug, Deserialize)]
struct RawPart {
    #[serde(default)]
    character: Option<String>,
    #[serde(default)]
    episode_count: i32,
}

/// What a series answers where a film answers its release dates.
#[derive(Debug, Default, Deserialize)]
struct RawContentRatings {
    #[serde(default)]
    results: Vec<RawContentRating>,
}

#[derive(Debug, Deserialize)]
struct RawContentRating {
    #[serde(default)]
    iso_3166_1: String,
    #[serde(default)]
    rating: String,
}

/// One season as a series lists it: its number and how long it is.
#[derive(Debug, Deserialize)]
struct RawSeasonLength {
    season_number: i32,
    #[serde(default)]
    episode_count: i32,
}

/// The other orders a series can be cut into, which the provider calls
/// episode groups.
#[derive(Debug, Deserialize)]
struct RawOrders {
    #[serde(default)]
    results: Vec<RawOfferedOrder>,
}

#[derive(Debug, Deserialize)]
struct RawOfferedOrder {
    id: String,
    #[serde(default)]
    name: String,
}

/// One of those orders, season by season.
#[derive(Debug, Deserialize)]
struct RawOrder {
    #[serde(default)]
    groups: Vec<RawOrderPart>,
}

#[derive(Debug, Deserialize)]
struct RawOrderPart {
    id: String,
    /// The number of the season, nought for the specials.
    order: i32,
    #[serde(default)]
    episodes: Vec<RawOrderedEpisode>,
}

/// Where an episode stands in that season, and where the provider's own
/// order keeps it.
#[derive(Debug, Deserialize)]
struct RawOrderedEpisode {
    #[serde(default)]
    order: i32,
    season_number: i32,
    episode_number: i32,
}

/// One season, with the episodes under it.
#[derive(Debug, Deserialize)]
struct RawSeason {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    overview: Option<String>,
    #[serde(default)]
    poster_path: Option<String>,
    #[serde(default)]
    air_date: Option<String>,
    #[serde(default)]
    episodes: Vec<RawEpisode>,
}

#[derive(Debug, Deserialize)]
struct RawEpisode {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    episode_number: i32,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    overview: Option<String>,
    #[serde(default)]
    still_path: Option<String>,
    #[serde(default)]
    air_date: Option<String>,
    #[serde(default)]
    runtime: Option<i64>,
    #[serde(default)]
    vote_average: Option<f64>,
    /// Who plays in this episode and not in every other: what the series'
    /// own cast leaves out.
    #[serde(default)]
    guest_stars: Vec<RawCast>,
    #[serde(default)]
    crew: Vec<RawCrew>,
}

#[derive(Debug, Default, Deserialize)]
struct RawReleaseDates {
    #[serde(default)]
    results: Vec<RawCountryReleases>,
}

#[derive(Debug, Deserialize)]
struct RawCountryReleases {
    #[serde(default)]
    iso_3166_1: String,
    #[serde(default)]
    release_dates: Vec<RawRelease>,
}

#[derive(Debug, Deserialize)]
struct RawRelease {
    #[serde(default)]
    certification: String,
}

#[derive(Debug, Default, Deserialize)]
struct RawVideos {
    #[serde(default)]
    results: Vec<RawVideo>,
}

#[derive(Debug, Deserialize)]
struct RawVideo {
    #[serde(default)]
    name: String,
    #[serde(default)]
    site: String,
    #[serde(default)]
    key: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    official: bool,
    #[serde(default)]
    iso_639_1: Option<String>,
}

// ---------------------------------------------------------------------------
// Turning it into what the rest of the server speaks
// ---------------------------------------------------------------------------

fn candidate_from(raw: RawMovie, catalogue: Catalogue) -> Candidate {
    Candidate {
        external_id: raw.id.to_string(),
        catalogue,
        title: raw
            .title
            .or_else(|| raw.original_title.clone())
            .unwrap_or_default(),
        original_title: raw.original_title,
        release_year: year_of(raw.release_date.as_deref()),
        overview: raw.overview.filter(|value| !value.trim().is_empty()),
        poster_path: raw.poster_path,
        popularity: raw.popularity,
        rating: raw.vote_average,
        votes: raw.vote_count,
        genres: raw.genre_ids,
        original_language: raw.original_language,
    }
}

/// One person, as the provider answers for them.
#[derive(Debug, Deserialize)]
struct RawPerson {
    #[serde(default)]
    name: String,
    #[serde(default)]
    biography: Option<String>,
    #[serde(default)]
    birthday: Option<String>,
    #[serde(default)]
    deathday: Option<String>,
    #[serde(default)]
    place_of_birth: Option<String>,
    #[serde(default)]
    profile_path: Option<String>,
    #[serde(default)]
    translations: Option<RawPersonTranslations>,
}

/// Everything somebody is credited on.
#[derive(Debug, Deserialize)]
struct RawWorksOfSomebody {
    #[serde(default)]
    cast: Vec<RawMixedWork>,
    #[serde(default)]
    crew: Vec<RawMixedWork>,
}

/// One work in an answer that says of each which catalogue it is from, and
/// what somebody did on it when it is about them.
#[derive(Debug, Deserialize)]
struct RawMixedWork {
    #[serde(flatten)]
    work: RawMovie,
    #[serde(default)]
    media_type: Option<String>,
    #[serde(default)]
    job: Option<String>,
    #[serde(default)]
    adult: bool,
    #[serde(default)]
    character: Option<String>,
    /// Their place in the billing of a film.
    #[serde(default)]
    order: Option<i32>,
    #[serde(default)]
    episode_count: i32,
}

impl RawMixedWork {
    /// Whether it is a talk show or the news, where an actor of any fame was a
    /// guest a hundred times and made nothing.
    fn has_only_guests(&self) -> bool {
        self.work.genre_ids.iter().any(|genre| GUESTS_ONLY.contains(genre))
    }

    /// Nothing for what is no work, like a person.
    fn catalogue(&self) -> Option<Catalogue> {
        match self.media_type.as_deref()? {
            "movie" => Some(Catalogue::Films),
            "tv" => Some(Catalogue::Series),
            _ => None,
        }
    }
}

/// The films of a saga.
#[derive(Debug, Deserialize)]
struct RawSaga {
    #[serde(default)]
    parts: Vec<RawMovie>,
}

#[derive(Debug, Default, Deserialize)]
struct RawPersonTranslations {
    #[serde(default)]
    translations: Vec<RawPersonTranslation>,
}

#[derive(Debug, Deserialize)]
struct RawPersonTranslation {
    iso_639_1: String,
    #[serde(default)]
    data: RawPersonText,
}

#[derive(Debug, Default, Deserialize)]
struct RawPersonText {
    #[serde(default)]
    biography: Option<String>,
}

/// Reads a person, their life in the language asked for and in English when
/// it is not written in that one.
fn person_from(raw: RawPerson) -> PersonDetails {
    let written = |text: Option<String>| text.filter(|value| !value.trim().is_empty());
    let biography = written(raw.biography).or_else(|| {
        raw.translations
            .unwrap_or_default()
            .translations
            .into_iter()
            .find(|translation| translation.iso_639_1 == "en")
            .and_then(|translation| written(translation.data.biography))
    });
    PersonDetails {
        name: raw.name,
        biography: biography.map(|text| text.trim().to_string()),
        born_on: written(raw.birthday),
        died_on: written(raw.deathday),
        birthplace: written(raw.place_of_birth),
        photo_path: written(raw.profile_path),
    }
}

/// The part of the crew a job is, among those a page shows.
fn part_of(job: &str) -> Option<&'static str> {
    Some(match job {
        "Director" => "director",
        "Screenplay" | "Writer" | "Story" => "writer",
        "Producer" => "producer",
        "Original Music Composer" => "composer",
        _ => return None,
    })
}

/// The works of a list, all of one catalogue when the question was, and each
/// saying which otherwise. Adult works are left out, as they are of a search.
fn works_listed(found: MixedResponse, catalogue: Option<Catalogue>) -> Vec<Candidate> {
    found
        .results
        .into_iter()
        .filter(|work| !work.adult)
        .filter_map(|work| {
            let catalogue = catalogue.or_else(|| work.catalogue())?;
            Some(candidate_from(work.work, catalogue))
        })
        .collect()
}

/// The works somebody played in or had one of the shown parts in, each once,
/// newest first and the best known first within a year.
///
/// Left out: talk shows and the news, and adult works, which no search here
/// answers either.
fn works_of_somebody(raw: RawWorksOfSomebody) -> Vec<Candidate> {
    let made = raw
        .crew
        .into_iter()
        .filter(|work| work.job.as_deref().and_then(part_of).is_some());
    let mut seen = HashSet::new();
    let mut works: Vec<Candidate> = raw
        .cast
        .into_iter()
        .chain(made)
        .filter(|work| !work.adult && !work.has_only_guests())
        .filter_map(|work| {
            let catalogue = work.catalogue()?;
            Some(candidate_from(work.work, catalogue))
        })
        .filter(|work| seen.insert((work.catalogue, work.external_id.clone())))
        .collect();
    works.sort_by(|one, other| {
        other
            .release_year
            .cmp(&one.release_year)
            .then_with(|| other.popularity.total_cmp(&one.popularity))
    });
    works
}

/// Everything somebody is credited on, what they did on each work gathered:
/// three parts in one series are one credit, of all their episodes.
fn career_from(raw: RawWorksOfSomebody) -> Vec<Credited> {
    let played = raw.cast.into_iter().map(|work| (work, true));
    let made = raw.crew.into_iter().map(|work| (work, false));
    let mut career: Vec<Credited> = Vec::new();
    let mut places: HashMap<(Catalogue, i64), usize> = HashMap::new();
    for (work, plays) in played.chain(made).filter(|(work, _)| !work.adult && !work.has_only_guests()) {
        let Some(catalogue) = work.catalogue() else { continue };
        let place = *places.entry((catalogue, work.work.id)).or_insert(career.len());
        let as_themselves = plays && work.character.as_deref().is_some_and(plays_nobody);
        let directed = work.job.as_deref().and_then(part_of) == Some("director");
        if place == career.len() {
            career.push(Credited {
                candidate: candidate_from(work.work, catalogue),
                billed: work.order,
                episodes: work.episode_count * i32::from(plays),
                as_themselves,
                directed,
            });
            continue;
        }
        let known = &mut career[place];
        known.billed = [known.billed, work.order].into_iter().flatten().min();
        known.episodes += work.episode_count * i32::from(plays);
        known.as_themselves &= as_themselves || !plays;
        known.directed |= directed;
    }
    career
}

/// Whether what a cast says somebody plays is themselves, or pictures of them
/// taken from elsewhere.
fn plays_nobody(character: &str) -> bool {
    let said = character.to_lowercase();
    let first = said.split(|letter: char| !letter.is_alphabetic()).next().unwrap_or_default();
    ["self", "himself", "herself", "themselves"].contains(&first) || said.contains("archive footage")
}

fn traits_from(raw: RawTraits, catalogue: Catalogue) -> Traits {
    Traits {
        keywords: raw
            .keywords
            .keywords
            .into_iter()
            .map(|keyword| Keyword {
                id: keyword.id.to_string(),
                name: keyword.name,
            })
            .collect(),
        genres: raw.genres.into_iter().map(|genre| genre.id).collect(),
        original_language: raw.original_language,
        release_year: year_of(raw.release_date.as_deref()),
        beside: works_listed(raw.recommendations, Some(catalogue)),
    }
}

/// The cast as they are billed, then the parts of the crew a page shows.
fn credits_from(cast: Vec<RawCast>, crew: Vec<RawCrew>) -> Vec<Credit> {
    let mut people: Vec<Credit> = cast
        .into_iter()
        .map(|person| Credit {
            external_id: person.id.to_string(),
            name: person.name,
            role: "actor".to_string(),
            character: person.character.filter(|value| !value.trim().is_empty()),
            ordinal: person.order,
            photo_path: person.profile_path,
        })
        .collect();

    // Only the parts a page actually shows are kept: a full crew runs to
    // hundreds of people and none of them are ever displayed.
    people.extend(crew.into_iter().filter_map(|person| {
        let role = part_of(person.job.as_deref()?)?;
        Some(Credit {
            external_id: person.id.to_string(),
            name: person.name,
            role: role.to_string(),
            character: None,
            ordinal: 0,
            photo_path: person.profile_path,
        })
    }));
    people
}

/// Who is among everybody of a series and not among its regulars, playing the
/// part they had for longest.
fn guests_from(raw: RawEverybodyOfSeries) -> Vec<Credit> {
    let regulars: HashSet<i64> = raw.credits.cast.iter().map(|person| person.id).collect();
    let mut guests: Vec<RawAcrossEpisodes> = raw
        .aggregate_credits
        .cast
        .into_iter()
        .filter(|person| !regulars.contains(&person.id))
        .collect();
    guests.sort_by_key(|person| std::cmp::Reverse(person.total_episode_count));
    guests
        .into_iter()
        .zip(0..)
        .map(|(person, ordinal)| Credit {
            external_id: person.id.to_string(),
            name: person.name,
            role: "actor".to_string(),
            character: person
                .roles
                .into_iter()
                .filter(|part| part.character.as_deref().is_some_and(|name| !name.trim().is_empty()))
                .max_by_key(|part| part.episode_count)
                .and_then(|part| part.character),
            ordinal,
            photo_path: person.profile_path,
        })
        .collect()
}

fn details_from(raw: DetailsResponse, language: &str) -> Details {
    let pictures = raw.images.unwrap_or_default();
    let credits = raw.credits.unwrap_or_default();
    let people = credits_from(credits.cast, credits.crew);

    let trailers = raw
        .videos
        .unwrap_or_default()
        .results
        .into_iter()
        .filter(|video| video.kind == "Trailer" || video.kind == "Teaser")
        .map(|video| Trailer {
            name: video.name,
            site: video.site,
            key: video.key,
            is_official: video.official,
            language: video
                .iso_639_1
                .map(|tag| melyxar_core::media::normalise_language(&tag)),
        })
        .collect();

    Details {
        external_id: raw.id.to_string(),
        imdb_id: RawExternalIds {
            imdb_id: raw.imdb_id,
        }
        .imdb_id()
        .or_else(|| raw.external_ids.and_then(RawExternalIds::imdb_id)),
        title: raw
            .title
            .clone()
            .or_else(|| raw.original_title.clone())
            .unwrap_or_default(),
        original_title: raw.original_title,
        original_language: raw
            .original_language
            .map(|tag| melyxar_core::media::normalise_language(&tag)),
        tagline: raw.tagline.filter(|value| !value.trim().is_empty()),
        overview: raw.overview.filter(|value| !value.trim().is_empty()),
        release_year: year_of(raw.release_date.as_deref()),
        release_date: day_of(raw.release_date.as_deref()),
        end_date: day_of(raw.last_air_date.as_deref()),
        status: raw.status.as_deref().and_then(series_status),
        // A film says how long it runs. A series says how long its episodes
        // run, as a list, because the answer has changed over the years; the
        // first is the one a page means by "an episode of this".
        runtime: raw
            .runtime
            .or_else(|| raw.episode_run_time.first().copied())
            .filter(|minutes| *minutes > 0)
            .map(|minutes| Millis::new(minutes * 60_000)),
        community_rating: raw.vote_average.filter(|value| *value > 0.0),
        age_rating_label: match raw.content_ratings {
            Some(ratings) => rating_for_series(ratings, language),
            None => age_rating(raw.release_dates.unwrap_or_default(), language),
        },
        genres: raw.genres.into_iter().map(|value| value.name).collect(),
        studios: raw
            .production_companies
            .into_iter()
            .map(|value| Studio {
                external_id: value.id.to_string(),
                name: value.name,
            })
            .collect(),
        credits: people,
        collection: raw.belongs_to_collection.map(|value| Collection {
            external_id: value.id.to_string(),
            name: value.name,
            poster_path: value.poster_path,
            backdrop_path: value.backdrop_path,
        }),
        poster_path: raw.poster_path,
        backdrop_path: best_backdrop(&pictures, raw.backdrop_path),
        logo_path: best_in_its_language(&pictures.logos, language),
        thumb_path: best_in_its_language(
            pictures
                .backdrops
                .iter()
                .filter(|image| carries_words(image)),
            language,
        ),
        trailers,
        season_lengths: raw
            .seasons
            .into_iter()
            .map(|season| SeasonLength {
                season: season.season_number,
                episodes: season.episode_count,
            })
            .collect(),
    }
}

/// One season of another order, its episodes first to last.
fn order_part_from(raw: RawOrderPart) -> OrderPart {
    let mut episodes = raw.episodes;
    episodes.sort_by_key(|episode| episode.order);
    OrderPart {
        external_id: raw.id,
        number: raw.order,
        places: episodes.into_iter().map(|episode| (episode.season_number, episode.episode_number)).collect(),
    }
}

/// One season and its episodes, as the rest of the server speaks of them.
fn season_from(raw: RawSeason, season_number: i32) -> SeasonDetails {
    SeasonDetails {
        external_id: raw.id.to_string(),
        season_number,
        name: raw.name.filter(|value| !value.trim().is_empty()),
        overview: raw.overview.filter(|value| !value.trim().is_empty()),
        poster_path: raw.poster_path,
        release_date: day_of(raw.air_date.as_deref()),
        release_year: year_of(raw.air_date.as_deref()),
        episodes: raw
            .episodes
            .into_iter()
            .map(|episode| EpisodeDetails {
                external_id: episode.id.to_string(),
                episode_number: episode.episode_number,
                name: episode.name.filter(|value| !value.trim().is_empty()),
                overview: episode.overview.filter(|value| !value.trim().is_empty()),
                still_path: episode.still_path,
                release_year: year_of(episode.air_date.as_deref()),
                runtime: episode
                    .runtime
                    .filter(|minutes| *minutes > 0)
                    .map(|minutes| Millis::new(minutes * 60_000)),
                community_rating: episode.vote_average.filter(|value| *value > 0.0),
                credits: credits_from(episode.guest_stars, episode.crew),
            })
            .collect(),
    }
}

/// The year a date string carries.
fn year_of(date: Option<&str>) -> Option<i32> {
    date?.get(..4)?.parse().ok()
}

/// A day as the provider writes it, year, month, day, or nothing for an
/// empty answer or one in any other shape.
/// Whether a series is still made, from the words the provider uses for it.
///
/// A series waiting for its first episode is one being made, and so is one
/// whose pilot alone is out. Whatever else it says, a film's own words among
/// them, says nothing about it.
fn series_status(said: &str) -> Option<SeriesStatus> {
    match said {
        "Returning Series" | "In Production" | "Planned" | "Pilot" => Some(SeriesStatus::Continuing),
        "Ended" => Some(SeriesStatus::Ended),
        "Canceled" | "Cancelled" => Some(SeriesStatus::Canceled),
        _ => None,
    }
}

fn day_of(date: Option<&str>) -> Option<String> {
    date.filter(|date| melyxar_core::time::is_a_day(date))
        .map(str::to_string)
}

/// The languages pictures are asked for.
///
/// The library's own first, and English behind it: a great many films are
/// drawn under an English title and under no other, so a library that asked
/// for its language alone would show a plain line of text for most of its
/// shelf.
///
/// And the ones carrying no language at all, which is what every backdrop
/// is: they were left out while this answer was read for title images alone,
/// since a title is words and so has a language. They are what the banner is
/// chosen from now, so they have to be in the answer. It is about twice as
/// long for it, once per film, and it is what lets a banner be picked for its
/// size rather than taken as offered.
fn image_languages(language: &str) -> String {
    format!("{},null", video_languages(language))
}

/// The languages trailers are asked for: the reader's own, and English behind
/// it. Asked for one language alone, the provider answers no trailer at all
/// for the many films that only have theirs in English.
fn video_languages(language: &str) -> String {
    let wanted = short_language(language);
    match wanted == "en" {
        true => wanted,
        false => format!("{wanted},en"),
    }
}

/// A language as the provider writes it on a picture: two letters, no country.
fn short_language(language: &str) -> String {
    language
        .split(['-', '_'])
        .next()
        .unwrap_or(language)
        .to_lowercase()
}

/// Whether words are written on a picture, which the provider says by giving
/// it a language.
fn carries_words(image: &RawImage) -> bool {
    image
        .iso_639_1
        .as_deref()
        .is_some_and(|tongue| !tongue.is_empty())
}

/// The picture with words on it a work is shown with, among those the
/// provider offers: its title image, or its thumb.
///
/// The language decides first: a shelf kept in one language wants the title
/// drawn in that language, however well thought of another is. Among those
/// left, the provider's own voters decide, which is the same thing that
/// settles two films sharing a name.
fn best_in_its_language<'a>(
    images: impl IntoIterator<Item = &'a RawImage>,
    language: &str,
) -> Option<String> {
    let wanted = short_language(language);
    let mut offered: Vec<(u8, f64, i64, &str)> = images
        .into_iter()
        .filter_map(|image| {
            let path = image.file_path.as_deref()?;
            if !is_readable_picture(path) {
                return None;
            }
            let tongue = image
                .iso_639_1
                .as_deref()
                .unwrap_or_default()
                .to_lowercase();
            let rank = match tongue.as_str() {
                spoken if spoken == wanted => 0,
                "en" => 1,
                _ => return None,
            };
            Some((rank, image.vote_average, image.vote_count, path))
        })
        .collect();

    offered.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then(right.1.total_cmp(&left.1))
            .then(right.2.cmp(&left.2))
    });
    offered
        .into_iter()
        .next()
        .map(|(_, _, _, path)| path.to_string())
}

/// How wide a picture has to be for the one the provider puts forward to be
/// kept as it is.
///
/// A banner is drawn across the whole top of a screen. Below this, a screen
/// of any size today is showing an enlargement, and what is lost there is
/// what the maintainer reported: a soft banner over a sharp page.
const WIDE_ENOUGH_FOR_A_BANNER: i64 = 1920;

/// The wide picture a work is shown behind, among those the provider offers.
///
/// The one put forward comes first when it is large enough: it is the one its
/// voters chose, and the widest of a set is often a frame somebody grabbed.
/// When it is not, the widest is taken instead, its own voters breaking a tie,
/// because a banner that covers a screen is a banner whose size is the first
/// thing anybody sees.
///
/// Only a picture with no words on it: one with the title written across it
/// is a thumb, and a banner already has the title drawn over it.
///
/// Nothing at all changes for a work whose set says nothing about sizes, or
/// whose set is empty: what the provider put forward stands.
fn best_backdrop(images: &RawImages, put_forward: Option<String>) -> Option<String> {
    let offered: Vec<(i64, f64, i64, &str)> = images
        .backdrops
        .iter()
        .filter(|image| !carries_words(image))
        .filter_map(|image| {
            let path = image.file_path.as_deref()?;
            let width = image.width.filter(|width| *width > 0)?;
            match is_readable_picture(path) {
                true => Some((width, image.vote_average, image.vote_count, path)),
                false => None,
            }
        })
        .collect();

    if let Some(chosen) = put_forward.as_deref() {
        let wide_enough = offered
            .iter()
            .find(|(_, _, _, path)| *path == chosen)
            .is_some_and(|(width, _, _, _)| *width >= WIDE_ENOUGH_FOR_A_BANNER);
        if wide_enough {
            return put_forward;
        }
    }

    offered
        .into_iter()
        .max_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then(left.1.total_cmp(&right.1))
                .then(left.2.cmp(&right.2))
        })
        .map(|(_, _, _, path)| path.to_string())
        .or(put_forward)
}

/// Whether a picture is in a form the media tool reads whatever it was built
/// with.
fn is_readable_picture(path: &str) -> bool {
    let extension = match path.rsplit_once('.') {
        Some((_, extension)) => extension.to_lowercase(),
        None => return false,
    };
    READABLE_PICTURES.contains(&extension.as_str())
}

/// The age rating, from the country that goes with the language asked for.
///
/// A rating means nothing without the country that issued it, so one country
/// is chosen rather than the first that happens to be listed. The country of
/// the language comes first, then the one most films carry.
fn age_rating(releases: RawReleaseDates, language: &str) -> Option<String> {
    let preferred = country_for_language(language);
    let pick = |country: &str| -> Option<String> {
        releases
            .results
            .iter()
            .find(|entry| entry.iso_3166_1.eq_ignore_ascii_case(country))?
            .release_dates
            .iter()
            .map(|release| release.certification.trim())
            .find(|certification| !certification.is_empty())
            .map(str::to_string)
    };
    pick(preferred).or_else(|| pick("US"))
}

/// The same reading, of what a series answers instead.
///
/// The same rule either way: the country that speaks the language being asked
/// for, and failing that the one whose ratings everybody recognises.
fn rating_for_series(ratings: RawContentRatings, language: &str) -> Option<String> {
    let pick = |country: &str| -> Option<String> {
        ratings
            .results
            .iter()
            .filter(|entry| entry.iso_3166_1.eq_ignore_ascii_case(country))
            .map(|entry| entry.rating.trim())
            .find(|rating| !rating.is_empty())
            .map(str::to_string)
    };
    pick(country_for_language(language)).or_else(|| pick("US"))
}

fn country_for_language(language: &str) -> &'static str {
    match language.split(['-', '_']).next().unwrap_or(language) {
        "fr" | "fre" | "fra" => "FR",
        "de" | "ger" | "deu" => "DE",
        "es" | "spa" => "ES",
        "it" | "ita" => "IT",
        _ => "US",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_number_goes_in_the_address_the_key_is_sent_to() {
        assert_eq!(a_number("27205").ok(), Some("27205"));
        for slipped in ["", "27205/../account", "27205?session_id=x", "../account", "12 3"] {
            assert!(a_number(slipped).is_err(), "{slipped:?}");
        }
        assert_eq!(an_imdb_number("tt1375666").ok(), Some("tt1375666"));
        for slipped in ["1375666", "tt", "tt13?x=1", "tt../1"] {
            assert!(an_imdb_number(slipped).is_err(), "{slipped:?}");
        }
    }

    #[test]
    fn a_life_not_written_in_the_language_asked_for_is_read_in_english() {
        let raw: RawPerson = serde_json::from_str(
            r#"{"name": "Ada Moss", "biography": "", "birthday": "1970-04-02", "deathday": null,
                "place_of_birth": "Harbourtown", "profile_path": "/face.jpg",
                "translations": {"translations": [
                    {"iso_639_1": "de", "data": {"biography": "Am Meer geboren."}},
                    {"iso_639_1": "en", "data": {"biography": "Born by the sea. "}}
                ]}}"#,
        )
        .expect("read");
        assert_eq!(
            person_from(raw),
            PersonDetails {
                name: "Ada Moss".to_string(),
                biography: Some("Born by the sea.".to_string()),
                born_on: Some("1970-04-02".to_string()),
                died_on: None,
                birthplace: Some("Harbourtown".to_string()),
                photo_path: Some("/face.jpg".to_string()),
            }
        );

        let own: RawPerson = serde_json::from_str(
            r#"{"biography": "Née au bord de la mer.", "birthday": "", "place_of_birth": null}"#,
        )
        .expect("read");
        let own = person_from(own);
        assert_eq!(own.biography.as_deref(), Some("Née au bord de la mer."));
        assert_eq!(own.born_on, None, "an empty date is no date");
    }

    #[test]
    fn the_works_of_somebody_are_each_there_once_newest_first_without_the_talk_shows() {
        let raw: RawWorksOfSomebody = serde_json::from_str(
            r#"{"cast": [
                    {"id": 1, "media_type": "movie", "title": "Salt Road", "release_date": "2011-03-01",
                     "popularity": 3.0, "genre_ids": [18]},
                    {"id": 2, "media_type": "tv", "name": "Late Tonight", "first_air_date": "2020-01-01",
                     "genre_ids": [10767]},
                    {"id": 1, "media_type": "tv", "name": "Distant Signal", "first_air_date": "2023-01-01"},
                    {"id": 9, "media_type": "movie", "title": "Behind Doors", "release_date": "2022-01-01",
                     "adult": true},
                    {"id": 5, "media_type": "movie", "title": "Announced", "release_date": ""}
                ], "crew": [
                    {"id": 1, "media_type": "movie", "title": "Salt Road", "release_date": "2011-03-01",
                     "job": "Director"},
                    {"id": 3, "media_type": "movie", "title": "Night Ferry", "release_date": "2011-09-01",
                     "job": "Producer", "popularity": 8.0},
                    {"id": 4, "media_type": "movie", "title": "Glass Orchard", "release_date": "2021-01-01",
                     "job": "Thanks"}
                ]}"#,
        )
        .expect("read");
        assert_eq!(
            works_of_somebody(raw)
                .iter()
                .map(|work| (work.title.as_str(), work.catalogue))
                .collect::<Vec<_>>(),
            vec![
                ("Distant Signal", Catalogue::Series),
                ("Night Ferry", Catalogue::Films),
                ("Salt Road", Catalogue::Films),
                ("Announced", Catalogue::Films),
            ]
        );
    }

    /// Shaped like a real answer, with invented content.
    const SEARCH: &str = r#"{
        "page": 1,
        "results": [
            {"id": 111, "title": "Quiet Harbour", "original_title": "Quiet Harbour",
             "release_date": "2019-05-17", "overview": "Un port, une nuit.",
             "poster_path": "/poster.jpg", "popularity": 12.5},
            {"id": 222, "title": "Quiet Harbour Revisited", "release_date": "2021-01-01",
             "overview": "", "popularity": 3.0}
        ]
    }"#;

    const DETAILS: &str = r#"{
        "id": 111,
        "imdb_id": "tt7654321",
        "title": "Quiet Harbour",
        "original_title": "Quiet Harbour",
        "original_language": "en",
        "tagline": "La mer ne rend rien.",
        "overview": "Un port, une nuit.",
        "release_date": "2019-05-17",
        "runtime": 118,
        "vote_average": 7.4,
        "poster_path": "/poster.jpg",
        "backdrop_path": "/backdrop.jpg",
        "genres": [{"id": 18, "name": "Drame"}, {"id": 53, "name": "Thriller"}],
        "production_companies": [{"id": 9, "name": "Invented Pictures"}],
        "belongs_to_collection": {"id": 77, "name": "Harbour Trilogy",
                                  "poster_path": "/c.jpg", "backdrop_path": null},
        "credits": {
            "cast": [
                {"id": 1, "name": "Alix Moreau", "character": "Camille", "order": 0,
                 "profile_path": "/a.jpg"},
                {"id": 2, "name": "Bruno Keller", "character": "Le gardien", "order": 1}
            ],
            "crew": [
                {"id": 3, "name": "Sacha Nord", "job": "Director"},
                {"id": 4, "name": "Rene Falk", "job": "Screenplay"},
                {"id": 5, "name": "Someone Else", "job": "Best Boy"}
            ]
        },
        "release_dates": {
            "results": [
                {"iso_3166_1": "US", "release_dates": [{"certification": "R", "type": 3}]},
                {"iso_3166_1": "FR", "release_dates": [{"certification": "12", "type": 3}]}
            ]
        },
        "videos": {
            "results": [
                {"name": "Bande annonce", "site": "YouTube", "key": "abc", "type": "Trailer",
                 "official": true, "iso_639_1": "fr"},
                {"name": "Interview", "site": "YouTube", "key": "def", "type": "Featurette"}
            ]
        },
        "images": {
            "posters": [{"file_path": "/another-poster.jpg", "iso_639_1": "fr"}],
            "backdrops": [],
            "logos": [
                {"file_path": "/drawn.svg", "iso_639_1": "fr",
                 "vote_average": 9.0, "vote_count": 30},
                {"file_path": "/english-favourite.png", "iso_639_1": "en",
                 "vote_average": 8.0, "vote_count": 20},
                {"file_path": "/french.png", "iso_639_1": "fr",
                 "vote_average": 1.2, "vote_count": 2},
                {"file_path": "/french-unloved.png", "iso_639_1": "fr",
                 "vote_average": 1.2, "vote_count": 1},
                {"file_path": "/spanish.png", "iso_639_1": "es",
                 "vote_average": 9.5, "vote_count": 50}
            ]
        }
    }"#;

    fn details(language: &str) -> Details {
        let raw: DetailsResponse = serde_json::from_str(DETAILS).expect("the answer parses");
        details_from(raw, language)
    }

    #[test]
    fn a_search_answer_becomes_candidates_in_the_order_it_arrived() {
        let found: SearchResponse = serde_json::from_str(SEARCH).expect("the answer parses");
        let candidates: Vec<Candidate> = found
            .results
            .into_iter()
            .map(|raw| candidate_from(raw, Catalogue::Films))
            .collect();

        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].external_id, "111");
        assert_eq!(candidates[0].title, "Quiet Harbour");
        assert_eq!(candidates[0].release_year, Some(2019));
        assert_eq!(candidates[1].overview, None, "an empty text is no text");
    }

    #[test]
    fn a_list_of_genres_keeps_each_with_its_identifier_as_text() {
        let listed: GenreList =
            serde_json::from_str(r#"{"genres": [{"id": 27, "name": "Horreur"}, {"id": 53, "name": "Thriller"}]}"#)
                .expect("the answer parses");
        assert_eq!(
            genres_from(listed),
            vec![
                Genre { id: "27".to_string(), name: "Horreur".to_string() },
                Genre { id: "53".to_string(), name: "Thriller".to_string() },
            ]
        );
    }

    #[test]
    fn a_series_gives_its_imdb_identifier_among_those_elsewhere() {
        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 222, "name": "Amber Field", "external_ids": {"imdb_id": "tt0000222"}}"#,
        )
        .expect("the answer parses");
        assert_eq!(details_from(raw, "fr").imdb_id.as_deref(), Some("tt0000222"));

        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 222, "name": "Amber Field", "external_ids": {"imdb_id": ""}}"#,
        )
        .expect("the answer parses");
        assert_eq!(details_from(raw, "fr").imdb_id, None, "an empty identifier is none");
    }

    #[test]
    fn a_series_says_whether_it_is_still_made() {
        let status = |said: &str| {
            let raw: DetailsResponse = serde_json::from_str(&format!(
                r#"{{"id": 222, "name": "Amber Field", "status": "{said}"}}"#
            ))
            .expect("the answer parses");
            details_from(raw, "fr").status
        };
        assert_eq!(status("Returning Series"), Some(SeriesStatus::Continuing));
        assert_eq!(status("In Production"), Some(SeriesStatus::Continuing));
        assert_eq!(status("Ended"), Some(SeriesStatus::Ended));
        assert_eq!(status("Canceled"), Some(SeriesStatus::Canceled));
        assert_eq!(status("Released"), None, "what a film says of itself");
        assert_eq!(details("fr").status, None, "a film says nothing of it");
    }

    #[test]
    fn a_series_says_how_long_each_of_its_seasons_is() {
        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 222, "name": "Amber Field", "seasons": [
                {"season_number": 0, "episode_count": 3},
                {"season_number": 1, "episode_count": 28}
            ]}"#,
        )
        .expect("the answer parses");
        assert_eq!(
            details_from(raw, "fr").season_lengths,
            [
                SeasonLength {
                    season: 0,
                    episodes: 3
                },
                SeasonLength {
                    season: 1,
                    episodes: 28
                },
            ]
        );
        assert!(details("fr").season_lengths.is_empty(), "a film holds none");
    }

    #[test]
    fn an_episode_names_its_guest_stars_and_who_made_it() {
        let raw: RawSeason = serde_json::from_str(
            r#"{"id": 9, "episodes": [{"id": 91, "episode_number": 1,
                "guest_stars": [{"id": 5, "name": "Ada Moss", "character": "Nell", "order": 3}],
                "crew": [
                    {"id": 6, "name": "Ben Oak", "job": "Director"},
                    {"id": 7, "name": "Someone Else", "job": "Gaffer"}
                ]}]}"#,
        )
        .expect("the answer parses");
        let episode = season_from(raw, 1).episodes.remove(0);
        let parts: Vec<(&str, &str)> = episode
            .credits
            .iter()
            .map(|credit| (credit.name.as_str(), credit.role.as_str()))
            .collect();
        assert_eq!(parts, [("Ada Moss", "actor"), ("Ben Oak", "director")]);
        assert_eq!(episode.credits[0].character.as_deref(), Some("Nell"));
    }

    #[test]
    fn a_season_says_the_day_it_came_out() {
        let season = |air_date: &str| {
            let raw: RawSeason = serde_json::from_str(&format!(
                r#"{{"id": 9, "air_date": {air_date}, "episodes": []}}"#
            ))
            .expect("the answer parses");
            season_from(raw, 1)
        };
        let dated = season(r#""2021-03-14""#);
        assert_eq!(dated.release_date.as_deref(), Some("2021-03-14"));
        assert_eq!(dated.release_year, Some(2021));
        let undated = season("null");
        assert_eq!((undated.release_date, undated.release_year), (None, None));
    }

    #[test]
    fn another_order_says_where_the_provider_keeps_each_of_its_episodes() {
        let raw: RawOrder = serde_json::from_str(
            r#"{"id": "5f", "name": "Seasons", "groups": [
                {"id": "a2", "name": "Season 2", "order": 2, "episodes": [
                    {"id": 8, "order": 1, "season_number": 1, "episode_number": 26, "name": "Second"},
                    {"id": 7, "order": 0, "season_number": 1, "episode_number": 25}]}]}"#,
        )
        .expect("the answer parses");
        let parts: Vec<_> = raw.groups.into_iter().map(order_part_from).collect();
        assert_eq!(
            parts,
            [OrderPart { external_id: "a2".to_string(), number: 2, places: vec![(1, 25), (1, 26)] }]
        );
    }

    #[test]
    fn a_film_gives_up_what_a_page_shows() {
        let film = details("fr");
        assert_eq!(film.external_id, "111");
        assert_eq!(film.imdb_id.as_deref(), Some("tt7654321"));
        assert_eq!(film.release_year, Some(2019));
        assert_eq!(film.runtime, Some(Millis::new(118 * 60_000)));
        assert_eq!(film.community_rating, Some(7.4));
        assert_eq!(film.genres, vec!["Drame", "Thriller"]);
        assert_eq!(
            film.studios,
            vec![Studio { external_id: "9".to_string(), name: "Invented Pictures".to_string() }]
        );
        assert_eq!(
            film.collection.expect("a collection").name,
            "Harbour Trilogy"
        );
        assert_eq!(film.original_language.as_deref(), Some("eng"));
    }

    #[test]
    fn the_guests_of_a_series_are_everybody_but_its_regulars() {
        let raw: RawEverybodyOfSeries = serde_json::from_value(serde_json::json!({
            "credits": {"cast": [{"id": 1, "name": "Ada Moss", "character": "Nell", "order": 0}]},
            "aggregate_credits": {"cast": [
                {"id": 1, "name": "Ada Moss", "roles": [{"character": "Nell", "episode_count": 30}], "total_episode_count": 30},
                {"id": 2, "name": "Ben Oak", "roles": [{"character": "Visitor", "episode_count": 1}], "total_episode_count": 1},
                {"id": 3, "name": "Cy Reed", "profile_path": "/cy.jpg", "total_episode_count": 5,
                 "roles": [{"character": "Clerk", "episode_count": 1}, {"character": "Judge", "episode_count": 4}]},
                {"id": 4, "name": "Dee Lark", "roles": [{"character": "", "episode_count": 1}], "total_episode_count": 1}
            ]}
        }))
        .expect("the answer parses");
        let told: Vec<_> = guests_from(raw)
            .into_iter()
            .map(|guest| (guest.name, guest.character, guest.ordinal))
            .collect();
        assert_eq!(
            told,
            [
                ("Cy Reed".to_string(), Some("Judge".to_string()), 0),
                ("Ben Oak".to_string(), Some("Visitor".to_string()), 1),
                ("Dee Lark".to_string(), None, 2),
            ]
        );
    }

    #[test]
    fn what_somebody_did_on_a_work_is_gathered_and_told_from_being_a_guest() {
        let raw: RawWorksOfSomebody = serde_json::from_value(serde_json::json!({
            "cast": [
                {"id": 1, "title": "Salt Road", "media_type": "movie", "character": "Camille", "order": 0},
                {"id": 2, "name": "Night Ferry", "media_type": "tv", "character": "The captain", "episode_count": 10},
                {"id": 2, "name": "Night Ferry", "media_type": "tv", "character": "The other captain", "episode_count": 7},
                {"id": 3, "name": "Drawn Town", "media_type": "tv", "character": "Himself (voice)", "episode_count": 1},
                {"id": 4, "title": "Twenty Years On", "media_type": "movie", "character": "Self", "order": 0},
                {"id": 5, "title": "Lookback", "media_type": "movie", "character": "Camille (archive footage)", "order": 3},
                {"id": 6, "name": "The Late Hour", "media_type": "tv", "character": "Self", "episode_count": 9, "genre_ids": [10767]},
                {"id": 7, "title": "Selfridge Lane", "media_type": "movie", "character": "Selfridge", "order": 2}
            ],
            "crew": [
                {"id": 1, "title": "Salt Road", "media_type": "movie", "job": "Director"},
                {"id": 8, "title": "Amber Field", "media_type": "movie", "job": "Producer"}
            ]
        }))
        .expect("the answer parses");
        let told: Vec<(String, Option<i32>, i32, bool, bool)> = career_from(raw)
            .into_iter()
            .map(|one| (one.candidate.external_id, one.billed, one.episodes, one.as_themselves, one.directed))
            .collect();
        let work = |id: &str, billed, episodes, themselves, directed| (id.to_string(), billed, episodes, themselves, directed);
        assert_eq!(
            told,
            [
                work("1", Some(0), 0, false, true),
                work("2", None, 17, false, false),
                work("3", None, 1, true, false),
                work("4", Some(0), 0, true, false),
                work("5", Some(3), 0, true, false),
                work("7", Some(2), 0, false, false),
                work("8", None, 0, false, false),
            ]
        );
    }

    #[test]
    fn the_traits_of_a_work_read_the_same_from_either_catalogue() {
        let read = |catalogue, answer: serde_json::Value| {
            traits_from(serde_json::from_value(answer).expect("the answer parses"), catalogue)
        };
        let lantern = Keyword { id: "12".to_string(), name: "lantern".to_string() };
        let film = read(
            Catalogue::Films,
            serde_json::json!({
                "release_date": "2017-08-24", "original_language": "en",
                "genres": [{"id": 27, "name": "Horreur"}],
                "keywords": {"keywords": [{"id": 12, "name": "lantern"}]},
                "recommendations": {"results": [{"id": 5, "title": "Night Ferry", "media_type": "movie", "genre_ids": [27]}]}
            }),
        );
        assert_eq!((film.release_year, film.original_language.as_deref()), (Some(2017), Some("en")));
        assert_eq!((film.genres, film.keywords), (vec![27], vec![lantern.clone()]));
        assert_eq!(film.beside[0].genres, [27]);
        let series = read(
            Catalogue::Series,
            serde_json::json!({"first_air_date": "2006-10-04", "keywords": {"results": [{"id": 12, "name": "lantern"}]}}),
        );
        assert_eq!((series.release_year, series.keywords), (Some(2006), vec![lantern]));
        assert!(series.beside.is_empty());
    }

    #[test]
    fn a_list_of_both_catalogues_leaves_out_what_is_no_work() {
        let answer = || -> MixedResponse {
            serde_json::from_value(serde_json::json!({"results": [
                {"id": 1, "title": "Salt Road", "media_type": "movie", "vote_average": 7.5, "vote_count": 320},
                {"id": 2, "name": "Night Ferry", "media_type": "tv"},
                {"id": 3, "name": "Ada Moss", "media_type": "person"},
                {"id": 4, "title": "Not Here", "media_type": "movie", "adult": true},
            ]}))
            .expect("the answer parses")
        };
        let told: Vec<(Catalogue, String)> = works_listed(answer(), None)
            .into_iter()
            .map(|work| (work.catalogue, work.title))
            .collect();
        assert_eq!(
            told,
            [(Catalogue::Films, "Salt Road".to_string()), (Catalogue::Series, "Night Ferry".to_string())]
        );
        let first = &works_listed(answer(), None)[0];
        assert_eq!((first.rating, first.votes), (7.5, 320));
    }

    #[test]
    fn only_the_parts_a_page_shows_are_kept() {
        let film = details("fr");
        let roles: Vec<&str> = film
            .credits
            .iter()
            .map(|credit| credit.role.as_str())
            .collect();

        assert_eq!(roles, vec!["actor", "actor", "director", "writer"]);
        assert!(
            !film
                .credits
                .iter()
                .any(|credit| credit.name == "Someone Else"),
            "a full crew runs to hundreds of people and none of them are shown"
        );
        assert_eq!(film.credits[0].character.as_deref(), Some("Camille"));
        assert_eq!(film.credits[0].ordinal, 0);
    }

    #[test]
    fn the_age_rating_comes_from_the_country_that_goes_with_the_language() {
        assert_eq!(details("fr").age_rating_label.as_deref(), Some("12"));
        assert_eq!(
            details("en").age_rating_label.as_deref(),
            Some("R"),
            "a rating means nothing without the country that issued it"
        );
    }

    #[test]
    fn a_missing_rating_for_the_country_falls_back_rather_than_inventing_one() {
        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 1, "release_dates": {"results":
                [{"iso_3166_1": "US", "release_dates": [{"certification": "PG-13"}]}]}}"#,
        )
        .expect("parses");
        assert_eq!(
            details_from(raw, "fr").age_rating_label.as_deref(),
            Some("PG-13")
        );
    }

    #[test]
    fn an_answer_holding_almost_nothing_is_still_read() {
        let raw: DetailsResponse = serde_json::from_str(r#"{"id": 42}"#).expect("parses");
        let film = details_from(raw, "fr");

        assert_eq!(film.external_id, "42");
        assert_eq!(film.title, "");
        assert_eq!(film.runtime, None);
        assert_eq!(film.community_rating, None);
        assert!(film.credits.is_empty());
        assert!(film.trailers.is_empty());
    }

    #[test]
    fn only_trailers_are_taken_for_trailers() {
        let film = details("fr");
        assert_eq!(film.trailers.len(), 1);
        assert_eq!(film.trailers[0].name, "Bande annonce");
        assert!(film.trailers[0].is_official);
        assert_eq!(film.trailers[0].language.as_deref(), Some("fre"));
        assert_eq!(
            film.trailers[0].watch_url().as_deref(),
            Some("https://www.youtube.com/watch?v=abc")
        );
    }

    #[test]
    fn a_runtime_of_zero_is_not_a_runtime() {
        let raw: DetailsResponse =
            serde_json::from_str(r#"{"id": 1, "runtime": 0, "vote_average": 0.0}"#)
                .expect("parses");
        let film = details_from(raw, "fr");
        assert_eq!(film.runtime, None);
        assert_eq!(film.community_rating, None);
    }

    #[test]
    fn a_picture_is_asked_for_at_its_full_size_so_the_sizes_served_stay_ours() {
        let provider = TmdbProvider::new("key").expect("a client");
        assert_eq!(
            provider.image_url("/poster.jpg"),
            "https://image.tmdb.org/t/p/original/poster.jpg"
        );
    }

    #[test]
    fn a_page_showing_pictures_straight_from_the_provider_asks_for_scaled_copies() {
        let provider = TmdbProvider::new("key").expect("a client");
        assert_eq!(
            provider.image_url_at("/poster.jpg", 342),
            "https://image.tmdb.org/t/p/w342/poster.jpg"
        );
        let elsewhere = provider.with_image_base_url("http://pictures.invalid");
        assert_eq!(elsewhere.image_url_at("/poster.jpg", 342), "http://pictures.invalid/poster.jpg");
    }

    #[test]
    fn a_year_is_read_off_a_date_and_never_guessed() {
        assert_eq!(year_of(Some("2019-05-17")), Some(2019));
        assert_eq!(year_of(Some("")), None);
        assert_eq!(year_of(None), None);
        assert_eq!(year_of(Some("bientot")), None);
    }

    #[test]
    fn the_title_image_is_the_one_drawn_in_the_language_of_the_shelf() {
        assert_eq!(
            details("fr").logo_path.as_deref(),
            Some("/french.png"),
            "a shelf kept in one language wants its own title, \
             however well thought of another is"
        );
        assert_eq!(
            details("en").logo_path.as_deref(),
            Some("/english-favourite.png")
        );
    }

    #[test]
    fn a_title_image_the_media_tool_might_not_read_is_not_chosen() {
        assert_ne!(
            details("fr").logo_path.as_deref(),
            Some("/drawn.svg"),
            "reading a drawing needs a piece the media tool is not always \
             built with, so it would show on one machine and not another"
        );
    }

    #[test]
    fn a_title_image_in_a_language_nobody_here_reads_is_left_alone() {
        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 1, "images": {"logos": [
                {"file_path": "/spanish.png", "iso_639_1": "es",
                 "vote_average": 9.5, "vote_count": 50}]}}"#,
        )
        .expect("parses");
        assert_eq!(
            details_from(raw, "fr").logo_path,
            None,
            "a title nobody can read is worse than the title written out"
        );
    }

    #[test]
    fn among_titles_of_the_same_language_the_provider_settles_it() {
        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 1, "images": {"logos": [
                {"file_path": "/seen-once.png", "iso_639_1": "fr",
                 "vote_average": 1.2, "vote_count": 1},
                {"file_path": "/seen-often.png", "iso_639_1": "fr",
                 "vote_average": 1.2, "vote_count": 9}]}}"#,
        )
        .expect("parses");
        assert_eq!(
            details_from(raw, "fr").logo_path.as_deref(),
            Some("/seen-often.png"),
            "two titles rated alike are told apart by how many said so"
        );
    }

    #[test]
    fn a_film_drawn_under_no_title_at_all_simply_has_none() {
        let raw: DetailsResponse = serde_json::from_str(r#"{"id": 1}"#).expect("parses");
        assert_eq!(details_from(raw, "fr").logo_path, None);
    }

    #[test]
    fn trailers_are_asked_for_in_english_behind_the_readers_language() {
        assert_eq!(video_languages("fr-FR"), "fr,en");
        assert_eq!(video_languages("en"), "en");
    }

    #[test]
    fn pictures_are_asked_for_in_the_language_of_the_shelf_in_english_and_in_none() {
        assert_eq!(image_languages("fr"), "fr,en,null");
        assert_eq!(image_languages("fr-FR"), "fr,en,null");
        assert_eq!(
            image_languages("en"),
            "en,null",
            "asking for English twice asks for nothing more"
        );
        assert!(
            image_languages("fr").contains("null"),
            "a wide picture carries no language, and it is among those that \
             the banner is chosen from"
        );
    }

    #[test]
    fn the_banner_is_the_one_put_forward_when_it_is_large_enough() {
        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 1, "backdrop_path": "/chosen.jpg", "images": {"backdrops": [
                 {"file_path": "/chosen.jpg", "width": 1920, "vote_average": 5.0},
                 {"file_path": "/huge.jpg", "width": 3840, "vote_average": 1.0}]}}"#,
        )
        .expect("parses");
        assert_eq!(
            details_from(raw, "fr").backdrop_path.as_deref(),
            Some("/chosen.jpg"),
            "the one its voters chose stands as long as it covers a screen"
        );
    }

    #[test]
    fn a_banner_too_small_for_a_screen_gives_way_to_the_widest_offered() {
        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 1, "backdrop_path": "/small.jpg", "images": {"backdrops": [
                 {"file_path": "/small.jpg", "width": 1280, "vote_average": 9.0},
                 {"file_path": "/wide.jpg", "width": 3840, "vote_average": 1.0},
                 {"file_path": "/middling.jpg", "width": 1920, "vote_average": 8.0}]}}"#,
        )
        .expect("parses");
        assert_eq!(
            details_from(raw, "fr").backdrop_path.as_deref(),
            Some("/wide.jpg"),
            "a banner drawn across a whole screen is read for its size first"
        );
    }

    #[test]
    fn a_film_whose_pictures_say_nothing_of_their_size_keeps_the_one_offered() {
        for answer in [
            r#"{"id": 1, "backdrop_path": "/only.jpg"}"#,
            r#"{"id": 1, "backdrop_path": "/only.jpg", "images": {"backdrops": []}}"#,
            r#"{"id": 1, "backdrop_path": "/only.jpg", "images": {"backdrops": [
                 {"file_path": "/only.jpg"}]}}"#,
        ] {
            let raw: DetailsResponse = serde_json::from_str(answer).expect("parses");
            assert_eq!(
                details_from(raw, "fr").backdrop_path.as_deref(),
                Some("/only.jpg"),
                "nothing known about the set is no reason to drop what was offered"
            );
        }
    }

    #[test]
    fn a_wide_picture_with_words_on_it_is_a_thumb_and_never_the_banner() {
        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 1, "backdrop_path": "/titled-en.jpg", "images": {"backdrops": [
                 {"file_path": "/titled-en.jpg", "iso_639_1": "en", "width": 3840,
                  "vote_average": 9.0},
                 {"file_path": "/titled-fr.jpg", "iso_639_1": "fr", "width": 1280,
                  "vote_average": 2.0},
                 {"file_path": "/plain.jpg", "width": 1920, "vote_average": 1.0}]}}"#,
        )
        .expect("parses");
        let described = details_from(raw, "fr");
        assert_eq!(
            described.backdrop_path.as_deref(),
            Some("/plain.jpg"),
            "a banner has the title drawn over it already, and a second one \
             written into the picture says it twice"
        );
        assert_eq!(
            described.thumb_path.as_deref(),
            Some("/titled-fr.jpg"),
            "the title written on a thumb is read like a title image: in the \
             language of the shelf first"
        );
    }

    #[test]
    fn a_banner_in_a_form_the_tool_cannot_read_is_never_chosen() {
        let raw: DetailsResponse = serde_json::from_str(
            r#"{"id": 1, "backdrop_path": "/small.jpg", "images": {"backdrops": [
                 {"file_path": "/small.jpg", "width": 1280},
                 {"file_path": "/huge.svg", "width": 3840}]}}"#,
        )
        .expect("parses");
        assert_eq!(
            details_from(raw, "fr").backdrop_path.as_deref(),
            Some("/small.jpg"),
            "the widest is no use if nothing here can open it"
        );
    }

    #[test]
    fn only_pictures_any_build_of_the_media_tool_reads_are_kept() {
        assert!(is_readable_picture("/a.png"));
        assert!(is_readable_picture("/a.PNG"));
        assert!(is_readable_picture("/a.jpg"));
        assert!(!is_readable_picture("/a.svg"));
        assert!(!is_readable_picture("/no-extension-at-all"));
    }
}

/// Checks made against the provider itself.
///
/// Left out of the ordinary run: they need the network, and a server that is
/// simply offline must not look like a server that is broken. Run them on
/// purpose with `cargo test -p melyxar-metadata -- --ignored`.
#[cfg(test)]
mod live {
    use super::*;

    #[tokio::test]
    #[ignore = "needs the network"]
    async fn a_key_the_provider_refuses_is_told_apart_from_a_provider_that_is_down() {
        let provider = TmdbProvider::new("definitely-not-a-key").expect("a client");
        let outcome = provider
            .search(Catalogue::Films, "Quiet Harbour", Some(2019), "fr")
            .await;

        match outcome {
            Err(ProviderError::Unauthorised) => {}
            other => panic!("a refused key must be recognised as such, got {other:?}"),
        }
    }

    /// The one thing no invented answer can check: that the provider still
    /// sends title images in the shape read here, and that a well known film
    /// really comes back with one.
    #[tokio::test]
    #[ignore = "needs the network"]
    async fn a_famous_film_really_comes_back_with_a_title_image() {
        let Some(key) = crate::defaults::provider_key() else {
            eprintln!("no key carried here, the provider was not asked");
            return;
        };
        let provider = TmdbProvider::new(key).expect("a client");

        // A film picked from a public catalogue for being well illustrated,
        // and drawn under a title in both languages asked for here.
        let film = provider
            .details(Catalogue::Films, "603", "fr")
            .await
            .expect("the provider answered");

        let path = film.logo_path.expect("a title image came back");
        assert!(
            is_readable_picture(&path),
            "a title image must be in a form any build of the media tool \
             reads, got {path}"
        );
    }

    #[tokio::test]
    #[ignore = "needs the network"]
    async fn a_provider_that_is_not_there_is_a_delay_rather_than_a_failure() {
        let provider = TmdbProvider::new("whatever")
            .expect("a client")
            .with_base_url("https://melyxar.invalid/3");
        let error = provider
            .search(Catalogue::Films, "Quiet Harbour", None, "fr")
            .await
            .expect_err("nothing answers there");

        assert!(
            error.is_worth_retrying(),
            "a provider that is down is tried again later, not given up on"
        );
        assert!(
            !error.to_string().contains("whatever"),
            "a failure must never carry the key into a log"
        );
    }
}
