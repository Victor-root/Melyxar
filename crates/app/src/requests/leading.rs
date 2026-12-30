//! Which titles go with one title, or with everything an account likes, and
//! in what order. Calculation only, from what the provider says of each.
//!
//! What the provider puts beside a title by itself is fine for some and far
//! off for others: beside a film drawn from a manga it puts police films of
//! forty years before. So its word is one sign among others here, and never
//! the heaviest. What weighs most is what titles are marked with, a school of
//! witches, a dream within a dream, and the fewer works carry a mark the more
//! it says. Fame and ratings only sort what has a tie already: they multiply
//! it and never stand in for it.
//!
//! The weights below were set by measure: against the ratings of a few hundred
//! viewers, part of what each liked was hidden, and what was counted is how
//! much of it came back. Taking what the provider puts beside the titles
//! watched last found 2.6 of 18, this finds 4.6.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use melyxar_metadata::{Candidate, Catalogue, Credited, Keyword, Marked, Traits};

/// The fewest people who must have rated a title for it to be offered, and
/// what they must have thought of it: a page that makes one want to watch
/// does not put forward what nobody liked.
const FEWEST_VOTES: i64 = 40;
const LOWEST_RATING: f64 = 6.0;

/// A rating by few people is worth less than the same one by many: each is
/// read as if this many more had given this one.
const WEIGHED_BY: f64 = 300.0;
const AN_ORDINARY_RATING: f64 = 6.4;

/// The ratings between which one title is told from another, and how many
/// votes, as a power of ten, a title everybody knows has.
const HARDLY_LIKED: f64 = 5.8;
const MUCH_LOVED: f64 = 8.2;
const KNOWN_TO_ALL: f64 = 4.3;

/// How many works a keyword is put on when it says nothing any more, and how
/// much one has to say to be listened to.
const SAYS_NOTHING: f64 = 9000.0;
const SAYS_ENOUGH: f64 = 0.7;

/// Keywords about how a work was made or sold rather than what it is.
const NOT_WHAT_IT_IS: [&str; 24] = [
    "3d",
    "aftercreditsstinger",
    "anthology",
    "based on children's book",
    "based on novel or book",
    "based on play or musical",
    "based on short story",
    "based on young adult novel",
    "black and white",
    "cult film",
    "directorial debut",
    "duringcreditsstinger",
    "ensemble cast",
    "imax",
    "independent film",
    "live action remake",
    "miniseries",
    "post-credits scene",
    "prequel",
    "reboot",
    "remake",
    "sequel",
    "spin off",
    "woman director",
];

/// The provider's number for what is drawn, which nobody who asks for one of
/// the two kinds takes for the other.
const ANIMATION: i64 = 16;
/// And for a documentary, where those shown play nobody.
const DOCUMENTARY: i64 = 99;

/// How much each sign weighs.
struct Weights {
    /// Being put beside it by the provider.
    beside: f64,
    /// Being marked with the same keywords, and how many of the rarest of
    /// them make a full score.
    themes: f64,
    full_score: usize,
    genres: f64,
    language: f64,
    /// How much of the total the least known, and the least liked, lose.
    fame: f64,
    rating: f64,
}

const BY_ONE_TITLE: Weights = Weights {
    beside: 0.4,
    themes: 2.5,
    full_score: 4,
    genres: 1.2,
    language: 0.3,
    fame: 0.5,
    rating: 0.5,
};

const BY_A_TASTE: Weights = Weights {
    beside: 1.0,
    themes: 1.3,
    full_score: 6,
    genres: 1.0,
    language: 0.5,
    fame: 0.7,
    rating: 0.75,
};

/// What ten years between two works take from what ties them.
const EACH_TEN_YEARS: f64 = 0.35;

/// The least tie that makes a title worth showing beside another.
const TIED_ENOUGH: f64 = 0.7;

/// What a director whose films an account watched is worth, and the most the
/// directors of one title are together.
const A_DIRECTOR: f64 = 0.5;
const MOST_FOR_DIRECTORS: f64 = 2.5;

