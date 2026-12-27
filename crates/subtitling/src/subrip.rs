//! A subtitle file in the SubRip form, which is what the server keeps.

use crate::Cue;
use crate::rows::on_rows;
use crate::text::joined;

/// The cues of a file, in the order they come, the rows of each put back
/// together. A block with no timing line that can be read, or with nothing
/// said, is not a cue and is left out.
pub fn parse(subrip: &str) -> Vec<Cue> {
    subrip
        .replace("\r\n", "\n")
        .split("\n\n")
        .filter_map(|block| {
            let mut lines = block.lines().map(str::trim).filter(|line| !line.is_empty());
            let (from_ms, to_ms) = lines.by_ref().find_map(timing)?;
            let text = joined(lines);
            (!text.is_empty()).then_some(Cue { from_ms, to_ms, text })
        })
        .collect()
}

/// The file those cues make, numbered from one, each on one or two rows.
pub fn render(cues: &[Cue]) -> String {
    cues.iter()
        .enumerate()
        .map(|(position, cue)| {
            format!(
                "{}\n{} --> {}\n{}\n\n",
                position + 1,
                timestamp(cue.from_ms),
                timestamp(cue.to_ms),
                on_rows(&cue.text)
            )
        })
        .collect()
}

/// When a cue is shown, from the line of the file that says it.
fn timing(line: &str) -> Option<(u64, u64)> {
    let (from, to) = line.split_once("-->")?;
    Some((milliseconds(from)?, milliseconds(to)?))
}

/// `01:02:03,456` as milliseconds. What follows it on the line, a position on
/// the screen, is not looked at.
fn milliseconds(stamp: &str) -> Option<u64> {
    let mut parts = stamp.split_whitespace().next()?.splitn(3, ':');
    let hours: u64 = parts.next()?.parse().ok()?;
    let minutes: u64 = parts.next()?.parse().ok()?;
    let (seconds, thousandths) = parts.next()?.split_once([',', '.'])?;
    let seconds: u64 = seconds.parse().ok()?;
    let thousandths: u64 = thousandths.parse().ok()?;
    hours
        .checked_mul(3_600)?
        .checked_add(minutes.checked_mul(60)?)?
        .checked_add(seconds)?
        .checked_mul(1_000)?
        .checked_add(thousandths)
}

fn timestamp(milliseconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02},{:03}",
        milliseconds / 3_600_000,
        milliseconds / 60_000 % 60,
        milliseconds / 1_000 % 60,
        milliseconds % 1_000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "1\n00:00:00,000 --> 00:00:11,000\n And so, my fellow Americans.\n\n2\n00:00:11,000 --> 00:00:14,000\n Hello\n there.\n\n";

    #[test]
    fn a_file_is_read_cue_by_cue_and_its_rows_put_together() {
        let cues = parse(FILE);
        assert_eq!(cues.len(), 2);
        assert_eq!((cues[0].from_ms, cues[0].to_ms), (0, 11_000));
        assert_eq!(cues[0].text, "And so, my fellow Americans.");
        assert_eq!(cues[1].text, "Hello there.");
    }

    #[test]
    fn a_file_written_by_a_windows_editor_reads_the_same() {
        assert_eq!(parse(&FILE.replace('\n', "\r\n")), parse(FILE));
    }

    #[test]
    fn what_is_written_is_read_back_and_numbered_from_one() {
        let cues = vec![
            Cue { from_ms: 0, to_ms: 2_500, text: "Hello there.".into() },
            Cue {
                from_ms: 3_723_456,
                to_ms: 3_726_000,
                text: "When we finally got to the lake house, there was nobody there at all.".into(),
            },
        ];
        let written = render(&cues);
        assert!(written.starts_with("1\n00:00:00,000 --> 00:00:02,500\nHello there.\n\n2\n01:02:03,456 --> 01:02:06,000\n"));
        assert!(written.contains("lake house,\nthere was"), "a long cue is on two rows: {written}");
        assert_eq!(parse(&written), cues);
    }

    #[test]
    fn a_block_that_says_nothing_or_has_no_time_is_not_a_cue() {
        assert!(parse("1\n00:00:00,000 --> 00:00:01,000\n\n\nnot a cue at all\n\n").is_empty());
        assert!(parse("1\nsoon --> later\nHello.\n\n").is_empty());
        assert!(parse("99999999999999999999:00:00,000 --> 00:00:01,000\nHello.\n\n").is_empty());
        assert!(parse("").is_empty());
    }

    #[test]
    fn a_position_written_after_the_time_is_passed_over() {
        let cues = parse("1\n00:00:01.500 --> 00:00:02,000 X1:10 X2:20\nHello.\n\n");
        assert_eq!((cues[0].from_ms, cues[0].to_ms), (1_500, 2_000));
    }
}
