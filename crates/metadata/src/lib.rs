//! External metadata providers, behind one trait.
//!
//! Everything outside this crate speaks the trait, so the film database can be
//! swapped, doubled or stood in for by a test without anything else changing.
//!
//! Two rules hold here. A provider is asked, never believed blindly: what it
//! returns is data the caller decides about. And a provider that cannot be
//! reached is a delay, never a failure of the library: the scan carries on and
//! the identification is tried again later.

#![forbid(unsafe_code)]

pub mod album_covers;
pub mod deezer;
pub mod defaults;
pub mod imdb;
pub mod lrclib;
pub mod model_files;
pub mod musicbrainz;
pub mod omdb;
pub mod opensubtitles;
pub mod orders;
pub mod pointed;
pub mod provider;
pub mod releases;
pub mod speech_models;
pub mod tmdb;
pub mod translation_models;

pub use provider::{
    best_first, Candidate, Catalogue, Collection, Credit, Credited, Details, EpisodeDetails, Genre, Keyword,
    Listing, Marked, MetadataProvider, OfferedPicture, PersonDetails, PictureKind, ProviderError, SeasonDetails, Studio, Trailer, Traits,
    Whose,
};
pub use omdb::OmdbClient;
pub use orders::{OfferedOrder, OrderPart};
pub use releases::{Release, Stage};
pub use tmdb::TmdbProvider;
