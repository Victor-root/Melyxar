<p align="center">
  <a href="https://victor-root.github.io/Melyxar/"><img src="assets/readme/banner.webp" alt="Melyxar. Your media, your server, your rules." width="100%"></a>
</p>

<p align="center">
  <a href="https://victor-root.github.io/Melyxar/"><img src="https://img.shields.io/badge/website-visit-00897B?style=for-the-badge&logo=githubpages&logoColor=white" alt="Visit the website"></a>
  <img src="https://img.shields.io/badge/status-in%20development-c81e1e?style=for-the-badge" alt="Status: in development">
  <a href="https://github.com/Victor-root/melyxar/commits/main"><img src="https://img.shields.io/github/last-commit/Victor-root/melyxar/main?style=for-the-badge&logo=git&logoColor=white&label=last%20update&color=1976D2" alt="Last update"></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-engine-B7410E?style=for-the-badge&logo=rust&logoColor=white" alt="Engine in Rust">
  <img src="https://img.shields.io/badge/Debian-13-A81D33?style=for-the-badge&logo=debian&logoColor=white" alt="Debian 13">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL%20v3-3DA639?style=for-the-badge" alt="License AGPL v3"></a>
</p>

<p align="center">
  <a href="https://victor-root.github.io/Melyxar/"><b>Website</b></a>
  &nbsp;·&nbsp;
  <a href="#-why-melyxar"><b>Why Melyxar?</b></a>
  &nbsp;·&nbsp;
  <a href="#-what-is-melyxar"><b>Features</b></a>
  &nbsp;·&nbsp;
  <a href="#-install-update-and-manage"><b>Install</b></a>
  &nbsp;·&nbsp;
  <a href="#-contributing"><b>Contributing</b></a>
</p>

<p align="center">
  <a href="https://victor-root.github.io/Melyxar/"><img src="assets/readme/home.webp" alt="The Melyxar home page on a computer and on a phone: a featured film, the libraries and the Continue watching row" width="100%"></a>
</p>

> [!WARNING]
> **Melyxar is under heavy development.** It already runs every day, but there
> is no stable release yet: every commit is published as it is, and the update
> command installs the latest one. An update rarely breaks anything, but it can
> happen from one commit to the next. If you install it, do so knowingly, keep
> backups (the script makes them, see below) and feel free to report anything
> that goes wrong.

## 💡 Why Melyxar?

I used Emby for years. When its code went closed, I moved to Jellyfin, its
open-source heir. But I never really felt at home there: it cannot be
customised enough, its interface feels dated to me, and several problems I ran
into every day were never fixed, and probably never will be.

I wanted to fix one of them myself. My contribution was turned down because it
had been written with the help of an AI, even though the fix worked. That was
the trigger, but not the real reason: with everything else, I would have ended
up writing Melyxar anyway.

So Melyxar is the server I wish I had found: free and open source, with a
polished, modern interface you can shape to your taste, and one that responds
instantly, even on a modest machine.

The goal is not to replace Jellyfin. Jellyfin has years of work behind it and
runs on an impressive range of devices and systems, which I salute: it is a
huge amount of work. Melyxar does not aim for that kind of compatibility. It
focuses on a Linux server, used at least in the browser and on Android. That is
already a colossal project, and I would rather do these few things well than
do everything halfway. It is also why the server will stay on Linux, with no
Windows version.

## ✨ What is Melyxar?

Melyxar is a media server you install at home, in the spirit of Jellyfin and
Emby, built on a fresh foundation with one strong requirement: everything must
respond instantly, including on a modest machine.

- 🎬 **Films, series and music**, organised from your own folders, with
  posters, overviews, cast and collections fetched automatically, and opening
  and end credits spotted by their sound and picture so you can skip them with
  one button.
- ⚡ **Playback that keeps up**, in the browser with nothing to install or in
  the interface installed as an app: direct play when the device can read the
  file, on-the-fly conversion otherwise, accelerated by the graphics card
  (Intel, AMD, NVIDIA), and HDR kept as it is on a screen that can show it.
- 👥 **Several accounts**, each with its own permissions, resume points,
  favourites, Watch later list and look, and everything they had watched
  brought over from an Emby or Jellyfin server.