/// How many keywords of a taste are asked about, how many of them count, and
/// how many are borrowed from the last titles liked when the taste is short.
const ASKED_ABOUT: usize = 40;
const COUNTED: usize = 25;
const ENOUGH_SHARED: usize = 12;
const BORROWED_FROM: usize = 6;
const BORROWED_EACH: usize = 6;

/// For a liked title to be named as the reason of another: how much the
/// keywords they share have to say, two rare ones between works of the very
/// same genres, more between others. The provider putting one beside the
/// other counts as one of the two.
const A_GOOD_REASON: f64 = 8.0;
const SAID_BY_THE_PROVIDER: f64 = 4.0;

/// How a title is named at the provider.
pub(super) type Name = (Catalogue, String);

pub(super) fn name_of(candidate: &Candidate) -> Name {
    (candidate.catalogue, candidate.external_id.clone())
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

/// A keyword, and the works of one catalogue it is put on.
#[derive(Debug, Clone)]
pub(super) struct Theme {
    pub keyword: Keyword,
    pub marked: Arc<Marked>,
}

impl Theme {
    /// How much the keyword says: the fewer works carry it, the more.
    fn says(&self) -> f64 {
        let says = (SAYS_NOTHING / f64::from(self.marked.total.max(1))).ln();
        if says > SAYS_ENOUGH { says } else { 0.0 }
    }
}

/// One liked title, and what tells it from the others.
#[derive(Debug, Clone)]
pub(super) struct Liked {
    pub name: Name,
    pub traits: Arc<Traits>,
}

/// A title to offer, and the liked one it goes with best, by its place, when
/// one is close enough to be the reason.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Lead {
    pub candidate: Candidate,
    pub from: Option<usize>,
    score: f64,
}

/// The keywords of a title that say what it is.
pub(super) fn telling(traits: &Traits) -> impl Iterator<Item = &Keyword> {
    traits.keywords.iter().filter(|keyword| !NOT_WHAT_IT_IS.contains(&keyword.name.as_str()))
}

/// What a place down a list is worth: the first ones little less than the
/// first of all.
fn worth_of_place(place: usize) -> f64 {
    1.0 / (place as f64 / 4.0 + 2.0).log2()
}

/// What is left of a tie once the title is seen for how known and how liked
/// it is.
fn seen_for_itself(tie: f64, candidate: &Candidate, weights: &Weights) -> f64 {
    let known = ((candidate.votes.max(1) as f64).log10() / KNOWN_TO_ALL).min(1.0);
    let liked = ((worth_of(candidate) - HARDLY_LIKED) / (MUCH_LOVED - HARDLY_LIKED)).clamp(0.0, 1.0);
    tie * (1.0 - weights.fame * (1.0 - known)) * (1.0 - weights.rating * (1.0 - liked))
}

/// What the themes say together when a title carries the most telling of them.
fn full_score(themes: impl Iterator<Item = f64>, of: usize) -> f64 {
    let mut said: Vec<f64> = themes.collect();
    said.sort_by(|one, other| other.total_cmp(one));
    let full: f64 = said.into_iter().take(of).sum();
    if full > 0.0 { full } else { 1.0 }
}

/// The signs gathered for one title before they are weighed.
struct Signs<'a> {
    candidate: &'a Candidate,
    beside: f64,
    themes: f64,
    directors: f64,
    /// Which of the themes it carries.
    carries: Vec<usize>,
}

/// The titles met so far, each once.
#[derive(Default)]
struct Gathered<'a>(HashMap<&'a str, Signs<'a>>);

