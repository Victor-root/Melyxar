//! A server whose only library holds personal videos, and what is asked of it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use melyxar_app::AppState;
use melyxar_app::upkeep::{self, UpkeepTask};
use melyxar_config::{Config, Directories, LibraryConfig, MediaToolsConfig, RootConfig};
use melyxar_core::id::MediaSourceId;
use melyxar_core::job::{JobPriority, JobState};
use melyxar_core::library::{Library, LibraryOptions};
use melyxar_core::media::{SubtitleDetails, Track, TrackKind};
use melyxar_core::refresh::RefreshMode;
use melyxar_database::Database;

/// A program of a few lines of shell, in place of the real one.
pub fn a_program(folder: &Path, name: &str, script: &str) -> PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{script}")).expect("the stand-in is written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("made runnable");
    path
}

/// A video with a sound track, and one without.
async fn some_videos(ffmpeg: &Path, folder: &Path) {
    std::fs::create_dir_all(folder).expect("the folder");
    let make = |name: &str, with_sound: bool| {
        let mut making = tokio::process::Command::new(ffmpeg);
        making.args(["-hide_banner", "-loglevel", "error", "-y"]);
        making.args(["-f", "lavfi", "-i", "testsrc2=size=128x72:rate=5:duration=3"]);
        if with_sound {
            making.args(["-f", "lavfi", "-i", "sine=frequency=440:duration=3"]);
        }
        making.args(["-c:v", "libx264", "-preset", "ultrafast"]);
        if with_sound {
            making.args(["-c:a", "aac", "-shortest"]);
        }
        making.arg(folder.join(name));
        making
    };
    for (name, with_sound) in [("Holiday.mkv", true), ("Silent.mkv", false)] {
        assert!(
            make(name, with_sound).status().await.expect("the tool runs").success(),
            "{name} is made"
        );
    }
}

/// A server whose only library holds two personal videos, one with a sound
/// track and one without, scanned, and asks to have them listened to.
pub async fn a_server(directory: &Path, media_tools: MediaToolsConfig) -> (AppState, Library) {
    let root = directory.join("media");
    some_videos(&melyxar_ffmpeg::testing::tools().ffmpeg, &root).await;
    let config = Config {
        directories: Directories {
            data: directory.join("data"),
            cache: directory.join("cache"),
            transcodes: directory.join("cache/transcodes"),
            ..Default::default()
        },
        media_tools,
        libraries: vec![LibraryConfig {
            name: "Home".into(),
            kind: "home_media".into(),
            metadata_language: "en".into(),
            roots: vec![RootConfig { label: "disk".into(), path: root }],
        }],
        ..Config::default()
    };
    melyxar_app::startup::prepare_directories(&config).expect("directories prepared");

    let database = Database::open_in_memory().await.expect("database opens");
    melyxar_app::startup::reconcile_libraries(&database, &config)
        .await
        .expect("libraries reconciled");
    let library = database.library_by_name("Home").await.expect("read").expect("declared");
    database
        .set_library_options(
            library.id,
            LibraryOptions { generate_subtitles: true, ..LibraryOptions::default() },
        )
        .await
        .expect("the library asks to have its videos listened to");
    let library = database.library_by_name("Home").await.expect("read").expect("declared");

    let (tools, capabilities) = melyxar_app::startup::media_tools(Ok(melyxar_ffmpeg::testing::tools())).await;
    let state = AppState::new(config, database, tools, capabilities);
    scan(&state, &library).await;
    (state, library)
}

pub async fn scan(state: &AppState, library: &Library) {
    let (scanned, _) =
        melyxar_app::scan::start_scan(state, library.clone(), JobPriority::REQUESTED, RefreshMode::WhatIsMissing)
            .await
            .expect("the scan starts")
            .wait()
            .await;
    assert_eq!(scanned, JobState::Succeeded, "the scan ran to the end");
}

/// Runs one of the tasks on the library, to its end.
pub async fn run(state: &AppState, task: UpkeepTask, library: &Library) -> JobState {
    upkeep::start(state, task, library.clone(), JobPriority::REQUESTED)
        .await
        .expect("the task starts")
        .completion
        .await
        .expect("the task ends")
}

pub async fn waiting(state: &AppState, task: UpkeepTask, library: &Library) -> i64 {
    upkeep::what_is_waiting_for(state, task, library.id).await.expect("read")
}

/// One video of the library, by the name of its file.
pub async fn the_video(state: &AppState, library: &Library, name: &str) -> MediaSourceId {
    let sources = state.database().sources_of_root(library.roots[0].id).await.expect("read");
    sources.into_iter().find(|source| source.relative_path.ends_with(name)).expect("scanned").id
}

/// The subtitles of one video of the library, with what each file says.
pub async fn subtitles_of(state: &AppState, library: &Library, video: &str) -> Vec<(Track, SubtitleDetails, String)> {
    let video = the_video(state, library, video).await;
    let mut found = Vec::new();
    for track in state.database().tracks_of_source(video).await.expect("read") {
        if let TrackKind::Subtitle(details) = track.kind.clone() {
            let file = details.downloaded_file.clone().expect("kept as a file of the server's own");
            let said = std::fs::read_to_string(state.config().directories.downloaded_subtitles().join(file))
                .expect("the file is there");
            found.push((track, details, said));
        }
    }
    found
}

/// How many subtitle files the server holds.
pub fn files_kept(state: &AppState) -> usize {
    std::fs::read_dir(state.config().directories.downloaded_subtitles()).expect("the folder is there").count()
}

/// A model on the disk, as a file of exactly the right size that holds
/// nothing: what stands in for the programs never opens it.
pub fn a_model(folder: &Path, file: &str, bytes: u64) {
    std::fs::create_dir_all(folder).expect("the folder of models");
    let file = std::fs::File::create(folder.join(file)).expect("created");
    file.set_len(bytes).expect("a sparse file of the right size");
}
