//! Reading one table of numbers out of a model file.
//!
//! The model that says when words are said is run by a program that gives back
//! what the model makes of each word, one step short of the answer: the last
//! step is a multiplication by a table that is in the model file. This finds
//! that table there. The file is one the server downloaded and checked, and
//! still nothing it says is believed further than the end of it.

use std::fs::File;
use std::io::{BufReader, Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::Path;

/// The longest name or text believed, in bytes: a model carries its whole
/// vocabulary, one short text at a time.
const LONGEST_TEXT: u64 = 1 << 24;
/// The widest and the longest a table is believed to be.
const LARGEST: u64 = 1 << 20;

/// Numbers in rows, the first of them read from a file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Table {
    pub(crate) width: usize,
    pub(crate) numbers: Vec<f32>,
}

impl Table {
    pub(crate) fn rows(&self) -> impl ExactSizeIterator<Item = &[f32]> {
        self.numbers.chunks_exact(self.width)
    }
}

/// How the numbers of a table are written down.
#[derive(Debug, Clone, Copy)]
enum Written {
    Whole,
    Half,
    /// The first half of a whole number.
    Cut,
    /// Thirty two small numbers sharing one scale.
    Eighths,
}

impl Written {
    fn known(kind: u32) -> Option<Self> {
        match kind {
            0 => Some(Self::Whole),
            1 => Some(Self::Half),
            8 => Some(Self::Eighths),
            30 => Some(Self::Cut),
            _ => None,
        }
    }

    /// What a row this wide weighs.
    fn row_bytes(self, width: usize) -> usize {
        match self {
            Self::Whole => width * 4,
            Self::Half | Self::Cut => width * 2,
            Self::Eighths => width / 32 * 34,
        }
    }

    fn read(self, bytes: &[u8], into: &mut Vec<f32>) {
        let by_two = || bytes.as_chunks().0.iter().map(|two| u16::from_le_bytes(*two));
        match self {
            Self::Whole => into.extend(bytes.as_chunks().0.iter().map(|four| f32::from_le_bytes(*four))),
            Self::Half => into.extend(by_two().map(from_half)),
            Self::Cut => into.extend(by_two().map(|bits| f32::from_bits(u32::from(bits) << 16))),
            Self::Eighths => {
                for [low, high, eighths @ ..] in bytes.as_chunks::<34>().0 {
                    let scale = from_half(u16::from_le_bytes([*low, *high]));
                    into.extend(eighths.iter().map(|small| f32::from(small.cast_signed()) * scale));
                }
            }
        }
    }
}

/// A number written in two bytes.
fn from_half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from(bits >> 10 & 0x1F);
    let fraction = f32::from(bits & 0x3FF) / 1_024.0;
    sign * match exponent {
        0 => fraction * 2f32.powi(-14),
        31 if fraction == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + fraction) * 2f32.powi(exponent - 15),
    }
}

