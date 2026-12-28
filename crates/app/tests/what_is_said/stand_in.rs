//! What stands in for the program the models run in.
//!
//! It is this very test program, started again by a line of shell: it listens
//! where it is told to and answers the way the real one does, which is all the
//! server ever sees of it.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};

use crate::setup::a_program;

/// What says to this program that it is the stand-in, with what it was told.
const STANDING_IN: &str = "MELYXAR_TEST_STANDS_IN_FOR_LLAMA";
/// The folder its program is in.
const STANDS_IN: &str = "MELYXAR_TEST_STANDS_IN";
/// What it hears in whatever it is given to listen to.
const HEARS: &str = "MELYXAR_TEST_HEARS";
/// The file that, for as long as it is there, keeps it from saying what it
/// hears.
const HELD_BY: &str = "held";
/// How wide what the model that places words makes of each of them is: a number
/// for each moment, and what is left over.
const WIDE: usize = 384;
/// How many moments half a minute holds.
const MOMENTS: usize = 376;

/// The program, listing these cards, one to a line, and hearing this.
pub fn a_llama(folder: &Path, cards: &str, hears: &str) -> PathBuf {
    let this = std::env::current_exe().expect("this program");
    a_program(
        folder,
        "llama-server",
        &format!(
            "if [ \"$1\" = --list-devices ]; then printf 'Available devices:\\n{cards}'; exit 0; fi\n\
             {HEARS}='{hears}' {STANDS_IN}='{}' {STANDING_IN}=\"$*\" exec '{}' --exact stand_in::the_stand_in --nocapture\n",
            folder.display(),
            this.display()
        ),
    )
}

/// Keeps the program of this folder from saying what it hears, until the file
/// answered is removed.
pub fn hold(folder: &Path) -> PathBuf {
    let held = folder.join(HELD_BY);
    std::fs::write(&held, "").expect("written");
    held
}

/// What it is told to hear to fall over whatever it is given to listen to.
pub const FALLS_OVER: &str = "nothing at all";

/// One card, with room for anything.
pub const A_CARD: &str = "  Vulkan0: A card (16384 MiB, 16000 MiB free)\\n";

/// The file of the model that places words, of exactly this size, as far as the
/// server reads it: its last table, which here changes nothing, so that the
/// stand-in says outright which moments it believes in.
pub fn a_model_that_places(path: &Path, bytes: u64) {
    let mut file = b"GGUF".to_vec();
    file.extend(3u32.to_le_bytes());
    file.extend(1u64.to_le_bytes());
    file.extend(0u64.to_le_bytes());
    file.extend(("output.weight".len() as u64).to_le_bytes());
    file.extend(b"output.weight");
    file.extend(2u32.to_le_bytes());
    file.extend((WIDE as u64).to_le_bytes());
    file.extend((MOMENTS as u64).to_le_bytes());
    file.extend(0u32.to_le_bytes());
    file.extend(0u64.to_le_bytes());
    file.resize(file.len().next_multiple_of(32), 0);
    file.extend((0..MOMENTS * WIDE).flat_map(|at| (if at / WIDE == at % WIDE { 1.0f32 } else { 0.0 }).to_le_bytes()));
    std::fs::write(path, file).expect("written");
    std::fs::File::options().write(true).open(path).expect("opened").set_len(bytes).expect("a sparse file");
}

/// Not a test unless it was started as the stand-in: then, one of the three
/// models. It dies on a card, and over what it is told to.
#[tokio::test]
async fn the_stand_in() {
    let Ok(told) = std::env::var(STANDING_IN) else {
        return;
    };
    let hears = std::env::var(HEARS).unwrap_or_default();
    let held = Path::new(&std::env::var(STANDS_IN).unwrap_or_default()).join(HELD_BY);
    let after = |name: &str| {
        let mut words = told.split(' ').skip_while(|word| *word != name);
        words.nth(1).unwrap_or_default().to_string()
    };
    let listener = UnixListener::bind(after("--host")).expect("bound");
    loop {
        let (mut stream, _) = listener.accept().await.expect("somebody asks");
        let (path, body) = asked_on(&mut stream).await;
        let question: Value = serde_json::from_str(&body).unwrap_or_default();
        let answer = match path.as_str() {
            "/health" => json!({}),
            _ if after("--device") != "none" => std::process::exit(9),
            "/tokenize" => {
                let tokens = [7, 9, 9].repeat(words_in(&question["content"]));
                json!({ "tokens": tokens })
            }
            "/embeddings" => json!([{ "index": 0, "embedding": beliefs(words_in(&question["content"]["content"][1]["text"])) }]),
            _ if told.contains("--mmproj") && hears == FALLS_OVER => std::process::exit(9),
            _ if told.contains("--mmproj") => {
                while held.exists() {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                said(&hears)
            }
            _ => said(&translated(&question)),
        };
        let answer = answer.to_string();
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
        let _ = stream.write_all(head.as_bytes()).await;
        let _ = stream.write_all(answer.as_bytes()).await;
    }
}

/// What is asked on this connection: of which path, and the question itself.
async fn asked_on(stream: &mut UnixStream) -> (String, String) {
    let mut asked = Vec::new();
    let mut chunk = [0u8; 1 << 16];
    loop {
        let read = stream.read(&mut chunk).await.expect("read");
        asked.extend_from_slice(&chunk[..read]);
        let Some(head_ends) = asked.windows(4).position(|four| four == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&asked[..head_ends]).into_owned();
        let length = head
            .lines()
            .find_map(|line| line.to_lowercase().strip_prefix("content-length: ").and_then(|length| length.parse().ok()))
            .unwrap_or(0);
        if asked.len() >= head_ends + 4 + length {
            let path = head.split(' ').nth(1).unwrap_or_default().to_string();
            return (path, String::from_utf8_lossy(&asked[head_ends + 4..]).into_owned());
        }
    }
}

fn said(text: &str) -> Value {
    json!({ "choices": [{ "message": { "content": text }, "finish_reason": "stop" }] })
}

/// It shouts what it is given to translate, falls over what it is told to, and
/// answers nothing to what it is told not to understand.
fn translated(question: &Value) -> String {
    let last = question["messages"].as_array().and_then(|messages| messages.last()).expect("a message");
    let said = last["content"].as_str().expect("a text").rsplit("\n\n").next().unwrap_or_default().to_uppercase();
    if said.contains("FALL OVER") {
        std::process::exit(9);
    }
    if said.contains("GIBBERISH") { String::new() } else { said }
}

/// How many words are asked about, each followed by its two marks.
fn words_in(text: &Value) -> usize {
    text.as_str().expect("a text").matches("<timestamp><timestamp>").count()
}

/// Every word a quarter of a second after the one before, sure of itself.
fn beliefs(words: usize) -> Vec<Vec<f32>> {
    let believing = |moment: usize| {
        let mut row = vec![0.0; WIDE];
        row[moment] = 9.0;
        row
    };
    let mut rows = vec![vec![0.0; WIDE]];
    for word in 0..words {
        rows.extend([vec![0.0; WIDE], believing(word * 3), believing(word * 3 + 3)]);
    }
    rows
}
