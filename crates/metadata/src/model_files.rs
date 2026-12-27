//! The models the server offers, and fetching them.
//!
//! A model is one big file, or a few that only work together. Those of the
//! models the server offers are written down with the address they are
//! published at, their size and their checksum, which is what a download is
//! checked against: a file that is not exactly the one written down is never
//! kept. The address is part of what is written down and never of what is
//! asked, so nobody can make the server fetch anything else.

use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

/// How long a connection may go without answering. The download as a whole
/// has no deadline of its own: the biggest model is five gigabytes, and a
/// slow line is no reason to give up on it halfway.
const SILENCE: Duration = Duration::from_secs(60);
/// How many times in a row a download that brings nothing is tried again.
const TRIES: u32 = 6;

/// One model the server offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// The word the interface and the database know it by.
    pub id: &'static str,
    /// Every file it needs. Two models may share one.
    pub files: &'static [ModelFile],
}

impl Model {
    /// What all its files weigh.
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }
}

/// One file of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFile {
    /// Its name in the server's folder.
    pub name: &'static str,
    /// Where it is published, at the revision the checksum belongs to.
    pub url: &'static str,
    /// What it weighs, to the byte.
    pub bytes: u64,
    /// Its SHA-256, in lower case.
    pub sha256: &'static str,
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("the models could not be reached: {0}")]
    Unreachable(String),
    #[error("the file could not be written: {0}")]
    Unwritable(String),
    #[error("the file received is not the model it was meant to be")]
    NotTheModel,
    #[error("the download was stopped")]
    Stopped,
}

/// Fetches a file to `to`, whole and checked or not at all.
///
/// It is written beside the place it is going, hashed as it arrives, and put
/// in its place with one rename once its size and its checksum are exactly
/// those written down. Anything else removes what was written. A line that
/// drops is taken up again from where it was: five gigabytes started over at
/// each cut would never arrive. `progress` is told how many bytes have
/// arrived, and `stop` is asked between chunks whether to give up.
pub async fn download(
    wanted: &ModelFile,
    to: &Path,
    progress: impl FnMut(u64),
    stop: impl Fn() -> bool,
) -> Result<(), DownloadError> {
    fetch(wanted.url, wanted, to, Duration::from_secs(5), progress, stop).await
}