/// Reads the first rows of the table called `name`, `at_most` of them.
pub(crate) fn first_rows(model: &Path, name: &str, at_most: usize) -> Result<Table> {
    let mut file = Reader(BufReader::with_capacity(1 << 20, File::open(model)?));
    if &file.bytes::<4>()? != b"GGUF" {
        return Err(not_a_model("it does not start like one"));
    }
    if !(2..=3).contains(&file.u32()?) {
        return Err(not_a_model("it is of a version nobody here knows"));
    }
    let (tables, facts) = (file.u64()?, file.u64()?);
    let mut aligned_on = 32;
    for _ in 0..facts {
        let fact = file.text()?;
        let kind = file.u32()?;
        match (fact.as_slice(), kind) {
            (b"general.alignment", 4) => aligned_on = u64::from(file.u32()?).max(1),
            _ => file.skip_value(kind)?,
        }
    }
    let mut found = None;
    for _ in 0..tables {
        let called = file.text()?;
        let mut sizes = [1u64; 4];
        let dimensions = file.u32()? as usize;
        for at in 0..dimensions {
            *sizes.get_mut(at).ok_or_else(|| not_a_model("a table has too many sides"))? = file.u64()?;
        }
        let (kind, starts_at) = (file.u32()?, file.u64()?);
        if called == name.as_bytes() {
            found = Some((sizes, kind, starts_at));
        }
    }
    let (sizes, kind, starts_at) = found.ok_or_else(|| not_a_model("the table looked for is not in it"))?;
    let written = Written::known(kind).ok_or_else(|| not_a_model("the table is written in a way nobody here reads"))?;
    if sizes[0] == 0 || !sizes[0].is_multiple_of(32) || sizes[0] > LARGEST || sizes[1] > LARGEST || sizes[2] * sizes[3] != 1 {
        return Err(not_a_model("the table is not of a shape that can be"));
    }

    let (width, rows) = (sizes[0] as usize, at_most.min(sizes[1] as usize));
    let after_the_list = file.0.stream_position()?;
    let numbers_at = after_the_list.next_multiple_of(aligned_on).checked_add(starts_at).ok_or_else(|| not_a_model("the table is nowhere"))?;
    file.0.seek(SeekFrom::Start(numbers_at))?;
    let mut bytes = vec![0; written.row_bytes(width) * rows];
    file.0.read_exact(&mut bytes)?;
    let mut numbers = Vec::with_capacity(width * rows);
    written.read(&bytes, &mut numbers);
    Ok(Table { width, numbers })
}

fn not_a_model(why: &str) -> Error {
    Error::new(ErrorKind::InvalidData, format!("the model file cannot be read: {why}"))
}

struct Reader(BufReader<File>);

impl Reader {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut bytes = [0; N];
        self.0.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }

    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.bytes()?))
    }

    fn text(&mut self) -> Result<Vec<u8>> {
        let length = self.u64()?;
        if length > LONGEST_TEXT {
            return Err(not_a_model("a text in it is longer than a text can be"));
        }
        let mut text = vec![0; length as usize];
        self.0.read_exact(&mut text)?;
        Ok(text)
    }

    fn skip(&mut self, bytes: u64) -> Result<()> {
        let by = i64::try_from(bytes).map_err(|_| not_a_model("a list in it is longer than a list can be"))?;
        self.0.seek_relative(by)
    }

    /// Passes over what a fact says, of which nothing here has any use.
    fn skip_value(&mut self, kind: u32) -> Result<()> {
        if kind == 8 {
            let length = self.u64()?;
            return self.skip(length);
        }
        if kind == 9 {
            let (kind, count) = (self.u32()?, self.u64()?);
            return match size_of_value(kind) {
                Some(size) => self.skip(count.checked_mul(size).ok_or_else(|| not_a_model("a list has no end"))?),
                None => (0..count).try_for_each(|_| self.skip_value(kind)),
            };
        }
        let size = size_of_value(kind).ok_or_else(|| not_a_model("a fact is of a kind nobody here knows"))?;
        self.skip(size)
    }
}

