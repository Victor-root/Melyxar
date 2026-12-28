//! Whether a card can really rebuild a picture, established by trying it.
//!
//! Three things have to be true before a card is used, and only the first can
//! be read anywhere: the tool was built with the hardware path, the machine
//! actually has the device, and the driver on it accepts the work. A build
//! listing a hardware path proves nothing about the second and third, and a
//! container that was never given the device looks exactly like a machine with
//! no card at all.
//!
//! So nothing here is read. A tiny picture is encoded on the card, once, at
//! start-up, for each codec worth having. What the tool printed when it
//! refused is kept word for word, because that sentence is the whole
//! difference between "the card is not being used" and knowing why.
//!
//! Every card of the machine is tried, each through the path it is driven by:
//! the open interface for Intel and AMD cards, Nvidia's own for Nvidia's. A
//! machine can carry one of each, and which of them does the work is a choice
//! made afterwards, among the cards that passed.
//!
//! One trial needs more than pixels. Converting wide gamut colour starts from
//! the numbers describing the screen a film was graded on, so a picture made on
//! the spot is no witness at all: it carries none, the filter refuses it, and
//! the answer would be that no card converts colour. A sample is encoded with
//! those numbers written in, which is the shape a real film arrives in.
//!
//! What every card shares lives here and in the files beside it: what a card
//! is, the search that proves it (`search`), and the trials it is put through
//! (`trials`). The grain of films is proved apart (`grain_search`,
//! `grain_trials`), once somebody wants it gone, and how much of a card that
//! takes is worked out in `pace`. What one maker's cards need lives in the
//! file of the path they are driven by, and nowhere else: `vaapi` for Intel's
//! and AMD's, `cuda` for Nvidia's. Each answers the same list of questions,
//! the `Driver` trait, so a fix made for one maker's cards is made where
//! nothing of another's can be reached, and a path that forgets a question
//! does not build.

mod cuda;
mod grain_search;
mod grain_trials;
mod pace;
mod search;
mod trials;
mod vaapi;

pub use grain_search::GrainSearch;
pub use pace::GrainPace;
pub use search::{CardSearch, Trial};
pub(crate) use trials::{A_GENERATED_PICTURE_SIZE, LOOKED_AT_HEIGHT, TRIAL_HEIGHT};

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use melyxar_core::user::{GrainReduction, WideGamutLevel};
use serde::Serialize;

use crate::grain::{card_filter, Effort};

/// The name the tool gives the card inside one invocation.
const DEVICE_NAME: &str = "card";

/// The name given to the Vulkan device opened on the same card.
const VULKAN_DEVICE_NAME: &str = "vk";

/// The layout of a picture Vulkan makes, and of a subtitle laid on it there.
///
/// One plane, because a picture of two does not come out of Vulkan whole:
/// asked for the encoder's own layout, the colour plane came out empty and
/// the picture green, on an Intel card and on Mesa's Vulkan alike, whether it
/// came down to the processor or passed to the card. Red first, because a
/// picture in the layout that puts blue first came out of Vulkan with the two
/// exchanged, faces turned blue, on an RX 6600 and on Mesa's Vulkan alike.
pub(crate) const VULKAN_LAYOUT: &str = "rgba";

/// What brings the converted picture, once down on the processor, to the
/// layout every encoder takes, in standard range. Done at its final size, it
/// costs little.
const BROUGHT_TO_THE_ENCODERS_LAYOUT: &str = "scale=out_color_matrix=bt709:out_range=tv";

/// The path a card is driven by, which decides everything the tool is told
/// about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CardPath {
    /// The open interface Intel's and AMD's cards are driven by.
    Vaapi,
    /// Nvidia's compute interface.
    Cuda,
}

impl CardPath {
    /// Every path, in the order their cards are tried.
    const ALL: [Self; 2] = [Self::Vaapi, Self::Cuda];

    /// The name the tool knows the path, its devices and its filters by.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vaapi => "vaapi",
            Self::Cuda => "cuda",
        }
    }

    /// Everything this path knows, kept in the one file that knows it.
    pub(crate) fn driver(self) -> &'static dyn Driver {
        match self {
            Self::Vaapi => &vaapi::Vaapi,
            Self::Cuda => &cuda::Cuda,
        }
    }
}

