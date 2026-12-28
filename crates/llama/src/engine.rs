//! The program, started on a model, asked, and let go of.

use std::collections::VecDeque;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::header::{CONTENT_TYPE, HOST};
use hyper::{Method, Request, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::UnixStream;
use tokio::process::{Child, Command};

use crate::Question;

/// Where the installation script puts the program, which is where it is looked
/// for when the configuration does not say otherwise.
pub const INSTALLED_AT: &str = "/opt/melyxar/llama/llama-server";

/// How long a model may take to be read from the disk. Several gigabytes from
/// a slow disk are minutes; past this it is not slow, it is stuck.
const OPENING_AT_MOST: Duration = Duration::from_secs(600);
/// How long one answer may take, on the slowest machine there is.
const ANSWER_AT_MOST: Duration = Duration::from_secs(300);
/// How often it is asked whether it is ready.
const EVERY: Duration = Duration::from_millis(200);
/// The memory of a card left to everything else, in mebibytes.
const LEFT_ON_THE_CARD: &str = "256";
/// The last things the program said, kept for when it stops.
const LAST_WORDS: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the program could not be started: {0}")]
    Starting(String),
    #[error("the program stopped: {0}")]
    Stopped(String),
    #[error("the program did not answer in time")]
    Silent,
    #[error("the program refused: {0}")]
    Refused(String),
}

/// The program, found on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    path: PathBuf,
}

/// A graphics card a model can run on, as the program sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// The name the program knows it by.
    pub id: String,
    /// The name its maker gave it.
    pub name: String,
    pub free_mebibytes: u64,
}

impl Tool {
    /// Finds the program where the configuration says, else where the
    /// installation script puts it. Nothing when it is not there: the server
    /// runs the same without it, minus what its models do.
    pub fn discover(configured: Option<&Path>) -> Option<Self> {
        let path = configured.unwrap_or(Path::new(INSTALLED_AT)).to_path_buf();
        path.is_file().then_some(Self { path })
    }

    /// The cards it can run a model on, none when there is none or when it
    /// cannot say.
    pub async fn cards(&self) -> Vec<Card> {
        let asked = Command::new(&self.path)
            .arg("--list-devices")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output();
        match tokio::time::timeout(Duration::from_secs(30), asked).await {
            Ok(Ok(output)) => cards_in(&String::from_utf8_lossy(&output.stdout)),
            _ => Vec::new(),
        }
    }
}

/// The cards in what the program lists, one to a line:
/// `  Vulkan0: AMD Radeon RX 6600 (8176 MiB, 7900 MiB free)`.
fn cards_in(listed: &str) -> Vec<Card> {
    listed
        .lines()
        .filter_map(|line| {
            let (id, rest) = line.trim().split_once(": ")?;
            let (name, memory) = rest.rsplit_once(" (")?;
            let free = memory.strip_suffix(" MiB free)")?.rsplit(", ").next()?;
            Some(Card { id: id.to_string(), name: name.to_string(), free_mebibytes: free.parse().ok()? })
        })
        .collect()
}

/// What a model is opened to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Answering what it is asked, in a conversation of `room` units at the
    /// most, its answer included.
    Answering { room: u32 },
    /// Saying what it makes of each unit of a text, `at_once` of them at the
    /// most with the sound before it.
    Reading { at_once: u32 },
}

/// What a model is opened with.
#[derive(Debug, Clone, Copy)]
pub struct Options<'a> {
    pub model: &'a Path,
    /// The part of the model that hears, for one that is given sound.
    pub hearing: Option<&'a Path>,
    pub work: Work,
    /// How many threads of the processor it may take.
    pub threads: usize,
    /// The card it runs on, or nothing for the processor alone.
    pub card: Option<&'a Card>,
}

/// A model, open. Letting go of it closes it, and gives back all the memory it
/// took.
pub struct Engine {
    child: Child,
    folder: Folder,
    said: Arc<Mutex<VecDeque<String>>>,
}

/// A folder of its own for the socket, which only this account may enter,
/// removed with the engine.
struct Folder(PathBuf);

impl Folder {
    fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        // The temporary folder and not the cache: the path of a socket may only
        // be about a hundred characters long, and a cache can be anywhere.
        let name = format!("melyxar-llama-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let path = std::env::temp_dir().join(name);
        std::fs::DirBuilder::new().mode(0o700).create(&path)?;
        Ok(Self(path))
    }

