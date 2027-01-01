//! The other ways a provider cuts a series into seasons, and which one the
//! files of a series were numbered by.
//!
//! Files carry the numbers of whoever named them, and catalogues do not agree:
//! one counts a long anime as a single season, another as four; one starts
//! every season again at one, another counts on. A provider keeps the other
//! ways of cutting beside its own, each naming its own episodes in another
//! order, so the right episode can still be told from the number on the disk.
//!
//! A wrong title is worse than none, so an order is only taken on evidence:
//! what the files hold has to fit it better than it fits the provider's own.

/// A season and an episode of it.
pub type Place = (i32, i32);

/// One of the orders a provider offers for a series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedOrder {
    pub external_id: String,
    pub name: String,
}

/// One season of such an order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderPart {
    pub external_id: String,
    pub number: i32,
    /// Where the provider's own order keeps each of its episodes, first to
    /// last.
    pub places: Vec<Place>,
}

/// How much is asked of an order before it is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Asks {
    /// Named after the catalogue most files are numbered by.
    FewerStrangers,
    /// Plainly the seasons of the series, as they aired.
    FewerStrangersToo,
    /// The seasons of one country or one shop: taken only when the files
    /// stop exactly where it does.
    AWholeFit,
}

impl OfferedOrder {
    fn asks(&self) -> Option<Asks> {
        let name = self.name.trim().to_lowercase();
        if name.contains("tvdb") {
            Some(Asks::FewerStrangers)
        } else if matches!(name.as_str(), "season" | "seasons") {
            Some(Asks::FewerStrangersToo)
        } else if name.contains("season") {
            Some(Asks::AWholeFit)
        } else {
            None
        }
    }
}

/// The orders worth reading, the likeliest first.
pub fn worth_reading(offered: Vec<OfferedOrder>) -> Vec<OfferedOrder> {
    let mut kept: Vec<_> = offered.into_iter().filter(|order| order.asks().is_some()).collect();
    kept.sort_by_key(OfferedOrder::asks);
    kept
}

/// Where the provider's own order keeps what the files call `held`.
pub fn place_in(parts: &[OrderPart], held: Place) -> Option<Place> {
    let part = parts.iter().find(|part| part.number == held.0)?;
    part.places.get(usize::try_from(held.1.checked_sub(1)?).ok()?).copied()
}

/// How many of the episodes held an order knows nothing of.
fn strangers(parts: &[OrderPart], held: &[Place]) -> usize {
    held.iter().filter(|place| place_in(parts, **place).is_none()).count()
}

/// Whether the files hold nothing an order lacks, and stop where its seasons
/// stop, the last one held aside, which may still be coming out.
pub fn fits_whole(parts: &[OrderPart], held: &[Place]) -> bool {
    let Some(last) = held.iter().map(|place| place.0).max() else {
        return false;
    };
    strangers(parts, held) == 0
        && parts.iter().filter(|part| part.number < last).all(|part| {
            let reached = held.iter().filter(|place| place.0 == part.number).map(|place| place.1).max();
            reached.is_none_or(|reached| usize::try_from(reached) == Ok(part.places.len()))
        })
}

/// The order the files were numbered by, among those read, the likeliest
/// first: the one that leaves the fewest of the episodes held unknown, and
/// fewer than the `unknown` of the provider's own order.
pub fn the_one_followed(
    read: Vec<(OfferedOrder, Vec<OrderPart>)>,
    held: &[Place],
    unknown: usize,
) -> Option<(OfferedOrder, Vec<OrderPart>)> {
    read.into_iter()
        .filter_map(|(order, parts)| {
            let left = strangers(&parts, held);
            let asks = order.asks()?;
            let taken = left < unknown && (asks < Asks::AWholeFit || fits_whole(&parts, held));
            taken.then_some((left, order, parts))
        })
        // The first of equals, which is the likeliest.
        .min_by_key(|(left, ..)| *left)
        .map(|(_, order, parts)| (order, parts))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(name: &str) -> OfferedOrder {
        OfferedOrder { external_id: name.to_string(), name: name.to_string() }
    }

    /// Seasons of these lengths, cut out of a single season of the provider.
    fn cut(lengths: &[i32]) -> Vec<OrderPart> {
        let mut next = 1;
        lengths
            .iter()
            .zip(1..)
            .map(|(length, number)| {
                let places = (next..next + length).map(|episode| (1, episode)).collect();
                next += length;
                OrderPart { external_id: format!("part-{number}"), number, places }
            })
            .collect()
    }

    fn held(seasons: &[(i32, i32)]) -> Vec<Place> {
        seasons.iter().flat_map(|(season, up_to)| (1..=*up_to).map(|episode| (*season, episode))).collect()
    }

    #[test]
    fn an_order_finds_an_episode_where_the_provider_keeps_it() {
        let parts = cut(&[24, 23]);
        assert_eq!(place_in(&parts, (1, 24)), Some((1, 24)));
        assert_eq!(place_in(&parts, (2, 1)), Some((1, 25)));
        assert_eq!(place_in(&parts, (2, 24)), None);
        assert_eq!(place_in(&parts, (2, 0)), None);
        assert_eq!(place_in(&parts, (3, 1)), None);
    }

    #[test]
    fn only_seasons_are_read_and_the_catalogue_files_follow_first() {
        let offered = ["Story Arcs", "Spanish Seasons", "Seasons", "Absolute", "Aired Order (TheTVDB)"];
        let kept: Vec<_> = worth_reading(offered.map(order).to_vec()).into_iter().map(|order| order.name).collect();
        assert_eq!(kept, ["Aired Order (TheTVDB)", "Seasons", "Spanish Seasons"]);
    }

    #[test]
    fn the_order_taken_leaves_fewer_episodes_unknown_than_the_provider_does() {
        let files = held(&[(1, 24), (2, 10)]);
        let read = || vec![(order("TVDB Order"), cut(&[24, 8])), (order("Seasons"), cut(&[24, 23]))];
        assert_eq!(the_one_followed(read(), &files, 10).expect("one fits").0.name, "Seasons");
        // No better than the provider's own order: that one stands.
        assert!(the_one_followed(vec![(order("TVDB Order"), cut(&[24, 8]))], &files, 2).is_none());
        // Of two as good, the likeliest.
        let equals = vec![(order("TVDB Order"), cut(&[24, 12])), (order("Seasons"), cut(&[24, 23]))];
        assert_eq!(the_one_followed(equals, &files, 10).expect("one fits").0.name, "TVDB Order");
    }

    #[test]
    fn the_seasons_of_one_country_are_taken_only_when_the_files_stop_where_they_do() {
        let spanish = || vec![(order("Spanish Seasons"), cut(&[58, 78, 12]))];
        assert!(the_one_followed(spanish(), &held(&[(1, 58), (2, 78), (3, 4)]), 20).is_some());
        assert!(the_one_followed(spanish(), &held(&[(1, 58), (3, 4)]), 20).is_some(), "a season not held says nothing");
        assert!(the_one_followed(spanish(), &held(&[(1, 50), (2, 78)]), 20).is_none());
    }
}
