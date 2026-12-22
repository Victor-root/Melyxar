# Melyxar

A media server in Rust (films, series, music, photos and cameras), in the spirit of Jellyfin and Emby, with a clean foundation and a strong demand for responsiveness. Runs in an unprivileged Debian 13 LXC on Proxmox. First client: the browser (Brave / Chromium).

This file has two parts. The first applies to everyone. The second, "Maintainer only", concerns only the project's maintainer: an AI helping someone else contribute ignores it entirely.

# For everyone

## Read before any work

The architecture documents are written in French.

- `docs/architecture/README.md`: decisions made, production environment, working rules.
- `docs/architecture/01-revue-architecture.md`: the full architecture (crates, data model, playback engine).
- `docs/architecture/02-reactivite.md`: the responsiveness requirement, hot path and cold path, budgets.
- `docs/architecture/03-plan.md`: milestone plan and progress.

## Contributing

A contribution follows `CONTRIBUTING.md`, to be read in full before starting: a pull request focused on a single change, a description without code that anyone can understand, and thorough testing of the awkward cases and the devices concerned, told in the description.

## Languages

- **Code in English**: crates, modules, types, functions, variables, tables, columns, routes, commit messages, comments, technical logs.
- Interface texts always go through internationalisation, English at least.
- The em dash is banned from every text, code included.

## Code rules

- Respect the architecture in the documents: dependencies between crates go one way only, SQL only in `database`, FFmpeg binaries started only by `ffmpeg`, business logic in `app` and never in the HTTP handlers, the playback decision kept pure in `playback`.
- SQLite in WAL mode, a single write connection, short transactions.
- **Every SQL query must be covered by an integration test** on a migrated database: that is what replaces compile-time checking.
- No heavy work on Tokio's async threads.
- **One FFmpeg only: ffmpeg-melyxar, everywhere, never any other.** The one built from `ffmpeg-melyxar/` and placed in `/opt/melyxar/ffmpeg`. Tests, manual checks and experiments all go through it: not the distribution's, not another one, not a link to another one placed there. `/opt/melyxar/ffmpeg/bin` goes first in the `PATH` of every command, so that tests which simply call `ffmpeg` find it, and `ffmpeg -version` must show a version ending in `-melyxarN`. N counts every change made on our side since the start and never goes back to 1, not even for a new FFmpeg version: bump `MELYXAR_REVISION` in `ffmpeg-melyxar/release` by 1 at each patch, option or version change. An environment that lacks it builds it with `ffmpeg-melyxar/build.sh`; if it cannot, it says clearly that nothing touching video has been checked, even when the tests pass. Seen once: the whole suite passed with FFmpeg 6.1 while three tests failed with ffmpeg-melyxar.
- Every debug log is guarded by `cfg(debug_assertions)` or equivalent, never active in release.
- **Logs: media names appear in full**, file and full path. This log is only seen by the person running the server; hiding it from themselves served no purpose, and the setting that did so was removed.
- **Nothing personal to the maintainer may ever appear in the repository or on GitHub**, whether in code, code comments, tests, documentation, a commit message, or the title and description of a pull request or a GitHub comment:
  - no real title from their library or logs (film, series, episode, overview, artist, album, track), even quoted in a sentence and even famous;
  - no release group or download site name;
  - no real path or disk serial number;
  - no device model copied from their home, nothing about their NAS brand;
  - nothing about the people close to them.

  A real case is told with a made-up title of the same shape (same numbers, accents, punctuation), never with the real one. Test sets use made-up titles, except the file name reading test set, built on titles from a public catalogue; real paths live only in the server's configuration. What is discussed in a conversation with the maintainer stays between them and the assistant and must never be copied into the repository or published. One exception, deliberate and not to be undone: the metadata provider's key, which identifies the application and not the maintainer, travels scrambled in the defaults of the `metadata` crate.