    fn socket(&self) -> PathBuf {
        self.0.join("llama.sock")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Engine {
    /// Starts the program on a model and waits until it is ready to answer.
    pub async fn open(tool: &Tool, options: Options<'_>) -> Result<Self, Error> {
        let starting = |error: std::io::Error| Error::Starting(error.to_string());
        let folder = Folder::new().map_err(starting)?;
        let arguments = arguments(options, &folder.socket());
        tracing::debug!(tool = %tool.path.display(), ?arguments, "llama.cpp is being started");
        let mut child = started(&tool.path, &arguments).map_err(starting)?;

        // What it says is read as it comes: left unread it would fill the pipe,
        // and the program would stop on its next word.
        let said = Arc::new(Mutex::new(VecDeque::with_capacity(LAST_WORDS)));
        if let Some(stderr) = child.stderr.take() {
            let said = said.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
                    if said.len() == LAST_WORDS {
                        said.pop_front();
                    }
                    said.push_back(line);
                }
            });
        }

        let mut engine = Self { child, folder, said };
        let since = Instant::now();
        loop {
            if let Some(why) = engine.stopped() {
                return Err(Error::Starting(why));
            }
            if matches!(engine.request(Method::GET, "/health", Bytes::new()).await, Ok((StatusCode::OK, _))) {
                tracing::debug!(took_ms = since.elapsed().as_millis() as u64, "llama.cpp has its model open");
                return Ok(engine);
            }
            if since.elapsed() > OPENING_AT_MOST {
                return Err(Error::Silent);
            }
            tokio::time::sleep(EVERY).await;
        }
    }

    /// What the program answers to a question, as it wrote it.
    pub async fn ask(&mut self, question: &Question) -> Result<Bytes, Error> {
        let asked = self.request(Method::POST, question.path(), question.body().clone());
        let answered = tokio::time::timeout(ANSWER_AT_MOST, asked).await.map_err(|_| Error::Silent)?;
        match answered {
            Ok((StatusCode::OK, body)) => Ok(body),
            Ok((status, body)) => {
                Err(Error::Refused(format!("{status}: {}", String::from_utf8_lossy(&body[..body.len().min(300)]))))
            }
            // The connection breaks a moment before the program is seen to be
            // gone, and why it went is what is worth saying.
            Err(error) => {
                tokio::time::sleep(EVERY).await;
                Err(Error::Stopped(self.stopped().unwrap_or(error)))
            }
        }
    }

    /// Closes the model and waits for its memory to be given back. Letting go
    /// of it does the first alone: a card looked at right after still says it
    /// is taken.
    pub async fn close(mut self) {
        if let Err(error) = self.child.kill().await {
            tracing::warn!(%error, "llama.cpp could not be stopped");
        }
    }

    /// Why the program is no longer running, or nothing while it is.
    fn stopped(&mut self) -> Option<String> {
        let status = self.child.try_wait().ok()??;
        let said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        let last = said.iter().map(|line| line.trim()).collect::<Vec<_>>().join(" / ");
        Some(if last.is_empty() { status.to_string() } else { format!("{status}: {last}") })
    }

    /// One question over the socket, on a connection of its own: there are few
    /// of them, and nothing to look after between two.
    async fn request(&self, method: Method, path: &str, body: Bytes) -> Result<(StatusCode, Bytes), String> {
        let stream = UnixStream::connect(self.folder.socket()).await.map_err(|error| error.to_string())?;
        let said = |error: hyper::Error| error.to_string();
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await.map_err(said)?;
        tokio::spawn(connection);
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(HOST, "localhost")
            .header(CONTENT_TYPE, "application/json")
            .body(Full::new(body))
            .map_err(|error| error.to_string())?;
        let response = sender.send_request(request).await.map_err(said)?;
        let status = response.status();
        let body = response.into_body().collect().await.map_err(said)?.to_bytes();
        Ok((status, body))
    }
}

/// What the program is told: the model, a socket only this account can reach,
/// one question at a time, and nothing it offers beside answering.
fn arguments(options: Options<'_>, socket: &Path) -> Vec<String> {
    let threads = options.threads.max(1).to_string();
    let mut arguments: Vec<String> = [
        "--model", &options.model.to_string_lossy(),
        "--host", &socket.to_string_lossy(),
        "--parallel", "1",
        "--threads", &threads,
        "--threads-batch", &threads,
        // Left to itself it keeps old conversations in memory, gigabytes of
        // them, for people who would come back to them.
        "--cache-ram", "0",
        "--offline",
        "--no-ui",
        "--no-slots",
        "--log-verbosity", "2",
    ]
    .map(str::to_string)
    .to_vec();
    if let Some(hearing) = options.hearing {
        arguments.extend(["--mmproj".to_string(), hearing.to_string_lossy().into_owned()]);
    }
    match options.work {
        Work::Answering { room } => arguments.extend(["--ctx-size".to_string(), room.to_string()]),
        // What it makes of a text is only given for a text read in one go.
        Work::Reading { at_once } => {
            arguments.extend(["--embeddings", "--pooling", "none"].map(str::to_string));
            for name in ["--ctx-size", "--batch-size", "--ubatch-size"] {
                arguments.extend([name.to_string(), at_once.to_string()]);
            }
        }
    }
    match options.card {
        Some(card) => arguments.extend(["--device", &card.id, "--fit-target", LEFT_ON_THE_CARD].map(str::to_string)),
        None => arguments.extend(["--device", "none"].map(str::to_string)),
    }
    arguments
}

