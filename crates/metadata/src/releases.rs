//! Where a work is out, read from what the film database says of it: the
//! services that carry it in one country right now, and the days it came out
//! online, on disc and in cinemas. Each of the two has holes the other fills,
//! so they are only ever read together.

use std::collections::HashMap;

use melyxar_core::time::Timestamp;
use serde::Deserialize;

use crate::provider::Catalogue;

/// How long after coming out a work can still be on its way to a country, in
/// days: a year and a half. Past that, nothing known of where it is out is a
/// hole in the data rather than a film still in cinemas.
const STILL_RECENT_DAYS: i64 = 548;

/// How far a work has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Out in the country, online, on disc or on television.
    Out,
    /// Out that way in another country only.
    Abroad,
    /// Shown in cinemas, and out no other way anywhere.
    InCinemas,
    /// Not out at all yet.
    Coming,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Out => "out",
            Self::Abroad => "abroad",
            Self::InCinemas => "cinemas",
            Self::Coming => "coming",
        }
    }
}

/// Where a work is out in one country.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Two letters.
    pub country: &'static str,
    /// The services that show it, paid for by the month or free, the most
    /// used first.
    pub streaming: Vec<String>,
    /// The ones that rent or sell it.
    pub on_demand: Vec<String>,
    pub on_disc: bool,
    /// Nothing when what is known is not enough to say.
    pub stage: Option<Stage>,
}

/// One work, with only what says where it is out.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct RawWhereOut {
    #[serde(default, alias = "first_air_date")]
    release_date: Option<String>,
    #[serde(default)]
    release_dates: RawDates,
    #[serde(default, rename = "watch/providers")]
    services: RawServices,
}

#[derive(Debug, Default, Deserialize)]
struct RawDates {
    #[serde(default)]
    results: Vec<RawCountryDates>,
}

#[derive(Debug, Deserialize)]
struct RawCountryDates {
    #[serde(default)]
    iso_3166_1: String,
    #[serde(default)]
    release_dates: Vec<RawDate>,
}

#[derive(Debug, Deserialize)]
struct RawDate {
    #[serde(default)]
    release_date: String,
    #[serde(default, rename = "type")]
    way: u8,
}

#[derive(Debug, Default, Deserialize)]
struct RawServices {
    #[serde(default)]
    results: HashMap<String, RawOffers>,
}

#[derive(Debug, Default, Deserialize)]
struct RawOffers {
    #[serde(default)]
    flatrate: Vec<RawService>,
    #[serde(default)]
    free: Vec<RawService>,
    #[serde(default)]
    ads: Vec<RawService>,
    #[serde(default)]
    rent: Vec<RawService>,
    #[serde(default)]
    buy: Vec<RawService>,
}

impl RawOffers {
    /// Whether these say the work is out. A work only on sale may be sold
    /// ahead of the day it comes out, which is no proof while that can be.
    fn carry_it(&self, may_be_sold_ahead: bool) -> bool {
        let shown = [&self.flatrate, &self.free, &self.ads, &self.rent];
        shown.iter().any(|offers| !offers.is_empty()) || (!self.buy.is_empty() && !may_be_sold_ahead)
    }
}

#[derive(Debug, Clone, Deserialize)]
struct RawService {
    #[serde(default)]
    provider_name: String,
    #[serde(default)]
    display_priority: i32,
}

/// The numbers the database gives each way of coming out.
const IN_SOME_CINEMAS: u8 = 2;
const IN_CINEMAS: u8 = 3;
const ONLINE: u8 = 4;
const ON_DISC: u8 = 5;
const ON_TELEVISION: u8 = 6;

const CINEMAS: [u8; 2] = [IN_SOME_CINEMAS, IN_CINEMAS];
const AT_HOME: [u8; 3] = [ONLINE, ON_DISC, ON_TELEVISION];

/// The services by name, each once, the most used first. A service sold again
/// under another roof, or cheaper with advertising, goes by a longer name and
/// is the same service: it is named only when it is the only one there.
fn named(offers: &[&[RawService]]) -> Vec<String> {
    let mut services: Vec<RawService> = offers.iter().flat_map(|some| some.iter().cloned()).collect();
    services.sort_by_key(|service| service.display_priority);
    let mut names: Vec<String> = Vec::new();
    for service in services {
        if !service.provider_name.is_empty() && !names.contains(&service.provider_name) {
            names.push(service.provider_name);
        }
    }
    let resold = |name: &String| name.ends_with(" Channel") || name.ends_with(" with Ads");
    if names.iter().any(|name| !resold(name)) {
        names.retain(|name| !resold(name));
    }
    let every = names.clone();
    names.retain(|name| !every.iter().any(|other| name.starts_with(&format!("{other} "))));
    names
}

