//! Which titles what an account liked leads to, and in what order: a title
//! several liked ones lead to goes ahead, then what people thought best of.
//! Calculation only, from the lists the provider gave for each liked title.

use std::collections::HashMap;

use melyxar_metadata::{Candidate, Catalogue};

/// The fewest people who must have rated a title for it to be offered, and
/// what they must have thought of it: a page that makes one want to watch
/// does not put forward what nobody liked.
const FEWEST_VOTES: i64 = 40;
const LOWEST_RATING: f64 = 6.0;

/// A rating by few people is worth less than the same one by many: each is
/// read as if this many more had given this one.
const WEIGHED_BY: f64 = 300.0;
const AN_ORDINARY_RATING: f64 = 6.4;

/// What each further liked title leading to the same one is worth, in points
/// of rating, and what each place down the provider's list takes away.
const EACH_MORE_LEAD: f64 = 0.9;
const EACH_PLACE_DOWN: f64 = 0.03;

/// How a title is named at the provider.
pub(super) type Name = (Catalogue, String);

pub(super) fn name_of(candidate: &Candidate) -> Name {
    (candidate.catalogue, candidate.external_id.clone())
}

/// A title something liked leads to.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Lead {
    pub candidate: Candidate,
    /// The liked titles leading to it, by their place in what was given.
    pub from: Vec<usize>,
    score: f64,
}

/// Whether a title is thought well enough of to be put forward.
pub(super) fn worth_offering(candidate: &Candidate) -> bool {
    candidate.poster_path.is_some() && candidate.votes >= FEWEST_VOTES && candidate.rating >= LOWEST_RATING
}

/// What a title is worth, on the scale of ratings.
pub(super) fn worth_of(candidate: &Candidate) -> f64 {
    let votes = candidate.votes as f64;
    (votes * candidate.rating + WEIGHED_BY * AN_ORDINARY_RATING) / (votes + WEIGHED_BY)
}

/// Every title these lists lead to, best first, each once.
pub(super) fn leads(lists: &[&[Candidate]]) -> Vec<Lead> {
    let mut found: HashMap<Name, (Lead, usize)> = HashMap::new();
    for (liked, list) in lists.iter().enumerate() {
        for (place, candidate) in list.iter().enumerate().filter(|(_, candidate)| worth_offering(candidate)) {
            found
                .entry(name_of(candidate))
                .and_modify(|(lead, best)| {
                    lead.from.push(liked);
                    *best = place.min(*best);
                })
                .or_insert_with(|| {
                    let lead = Lead { candidate: candidate.clone(), from: vec![liked], score: 0.0 };
                    (lead, place)
                });
        }
    }
    let mut leads: Vec<Lead> = found
        .into_values()
        .map(|(mut lead, place)| {
            lead.score = worth_of(&lead.candidate) + EACH_MORE_LEAD * (lead.from.len() - 1) as f64
                - EACH_PLACE_DOWN * place as f64;
            lead
        })
        .collect();
    leads.sort_by(|one, other| {
        other
            .score
            .total_cmp(&one.score)
            .then_with(|| one.candidate.external_id.cmp(&other.candidate.external_id))
    });
    leads
}

/// The same things, begun elsewhere each day, so that what is taken from the
/// front changes from one day to the next.
pub(super) fn turned<T>(mut things: Vec<T>, day: i32, by: usize) -> Vec<T> {
    if !things.is_empty() {
        let turn = day.unsigned_abs() as usize * by % things.len();
        things.rotate_left(turn);
    }
    things
}

/// The three places shown of a run, around the one that is missing: the two
/// before it, or the ones after when it comes too soon.
pub(super) fn around(missing: usize, of: usize) -> std::ops::Range<usize> {
    let end = (missing + 1).max(3).min(of);
    end.saturating_sub(3)..end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(id: &str, rating: f64, votes: i64) -> Candidate {
        Candidate {
            external_id: id.to_string(),
            catalogue: Catalogue::Films,
            title: id.to_string(),
            original_title: None,
            release_year: None,
            overview: None,
            poster_path: Some("/poster.jpg".to_string()),
            popularity: 1.0,
            rating,
            votes,
        }
    }

    fn order(leads: &[Lead]) -> Vec<&str> {
        leads.iter().map(|lead| lead.candidate.external_id.as_str()).collect()
    }

    #[test]
    fn a_title_several_liked_ones_lead_to_goes_ahead_of_a_better_rated_one() {
        let first = [title("best", 8.0, 9000), title("both", 7.4, 9000)];
        let second = [title("both", 7.4, 9000), title("other", 7.0, 9000)];
        let found = leads(&[&first, &second]);
        assert_eq!(order(&found), ["both", "best", "other"]);
        assert_eq!(found[0].from, [0, 1]);
        assert_eq!(found[1].from, [0]);
    }

    #[test]
    fn what_nobody_liked_or_nobody_rated_is_left_out() {
        let mut faceless = title("faceless", 9.0, 9000);
        faceless.poster_path = None;
        let list = [title("poor", 5.9, 9000), title("unheard", 9.5, 12), faceless, title("fair", 6.0, 40)];
        assert_eq!(order(&leads(&[&list])), ["fair"]);
    }

    #[test]
    fn a_rating_by_few_weighs_less_than_a_near_one_by_many() {
        let list = [title("few", 8.4, 45), title("many", 8.0, 12000)];
        assert_eq!(order(&leads(&[&list])), ["many", "few"]);
    }

    #[test]
    fn a_film_and_a_series_of_the_same_number_are_two_titles() {
        let mut series = title("5", 7.0, 500);
        series.catalogue = Catalogue::Series;
        assert_eq!(leads(&[&[title("5", 7.0, 500), series]]).len(), 2);
    }

    #[test]
    fn a_day_later_something_else_comes_first() {
        let things = |day| turned(vec![0, 1, 2, 3, 4, 5, 6], day, 5);
        assert_eq!(things(0), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(things(1), [5, 6, 0, 1, 2, 3, 4]);
        assert_ne!(things(1), things(2));
        assert!(turned(Vec::<i32>::new(), 3, 5).is_empty());
    }

    #[test]
    fn the_missing_one_is_shown_with_what_comes_before_it() {
        assert_eq!(around(2, 3), 0..3);
        assert_eq!(around(4, 9), 2..5);
        assert_eq!(around(0, 5), 0..3);
        assert_eq!(around(1, 2), 0..2);
        assert_eq!(around(0, 1), 0..1);
    }
}