/// What one path knows about the cards it drives.
pub(crate) trait Driver: Sync {
    /// The cards of this machine the path drives, in the order the machine
    /// lists them, not yet asked anything.
    fn find(&self) -> Vec<Card>;

    /// What the tool calls this path's encoders, after the codec.
    fn encoders_are_called(&self) -> &'static str;

    /// The ways this path converts wide gamut colour, best first.
    fn recipes(&self) -> &'static [ToneMapping];

    /// The ways one of its cards may take the grain off a film, best first.
    fn grain_recipes(&self, card: &Card) -> &'static [GrainRecipe];

    /// What to put before the input so the tool opens the card, and reads
    /// the film on it when it does.
    ///
    /// Reading is an option of the input, and an option of the input placed
    /// after it applies to nothing.
    fn opening(&self, card: &Card, reads_the_film: bool, treatment: &Treatment) -> Vec<String>;

    /// The filters the picture goes through.
    ///
    /// Where the picture comes from changes the chain entirely. A film the card
    /// read itself is already up there, and asking to hand it up again is how a
    /// card refuses a film it was reading perfectly well. A film the processor
    /// read has to be handed up first, and in the layout the work needs.
    fn chain(
        &self,
        card: &Card,
        sizing: Sizing,
        treatment: &Treatment,
        reads_the_film: bool,
    ) -> Vec<String>;

    /// What hands the picture back up to the card once it came down to the
    /// processor, for a recipe after which the encoder wants it on the card.
    /// It goes last, after a subtitle the processor lays on the way.
    fn back_up(&self, card: &Card, treatment: &Treatment) -> Option<&'static str>;

    /// Whether the card reads a film in one codec for itself, for what is
    /// then done to its picture.
    fn reads_for(&self, card: &Card, codec: &str, treatment: &Treatment) -> bool;

    /// What the encoder is told about the card it runs on.
    fn encoder_arguments(&self, card: &Card) -> Vec<String>;

    /// What the encoder is told so that a forced key frame starts a segment a
    /// player can read on its own.
    fn key_frame_arguments(&self) -> &'static [&'static str];

    /// Where the server reads how busy the card is.
    fn work_tally(&self, card: &Card) -> WorkTally;

    /// Whether the machine lets the card fall asleep when idle while its maker
    /// is known to come back from that sleep too slowly to rebuild a film.
    /// Read from the machine each time, since it is set outside this server.
    fn left_to_sleep(&self, card: &Card) -> bool;

    /// The layouts a subtitle made of pictures is offered to the card in, in
    /// the order they are tried.
    fn subtitle_layouts(&self) -> &'static [&'static str];

    /// Whether the card's filter brings a subtitle to the size of the picture
    /// itself. When it does not, the server works the size out and the
    /// subtitle arrives at it.
    fn sizes_what_it_lays(&self) -> bool;

    /// The filter graph that lays a subtitle onto the picture on the card.
    ///
    /// `before` is everything done to the picture first: painting the words on
    /// and then shrinking would shrink the words with it.
    fn paint(
        &self,
        picture: &str,
        before: Option<&str>,
        subtitle: i32,
        layout: &str,
        sized: Option<(i32, i32)>,
    ) -> String;
}

/// Where the server reads how busy a card is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkTally {
    /// The tally the driver keeps for each program that has the card open.
    PerHandle,
    /// NVIDIA's management library, asked about the card at this slot on the
    /// machine.
    NvidiaLibrary { slot: String },
}

/// How large the picture comes out of the card's filters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sizing {
    /// Made this tall, keeping its shape.
    pub height: Option<i32>,
    /// Cut out of the larger frame the card hands it on in.
    pub cut: Option<Cut>,
}

/// Where a picture sits in the frame a film carries it in, and how large it
/// comes out once cut from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    /// Its size once made smaller, as the tool would make it.
    pub out: (i32, i32),
}

impl From<Option<i32>> for Sizing {
    fn from(height: Option<i32>) -> Self {
        Self { height, cut: None }
    }
}

impl Sizing {
    /// What a filter that sizes the picture is told, when it is told
    /// anything: the size worked out for a cut picture, since the filter
    /// would otherwise keep the shape of the whole frame.
    pub(crate) fn size(&self) -> Option<String> {
        match self.cut {
            Some(Cut { out: (width, height), .. }) => Some(format!("w={width}:h={height}")),
            None => self.height.map(|height| format!("w=-2:h={height}")),
        }
    }
}