/// Reads where a work stands in a country on a day.
pub(crate) fn release_from(
    raw: RawWhereOut,
    catalogue: Catalogue,
    country: &'static str,
    now: Timestamp,
) -> Release {
    let day = |at: Timestamp| at.date().to_string();
    let today = day(now);
    let recent_since = day(now - time::Duration::days(STILL_RECENT_DAYS));

    // Days are written year, month, day, so they sort as they stand.
    let came_out = |ways: &[u8], here_only: bool, by: &dyn Fn(&str) -> bool| {
        raw.release_dates
            .results
            .iter()
            .filter(|dates| !here_only || dates.iso_3166_1 == country)
            .flat_map(|dates| &dates.release_dates)
            .any(|date| ways.contains(&date.way) && by(date.release_date.get(..10).unwrap_or_default()))
    };
    let already = |day: &str| !day.is_empty() && day <= today.as_str();
    let later = |day: &str| day > today.as_str();

    let first = raw.release_date.as_deref().filter(|day| !day.is_empty());
    let recent = first.is_some_and(|day| day >= recent_since.as_str());
    let at_home_somewhere = came_out(&AT_HOME, false, &already);
    let may_be_sold_ahead = recent && !at_home_somewhere;

    let offers = raw.services.results.get(country).filter(|offers| offers.carry_it(may_be_sold_ahead));
    let streaming = offers
        .map(|offers| named(&[&offers.flatrate, &offers.free, &offers.ads]))
        .unwrap_or_default();
    let on_demand = offers.map(|offers| named(&[&offers.rent, &offers.buy])).unwrap_or_default();
    let on_disc = came_out(&[ON_DISC], true, &already);
    let out_here = offers.is_some() || came_out(&AT_HOME, true, &already);
    let out_anywhere = out_here
        || at_home_somewhere
        || raw.services.results.values().any(|offers| offers.carry_it(may_be_sold_ahead));

    let stage = match catalogue {
        _ if out_here => Some(Stage::Out),
        _ if out_anywhere => recent.then_some(Stage::Abroad),
        Catalogue::Series => first.filter(|day| later(day)).map(|_| Stage::Coming),
        Catalogue::Films => {
            let awaited_here = came_out(&CINEMAS, true, &later) && !came_out(&CINEMAS, true, &already);
            let shown = match raw.release_dates.results.is_empty() {
                true => first.is_some_and(already),
                false => came_out(&CINEMAS, false, &already),
            };
            match first {
                None => None,
                Some(_) if awaited_here || !shown => recent.then_some(Stage::Coming),
                Some(_) => recent.then_some(Stage::InCinemas),
            }
        }
    };
    Release {
        country,
        streaming,
        on_demand,
        on_disc,
        stage,
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    const NOW: Timestamp = datetime!(2026-12-30 12:00 UTC);

    fn read(catalogue: Catalogue, answer: serde_json::Value) -> Release {
        release_from(serde_json::from_value(answer).expect("the answer parses"), catalogue, "FR", NOW)
    }

    fn film(first: &str, dates: serde_json::Value, services: serde_json::Value) -> Release {
        read(
            Catalogue::Films,
            serde_json::json!({
                "release_date": first,
                "release_dates": {"results": dates},
                "watch/providers": {"results": services},
            }),
        )
    }

    fn day(country: &str, way: u8, day: &str) -> serde_json::Value {
        serde_json::json!({"iso_3166_1": country, "release_dates": [{"type": way, "release_date": format!("{day}T00:00:00.000Z")}]})
    }

    fn service(name: &str, priority: i32) -> serde_json::Value {
        serde_json::json!({"provider_name": name, "display_priority": priority})
    }

    #[test]
    fn a_service_carrying_it_says_it_is_out_even_without_a_day() {
        let out = film("2026-11-20", serde_json::json!([]), serde_json::json!({"FR": {"flatrate": [service("Nimbus", 1)]}}));
        assert_eq!(out.stage, Some(Stage::Out));
        assert_eq!(out.streaming, ["Nimbus"]);
        assert!(!out.on_disc);
    }

    #[test]
    fn a_day_past_says_it_is_out_even_without_a_service() {
        let out = film("2026-07-01", serde_json::json!([day("FR", ON_DISC, "2026-12-01")]), serde_json::json!({}));
        assert_eq!(out.stage, Some(Stage::Out));
        assert!(out.on_disc);
    }

    #[test]
    fn out_elsewhere_only_is_said_of_a_recent_work_and_of_no_other() {
        let dates = |first: &str| serde_json::json!([day("FR", IN_CINEMAS, first), day("US", ONLINE, first)]);
        assert_eq!(film("2026-09-28", dates("2026-09-28"), serde_json::json!({})).stage, Some(Stage::Abroad));
        assert_eq!(film("2009-09-28", dates("2009-09-28"), serde_json::json!({})).stage, None);
        let carried = film("2026-09-28", serde_json::json!([]), serde_json::json!({"US": {"rent": [service("Rentals", 3)]}}));
        assert_eq!(carried.stage, Some(Stage::Abroad));
        assert!(carried.on_demand.is_empty(), "what another country rents is not said to be rented here");
    }

    #[test]
    fn a_film_sold_ahead_of_its_day_is_still_in_cinemas() {
        let sold = serde_json::json!({"US": {"buy": [service("Rentals", 3)]}, "FR": {"buy": [service("Rentals", 3)]}});
        let shown = |first: &str, more: serde_json::Value| {
            let mut dates = vec![day("FR", IN_CINEMAS, first)];
            dates.extend(more.as_array().cloned().unwrap_or_default());
            film(first, serde_json::Value::Array(dates), sold.clone())
        };
        let ahead = shown("2026-12-16", serde_json::json!([]));
        assert_eq!(ahead.stage, Some(Stage::InCinemas));
        assert!(ahead.on_demand.is_empty(), "nothing can be watched there yet");
        let out = shown("2026-09-16", serde_json::json!([day("US", ONLINE, "2026-12-01")]));
        assert_eq!((out.stage, out.on_demand.len()), (Some(Stage::Out), 1));
        assert_eq!(shown("1987-12-16", serde_json::json!([])).stage, Some(Stage::Out), "an old film on sale is out");
    }

    #[test]
    fn a_film_out_nowhere_is_in_cinemas_until_nobody_can_tell() {
        let shown = |first: &str| film(first, serde_json::json!([day("FR", IN_CINEMAS, first)]), serde_json::json!({}));
        assert_eq!(shown("2026-12-16").stage, Some(Stage::InCinemas));
        assert_eq!(shown("1987-12-16").stage, None, "an old film nobody describes is not in cinemas");
    }

    #[test]
    fn a_film_not_shown_here_yet_is_coming() {
        let awaited = serde_json::json!([day("US", IN_CINEMAS, "2026-12-18"), day("FR", IN_CINEMAS, "2027-01-20")]);
        assert_eq!(film("2026-12-18", awaited, serde_json::json!({})).stage, Some(Stage::Coming));
        assert_eq!(film("2027-05-01", serde_json::json!([]), serde_json::json!({})).stage, Some(Stage::Coming));
        let festival = serde_json::json!([day("FR", 1, "2026-09-02")]);
        assert_eq!(film("2026-09-02", festival, serde_json::json!({})).stage, Some(Stage::Coming), "a festival is not cinemas");
        assert_eq!(film("", serde_json::json!([]), serde_json::json!({})).stage, None, "no day at all says nothing");
    }

    #[test]
    fn a_series_is_coming_until_it_airs_and_then_says_only_what_is_known() {
        let series = |first: &str, services: serde_json::Value| {
            read(Catalogue::Series, serde_json::json!({"first_air_date": first, "watch/providers": {"results": services}}))
        };
        assert_eq!(series("2027-02-01", serde_json::json!({})).stage, Some(Stage::Coming));
        assert_eq!(series("2026-10-01", serde_json::json!({})).stage, None);
        assert_eq!(
            series("2026-10-01", serde_json::json!({"US": {"flatrate": [service("Nimbus", 1)]}})).stage,
            Some(Stage::Abroad)
        );
    }

    #[test]
    fn a_service_sold_under_several_names_is_named_once() {
        let offers = |names: &[(&str, i32)]| -> Vec<RawService> {
            names
                .iter()
                .map(|(name, priority)| RawService { provider_name: name.to_string(), display_priority: *priority })
                .collect()
        };
        let sold = offers(&[("Harbour Max Shop Channel", 9), ("Nimbus Standard with Ads", 4), ("Harbour Max", 6), ("Nimbus", 0), ("Nimbus", 0)]);
        assert_eq!(named(&[&sold]), ["Nimbus", "Harbour Max"]);
        let premium = offers(&[("Summit Plus Premium", 2), ("Summit Plus", 5)]);
        assert_eq!(named(&[&premium]), ["Summit Plus"]);
        let resold_only = offers(&[("Lantern Shop Channel", 3)]);
        assert_eq!(named(&[&resold_only]), ["Lantern Shop Channel"], "better than saying nothing");
    }
}