impl<'a> Gathered<'a> {
    fn of(&mut self, candidate: &'a Candidate) -> &mut Signs<'a> {
        self.0.entry(&candidate.external_id).or_insert_with(|| Signs {
            candidate,
            beside: 0.0,
            themes: 0.0,
            directors: 0.0,
            carries: Vec::new(),
        })
    }
}

fn best_first(leads: &mut [Lead]) {
    leads.sort_by(|one, other| {
        other
            .score
            .total_cmp(&one.score)
            .then_with(|| one.candidate.external_id.cmp(&other.candidate.external_id))
    });
}

/// The titles that go with one, the closest first. `themes` are its own
/// keywords.
pub(super) fn beside_one(title: &Traits, id: &str, themes: &[Theme]) -> Vec<Candidate> {
    let weights = &BY_ONE_TITLE;
    let mut gathered = Gathered::default();
    for (place, candidate) in title.beside.iter().enumerate().filter(|(_, one)| worth_offering(one)) {
        gathered.of(candidate).beside = worth_of_place(place);
    }
    let full = full_score(themes.iter().map(Theme::says), weights.full_score);
    for theme in themes {
        let says = theme.says() / full;
        for candidate in theme.marked.best_known.iter().filter(|one| worth_offering(one)) {
            gathered.of(candidate).themes += says;
        }
    }

    let mut leads: Vec<Lead> = gathered
        .0
        .into_values()
        .filter(|signs| signs.candidate.external_id != id)
        .filter_map(|signs| {
            let candidate = signs.candidate;
            let shared = shared_genres(&title.genres, &candidate.genres);
            if shared == 0.0 {
                return None;
            }
            let same_language = title.original_language.is_some()
                && title.original_language == candidate.original_language;
            let apart = match (title.release_year, candidate.release_year) {
                (Some(one), Some(other)) => f64::from((one - other).abs()),
                _ => 0.0,
            };
            let tie = weights.beside * signs.beside
                + weights.themes * signs.themes.min(1.0)
                + weights.genres * shared
                + if same_language { weights.language } else { 0.0 };
            let score = seen_for_itself(tie / (1.0 + EACH_TEN_YEARS * apart / 10.0), candidate, weights);
            (score >= TIED_ENOUGH).then(|| Lead { candidate: candidate.clone(), from: None, score })
        })
        .collect();
    best_first(&mut leads);
    leads.into_iter().map(|lead| lead.candidate).collect()
}

/// The keywords of a taste worth asking about: those several liked titles
/// carry, the most shared first, and those of the last ones liked when few are
/// shared.
pub(super) fn shared_keywords(liked: &[Liked]) -> Vec<Keyword> {
    let mut counted: Vec<(&Keyword, usize)> = Vec::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    for keyword in liked.iter().flat_map(|title| telling(&title.traits)) {
        let place = *places.entry(&keyword.id).or_insert(counted.len());
        match counted.get_mut(place) {
            Some((_, times)) => *times += 1,
            None => counted.push((keyword, 1)),
        }
    }
    let mut shared: Vec<(&Keyword, usize)> = counted.into_iter().filter(|(_, times)| *times > 1).collect();
    // The sort keeps the order of those shared as much: the latest first.
    shared.sort_by_key(|(_, times)| std::cmp::Reverse(*times));
    let mut asked: Vec<Keyword> = shared.into_iter().map(|(keyword, _)| keyword.clone()).collect();
    if asked.len() < ENOUGH_SHARED {
        for title in liked.iter().take(BORROWED_FROM) {
            for keyword in telling(&title.traits).take(BORROWED_EACH) {
                if !asked.contains(keyword) {
                    asked.push(keyword.clone());
                }
            }
        }
    }
    asked.truncate(ASKED_ABOUT);
    asked
}

/// The titles of one catalogue that go with everything liked, the best first:
/// `themes` are the keywords of the taste, `directed` what each director met
/// more than once made, with how many titles of theirs were watched.
pub(super) fn beside_all(
    catalogue: Catalogue,
    liked: &[Liked],
    themes: &[Theme],
    directed: &[(i64, Vec<Candidate>)],
) -> Vec<Lead> {
    let weights = &BY_A_TASTE;
    let known: HashSet<&Name> = liked.iter().map(|title| &title.name).collect();
    let of_it: Vec<&Liked> = liked.iter().filter(|title| title.name.0 == catalogue).collect();

    let mut gathered = Gathered::default();
    for title in &of_it {
        for (place, candidate) in title.traits.beside.iter().enumerate().filter(|(_, one)| worth_offering(one)) {
            gathered.of(candidate).beside += worth_of_place(place);
        }
    }

    // A keyword counts for how many liked titles carry it and how much it says.
    let carried = |theme: &Theme| {
        liked.iter().filter(|title| title.traits.keywords.iter().any(|one| one.id == theme.keyword.id)).count()
    };
    let mut weighed: Vec<(usize, f64)> =
        themes.iter().enumerate().map(|(place, theme)| (place, carried(theme) as f64 * theme.says())).collect();
    weighed.retain(|(_, weight)| *weight > 0.0);
    weighed.sort_by(|one, other| other.1.total_cmp(&one.1));
    weighed.truncate(COUNTED);
    let full = full_score(weighed.iter().map(|(_, weight)| *weight), weights.full_score);
    for &(place, weight) in &weighed {
        for candidate in themes[place].marked.best_known.iter().filter(|one| worth_offering(one)) {
            let signs = gathered.of(candidate);
            signs.themes += weight / full;
            signs.carries.push(place);
        }
    }
    for (watched, films) in directed {
        for film in films.iter().filter(|film| film.catalogue == catalogue && worth_offering(film)) {
            gathered.of(film).directors += (*watched as f64).ln_1p();
        }
    }

    let mut genres: HashMap<i64, f64> = HashMap::new();
    for genre in of_it.iter().flat_map(|title| &title.traits.genres) {
        *genres.entry(*genre).or_default() += 1.0;
    }
    let most = genres.values().copied().fold(1.0, f64::max);
    let spoken = |language: &Option<String>| {
        let same = liked.iter().filter(|title| language.is_some() && title.traits.original_language == *language);
        same.count() as f64 / liked.len().max(1) as f64
    };

    let mut leads: Vec<Lead> = gathered
        .0
        .into_values()
        .filter(|signs| !known.contains(&name_of(signs.candidate)))
        .map(|signs| {
            let candidate = signs.candidate;
            let watched: f64 = candidate.genres.iter().filter_map(|genre| genres.get(genre)).sum();
            let tie = weights.beside * signs.beside.ln_1p()
                + weights.themes * signs.themes.min(1.5)
                + A_DIRECTOR * signs.directors.min(MOST_FOR_DIRECTORS)
                + weights.genres * watched / candidate.genres.len().max(1) as f64 / most
                + weights.language * spoken(&candidate.original_language);
            Lead {
                from: closest(candidate, &signs.carries, liked, themes),
                candidate: candidate.clone(),
                score: seen_for_itself(tie, candidate, weights),
            }
        })
        .collect();
    best_first(&mut leads);
    leads
}

/// The liked title of the same catalogue a title goes with best. Nothing when
/// none is close enough for a reason anybody would see.
fn closest(candidate: &Candidate, carries: &[usize], liked: &[Liked], themes: &[Theme]) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (place, title) in liked.iter().enumerate().filter(|(_, title)| title.name.0 == candidate.catalogue) {
        let put_beside = title.traits.beside.iter().any(|one| one.external_id == candidate.external_id);
        let mut said = if put_beside { SAID_BY_THE_PROVIDER } else { 0.0 };
        for theme in carries.iter().map(|&theme| &themes[theme]) {
            if title.traits.keywords.iter().any(|one| one.id == theme.keyword.id) {
                said += theme.says();
            }
        }
        let close = said * shared_genres(&title.traits.genres, &candidate.genres);
        if close >= A_GOOD_REASON && best.is_none_or(|(_, known)| close > known) {
            best = Some((place, close));
        }
    }
    best.map(|(place, _)| place)
}