async fn fetch(
    url: &str,
    wanted: &ModelFile,
    to: &Path,
    pause: Duration,
    mut progress: impl FnMut(u64),
    stop: impl Fn() -> bool,
) -> Result<(), DownloadError> {
    let client = reqwest::Client::builder()
        .read_timeout(SILENCE)
        .connect_timeout(SILENCE)
        .user_agent(concat!("Melyxar/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| DownloadError::Unreachable(error.to_string()))?;

    let written_to = to.with_extension("part");
    let unwritable = |error: std::io::Error| DownloadError::Unwritable(error.to_string());
    let mut file = tokio::fs::File::create(&written_to).await.map_err(unwritable)?;
    let mut arrived = Arrived { hash: Sha256::new(), bytes: 0 };
    let outcome = async {
        let mut tries = 0;
        loop {
            let before = arrived.bytes;
            let outcome = more_of_it(&client, url, wanted.bytes, &mut file, &mut arrived, &mut progress, &stop).await;
            tries = if arrived.bytes > before { 1 } else { tries + 1 };
            match outcome {
                Err(DownloadError::Unreachable(why)) if tries < TRIES => {
                    tracing::debug!(file = wanted.name, why, arrived = arrived.bytes, "the download of a model is taken up again");
                    tokio::time::sleep(pause * tries).await;
                    if stop() {
                        return Err(DownloadError::Stopped);
                    }
                }
                Ok(()) => return file.flush().await.map_err(unwritable),
                Err(error) => return Err(error),
            }
        }
    }
    .await;
    drop(file);

    let checked = outcome.and_then(|()| {
        if arrived.bytes == wanted.bytes && as_hexadecimal(&arrived.hash.finalize()) == wanted.sha256 {
            Ok(())
        } else {
            Err(DownloadError::NotTheModel)
        }
    });
    match checked {
        Ok(()) => tokio::fs::rename(&written_to, to).await.map_err(unwritable),
        Err(error) => {
            let _ = tokio::fs::remove_file(&written_to).await;
            Err(error)
        }
    }
}

/// What has arrived of a model so far.
struct Arrived {
    hash: Sha256,
    bytes: u64,
}

/// Asks for what is missing of a model, and writes it down until it is all
/// there or the line drops.
async fn more_of_it(
    client: &reqwest::Client,
    url: &str,
    whole: u64,
    file: &mut tokio::fs::File,
    arrived: &mut Arrived,
    progress: &mut impl FnMut(u64),
    stop: &impl Fn() -> bool,
) -> Result<(), DownloadError> {
    let unreachable = |error: reqwest::Error| DownloadError::Unreachable(error.to_string());
    let from = arrived.bytes;
    let mut asked = client.get(url);
    if from > 0 {
        asked = asked.header(reqwest::header::RANGE, format!("bytes={from}-"));
    }
    let mut response = asked.send().await.map_err(unreachable)?;
    let expected = if from > 0 { 206 } else { 200 };
    if response.status().as_u16() != expected {
        return Err(DownloadError::Unreachable(format!("the answer was {}", response.status().as_u16())));
    }
    while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
        if stop() {
            return Err(DownloadError::Stopped);
        }
        // More than the model weighs is not the model, and is refused before
        // it fills the disk.
        if arrived.bytes + chunk.len() as u64 > whole {
            return Err(DownloadError::NotTheModel);
        }
        file.write_all(&chunk).await.map_err(|error| DownloadError::Unwritable(error.to_string()))?;
        arrived.hash.update(&chunk);
        arrived.bytes += chunk.len() as u64;
        progress(arrived.bytes);
    }
    // An answer that ends early is a line that dropped, whatever it says.
    if arrived.bytes < whole {
        return Err(DownloadError::Unreachable("the answer ended before the model did".to_string()));
    }
    Ok(())
}

/// Bytes as the text a checksum is written down in.
fn as_hexadecimal(bytes: &[u8]) -> String {
    use std::fmt::Write;

    let mut written = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(written, "{byte:02x}");
    }
    written
}