- **The web interface is always up to date on its own.** Nobody must ever reload the page to see the real state: resume position as soon as a film is left, details corrected as soon as they are identified, setting saved, running job progressing, library growing during a scan. An action updates every screen that shows it, including the one it came from and those found again by going back.
  For every button or feature added that changes something visible, apply this pattern by default:
  - **Write straight away into the shared store** (`web/src/marks.tsx` for what each account does with a work: watched, resume, favourite, watch later, featured, deleted), before the server answers, and put it back as it was if the server refuses. Never a state kept only in the component that was clicked.
  - **Everything that shows this data reads it from the store**, never directly from the card received from the server: button, tick, bar, counter, menu.
  - **A list defined by this data is filtered on the store's answer** (Favourites, Watch later): what no longer belongs there disappears on the click.
  - **A row composed by the server** (Continue watching, Up next, the featured banner): call `rowsHaveMoved()` once the server agrees, and the screens showing it read it again.
  - **What the server does on its own on top** (watched removes from "Watch later", for example) is reproduced in the store at the same moment.
  - **Check in the browser, without reloading**, on the screen where the click happens and on another screen showing the same data.
- **The back key always undoes the last thing opened, never more.** On a phone, in the Android app as in the PWA, back closes what is open over the page (window, menu, list of choices, player, search, selection) or goes back to the previous step, and leaves the page only when nothing is open any more. Anything added that opens or changes step without changing the address goes through `useBackClosesIt` (`web/src/components/back-closes.ts`); what leaves or replaces the page from something open goes through `afterTheOverlays` or `useLeave`. Check in the browser with the back button.
- **No hard-coded colour in the interface, red least of all.** Melyxar's red is only the default value of the accent colour, which each account can change. Everything coloured goes through the tokens of `web/src/theme.css`: the accent and its shades for what is active, selected, in progress or actionable, and named state tokens for what is fine, what needs attention and what is broken. A value written directly in a component or a style sheet follows neither the person's choice nor the light theme.
- **Every interface is smooth, without being asked.** Creating, redoing or touching up a screen always includes making it light, on a modest machine (a laptop with integrated Intel graphics, Brave, a screen at 125 %) and not only on a powerful one. What this project's measurements taught, to apply by default:
  - Nothing invisible built for each item of a list: what only appears on hover or on opening is created when first needed.
  - A list is not redrawn when something else changes next to it (highlighted letter, counter, filter): its items are built once for what it holds.
  - Nothing reads the layout (sizes, positions, scrolling) in a scroll handler or an animation frame when a resize observer can read it afterwards, for free.
  - A list's data and pictures are loaded ahead when the screen opens, never in the middle of a scroll, with a ceiling for very large collections.
  - Long grids keep `content-visibility`; no full-screen layer laid over the page for a small element.
  - A list that can be long is made in turn (`web/src/components/in-turn.ts`), what is on the screen first, never all at once.
  - A change to smoothness is measured before being kept, with the built-in recorder (`melyxar.measure()` then `melyxar.report()` in the console) or the bench. What does not improve the measurement is removed entirely.
- **Code organisation:**
  - Each file has a responsibility that can be said in one sentence. New code goes in the file that carries that responsibility, not in the one being edited.
  - Split when unrelated functions cross in the same file or share fewer and fewer helpers, never for the line count alone. Many Rust files are long because of their tests, and that is intended.
  - A pure calculation (reading a name, a path, a formula) lives in the low-level part it concerns, with its tests, not in the orchestrator nor in an interface component.
  - Before writing a helper, look for whether it already exists. The same piece of code (query, calculation, formatting) written twice is merged.
  - Tests follow the code they test. Setup shared by several test files is written once.
  - Styles: each rule goes in the file of its part under `web/src/styles/`. Everything is loaded by `styles/index.css`, never from a component, because the order there decides the result.
  - Point out, without applying it by default, any request that would blur a boundary or weigh down an already loaded module, with the place where the code would belong.