- 🛠️ **Complete administration** from the browser: libraries, scheduled tasks,
  accounts, devices, activity log, machine status.

## 📱 Apps

- 🌐 **Browser**: the full interface, on a computer, tablet or phone, whatever
  the system, and installable as an app.
- 🤖 **Android** (phone, Android TV and Android Auto): the app is already
  written, but not published yet. It still changes a lot from one version to
  the next while Melyxar is under heavy development. Once published, I
  recommend installing it with [Omnify](https://github.com/Victor-root/Omnify),
  my F-Droid client that also installs apps published on GitHub: it works on
  phones as well as on Android TV, and keeps Melyxar up to date on its own.

  <a href="https://victor-root.github.io/Omnify/add.html?url=https%3A%2F%2Fgithub.com%2FVictor-root%2Fmelyxar"><img src="https://victor-root.github.io/Omnify/assets/get-it-on-omnify.svg" alt="Get it on Omnify"/></a>

- 🪟 **Windows**: an app is planned.
- 🍎 **Apple** (iPhone, iPad, Mac, Apple TV): no app, and there will not be
  one. Apple charges for the right to publish on its devices and locks down
  everything it touches: that is the opposite of the spirit of free software,
  and I do not want to spend my time on it. The interface remains usable in the
  browser.
- 📺 **Smart TVs** (Samsung, LG and the others): no app from me. Each brand has
  its own system, its own rules and its own review process, often reserved for
  partners under contract: to me, that is quite far from the spirit of free
  software, and I do not want to deal with it. If someone wants to take it on
  and look after it, contributions are welcome. In the meantime, an Android TV
  or Google TV box plugged into the TV does the job very well.

The apps will never be published on the Play Store or the Microsoft Store:
those stores charge developers, and Melyxar does not want to depend on any big
platform. They will be distributed directly.

## 📋 Requirements

- A **Debian 13 LXC** container, for example on Proxmox. For now this is the
  only supported installation, the one Melyxar is developed and used in every
  day. A Docker version will come later, but the LXC container will remain the
  recommended method.
- **Root** access.
- **Linux only**: there will be no server version for Windows.
- Optional: an Intel, AMD or NVIDIA graphics card for hardware conversion.

For now, the installation compiles Melyxar and its FFmpeg on the machine
itself: the first time takes a while, and later updates only rebuild what
changed. A ready-to-install `.deb` package will come later. During development,
publishing packages for every change would add one more step for no benefit.

## 🚀 Install, update and manage

Everything goes through a single script, run as root. It opens a menu to
install, update, back up, restore or uninstall:

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/Victor-root/melyxar/main/scripts/melyxar.sh)
```

Melyxar then opens in the browser at `http://machine-address:2100`, where a
wizard guides the first setup.

To run an action without going through the menu, for example from a scheduled
task, add its name to the command: `install`, `update`, `status`, `backup`,
`restore` or `uninstall`.

## 📂 Where things live

| | |
|---|---|
| Configuration | `/etc/melyxar/melyxar.toml` |
| Data and backups | `/var/lib/melyxar` |
| Cache | `/var/cache/melyxar` |
| Source | `/opt/melyxar/source` |

## 🤝 Contributing

I am very open to contributions, as long as they are done well. Melyxar is a
big project and I cannot do everything myself: if a feature is missing for you
or a bug bothers you and I do not have time to deal with it, suggest it. We
talk it over together, then you can get started.

- 🐛 **A problem**: open an issue describing what you were doing, with the
  script's output or the server log. Remove anything you do not want to make
  public (file names, paths, addresses).
- 💬 **An idea**: an issue if it is quick, a discussion if it is a big piece,
  ideally before writing any code, to talk about it first.
- 🧑‍💻 **Code**: start by reading `CLAUDE.md` and `docs/architecture/`, which
  describe the architecture, the decisions already made and the project's
  rules. Code and commit messages are in English, and interface texts always
  go through the translations.

All the details, including what a bug report needs and how to test, are in
[CONTRIBUTING.md](CONTRIBUTING.md).

## 📜 License

Melyxar is distributed under the [GNU AGPL v3](LICENSE) license.