/// What a card does to the picture on its way to its encoder, beyond giving it
/// its size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Treatment {
    /// Its wide gamut colour converted to standard range, as bright as this
    /// says.
    pub tone_map: Option<WideGamutLevel>,
    /// This much of its grain taken off, with this much work.
    pub grain: Option<(GrainReduction, Effort)>,
    /// Handed to the encoder in ten bits rather than eight: what a picture
    /// needs to keep its wide gamut colour, and what keeps a sky smooth once
    /// no grain hides its steps. A picture whose colours are converted comes
    /// out in eight whatever this says.
    pub ten_bits: bool,
}

impl Treatment {
    /// Nothing but its colours converted.
    pub fn converted(brightness: WideGamutLevel) -> Self {
        Self {
            tone_map: Some(brightness),
            ..Self::default()
        }
    }

    /// The layout the encoder is handed the picture in.
    fn layout(&self) -> &'static str {
        match self.ten_bits && self.tone_map.is_none() {
            true => TEN_BITS,
            false => EIGHT_BITS,
        }
    }
}

/// The layouts encoders take, of eight bits and of ten.
const EIGHT_BITS: &str = "nv12";
const TEN_BITS: &str = "p010";

/// How a card takes the grain off a film.
///
/// A recipe for the same reason as the conversion of colours: the filter is
/// one, and runs on Vulkan, but how the picture reaches it and leaves it is
/// each path's business.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GrainRecipe {
    /// The card's own reader reads the film, the picture passes to Vulkan
    /// where it is, and back to the card once cleaned.
    WhereItIs,
    /// Vulkan reads the film, or is handed what the processor read, and the
    /// cleaned picture comes down to the processor on its way to the encoder.
    ThroughVulkan,
}

/// How a card takes the grain off films, and how far it was proved to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GrainRemoval {
    pub recipe: GrainRecipe,
    /// Whether a picture of ten bits goes through whole, which a film keeping
    /// its wide gamut colour needs.
    pub in_ten_bits: bool,
    /// Whether the card then converts the colours of what it cleaned.
    pub before_converting: bool,
    /// The codecs Vulkan was proved to read for it.
    pub read_by_vulkan: BTreeSet<String>,
    pub pace: GrainPace,
}

impl GrainRemoval {
    /// A way of doing it not proved to do anything yet.
    fn unproved(recipe: GrainRecipe) -> Self {
        Self {
            recipe,
            in_ten_bits: false,
            before_converting: false,
            read_by_vulkan: BTreeSet::new(),
            pace: GrainPace::default(),
        }
    }
}

/// How a card converts wide gamut colour to standard range.
///
/// A recipe rather than a yes or a no, because the paths differ in more than
/// the name of a filter: which recipes a path offers, and in which order, is
/// its own business. The first one the card is proved to run is the one it
/// keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToneMapping {
    /// The card's own conversion filter, fed by the card's own reader.
    OwnFilter,
    /// Vulkan on the same card converts, and the picture comes down to the
    /// processor at its final size for the encoder. Vulkan reads the film
    /// itself when it was proved to read a wide gamut one, and the processor
    /// reads it otherwise.
    ThroughVulkan { reads: bool },
    /// Vulkan on the same card converts, and the picture goes back up to the
    /// card for its encoder. Vulkan reads the film itself when it was proved
    /// to read a wide gamut one, and the processor reads it otherwise.
    VulkanBesideTheCard { vulkan_reads: bool },
    /// Vulkan on the same card converts, a subtitle made of pictures is laid
    /// there too, and the picture passes to the card's encoder without ever
    /// coming down. Vulkan reads the film itself when it was proved to read a
    /// wide gamut one, and the processor reads it otherwise.
    VulkanOnTheCard { vulkan_reads: bool },
}