/// The program, started at the lowest priority there is, so that it gives way
/// to everything else the machine is asked to do.
fn started(tool: &Path, arguments: &[String]) -> std::io::Result<Child> {
    let start = |mut command: Command| {
        command
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
    };
    let mut quietly = Command::new("nice");
    quietly.args(["-n", "19"]).arg(tool);
    match start(quietly) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => start(Command::new(tool)),
        started => started,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A model opened on the processor to answer, with nothing particular.
    fn simply(model: &Path) -> Options<'_> {
        Options { model, hearing: None, work: Work::Answering { room: 4_096 }, threads: 2, card: None }
    }

    #[test]
    fn the_cards_are_read_from_what_the_program_lists() {
        let listed = "Available devices:\n  Vulkan0: AMD Radeon RX 6600 XT (RADV NAVI23) (8176 MiB, 2575 MiB free)\n  Vulkan1: Intel(R) Arc(tm) A380 Graphics (DG2) (6088 MiB, 5479 MiB free)\n";
        assert_eq!(
            cards_in(listed),
            [
                Card { id: "Vulkan0".into(), name: "AMD Radeon RX 6600 XT (RADV NAVI23)".into(), free_mebibytes: 2_575 },
                Card { id: "Vulkan1".into(), name: "Intel(R) Arc(tm) A380 Graphics (DG2)".into(), free_mebibytes: 5_479 },
            ]
        );
        assert!(cards_in("Available devices:\n").is_empty());
        assert!(cards_in("error: something (else)\n").is_empty());
    }

    #[test]
    fn it_is_reached_by_a_socket_alone_and_runs_where_it_is_told() {
        let card = Card { id: "Vulkan1".into(), name: "A card".into(), free_mebibytes: 5_000 };
        let options = Options { threads: 0, ..simply(Path::new("/data/model.gguf")) };
        let alone = arguments(options, Path::new("/tmp/x/llama.sock")).join(" ");
        assert!(alone.contains("--model /data/model.gguf") && alone.contains("--host /tmp/x/llama.sock"));
        assert!(alone.contains("--ctx-size 4096") && !alone.contains("--mmproj") && !alone.contains("--embeddings"));
        assert!(alone.contains("--threads 1 "), "at least one thread, whatever was asked: {alone}");
        assert!(alone.contains("--cache-ram 0") && alone.contains("--offline"));
        assert!(alone.ends_with("--device none"));
        let on_a_card = arguments(Options { card: Some(&card), ..options }, Path::new("/tmp/x/llama.sock")).join(" ");
        assert!(on_a_card.contains("--device Vulkan1"));
    }

    #[test]
    fn a_model_that_reads_is_given_its_ears_and_all_it_reads_in_one_go() {
        let options = Options {
            hearing: Some(Path::new("/data/ears.gguf")),
            work: Work::Reading { at_once: 1_024 },
            ..simply(Path::new("/data/model.gguf"))
        };
        let told = arguments(options, Path::new("/tmp/x/llama.sock")).join(" ");
        assert!(told.contains("--mmproj /data/ears.gguf") && told.contains("--embeddings --pooling none"));
        assert!(told.contains("--ctx-size 1024 --batch-size 1024 --ubatch-size 1024"), "{told}");
    }

    #[test]
    fn a_program_that_is_not_there_is_not_found() {
        assert_eq!(Tool::discover(Some(Path::new("/nowhere/llama-server"))), None);
    }

    #[test]
    fn the_folder_of_the_socket_is_closed_to_everybody_else_and_goes_with_the_engine() {
        let folder = Folder::new().expect("made");
        let path = folder.0.clone();
        assert_eq!(std::fs::metadata(&path).expect("there").permissions().mode() & 0o777, 0o700);
        assert!(folder.socket().as_os_str().len() < 100, "a longer path is no socket");
        drop(folder);
        assert!(!path.exists());
    }

    /// A program that says something and stops, the way one does when the
    /// model does not fit.
    #[tokio::test]
    async fn a_program_that_stops_says_why() {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("llama-server");
        std::fs::write(&path, "#!/bin/sh\necho 'not enough memory' >&2\nexit 3\n").expect("written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("runnable");
        let tool = Tool::discover(Some(&path)).expect("found");
        assert!(tool.cards().await.is_empty(), "a program that cannot say has no card");
        match Engine::open(&tool, simply(Path::new("/data/model.gguf"))).await {
            Err(Error::Starting(why)) => assert!(why.contains("not enough memory"), "{why}"),
            Err(other) => panic!("{other}"),
            Ok(_) => panic!("nothing was started"),
        }
    }
}