/// What a value weighs, for the kinds that always weigh the same.
fn size_of_value(kind: u32) -> Option<u64> {
    match kind {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn text(into: &mut Vec<u8>, said: &str) {
        into.extend((said.len() as u64).to_le_bytes());
        into.extend(said.as_bytes());
    }

    /// A model file holding facts of several kinds, a table nobody asks for,
    /// and one of these numbers, written in this way.
    pub(crate) fn a_model(folder: &Path, name: &str, width: u64, rows: u64, kind: u32, numbers: &[u8]) -> std::path::PathBuf {
        let mut file = b"GGUF".to_vec();
        file.extend(3u32.to_le_bytes());
        file.extend(2u64.to_le_bytes());
        file.extend(4u64.to_le_bytes());
        text(&mut file, "general.name");
        file.extend(8u32.to_le_bytes());
        text(&mut file, "a model");
        text(&mut file, "general.alignment");
        file.extend(4u32.to_le_bytes());
        file.extend(64u32.to_le_bytes());
        text(&mut file, "words");
        file.extend(9u32.to_le_bytes());
        file.extend(8u32.to_le_bytes());
        file.extend(2u64.to_le_bytes());
        text(&mut file, "one");
        text(&mut file, "another");
        text(&mut file, "weights");
        file.extend(9u32.to_le_bytes());
        file.extend(6u32.to_le_bytes());
        file.extend(3u64.to_le_bytes());
        file.extend([0; 12]);
        for (called, sides, kind, at) in [("first", [32, 1], 0u32, 0u64), (name, [width, rows], kind, 128)] {
            text(&mut file, called);
            file.extend(2u32.to_le_bytes());
            file.extend(sides.iter().flat_map(|side: &u64| side.to_le_bytes()));
            file.extend(kind.to_le_bytes());
            file.extend(at.to_le_bytes());
        }
        file.resize(file.len().next_multiple_of(64) + 128, 7);
        file.extend(numbers);
        let path = folder.join("model.gguf");
        std::fs::write(&path, file).expect("written");
        path
    }

    #[test]
    fn a_table_is_found_and_only_the_rows_asked_for_are_read() {
        let folder = tempfile::tempdir().expect("folder");
        let numbers: Vec<u8> = (0..96).flat_map(|at| (at as f32 / 2.0).to_le_bytes()).collect();
        let model = a_model(folder.path(), "output", 32, 3, 0, &numbers);
        let table = first_rows(&model, "output", 2).expect("read");
        assert_eq!((table.width, table.rows().len()), (32, 2));
        assert_eq!(table.rows().last().expect("a row")[..3], [16.0, 16.5, 17.0]);
        assert_eq!(first_rows(&model, "output", 50).expect("read").rows().len(), 3);
        assert!(first_rows(&model, "elsewhere", 2).is_err());
    }

    #[test]
    fn every_way_of_writing_numbers_gives_them_back() {
        let folder = tempfile::tempdir().expect("folder");
        let read = |kind: u32, bytes: Vec<u8>| first_rows(&a_model(folder.path(), "output", 32, 1, kind, &bytes), "output", 1).expect("read").numbers;
        // One and a half, less two, and the smallest there is.
        let half: Vec<u8> = [0x3E00u16, 0xC000, 0x0001].into_iter().chain([0; 29]).flat_map(u16::to_le_bytes).collect();
        assert_eq!(read(1, half)[..3], [1.5, -2.0, 2f32.powi(-24)]);
        let cut: Vec<u8> = [0x3FC0u16, 0xC000].into_iter().chain([0; 30]).flat_map(u16::to_le_bytes).collect();
        assert_eq!(read(30, cut)[..2], [1.5, -2.0]);
        let mut eighths = 0x3800u16.to_le_bytes().to_vec();
        eighths.extend([3u8, 255, 128].into_iter().chain([0; 29]));
        assert_eq!(read(8, eighths)[..4], [1.5, -0.5, -64.0, 0.0]);
    }

    #[test]
    fn what_is_not_a_model_is_refused_and_never_read_past_its_end() {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("model.gguf");
        std::fs::write(&path, "a page that says no").expect("written");
        assert!(first_rows(&path, "output", 1).is_err());

        let whole = std::fs::read(a_model(folder.path(), "output", 32, 1, 0, &[1; 128])).expect("read");
        for length in (0..whole.len()).step_by(7) {
            std::fs::write(&path, &whole[..length]).expect("written");
            assert!(first_rows(&path, "output", 1).is_err(), "cut at {length}");
        }
        let endless = {
            let mut file = whole.clone();
            file[24..32].copy_from_slice(&u64::MAX.to_le_bytes());
            file
        };
        std::fs::write(&path, endless).expect("written");
        assert!(first_rows(&path, "output", 1).is_err());
    }
}