impl ToneMapping {
    /// What the trial of this recipe is called in a report.
    fn trial_name(self) -> &'static str {
        match self {
            Self::OwnFilter => "convert_wide_gamut",
            Self::ThroughVulkan { reads: true } => "convert_wide_gamut_vulkan_reading",
            Self::ThroughVulkan { reads: false } => "convert_wide_gamut_vulkan",
            Self::VulkanBesideTheCard { vulkan_reads: true } => {
                "convert_wide_gamut_vulkan_reading_beside_the_card"
            }
            Self::VulkanBesideTheCard { vulkan_reads: false } => {
                "convert_wide_gamut_vulkan_beside_the_card"
            }
            Self::VulkanOnTheCard { vulkan_reads: true } => {
                "convert_wide_gamut_vulkan_reading_on_the_card"
            }
            Self::VulkanOnTheCard { vulkan_reads: false } => "convert_wide_gamut_vulkan_on_the_card",
        }
    }

    /// Whether the card reads the sample in the trial of this recipe.
    fn read_in_its_trial(self) -> bool {
        match self {
            Self::OwnFilter => false,
            Self::ThroughVulkan { reads } => reads,
            Self::VulkanBesideTheCard { vulkan_reads } | Self::VulkanOnTheCard { vulkan_reads } => {
                vulkan_reads
            }
        }
    }

    /// Whether this recipe converts what the card's own reader reads, which is
    /// what a trial of that reader then runs through.
    fn fed_by_the_cards_own_reader(self) -> bool {
        matches!(self, Self::OwnFilter)
    }

    /// Whether the picture leaves the card once converted.
    pub fn brings_the_picture_down(self) -> bool {
        matches!(
            self,
            Self::ThroughVulkan { .. } | Self::VulkanBesideTheCard { .. }
        )
    }

    /// Whether a subtitle made of pictures is laid by Vulkan, where the
    /// picture is once converted.
    pub fn lays_on_vulkan(self) -> bool {
        matches!(self, Self::VulkanOnTheCard { .. })
    }
}

/// A card this machine can really rebuild a picture on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    pub way: CardPath,
    /// What the card is kept under when it is chosen: its path and where it
    /// sits on the machine. The name of its device file can change from one
    /// start to the next, where it sits does not.
    pub key: String,
    /// What a person calls it.
    pub name: String,
    /// The file opened to reach it, which is also what is checked to say it is
    /// still there.
    pub device: PathBuf,
    /// How the tool is told which card it is: its device file on the open
    /// interface, its number on Nvidia's.
    pub address: String,
    /// Codecs proven to come out of this card, each with the encoder that
    /// produced it. Proven one by one: a build carrying an encoder is not a
    /// driver that accepts it, and this generation of cards differs from the
    /// last one in exactly that.
    pub encoders: BTreeMap<String, String>,
    /// Codecs the card was proved to read for itself.
    ///
    /// Kept apart from what it writes, because they are not the same list and
    /// never have been: a card reads codecs it cannot write, and the generation
    /// that first wrote one had been reading it for years. A film in a codec
    /// that is not here is decoded by the processor and handed up, which works
    /// whatever the film holds.
    pub decoders: BTreeSet<String>,
    /// Whether the card can also make the picture smaller. It nearly always
    /// can; a card that cannot is used at the size of the film rather than not
    /// used at all.
    pub can_scale: bool,
    /// How the card converts wide gamut colour to standard range, when one way
    /// was proved to work on it.
    ///
    /// This is the expensive part of a wide gamut film, so a card without one
    /// is left out of those films entirely and they are rebuilt in software,
    /// where the ceiling on the picture size applies.
    pub tone_mapping: Option<ToneMapping>,
    /// The layout a subtitle made of pictures is handed up to the card in,
    /// when the card was proved to lay one onto a picture.
    ///
    /// Absent when it was not, and a film with such a subtitle is then
    /// rebuilt by the processor: handing the picture down to lay the subtitle
    /// on it and up again was measured to hold gigabytes and to run at a
    /// fraction of real time.
    pub picture_subtitle_layout: Option<String>,
    /// Codecs proved to come out of this card in ten bits, still saying which
    /// wide gamut colours they carry: what a film rebuilt without being
    /// converted is written in.
    pub ten_bit_encoders: BTreeSet<String>,
    /// How the card takes the grain off a film, when one way was proved to.
    /// The one thing not proved as the server starts: [`GrainSearch`] is
    /// asked for it, once somebody wants it.
    pub grain: Option<GrainRemoval>,
}

impl Card {
    /// A card found on the machine and not yet asked anything.
    pub(crate) fn unproved(
        way: CardPath,
        key: String,
        name: String,
        device: PathBuf,
        address: String,
    ) -> Self {
        Self {
            way,
            key,
            name,
            device,
            address,
            encoders: BTreeMap::new(),
            decoders: BTreeSet::new(),
            can_scale: true,
            tone_mapping: None,
            picture_subtitle_layout: None,
            ten_bit_encoders: BTreeSet::new(),
            grain: None,
        }
    }

