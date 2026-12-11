<div align="center">

# TurboMC Server

**Run, update and manage your Minecraft servers from one familiar window.**

[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0--only-C4282D?style=for-the-badge&logo=gnu&logoColor=white)](LICENSE)
[![Qt 6](https://img.shields.io/badge/Qt-6.8-41CD52?style=for-the-badge&logo=qt&logoColor=white)](https://www.qt.io/)
[![C++](https://img.shields.io/badge/C%2B%2B-23-00599C?style=for-the-badge&logo=cplusplus&logoColor=white)](CMakeLists.txt)
[![Status](https://img.shields.io/badge/status-early%20development-orange?style=for-the-badge)](#-status)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%C2%B7%20Windows%20%C2%B7%20macOS-555?style=for-the-badge)](#-building)

<br />

TurboMC Server is a desktop app that keeps all your Minecraft **servers** in one list, the way
[Prism Launcher](https://prismlauncher.org) keeps your game installs: pick a version, install mods or plugins
from Modrinth, change versions with one click, and start the server with a live console.<br />
No Docker, no panel, no web server to babysit.

<sub>Part of <a href="https://turbosuite.prismalite.org">TurboSuite</a> by TurboNZL.</sub>

</div>

> [!IMPORTANT]
> TurboMC Server is a **fork** of [Prism Launcher](https://github.com/PrismLauncher/PrismLauncher) (itself a fork of
> MultiMC) and is **not** affiliated with, endorsed by, or supported by the Prism Launcher project.
> It is also not affiliated with Mojang or Microsoft. Please do not ask Prism for help with it.

---

## ✨ What it does

| | |
|---|---|
| 🗂️ **One list for every server** | Each server is an *instance* with its own folder, settings, notes and world list, in the same MultiMC-style window you may already know. |
| ⬇️ **Install in two clicks** | Choose the software and a Minecraft version; the right jar is downloaded, and checked against the checksum when the provider publishes one. |
| 🔁 **Change versions easily** | Switch software or version from the **Server version** page. Nothing updates on its own. |
| 🖥️ **Live console** | Start, stop (graceful, with a save) or kill. Type commands, search the log, colour-coded warnings and errors. |
| 📜 **EULA handled** | The Minecraft EULA is shown once, and only you can accept it. |
| 🧩 **Mods and plugins** | Browse and install from Modrinth, filtered to what your server software can load. Installs the newest release for your Minecraft version, adds required dependencies, and lets you turn things off or remove them. |
| ☕ **Java aware** | The Java version each Minecraft release needs is looked up and recorded. |

### Supported server software

| Software | Install | Mods / plugins | Notes |
|---|:---:|---|---|
| **Vanilla** | ✅ | data packs | Official Mojang server |
| **Paper** | ✅ | Paper / Spigot / Bukkit plugins | |
| **Purpur** | ✅ | Purpur / Paper / Spigot / Bukkit plugins | |
| **Fabric** | ✅ | Fabric mods (Modrinth) | Geyser and Floodgate are available on Modrinth for Bedrock crossplay |
| Quilt | 📋 | | Planned |
| Rust servers (e.g. Pumpkin) | 📋 | | Planned as *experimental*, pre-1.0 upstream |

## 🚦 Status

TurboMC Server is in **early development**. The core works end to end (install → EULA → start → console → graceful stop,
tested on Vanilla, Paper, Purpur and Fabric), but a lot is still on the way. There are no packaged releases yet.

| Area | State |
|---|:---:|
| Create / install servers (Vanilla, Paper, Purpur, Fabric) | ✅ |
| Start, stop, kill, live console with commands | ✅ |
| Switch software / version | ✅ |
| Modrinth mods and plugins for the installed software (search, install with dependencies, turn off, remove) | ✅ checked against live Modrinth on Paper |
| `server.properties` editor | ✅ |
| World backups (restore, delete), with an automatic one before version changes | ✅ |
| playit.gg tunnel manager (run only while the server runs) | ✅ account link and tunnel lookup tested; agent online state needs a real network |
| Port tools: port-clash check, home-network addresses, UPnP open/close (only when you press the button) | ✅ UPnP tested against a simulated router, not a real one |
| Java: picks the right installed Java per server; one-click download of a Temurin JRE into the app's own folder | ✅ |
| Import a server folder you already have (jar, memory and Java read from its `start.sh`; files stay where they are) | ✅ Fabric tested with a folder shaped like a real one; Forge/NeoForge not supported |
| Disk space view (what takes the space in a server folder) | ✅ |
| Animations (dialogs pop, pages fade, hover easing, smooth progress) | ✅ |
| Property changes offer to run the matching console command on a running server | ✅ whitelist, difficulty, default game mode |
| Optional, opt-in update checks | 📋 |
| Quilt, experimental Rust servers | 📋 |
| Linux `.deb` (Qt bundled), built by CI | 🚧 untested CI |
| AppImage, Windows and macOS builds | 📋 |

✅ done · 🚧 in progress · 📋 planned

**Nothing updates automatically.** Version changes, mod updates and tunnels only happen when you ask for them. The **Updates** button on the server list checks GitHub only when you click it, and **Update now** runs the same script as the one-paste install.

## 🪟 How it is built now

Two programs: the **core** (C++, the Prism-derived code that installs, runs and backs up servers, started with `--serve` so it has no window, see [docs/development/API.md](docs/development/API.md)) and the **window** (`desktop/`, an Electron app written in React and TypeScript on [turboengine](https://github.com/TurboNZL/turboengine): its themes, appearance picker, window frame and logo). The window starts the core by itself and talks to it over a local socket. The old Qt window is still in the tree and in the package as `turbomc-server-classic`.

The window opens straight away with a plain splash (the logo and a spinner, drawn by the HTML itself) while the core starts in the background, and the heavier pages load only when you open them.

Try the new window from source (after building the core as below; needs Node 20.19 or newer):

```bash
cd desktop && npx -y pnpm@10 install && TURBOMC_CORE=../build/turbomc-server npx -y pnpm@10 start
```

Working in the new window: server list with groups, **import an existing server folder** (drop it on the window or choose it; the window reads its software, version, Java and memory and can start it right away so you can test it), create a server (software and version list, progress), start / stop / kill, EULA and Java prompts (Java is downloaded for you), live console with a command box, switching a server's software or version (the world is backed up first), `server.properties` editor, backups (create, restore, delete), Modrinth mods and plugins, worlds, notes, per-server memory and Java settings, playit.gg, network (LAN address, port check, UPnP) and disk pages, and the appearance picker (UI styles, palettes, light and dark). Everything else is on the roadmap below.

The logo is made with turboengine's logo framework: `branding/logo.json` (the pickaxe emblem in magenta beside the engine mark) and `node scripts/gen-icons.mjs` writes the app icons.

## ⚡ Install or update in one paste

Works on x86-64 Linux (Arch, Debian/Ubuntu, Fedora). It downloads the ready-made build from the nightly release (built by GitHub Actions, Qt included), and puts a `turbomc-server` command in `~/.local/bin`. Run the same line again any time to update. Your servers are never touched.

```bash
curl -fsSL https://raw.githubusercontent.com/TurboNZL/turbomc-server/main/scripts/update.sh | bash
```

If no ready-made build is available it falls back to compiling from source, which takes a while the first time.

## 📦 Installing (early builds)

Linux (Debian / Ubuntu) builds are published as a rolling **nightly** release of the latest commit on `main`:
[Releases → Nightly](https://github.com/TurboNZL/turbomc-server/releases/tag/nightly).

```bash
sudo apt install ./turbomc-server_*.deb
turbomc-server
```

The package bundles Qt, so it does not depend on your distribution's Qt version. You need a **Java** runtime to run
servers (`default-jre-headless` is pulled in; newer Minecraft versions need a newer Java, which you can point the app at in Settings).
TurboMC Server keeps its data in `~/.local/share/TurboMCServer`, separate from any Prism Launcher install.

## 🔨 Building

You need a C++23 compiler, CMake ≥ 3.28, Ninja and **Qt 6.8 or newer**. Most distributions ship an older Qt, so use
the [Qt online installer](https://www.qt.io/download-qt-installer) or [`aqtinstall`](https://github.com/miurahr/aqtinstall).

<details>
<summary><b>Debian / Ubuntu example</b></summary>

```bash
sudo apt install build-essential cmake ninja-build pkg-config extra-cmake-modules \
    libcmark-dev cmark libarchive-dev libqrencode-dev libtomlplusplus-dev zlib1g-dev \
    libgl-dev libvulkan-dev openjdk-17-jdk-headless
pip install aqtinstall
aqt install-qt linux desktop 6.8.3 linux_gcc_64 -m qtnetworkauth -O ~/Qt
```

`openjdk-17-jdk-headless` is needed because the bundled Java helper jars target Java 7 and newer JDKs cannot compile that.

```bash
git clone https://github.com/TurboNZL/turbomc-server
cd turbomc-server
git submodule update --init libraries/libnbtplusplus

CMAKE_PREFIX_PATH=~/Qt/6.8.3/gcc_64 \
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release \
      -DLauncher_QT_VERSION_MAJOR=6 -DBUILD_TESTING=OFF
cmake --build build
```

Run it with `LD_LIBRARY_PATH=~/Qt/6.8.3/gcc_64/lib ./build/turbomc-server`.

To make a `.deb` with Qt bundled: `scripts/package-linux.sh build ~/Qt/6.8.3/gcc_64 0.1.0 dist`.

</details>

### API keys

This build ships with **no third-party API keys**. Modrinth needs none, and Prism Launcher's keys are not reused here.
CurseForge is intentionally not supported.

## 🤝 Community & support

Found a bug or have an idea? [Open an issue](https://github.com/TurboNZL/turbomc-server/issues).
Please include your OS, the server software and version, and the console log.

## 🙏 Credits

TurboMC Server stands on the shoulders of:

- **[Prism Launcher](https://prismlauncher.org)** and its contributors, the code this project is forked from
- **[PolyMC](https://github.com/PolyMC/PolyMC)** and **[MultiMC](https://github.com/MultiMC/Launcher)**, where Prism came from
- **[PaperMC](https://papermc.io)**, **[Purpur](https://purpurmc.org)**, **[FabricMC](https://fabricmc.net)** and **Mojang**, whose servers it installs
- **[Modrinth](https://modrinth.com)** for the mod and plugin platform

Full copyright and licence notices are in [COPYING.md](COPYING.md).

## 🍴 Forking & redistributing

You are free to fork and redistribute under the terms of the [license](LICENSE) (this is a legal responsibility). In short:

- Keep it **GPL-3.0-only**, give recipients the source, and keep the copyright notices in [COPYING.md](COPYING.md).
- Make clear that your fork is not TurboMC Server, and is not endorsed by or affiliated with it.
- Use **your own API keys** (or none). Do not reuse keys from this repository's history.
- Do not use Mojang's or Microsoft's branding, or Prism Launcher's name and logo, to suggest an official connection.

## 📄 License

[![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0--only-C4282D?logo=gnu&logoColor=white)](LICENSE)

All code is available under the **GPL-3.0-only** license, inherited from Prism Launcher. Parts derived from MultiMC
remain under their original Apache-2.0 notices (see [COPYING.md](COPYING.md)).

*Minecraft is a trademark of Mojang Synergies AB. This project is not an official Minecraft product.*