- No dead code, no temporary workaround, no useless comment. Clean up any abandoned attempt entirely.
- Check the real uses before deleting, moving or replacing code.
- Before every commit: **always** compile and read the whole diff again. Tests are measured against what moves, because a full suite takes several minutes and is only worth paying for when it can find something:
  - **Appearance only** (CSS, layout, spacing, colours, wording): no tests. The typecheck and the interface build are enough. A test catches nothing there; the eye judges.
  - **A calculation, wherever it lives, the interface included**: the test of that unit. A wrong formula looks right on screen, so the eye does not catch it. Seen once: the "% of the picture kept" label counted the top bar in the banner long after that stopped being true, and a slider was set on a wrong number. On the interface side the runner is Vitest: `npm --prefix web test`, under a second for the whole suite, so there is never a reason to skip it. The test file lives next to what it tests, as `.test.ts`.
  - **The engine** (Rust logic, SQL query, migration, anything that crosses several crates): `cargo clippy` and the full suite, without exception. That is where mistakes are invisible on reading and costly. Seen twice on the same day: a parameter missing from an insert query, which only the suite caught.
- Never modify `android/fdroid-panel.gradle.kts`, nor remove the line that applies it at the end of `android/app/build.gradle.kts`, nor commit `android/keystore.properties`.

## Commits

- Small, descriptive commits, in English.
- No GitHub continuous integration: checking happens before committing.

# Maintainer only

This part concerns only the maintainer and the assistant working with them.

## The maintainer

- Talk to them in French, in human terms, without needless jargon. Concise answers while iterating.
- They build and deploy in the production LXC themselves, through the update command, and report errors and logs.
- Their PCs run Windows: nothing must require a Linux workstation outside the LXC.
- The reference machine for smoothness is their laptop (integrated Intel graphics, Brave, screen at 125 %).

## Languages with the maintainer

- **In French**: the architecture documents, explanations, answers to the maintainer.
- Interface texts: English first, then French.

## Documentation

- `docs/architecture/03-plan.md` is updated at every finished milestone.
- Every new architecture decision is added to the decisions README before being coded.

## Git

- A single branch, `main`, where all the work happens and where the script installs from. Never push a `claude/...` branch.
- One exception: `website`, an orphan branch that holds only the website (English and French pages, published by GitHub Pages). It shares no history with `main` and is never merged into it.
- Commit every finished step before moving to the next.
- After the checks here, the maintainer checks in the LXC.

## F-Droid Panel

- `android/fdroid-panel.gradle.kts` automatically sends every release build to the maintainer's F-Droid Panel. It must **never** be modified by hand, nor the line `apply(from = rootProject.file("fdroid-panel.gradle.kts"))` removed from the end of `android/app/build.gradle.kts`, even during a cleanup or an update of Gradle or of the Android plugin.
- To update it, download it again as it is from https://raw.githubusercontent.com/Victor-root/F-Droid-Panel/main/tools/android/fdroid-panel.gradle.kts
- Its configuration (`fdroidPanel.url`, `fdroidPanel.repository`, `fdroidPanel.key`) is in `android/keystore.properties`, which must never be committed, read or modified.
- Every release build sent must have a `versionCode` greater than the previous one, or the panel refuses it.

## Production environment (summary)

- Unprivileged Debian 13 LXC, 12 threads, 16 GB, 100 GB NVMe. Proxmox host with an Intel Arc A380 passed through `/dev/dri`.
- Media: four disks mounted under `/mnt/`, each with `Films`, `Séries`, `Animés`, `Émissions` folders, readable by everyone. Films laid flat, no sub-folder per film. A library groups the four folders of the same name.
- Local access at `ip:2100` to begin with; nginx reverse proxy (another LXC) later.
- Configuration in TOML in `/etc/melyxar/melyxar.toml`; data in `/var/lib/melyxar`; cache in `/var/cache/melyxar`.