    /// The layout a subtitle made of pictures is handed up in, when this card
    /// was proved to paint one onto a picture.
    pub fn picture_subtitle_layout(&self) -> Option<&str> {
        self.picture_subtitle_layout.as_deref()
    }

    /// Whether the card was proved to convert wide gamut colour.
    pub fn can_tone_map(&self) -> bool {
        self.tone_mapping.is_some()
    }

    /// The recipe that converts the colours, when they are to be.
    fn conversion(&self, treatment: &Treatment) -> Option<ToneMapping> {
        self.tone_mapping.filter(|_| treatment.tone_map.is_some())
    }

    /// The recipe that takes the grain off, when it is to be.
    fn grain_recipe(&self, treatment: &Treatment) -> Option<GrainRecipe> {
        self.grain
            .as_ref()
            .filter(|_| treatment.grain.is_some())
            .map(|grain| grain.recipe)
    }

    /// Whether the card was proved to take the grain off a film along with
    /// everything else asked of its picture.
    pub fn takes_the_grain_off(&self, treatment: &Treatment) -> bool {
        self.grain.as_ref().is_some_and(|grain| {
            match (treatment.tone_map.is_some(), treatment.ten_bits) {
                (true, _) => grain.before_converting,
                (false, true) => grain.in_ten_bits,
                (false, false) => true,
            }
        })
    }

    /// Whether Vulkan was proved to read a codec for the filter that takes the
    /// grain off, which takes a picture from Vulkan alone. What converts
    /// colours takes one from anywhere, so its trial passes just as well with
    /// the processor reading in Vulkan's place.
    fn vulkan_reads_to_clean(&self, codec: &str) -> bool {
        self.grain
            .as_ref()
            .is_some_and(|grain| grain.read_by_vulkan.contains(codec))
    }

    /// Whether the card was proved to write a codec in ten bits, its wide
    /// gamut colours still told.
    pub fn writes_ten_bits(&self, codec: &str) -> bool {
        self.ten_bit_encoders.contains(codec)
    }

    /// Whether the picture comes down to the processor on its way to the
    /// encoder, which is where a subtitle is then laid on it.
    pub fn brings_the_picture_down(&self, treatment: &Treatment) -> bool {
        match self.conversion(treatment) {
            Some(recipe) => recipe.brings_the_picture_down(),
            None => self.grain_recipe(treatment) == Some(GrainRecipe::ThroughVulkan),
        }
    }

    /// Whether a film with a subtitle made of pictures can be rebuilt here:
    /// the card lays it when it was proved to, and the processor does when
    /// the picture comes down to it anyway, at its final size, which costs
    /// next to nothing.
    pub fn takes_a_picture_subtitle(&self, treatment: &Treatment) -> bool {
        self.picture_subtitle_layout.is_some()
            || self.brings_the_picture_down(treatment)
            || self.lays_on_vulkan(treatment)
    }

    /// Whether a subtitle made of pictures is laid by Vulkan on the card: the
    /// recipe that converts the colours keeps the picture there, and proved it
    /// lays one at its trial.
    pub fn lays_on_vulkan(&self, treatment: &Treatment) -> bool {
        self.conversion(treatment).is_some_and(ToneMapping::lays_on_vulkan)
    }

    /// Whether a film that says its picture sits inside a larger frame can be
    /// read by the card: what follows the reading has to cut it out.
    pub fn cuts_what_it_reads(&self, treatment: &Treatment) -> bool {
        match self.conversion(treatment) {
            // Vulkan's conversion cuts and sizes in one pass.
            Some(recipe) if !recipe.fed_by_the_cards_own_reader() => true,
            _ => self.can_scale && self.grain_recipe(treatment) != Some(GrainRecipe::ThroughVulkan),
        }
    }

    /// The encoder that produces one codec here, when this card produces it.
    pub fn encoder_for(&self, codec: &str) -> Option<&str> {
        self.encoders.get(codec).map(String::as_str)
    }

    /// Whether the card's own reader was proved to read one codec.
    pub fn reads(&self, codec: &str) -> bool {
        self.decoders.contains(codec)
    }