/// How much two works are of the same genres, from nought to one.
fn shared_genres(one: &[i64], other: &[i64]) -> f64 {
    let one: HashSet<i64> = one.iter().copied().collect();
    let other: HashSet<i64> = other.iter().copied().collect();
    let shared = one.intersection(&other).count() as f64 / one.union(&other).count().max(1) as f64;
    match one.contains(&ANIMATION) == other.contains(&ANIMATION) {
        true => shared,
        false => shared / 2.0,
    }
}

/// Films and series in one list, each kind for as much of it as it is of what
/// is watched.
pub(super) fn mingled<T>(films: Vec<T>, series: Vec<T>, share_of_films: f64) -> Vec<T> {
    let share = [share_of_films, 1.0 - share_of_films];
    let mut lists = [films.into_iter().peekable(), series.into_iter().peekable()];
    let mut taken = [0.0; 2];
    let mut all = Vec::new();
    loop {
        // The one furthest behind its share, among those with anything left.
        let next = (0..2)
            .filter(|&kind| share[kind] > 0.0 && lists[kind].peek().is_some())
            .min_by(|&one, &other| {
                let behind = |kind: usize| (taken[kind] + 1.0) / share[kind];
                behind(one).total_cmp(&behind(other))
            });
        let Some(kind) = next else { return all };
        taken[kind] += 1.0;
        all.extend(lists[kind].next());
    }
}