/// Whether the file on the disk is the one wanted, whole: cheap to ask, and
/// enough to tell one that was put there by a download that finished from one
/// that is missing or was cut. The content was checked when it arrived.
pub fn is_whole(wanted: &ModelFile, file: &Path) -> bool {
    std::fs::metadata(file).is_ok_and(|found| found.is_file() && found.len() == wanted.bytes)
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    /// What the test file weighs and hashes to: the word "hello".
    const HELLO: ModelFile = ModelFile {
        name: "test.gguf",
        url: "",
        bytes: 5,
        sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    };

    /// A server that gives each request the next of these answers: its status,
    /// what it claims to weigh, and what it really sends before hanging up.
    /// Answers what each request asked for from which byte.
    async fn serving(answers: &'static [(&'static str, usize, &'static [u8])]) -> (String, tokio::task::JoinHandle<Vec<Option<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bound");
        let address = listener.local_addr().expect("address");
        let asked = tokio::spawn(async move {
            let mut asked_for = Vec::new();
            for (status, claimed, body) in answers {
                let Ok((mut stream, _)) = listener.accept().await else { break };
                let mut asked = [0u8; 1024];
                let read = stream.read(&mut asked).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&asked[..read]).to_lowercase();
                asked_for.push(head.lines().find_map(|line| line.strip_prefix("range: ").map(str::to_string)));
                let head = format!("HTTP/1.1 {status}\r\nContent-Length: {claimed}\r\nConnection: close\r\n\r\n");
                let _ = stream.write_all(head.as_bytes()).await;
                let _ = stream.write_all(body).await;
            }
            asked_for
        });
        (format!("http://{address}/test.gguf"), asked)
    }

    async fn fetched(url: &str, to: &Path, stop: bool) -> Result<Vec<u64>, DownloadError> {
        let mut told = Vec::new();
        fetch(url, &HELLO, to, Duration::ZERO, |done| told.push(done), || stop).await.map(|()| told)
    }

    #[tokio::test]
    async fn the_model_is_kept_once_it_is_exactly_the_one_written_down() {
        let folder = tempfile::tempdir().expect("folder");
        let to = folder.path().join(HELLO.name);
        let (url, _) = serving(&[("200 OK", 5, b"hello")]).await;
        let told = fetched(&url, &to, false).await.expect("downloaded");
        assert_eq!(std::fs::read(&to).expect("kept"), b"hello");
        assert_eq!(told.last(), Some(&5));
        assert!(is_whole(&HELLO, &to));
        assert!(!to.with_extension("part").exists());
    }

    #[tokio::test]
    async fn a_line_that_drops_is_taken_up_again_where_it_was() {
        let folder = tempfile::tempdir().expect("folder");
        let to = folder.path().join(HELLO.name);
        let (url, asked) = serving(&[
            ("200 OK", 5, b"he"),
            ("503 Service Unavailable", 0, b""),
            ("206 Partial Content", 3, b"l"),
            ("206 Partial Content", 2, b"lo"),
        ])
        .await;
        let told = fetched(&url, &to, false).await.expect("downloaded");
        assert_eq!(std::fs::read(&to).expect("kept"), b"hello");
        assert_eq!(told, [2, 3, 5]);
        assert_eq!(
            asked.await.expect("served"),
            [None, Some("bytes=2-".into()), Some("bytes=2-".into()), Some("bytes=3-".into())]
        );
    }

    #[tokio::test]
    async fn a_file_that_is_not_the_model_is_never_kept() {
        let folder = tempfile::tempdir().expect("folder");
        let to = folder.path().join(HELLO.name);
        // The right size with something else in it, then too much of it.
        for answer in [&[("200 OK", 5, b"world" as &[u8])], &[("200 OK", 14, b"hello and more" as &[u8])]] {
            let (url, _) = serving(answer).await;
            assert!(matches!(fetched(&url, &to, false).await, Err(DownloadError::NotTheModel)));
        }
        assert!(!to.exists(), "nothing is put in place");
        assert!(!to.with_extension("part").exists(), "and nothing is left beside it");
    }

    #[tokio::test]
    async fn a_download_that_is_stopped_leaves_nothing_and_a_refusal_is_said() {
        let folder = tempfile::tempdir().expect("folder");
        let to = folder.path().join(HELLO.name);
        let (url, _) = serving(&[("200 OK", 5, b"hello")]).await;
        assert!(matches!(fetched(&url, &to, true).await, Err(DownloadError::Stopped)));
        assert!(!to.exists() && !to.with_extension("part").exists());

        let (url, _) = serving(&[("404 Not Found", 0, b"")]).await;
        assert!(matches!(fetched(&url, &to, false).await, Err(DownloadError::Unreachable(_))));
        assert!(!to.with_extension("part").exists());
    }

    /// Every file the server may ever fetch.
    #[test]
    fn what_is_offered_is_pinned_to_a_revision_and_to_a_checksum() {
        let offered = crate::speech_models::MODELS.iter().chain(&crate::translation_models::MODELS);
        for file in offered.flat_map(|model| model.files) {
            assert!(file.url.starts_with("https://huggingface.co/"), "{}", file.url);
            assert!(file.url.ends_with(file.name) && !file.url.contains("/main/"), "{}", file.url);
            assert!(file.sha256.len() == 64 && file.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()), "{}", file.name);
        }
    }

    #[test]
    fn a_file_that_is_missing_or_cut_is_not_a_whole_model() {
        let folder = tempfile::tempdir().expect("folder");
        let file = folder.path().join(HELLO.name);
        assert!(!is_whole(&HELLO, &file));
        std::fs::write(&file, b"hel").expect("written");
        assert!(!is_whole(&HELLO, &file));
        std::fs::write(&file, b"hello").expect("written");
        assert!(is_whole(&HELLO, &file));
    }
}