    /// Whether the card reads a film in one codec for itself, given what is
    /// then done to its picture: the recipes that work on Vulkan read it with
    /// something other than the card's own reader.
    pub fn reads_for(&self, codec: &str, treatment: &Treatment) -> bool {
        self.way.driver().reads_for(self, codec, treatment)
    }

    /// Where the server reads how busy the card is.
    pub fn work_tally(&self) -> WorkTally {
        self.way.driver().work_tally(self)
    }

    /// Whether the machine lets it fall asleep when its maker's cards come
    /// back from that sleep too slowly. Reads the machine, so not for a
    /// thread that must not wait.
    pub fn left_to_sleep(&self) -> bool {
        self.way.driver().left_to_sleep(self)
    }

    /// What the encoder is told about the card it runs on.
    pub fn encoder_arguments(&self) -> Vec<String> {
        self.way.driver().encoder_arguments(self)
    }

    /// What the encoder is told so that a forced key frame starts a segment a
    /// player can read on its own.
    pub fn key_frame_arguments(&self) -> &'static [&'static str] {
        self.way.driver().key_frame_arguments()
    }

    /// How much this card keeps away from the processor, compared between
    /// cards when nobody chose one: converting colour first, since a film
    /// that needs it and is refused goes to the processor whole, then painting
    /// subtitles for the same reason, then how many codecs it writes and
    /// reads.
    fn reach(&self) -> (bool, bool, usize, usize) {
        (
            self.can_tone_map(),
            self.picture_subtitle_layout.is_some(),
            self.encoders.len(),
            self.decoders.len(),
        )
    }

    /// What to put before the input so the tool opens the card, and reads the
    /// film on it when it does.
    pub fn opening_arguments(&self, reads_the_film: bool, treatment: &Treatment) -> Vec<String> {
        self.way.driver().opening(self, reads_the_film, treatment)
    }

    /// The filters the picture goes through on the card, handed back up to it
    /// at the end when they brought it down.
    pub fn filters_for(
        &self,
        sizing: impl Into<Sizing>,
        treatment: &Treatment,
        reads_the_film: bool,
    ) -> Vec<String> {
        let mut filters = self.filters_until_it_comes_down(sizing, treatment, reads_the_film);
        filters.extend(self.back_up(treatment).map(str::to_string));
        filters
    }

    /// The same filters, stopped where the picture comes down to the
    /// processor: what a subtitle the processor lays is laid after.
    pub fn filters_until_it_comes_down(
        &self,
        sizing: impl Into<Sizing>,
        treatment: &Treatment,
        reads_the_film: bool,
    ) -> Vec<String> {
        self.way
            .driver()
            .chain(self, sizing.into(), treatment, reads_the_film)
    }

    /// What hands the picture back up to the card after it came down, when
    /// the encoder wants it there.
    pub fn back_up(&self, treatment: &Treatment) -> Option<&'static str> {
        self.way.driver().back_up(self, treatment)
    }
}

/// What the encoder of one codec is called on one path.
fn encoder_name(codec: &str, way: CardPath) -> String {
    format!("{codec}_{}", way.driver().encoders_are_called())
}

/// The card opened under its name and, when it reads the film, the reader
/// the film is read with: the part of an opening every path shares.
///
/// `also` is what a path opens beside the card, `filters_on` the device the
/// filters work on, and `reads_with` the reader and the device it reads on,
/// which are the card's own unless the path says otherwise.
fn opening_with(
    card: &Card,
    also: &[String],
    filters_on: &str,
    reads_with: (&str, &str),
    reads_the_film: bool,
) -> Vec<String> {
    let (reader, device) = reads_with;
    let mut arguments = vec![
        "-init_hw_device".to_string(),
        format!("{}={DEVICE_NAME}:{}", card.way.as_str(), card.address),
    ];
    arguments.extend_from_slice(also);
    arguments.extend(["-filter_hw_device".to_string(), filters_on.to_string()]);
    if reads_the_film {
        arguments.extend([
            "-hwaccel".to_string(),
            reader.to_string(),
            // Without this the card decodes and then hands every frame back
            // down to the processor, which is most of the cost of decoding and
            // all of the point of not doing it there.
            "-hwaccel_output_format".to_string(),
            reader.to_string(),
            "-hwaccel_device".to_string(),
            device.to_string(),
        ]);
    }
    arguments
}

