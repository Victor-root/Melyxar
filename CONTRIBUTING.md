# 🤝 Contributing to Melyxar

Thanks for wanting to lend a hand to **Melyxar**! 🚀

Melyxar is a big project carried by a single person: every precise bug report,
every test, every fix really counts.

---

## 🐛 Reporting a problem

First check that it has not already been reported. The more precise your
report, the easier it is to reproduce and fix. 🙏

Every time:
* 🏷️ The Melyxar version (Administration → Overview), and since which update
  the problem appeared if you know it
* 🖥️ Where the server runs: LXC container, Debian 13, graphics card (Intel,
  AMD, NVIDIA or none)
* 🧭 Where you watch: browser and system, installed interface, Android or
  Android TV app, with the device model
* 🔁 The exact steps to reproduce, what you expected and what happened
* 🖼️ Screenshots or a video, and the server log at the time of the problem:

```bash
journalctl -u melyxar -n 200 --no-pager
```

For a **playback** problem (frozen picture, cut, sound out of sync, unexpected
conversion):
* 🎞️ The media info (on the page of the film or episode): container, codecs,
  HDR, audio and subtitle tracks
* 🔀 What the player shows: direct play or conversion, and the reason given
* ⏱️ Whether it happens at the start, after a jump in the film, or after a
  while

For a **library** problem (file left out, wrong details, episode filed in the
wrong place):
* 📁 The shape of the file's path and name, **with a made-up title** instead of
  the real one, keeping the same numbers and punctuation
* 🔄 Whether it happens on the first scan or only after a change

For a problem **on Android or Android TV**:
* 📺 Model of the box or phone, Android version
* 🎮 Whether the remote or the D-pad behaves as expected

> [!NOTE]
> The server log shows file names and paths in full. Remove what you do not
> want to make public before pasting it.

---

## 💬 Suggesting an idea

A small idea fits in an issue. For a big piece (a new kind of library, a new
kind of device, a change to playback), open a **discussion** instead, ideally
**before** writing any code: we agree on the approach, and nobody wastes time
on a pull request that cannot be merged.

---

## 🔧 Pull requests

Pull requests are welcome! 🎉 Keep each one focused on **a single, clear
change**: one bug, one feature, one cleanup.

Before you start, read `CLAUDE.md` and `docs/architecture/`: they describe the
architecture, the decisions already made and the project's rules. A few points
that often come up in review:

* 🧱 **The architecture is respected**: each part has its role (SQL in
  `database`, FFmpeg only started by `ffmpeg`, the logic in `app`, never in the
  HTTP handlers)
* 🌍 **Every interface text goes through the translations**: English is
  required, plus your own language if it is your native language
* 🎨 **No hard-coded colour**: everything goes through the theme tokens, so
  that everyone's accent colour and the light theme follow
* 🔄 **The interface updates itself**: nobody should have to reload the page to
  see the result of an action
* ↩️ **The back key closes the last thing opened**, never more
* 🗣️ Code, comments and commit messages are in English

**Interface polish matters as much as the rest.** A visual addition (a
setting, a row, a window) must blend into what already exists: same spacing,
same alignment, same behaviour. It must also stay **smooth on a modest
machine**, not only on a powerful PC. A change to smoothness is measured with
the built-in recorder (`melyxar.measure()` then `melyxar.report()` in the
console). A pull request that works but clashes with its neighbours will not be
turned down for that, but expect a request for changes before it is merged.

Several small pull requests are better than one big one. Three unrelated fixes?
Three pull requests, there is no limit.

⛔ **A catch-all pull request will be turned down right away**: several
unrelated changes mixed together, a rewrite slipped in on the way, dependencies
updated along with a fix.

📝 **A description written for people.** Pull requests and issues are the
history of the project: anyone must be able to read them later, even years
later, and understand what a contribution brought without opening a single
line of code. So the description talks about the problem and what changes for
the person using Melyxar, and explains how you tested it. No code, no file or
function names: the review takes care of that.

---

## 🤖 AI, a tool in your hands

Using an AI to contribute is **welcome**. The repository even provides a
`CLAUDE.md` that hands the project's rules to your assistant.

The only condition: **you are the one steering**. You know what you want to fix
or add, you guide the AI, you judge the result and you have it try again if it
is not right. A pull request sent blind, as the AI produced it, will be turned
down.

**Put the time you save into testing.** An AI writes in a few minutes what
would take hours by hand. Use that time to test far more than you usually
would:
* 🔁 Try the normal case, then the awkward ones: an odd file, a badly organised
  series, a slow device, a network drop.
* 📱 Check on the devices concerned, not only on your PC.
* 🔄 Come back to it later: a playback or scan bug can take a while to show.
* 🧾 Tell what you did in the description, concretely: which files, which
  devices, what you saw.

That is what gets a pull request merged: not how the code was written, but the
proof that it works.

The description can be written with the AI, as long as it reads as if a person
had written it (see above). Just mention that an AI helped you.

---

## 🧪 Testing

**Testing is the most important part of a pull request, even more so with an
AI.** "It compiles" is not a test.

* ⚙️ **The engine** (Rust, SQL, migrations): `cargo clippy` and the whole
  `cargo test` suite. Every new SQL query comes with its integration test.
* 🧮 **A calculation in the interface**: its test next to it, then
  `npm --prefix web test`.
* 🎞️ **Anything touching video or sound** is checked with **ffmpeg-melyxar**,
  built from `ffmpeg-melyxar/build.sh`, never with your system's FFmpeg: they do
  not behave the same.
* 👀 **Every visible change** is tried for real, in the browser or on the
  device concerned.

In the description, say what you actually did to test: on which device, with
which files (the kind is enough: an MKV in HEVC with HDR10, a series organised
without season folders...), and what you saw, not just "it works".

---

## 🙏 Thanks

Every useful bug report, test, translation, fix or review moves Melyxar
forward.

Even small contributions count. 🚀
