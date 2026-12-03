#!/usr/bin/env bash
# TurboMC Server: install or update from source, in one go. Safe to run again any time.
#
#   curl -fsSL https://raw.githubusercontent.com/TurboNZL/turbomc-server/main/scripts/update.sh | bash
#
# What it does: downloads the ready-made build that GitHub makes of every update (seconds), or, if there is none
# for your machine, gets the source and builds it (minutes), then puts a `turbomc-server` command in ~/.local/bin. Your servers and settings are never touched
# (they live in ~/.local/share/TurboMCServer). Nothing runs unless you run this.
#
# Options (environment variables):
#   TURBOMC_SRC=dir    where the source lives (default ~/.local/share/turbomc-src)
#   TURBOMC_QT=dir     a Qt 6.8+ install (e.g. ~/Qt/6.8.3/gcc_64); otherwise the system Qt is used if it is new enough
#   TURBOMC_NO_DEPS=1  do not try to install missing packages
#   TURBOMC_BUILD=1    build from source instead of using the ready-made build from GitHub
set -euo pipefail

SRC="${TURBOMC_SRC:-$HOME/.local/share/turbomc-src}"
BIN="$HOME/.local/bin"
REPO="https://github.com/TurboNZL/turbomc-server"
say() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }
die() { printf '\n\033[1;31mProblem: %s\033[0m\n' "$*" >&2; exit 1; }

# ---------------------------------------------------------------- prebuilt (fast path)
# GitHub builds a ready-to-run copy of every commit on main. Use it unless asked to build, or if it is not available.
APP="${TURBOMC_APP:-$HOME/.local/share/turbomc-app}"
ASSET="${TURBOMC_ASSET:-https://github.com/TurboNZL/turbomc-server/releases/download/nightly}"
runtime_missing() { LD_LIBRARY_PATH="$1/lib" ldd "$1/bin/turbomc-ui" "$1/bin/turbomc-server" 2>/dev/null | grep "not found" | sort -u || true; }
install_runtime_pkgs() {
  [ "${TURBOMC_NO_DEPS:-0}" = 1 ] && return
  if command -v pacman >/dev/null; then
    sudo pacman -S --needed --noconfirm libxkbcommon-x11 wayland fontconfig vulkan-icd-loader mesa libglvnd libxcb xcb-util-cursor \
      xcb-util-image xcb-util-keysyms xcb-util-renderutil xcb-util-wm jre-openjdk-headless >/dev/null 2>&1 || true
  elif command -v apt-get >/dev/null; then
    sudo apt-get install -y libxkbcommon-x11-0 libxcb-cursor0 libxcb-icccm4 libxcb-keysyms1 libxcb-xkb1 libxcb-image0 libxcb-render-util0 \
      libxcb-shape0 libxcb-xinerama0 libfontconfig1 libvulkan1 libwayland-client0 mesa-vulkan-drivers default-jre-headless >/dev/null 2>&1 || true
  elif command -v dnf >/dev/null; then
    sudo dnf install -y libxkbcommon-x11 xcb-util-cursor xcb-util-image xcb-util-keysyms xcb-util-renderutil xcb-util-wm fontconfig \
      vulkan-loader wayland-devel mesa-vulkan-drivers java-17-openjdk-headless >/dev/null 2>&1 || true
  fi
}
try_prebuilt() {
  [ "${TURBOMC_BUILD:-0}" = 1 ] && return 1
  [ "$(uname -m)" = x86_64 ] || return 1
  command -v curl >/dev/null && command -v tar >/dev/null || return 1
  local tmp new
  tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' RETURN
  say "Looking for the latest ready-made build"
  curl -fsSL -o "$tmp/COMMIT" "$ASSET/COMMIT" 2>/dev/null || { echo "No ready-made build is published yet."; return 1; }
  if [ -f "$APP/COMMIT" ] && cmp -s "$APP/COMMIT" "$tmp/COMMIT"; then
    echo "Already on the latest build ($(cut -c1-9 "$APP/COMMIT"))."
  else
    say "Downloading it (about 100 MB)"
    curl -fL --progress-bar -o "$tmp/app.tar.gz" "$ASSET/turbomc-server-linux-x86_64.tar.gz" || return 1
    tar -C "$tmp" -xzf "$tmp/app.tar.gz" || return 1
    new="$tmp/turbomc-server"
    [ -x "$new/bin/turbomc-ui" ] || return 1
    if [ -n "$(runtime_missing "$new")" ]; then
      say "Installing a few system libraries it needs (asks for your password)"
      install_runtime_pkgs
    fi
    [ -n "$(runtime_missing "$new")" ] && { echo "Still missing: $(runtime_missing "$new" | tr '\n' ' ')"; return 1; }
    rm -rf "$APP.old"; [ -d "$APP" ] && mv "$APP" "$APP.old"
    mkdir -p "$(dirname "$APP")"; mv "$new" "$APP"; rm -rf "$APP.old"
  fi
  mkdir -p "$BIN"; ln -sf "$APP/turbomc-ui.sh" "$BIN/turbomc-server"; ln -sf "$APP/turbomc-server.sh" "$BIN/turbomc-server-classic"
  command -v java >/dev/null || echo "Note: no Java found. Servers need one (Arch: sudo pacman -S jre-openjdk-headless)."
  case ":$PATH:" in *":$BIN:"*) ;; *) echo "Note: add $BIN to your PATH to run it by name (fish: fish_add_path ~/.local/bin)" ;; esac
  say "Done. Start it with:  turbomc-server"
  return 0
}
if try_prebuilt; then exit 0; fi
echo "Falling back to building from source."