/// Vulkan opened on the card already opened, chosen by the tool as the same
/// card rather than whichever the machine lists first.
fn vulkan_on_the_card() -> Vec<String> {
    vec![
        "-init_hw_device".to_string(),
        format!("vulkan={VULKAN_DEVICE_NAME}@{DEVICE_NAME}"),
    ]
}

/// Vulkan making the picture smaller and converting its colours in one pass,
/// cutting it out of its frame on the way when it comes in one: Vulkan reads
/// none of what the film says about its frame, only what it is told here.
///
/// It comes out in `VULKAN_LAYOUT`, in full range; what follows brings it to
/// the encoder's layout, in standard range.
fn converted_by_vulkan(sizing: Sizing, brightness: WideGamutLevel) -> String {
    let cut = sizing
        .cut
        .map(|cut| {
            format!(
                "crop_x={}:crop_y={}:crop_w={}:crop_h={}:",
                cut.left, cut.top, cut.width, cut.height
            )
        })
        .unwrap_or_default();
    let size = sizing.size().map(|size| format!("{size}:")).unwrap_or_default();
    let colours = crate::wide_gamut::vulkan_colours(brightness);
    let forgets = crate::wide_gamut::FORGETS_THE_FILMS_SCREEN;
    format!("libplacebo={cut}{size}format={VULKAN_LAYOUT}:{colours},{forgets}")
}

/// The same, brought down to the processor at its final size and to the
/// layout every encoder takes.
fn converted_by_vulkan_and_brought_down(
    sizing: Sizing,
    brightness: WideGamutLevel,
) -> Vec<String> {
    vec![
        converted_by_vulkan(sizing, brightness),
        "hwdownload".to_string(),
        format!("format={VULKAN_LAYOUT}"),
        BROUGHT_TO_THE_ENCODERS_LAYOUT.to_string(),
        "format=nv12".to_string(),
    ]
}

/// What hands a picture the processor read up to the device the filters work
/// on, with all its bits: wide gamut colour arrives with ten to a channel, and
/// handed up in eight it would lose exactly what is about to be worked on.
fn handed_up_whole() -> [String; 2] {
    [format!("format={TEN_BITS}"), "hwupload".to_string()]
}

/// Vulkan taking the grain off, and what is left to do of the sizing.
///
/// Made smaller first when it is to be, which is fewer points to clean and
/// takes some of the grain with it. Not a picture still in its frame: Vulkan's
/// own filter cannot cut one out, and what follows does both.
fn cleaned_by_vulkan(
    sizing: Sizing,
    (reduction, effort): (GrainReduction, Effort),
    layout: Option<&str>,
) -> (Vec<String>, Sizing) {
    let mut filters = Vec::new();
    let left = match sizing.cut {
        Some(_) => sizing,
        None => {
            filters.extend(sizing.size().map(|size| format!("scale_vulkan={size}")));
            Sizing::default()
        }
    };
    filters.push(card_filter(reduction, effort, layout));
    (filters, left)
}

/// Vulkan taking the grain off a picture that then comes down to the
/// processor, in the layout the encoder takes.
fn cleaned_by_vulkan_and_brought_down(
    sizing: Sizing,
    grain: (GrainReduction, Effort),
    layout: &str,
    reads_the_film: bool,
) -> Vec<String> {
    let mut filters = Vec::new();
    if !reads_the_film {
        filters.extend(handed_up_whole());
    }
    filters.extend(cleaned_by_vulkan(sizing, grain, Some(layout)).0);
    filters.extend(["hwdownload".to_string(), format!("format={layout}")]);
    filters
}

/// The part of a chain every path shares: the picture handed up when the
/// processor read it, and made smaller on the card by its own filter.
///
/// `layout` is the one the encoder takes, left out for a picture that has more
/// done to it first on the card: that starts from the bits it has.
fn handed_up_and_made_smaller(
    card: &Card,
    sizing: Sizing,
    layout: Option<&str>,
    reads_the_film: bool,
) -> Vec<String> {
    let way = card.way.as_str();
    let mut filters = Vec::new();

    if !reads_the_film {
        filters.extend([
            format!("format={}", layout.unwrap_or(TEN_BITS)),
            "hwupload".to_string(),
        ]);
    }

    // Made smaller first for the same reason as in software: converting
    // colours is the most expensive thing done to a picture, so doing it on
    // fewer pixels costs less.
    //
    // A picture cut out of its frame is always given its size: the card's
    // filter reads the cut the film asks for, but would size what comes out by
    // the whole frame, and stretch the picture to it.
    match (sizing.size().filter(|_| card.can_scale), layout) {
        // Something else leaves the picture in the layout the encoder takes,
        // so the resize before it must not throw away the bits it works from.
        (Some(size), None) => filters.push(format!("scale_{way}={size}")),
        (Some(size), Some(layout)) => {
            filters.push(format!("scale_{way}={size}:format={layout}"));
        }
        // A film the card read itself is handed over in the layout it was
        // written in, and anything worth a card is written with ten bits to a
        // channel where the encoder takes eight. One more pass on the card
        // costs nothing measurable; leaving it out is a refusal in the middle
        // of somebody's film.
        (None, Some(layout)) if reads_the_film => {
            filters.push(format!("scale_{way}=format={layout}"));
        }
        (None, _) => {}
    }

    filters
}