/// Whether somebody has a part worth going to a work for: among the first
/// billed of a film, or in more than a few episodes of a series, and playing
/// somebody.
pub(super) fn has_a_real_part(credited: &Credited) -> bool {
    let shown = credited.billed.is_some_and(|place| place < 5) || credited.episodes >= 5;
    shown && !credited.as_themselves && !credited.candidate.genres.contains(&DOCUMENTARY)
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

    const CRIME: i64 = 80;
    const HORROR: i64 = 27;

    /// A title well known and well liked, of these genres.
    fn title(id: &str, genres: &[i64]) -> Candidate {
        Candidate {
            external_id: id.to_string(),
            catalogue: Catalogue::Films,
            title: id.to_string(),
            original_title: None,
            release_year: Some(2017),
            overview: None,
            poster_path: Some("/poster.jpg".to_string()),
            popularity: 1.0,
            rating: 7.5,
            votes: 9000,
            genres: genres.to_vec(),
            original_language: Some("en".to_string()),
        }
    }

    fn keyword(name: &str) -> Keyword {
        Keyword { id: name.to_string(), name: name.to_string() }
    }

    fn traits(keywords: &[&str], genres: &[i64], beside: Vec<Candidate>) -> Traits {
        Traits {
            keywords: keywords.iter().map(|name| keyword(name)).collect(),
            genres: genres.to_vec(),
            original_language: Some("en".to_string()),
            release_year: Some(2017),
            beside,
        }
    }

    fn theme(name: &str, total: u32, best_known: Vec<Candidate>) -> Theme {
        Theme { keyword: keyword(name), marked: Arc::new(Marked { total, best_known }) }
    }

    fn liked(id: &str, traits: Traits) -> Liked {
        Liked { name: (Catalogue::Films, id.to_string()), traits: Arc::new(traits) }
    }

    fn ids(titles: &[Candidate]) -> Vec<&str> {
        titles.iter().map(|one| one.external_id.as_str()).collect()
    }

    #[test]
    fn a_title_marked_alike_goes_before_one_the_provider_puts_beside_for_no_reason() {
        let old = Candidate { release_year: Some(1975), ..title("old police film", &[CRIME]) };
        let own = traits(&["death god"], &[HORROR, CRIME], vec![old]);
        let themes = [theme("death god", 40, vec![title("other death god", &[HORROR])])];
        assert_eq!(ids(&beside_one(&own, "own", &themes)), ["other death god"], "forty years and one genre are no tie");
    }

    #[test]
    fn fame_never_stands_in_for_a_tie() {
        let own = traits(&["dream", "city"], &[HORROR], Vec::new());
        let famous = Candidate { votes: 30_000, rating: 8.7, ..title("famous", &[CRIME]) };
        let modest = Candidate { votes: 700, rating: 7.0, ..title("modest", &[HORROR]) };
        let themes = [
            theme("dream", 60, vec![modest]),
            theme("city", 8000, vec![famous, title("own", &[HORROR])]),
        ];
        assert_eq!(ids(&beside_one(&own, "own", &themes)), ["modest"], "and a title never goes with itself");
    }

    #[test]
    fn what_is_drawn_is_not_offered_beside_what_is_filmed_as_readily() {
        let own = traits(&["ghost"], &[HORROR], Vec::new());
        let themes = [theme("ghost", 200, vec![title("drawn", &[HORROR, ANIMATION]), title("filmed", &[HORROR, CRIME])])];
        assert_eq!(ids(&beside_one(&own, "own", &themes)), ["filmed", "drawn"]);
    }

    #[test]
    fn how_a_work_was_made_is_not_what_it_is() {
        let made = traits(&["sequel", "live action remake", "witch"], &[HORROR], Vec::new());
        assert_eq!(telling(&made).map(|one| one.name.as_str()).collect::<Vec<_>>(), ["witch"]);
    }

    #[test]
    fn the_keywords_of_a_taste_are_the_shared_ones_and_the_latest_when_few_are() {
        let all: Vec<Liked> = (0..3)
            .map(|place| {
                let own: Vec<String> = (0..9).map(|word| format!("{place}-{word}")).collect();
                let mut words: Vec<&str> = own.iter().map(String::as_str).collect();
                words.push("witch");
                if place < 2 {
                    words.push("school");
                }
                liked(&place.to_string(), traits(&words, &[HORROR], Vec::new()))
            })
            .collect();
        let asked = shared_keywords(&all);
        assert_eq!((asked[0].name.as_str(), asked[1].name.as_str()), ("witch", "school"));
        assert_eq!(asked.len(), 2 + 3 * BORROWED_EACH);
    }

    #[test]
    fn a_taste_leads_to_what_several_titles_share_and_names_the_closest() {
        let night = liked("night", traits(&["witch", "school"], &[HORROR], vec![title("apart", &[HORROR])]));
        let day = liked("day", traits(&["heist"], &[CRIME], Vec::new()));
        let themes = [
            theme("witch", 90, vec![title("witches", &[HORROR]), title("night", &[HORROR])]),
            theme("school", 300, vec![title("witches", &[HORROR])]),
            theme("heist", 200, vec![title("robbers", &[CRIME])]),
        ];
        let found = beside_all(Catalogue::Films, &[night, day], &themes, &[]);
        let told: Vec<(&str, Option<usize>)> =
            found.iter().map(|lead| (lead.candidate.external_id.as_str(), lead.from)).collect();
        assert_eq!(told[0], ("witches", Some(0)));
        assert!(told.contains(&("robbers", None)), "one keyword is no reason anybody would see");
        assert!(told.contains(&("apart", None)), "nor is being put beside it alone");
        assert!(!told.iter().any(|(id, _)| *id == "night"), "a title liked is not offered");
    }

    #[test]
    fn a_director_met_before_brings_their_other_films_forward() {
        let one = liked("one", traits(&[], &[CRIME], vec![title("plain", &[CRIME])]));
        let directed = [(5, vec![title("theirs", &[CRIME])])];
        let found = beside_all(Catalogue::Films, &[one], &[], &directed);
        assert_eq!(found[0].candidate.external_id, "theirs");
    }

    #[test]
    fn what_nobody_liked_or_nobody_rated_is_not_offered() {
        let poor = Candidate { rating: 5.9, ..title("poor", &[]) };
        let unheard = Candidate { votes: 12, ..title("unheard", &[]) };
        let faceless = Candidate { poster_path: None, ..title("faceless", &[]) };
        assert!([poor, unheard, faceless].iter().all(|one| !worth_offering(one)));
        assert!(worth_offering(&title("fair", &[])));
    }

    #[test]
    fn films_and_series_are_mingled_for_as_much_as_each_is_watched() {
        let mix = |share| mingled(vec!["f"; 6], vec!["s"; 6], share).concat();
        assert_eq!(&mix(0.75)[..8], "fffsfffs");
        assert_eq!(mix(1.0), "ffffff", "a kind nobody watches is not offered");
        assert_eq!(mingled(vec!["f"], vec!["s"; 3], 0.5).concat(), "fsss", "and the rest follows once one runs out");
    }

    #[test]
    fn a_voice_in_one_episode_or_being_oneself_is_no_part() {
        let part = |billed, episodes, as_themselves, genres: &[i64]| Credited {
            candidate: title("work", genres),
            billed,
            episodes,
            as_themselves,
            directed: false,
        };
        assert!(has_a_real_part(&part(Some(0), 0, false, &[CRIME])));
        assert!(has_a_real_part(&part(None, 10, false, &[CRIME])));
        assert!(!has_a_real_part(&part(None, 1, false, &[CRIME])), "a voice in one episode");
        assert!(!has_a_real_part(&part(Some(28), 0, false, &[CRIME])), "a passer-by");
        assert!(!has_a_real_part(&part(Some(0), 0, true, &[CRIME])), "as themselves");
        assert!(!has_a_real_part(&part(Some(0), 0, false, &[DOCUMENTARY])));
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