# ---------------------------------------------------------------- packages
need_pkgs() {
  command -v cmake >/dev/null && command -v ninja >/dev/null && command -v git >/dev/null && command -v cargo >/dev/null \
    && command -v pkg-config >/dev/null && [ -n "$(java17)" ]
}
java17() {
  for d in /usr/lib/jvm/java-17-openjdk* /usr/lib/jvm/jdk-17* /usr/lib64/jvm/java-17*; do
    [ -x "$d/bin/javac" ] && { echo "$d"; return; }
  done
}
install_pkgs() {
  [ "${TURBOMC_NO_DEPS:-0}" = 1 ] && return
  if command -v pacman >/dev/null; then
    say "Installing build tools (asks for your password once)"
    sudo pacman -S --needed --noconfirm base-devel cmake ninja git pkgconf extra-cmake-modules jdk17-openjdk rustup \
      qt6-base qt6-5compat qt6-svg qt6-imageformats qt6-networkauth cmark zlib tomlplusplus libarchive qrencode \
      libxkbcommon-x11 wayland fontconfig vulkan-icd-loader mesa vulkan-radeon vulkan-intel libglvnd 2>&1 | tail -3 || true
    command -v rustup >/dev/null && rustup default stable >/dev/null 2>&1 || true
  elif command -v apt-get >/dev/null; then
    say "Installing build tools (asks for your password once)"
    # an unrelated broken apt source (missing key etc.) must not stop us
    sudo apt-get update -qq || echo "(apt update had a problem with one of your package sources, carrying on with what is already known)"
    sudo apt-get install -y build-essential cmake ninja-build pkg-config extra-cmake-modules git curl \
      libcmark-dev cmark libarchive-dev libqrencode-dev libtomlplusplus-dev zlib1g-dev libgl-dev libvulkan-dev \
      openjdk-17-jdk-headless python3-pip libxkbcommon-x11-dev libwayland-dev libfontconfig-dev mesa-vulkan-drivers libvulkan1
    if ! command -v cargo >/dev/null; then
      curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
      . "$HOME/.cargo/env"
    fi
  elif command -v dnf >/dev/null; then
    say "Installing build tools (asks for your password once)"
    sudo dnf install -y gcc-c++ cmake ninja-build git pkgconf extra-cmake-modules java-17-openjdk-devel cargo rust cmark-devel \
      libarchive-devel qrencode-devel tomlplusplus-devel zlib-devel mesa-libGL-devel vulkan-loader-devel libxkbcommon-x11-devel \
      wayland-devel fontconfig-devel qt6-qtbase-devel qt6-qt5compat-devel qt6-qtsvg-devel qt6-qtnetworkauth-devel
  else
    say "I don't know this distribution's package manager. Install: a C++23 compiler, cmake, ninja, git, Rust, JDK 17 and Qt 6.8+, then run this again."
  fi
}
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
need_pkgs || install_pkgs
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
need_pkgs || die "still missing cmake, ninja, git, cargo, pkg-config or JDK 17 (see the list above)"