/// Cards the tests of every file of this module are run against.
#[cfg(test)]
pub(crate) mod test_cards {
    use super::*;

    /// Nothing done to the picture.
    pub(crate) const PLAIN: Treatment = Treatment {
        tone_map: None,
        grain: None,
        ten_bits: false,
    };

    /// Colours converted, at the step every account starts on.
    pub(crate) const CONVERTED: Treatment = Treatment {
        tone_map: Some(WideGamutLevel::STANDARD),
        ..PLAIN
    };

    /// Its grain taken off, and nothing else.
    pub(crate) const CLEANED: Treatment = Treatment {
        grain: Some((GrainReduction::Normal, Effort::Full)),
        ..PLAIN
    };

    /// What a card is told apart by once it was proved to take the grain off
    /// everything it is asked to.
    pub(crate) fn takes_grain_off(recipe: GrainRecipe) -> Option<GrainRemoval> {
        Some(GrainRemoval {
            recipe,
            in_ten_bits: true,
            before_converting: true,
            read_by_vulkan: ["h264".to_string(), "hevc".to_string()].into_iter().collect(),
            pace: GrainPace::default(),
        })
    }

    /// An Intel card, with a say in what it was proved able to do.
    pub(crate) fn intel(can_scale: bool, can_tone_map: bool) -> Card {
        Card {
            encoders: [
                ("h264".to_string(), "h264_vaapi".to_string()),
                ("av1".to_string(), "av1_vaapi".to_string()),
            ]
            .into_iter()
            .collect(),
            decoders: ["hevc".to_string()].into_iter().collect(),
            can_scale,
            tone_mapping: can_tone_map.then_some(ToneMapping::OwnFilter),
            ..Card::unproved(
                CardPath::Vaapi,
                "vaapi:0000:03:00.0".to_string(),
                "Intel DG2 [Arc A380]".to_string(),
                PathBuf::from("/dev/dri/renderD128"),
                "/dev/dri/renderD128".to_string(),
            )
        }
    }

    /// An Nvidia card that was proved to do what an RTX 3060 does, but convert
    /// colour.
    pub(crate) fn nvidia() -> Card {
        Card {
            encoders: [
                ("h264".to_string(), "h264_nvenc".to_string()),
                ("hevc".to_string(), "hevc_nvenc".to_string()),
            ]
            .into_iter()
            .collect(),
            decoders: ["h264".to_string(), "hevc".to_string(), "av1".to_string()]
                .into_iter()
                .collect(),
            ..Card::unproved(
                CardPath::Cuda,
                "cuda:0000:0c:00.0".to_string(),
                "NVIDIA GeForce RTX 3060".to_string(),
                PathBuf::from("/dev/nvidia0"),
                "0".to_string(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_cards::intel as card;
    use super::*;

    #[test]
    fn a_card_only_offers_a_codec_it_was_proved_to_produce() {
        let card = card(true, true);
        assert_eq!(card.encoder_for("h264"), Some("h264_vaapi"));
        assert_eq!(card.encoder_for("av1"), Some("av1_vaapi"));
        assert_eq!(
            card.encoder_for("hevc"),
            None,
            "a build carrying an encoder is not a driver that accepts it"
        );
    }

    #[test]
    fn every_path_names_its_encoders_its_own_way() {
        assert_eq!(encoder_name("hevc", CardPath::Cuda), "hevc_nvenc");
        assert_eq!(encoder_name("hevc", CardPath::Vaapi), "hevc_vaapi");
    }
}