# ---------------------------------------------------------------- source
say "Getting the latest source"
if [ -d "$SRC/.git" ]; then
  git -C "$SRC" fetch -q origin main
  git -C "$SRC" reset -q --hard origin/main
else
  mkdir -p "$(dirname "$SRC")"
  git clone -q "$REPO" "$SRC"
fi
git -C "$SRC" submodule update -q --init libraries/libnbtplusplus
echo "At $(git -C "$SRC" log -1 --format='%h %s')"

# ---------------------------------------------------------------- Qt
QT="${TURBOMC_QT:-}"
if [ -z "$QT" ]; then
  for d in "$HOME"/Qt/6.*/gcc_64 "$HOME"/qt/6.*/gcc_64; do [ -d "$d/lib/cmake/Qt6" ] && QT="$d"; done
fi
# the system Qt is only usable if it is 6.8+ and has every module we link
system_qt_ok() {
  pkg-config --exists Qt6Core Qt6Widgets Qt6Network Qt6NetworkAuth Qt6Xml Qt6Concurrent 2>/dev/null || return 1
  case "$(pkg-config --modversion Qt6Core 2>/dev/null)" in 6.[89].*|6.[1-9][0-9].*|[7-9].*) return 0 ;; *) return 1 ;; esac
}
if [ -z "$QT" ]; then
  if ! system_qt_ok && [ "${TURBOMC_NO_DEPS:-0}" != 1 ] && command -v apt-get >/dev/null; then
    say "Installing the Qt development packages (asks for your password)"
    for p in qt6-base-dev qt6-base-private-dev qt6-networkauth-dev libqt6core5compat6-dev qt6-svg-dev; do
      sudo apt-get install -y "$p" >/dev/null 2>&1 || echo "(could not install $p)"
    done
  fi
  if system_qt_ok; then
    echo "Using the system Qt $(pkg-config --modversion Qt6Core)"
  else
    say "Your system Qt ($(pkg-config --modversion Qt6Core 2>/dev/null || echo none)) is older than 6.8 or lacks a module, fetching Qt 6.8.3 (about 400 MB, once)"
    python3 -m pip install --user -q aqtinstall 2>/dev/null || python3 -m pip install --user -q --break-system-packages aqtinstall
    "$HOME/.local/bin/aqt" install-qt linux desktop 6.8.3 linux_gcc_64 -m qtnetworkauth -O "$HOME/Qt"
    QT="$HOME/Qt/6.8.3/gcc_64"
  fi
fi

# ---------------------------------------------------------------- build
say "Building the core (the first time takes a while, later updates are quick)"
export JAVA_HOME="$(java17)"
jobs="$(nproc 2>/dev/null || echo 2)"
cmake -S "$SRC" -B "$SRC/build" -G Ninja -DCMAKE_BUILD_TYPE=Release -DLauncher_QT_VERSION_MAJOR=6 -DBUILD_TESTING=OFF \
  ${QT:+-DCMAKE_PREFIX_PATH="$QT"} -Wno-dev >/dev/null
cmake --build "$SRC/build" -j"$jobs"

say "Building the window"
( cd "$SRC/ui" && cargo build --release )

# ---------------------------------------------------------------- install
say "Installing"
mkdir -p "$BIN"
LIBS=""
[ -n "$QT" ] && LIBS="export LD_LIBRARY_PATH=\"$QT/lib\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}\"; export QT_PLUGIN_PATH=\"$QT/plugins\""
cat > "$BIN/turbomc-server" <<LAUNCH
#!/bin/sh
# written by scripts/update.sh
$LIBS
export TURBOMC_CORE="$SRC/build/turbomc-server"
exec "$SRC/ui/target/release/turbomc-ui" "\$@"
LAUNCH
chmod +x "$BIN/turbomc-server"
case ":$PATH:" in *":$BIN:"*) ;; *) echo "Note: add $BIN to your PATH to run it by name (fish: fish_add_path ~/.local/bin)" ;; esac

say "Done. Start it with:  turbomc-server"
