#!/usr/bin/env bash
# Builds a .deb with Qt bundled (so it does not depend on the distro's Qt version).
#
#   scripts/package-linux.sh <build-dir or install prefix> <qt-dir> <version> <out-dir> [window folder]
#
# The window folder is the packed Electron window (desktop/dist/linux-unpacked, from `pnpm run dist` in desktop/). With it,
# `turbomc-server` opens the window (which starts the core in the background) and the old Qt window stays available as
# `turbomc-server-classic`. Without it, `turbomc-server` is the old Qt window.
#
# <qt-dir> is the Qt prefix used for the build, e.g. ~/Qt/6.8.3/gcc_64.
# Needs: dpkg-deb, patchelf is NOT required (a wrapper script sets the library path).
set -euo pipefail

BUILD=$(realpath "${1:?build dir}")
QT=$(realpath "${2:?qt dir}")
VERSION="${3:?version}"
OUT=$(mkdir -p "${4:?out dir}" && realpath "$4")
UI_DIR=${5:-}

NAME=turbomc-server
APP=opt/$NAME
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
ROOT=$STAGE/pkg
mkdir -p "$ROOT/$APP" "$ROOT/DEBIAN" "$ROOT/usr/bin" "$ROOT/usr/share"

echo "== install"
if [ -f "$BUILD/CMakeCache.txt" ]; then
    cmake --install "$BUILD" --prefix "$ROOT/$APP" >/dev/null
else
    # <build-dir> is an install prefix made earlier by `cmake --install` (CI builds and packages on different machines)
    cp -a "$BUILD/." "$ROOT/$APP/"
fi
rm -f "$ROOT/$APP"/share/TurboMCServer/NewLaunch*.jar   # client-launch helpers, unused by a server manager

echo "== bundle Qt and private libraries"
LIB=$ROOT/$APP/lib
PLUG=$ROOT/$APP/plugins
mkdir -p "$LIB" "$PLUG"
for p in platforms platforminputcontexts imageformats iconengines xcbglintegrations tls networkinformation platformthemes; do
    [ -d "$QT/plugins/$p" ] || continue
    mkdir -p "$PLUG/$p"
    cp -a "$QT"/plugins/"$p"/*.so "$PLUG/$p/" 2>/dev/null || true
done
rm -f "$PLUG"/platformthemes/libqgtk3.so

# Libraries we ship: everything from the Qt prefix, plus the few third-party libs that Ubuntu/Debian versions differ on.
bundle_deps() {
    LD_LIBRARY_PATH="$QT/lib" ldd "$1" 2>/dev/null | awk '/=> \// {print $3}' | while read -r lib; do
        case "$lib" in
            "$QT"/*|*/libtomlplusplus.so*|*/libcmark.so*|*/libarchive.so*|*/liblz4.so*) cp -naL "$lib" "$LIB/" ;;
        esac
    done
}
bundle_deps "$ROOT/$APP/bin/$NAME"
while IFS= read -r so; do bundle_deps "$so"; done < <(find "$PLUG" -name '*.so')
# Qt libraries loaded lazily by plugins
bundle_deps "$LIB/libQt6Gui.so.6"
for extra in libQt6XcbQpa.so.6 libQt6WaylandClient.so.6 libQt6DBus.so.6 libQt6OpenGL.so.6 libQt6Svg.so.6; do
    [ -e "$QT/lib/$extra" ] && cp -naL "$QT/lib/$extra" "$LIB/" || true
done

# The third-party libraries above pull in their own dependencies (libarchive -> libxml2, ICU, nettle, ...), and
# distributions disagree on those versions (for example libxml2.so.2 vs .so.16). Bundle that whole closure, except
# for libraries every Linux desktop provides in a stable form (C library, GL/EGL, X11/xcb, fonts, D-Bus, GLib).
is_universal() {
    case "$(basename "$1")" in
        libc.so*|libm.so*|libdl.so*|libpthread.so*|librt.so*|libresolv.so*|libutil.so*|libgcc_s.so*|libstdc++.so*|ld-linux*|linux-vdso*) return 0 ;;
        libGL.so*|libGLX.so*|libGLdispatch.so*|libOpenGL.so*|libEGL.so*|libvulkan.so*|libdrm.so*|libgbm.so*|libwayland*) return 0 ;;
        libX*|libxcb*|libxkb*|libfontconfig.so*|libfreetype.so*|libpng*.so*|libz.so*|libdbus-1.so*|libsystemd.so*) return 0 ;;
        libglib-2*|libgobject-2*|libgio-2*|libgmodule-2*|libgthread-2*|libffi.so*|libpcre2*|libmount.so*|libblkid.so*|libselinux.so*|libcap.so*) return 0 ;;
    esac
    return 1
}
queue=$(ls "$LIB"/libarchive.so* "$LIB"/libcmark.so* "$LIB"/libtomlplusplus.so* 2>/dev/null || true)
while [ -n "$queue" ]; do
    next=""
    for f in $queue; do
        for dep in $(LD_LIBRARY_PATH="$QT/lib" ldd "$f" 2>/dev/null | awk '/=> \// {print $3}'); do
            case "$dep" in "$QT"/*) continue ;; esac
            is_universal "$dep" && continue
            if [ ! -e "$LIB/$(basename "$dep")" ]; then
                cp -L "$dep" "$LIB/"
                next="$next $LIB/$(basename "$dep")"
            fi
        done
    done
    queue=$next
done

strip --strip-unneeded "$LIB"/*.so* "$ROOT/$APP/bin/$NAME" 2>/dev/null || true

echo "== wrapper, desktop integration"
cat > "$ROOT/$APP/$NAME.sh" <<'WRAP'
#!/bin/sh
DIR=$(dirname "$(readlink -f "$0")")
export LD_LIBRARY_PATH="$DIR/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export QT_PLUGIN_PATH="$DIR/plugins"
export QT_QPA_PLATFORM_PLUGIN_PATH="$DIR/plugins/platforms"
exec "$DIR/bin/turbomc-server" "$@"
WRAP
chmod 755 "$ROOT/$APP/$NAME.sh"
if [ -n "$UI_DIR" ]; then
    [ -x "$UI_DIR/turbomc-server-window" ] || { echo "no turbomc-server-window in $UI_DIR" >&2; exit 1; }
    mkdir -p "$ROOT/$APP/window"
    cp -a "$UI_DIR/." "$ROOT/$APP/window/"
    # Chromium's sandbox helper must be setuid root to work where unprivileged user namespaces are off (Ubuntu 24.04+).
    # The .deb ships it that way (dpkg-deb --root-owner-group makes it root's); bin/turbomc-ui falls back when it is not.
    chmod 4755 "$ROOT/$APP/window/chrome-sandbox"
    install -m 755 "$(dirname "$0")/turbomc-ui" "$ROOT/$APP/bin/turbomc-ui"
    cat > "$ROOT/$APP/turbomc-ui.sh" <<'WRAP'
#!/bin/sh
DIR=$(dirname "$(readlink -f "$0")")
export TURBOMC_CORE="$DIR/turbomc-server.sh"
exec "$DIR/bin/turbomc-ui" "$@"
WRAP
    chmod 755 "$ROOT/$APP/turbomc-ui.sh"
    ln -s "/$APP/turbomc-ui.sh" "$ROOT/usr/bin/$NAME"
    ln -s "/$APP/$NAME.sh" "$ROOT/usr/bin/$NAME-classic"
else
    ln -s "/$APP/$NAME.sh" "$ROOT/usr/bin/$NAME"
fi
for d in applications icons metainfo mime; do
    [ -d "$ROOT/$APP/share/$d" ] && mkdir -p "$ROOT/usr/share/$d" && cp -a "$ROOT/$APP/share/$d/." "$ROOT/usr/share/$d/"
done

echo "== control file"
SIZE=$(du -sk "$ROOT" | cut -f1)
cat > "$ROOT/DEBIAN/control" <<CTRL
Package: $NAME
Version: $VERSION
Section: games
Priority: optional
Architecture: amd64
Installed-Size: $SIZE
Maintainer: TurboNZL <noreply@users.noreply.github.com>
Homepage: https://github.com/TurboNZL/turbomc-server
Depends: libc6, libstdc++6, libgcc-s1, libgl1, libopengl0, libegl1, libxkbcommon0, libxkbcommon-x11-0, libxcb-cursor0, libxcb-icccm4, libxcb-keysyms1, libxcb-xkb1, libxcb-image0, libxcb-render-util0, libxcb-shape0, libxcb-xinerama0, libfontconfig1, libfreetype6, libdbus-1-3, libglib2.0-0, libvulkan1, libwayland-client0, mesa-vulkan-drivers | vulkan-icd, libnss3, libgtk-3-0 | libgtk-3-0t64, libgbm1, libasound2 | libasound2t64, default-jre-headless | java-runtime-headless
Description: Run, update and manage Minecraft servers from one window
 TurboMC Server keeps all your Minecraft servers in one list. Install Vanilla,
 Paper, Purpur or Fabric, change versions, install Modrinth mods and plugins,
 edit server.properties, back up worlds and watch a live console.
 .
 Fork of Prism Launcher; not affiliated with Prism Launcher, Mojang or Microsoft.
CTRL

echo "== portable tarball (unpack anywhere, run turbomc-ui.sh; used by scripts/update.sh)"
echo "${GITHUB_SHA:-$(git -C "$BUILD/.." rev-parse HEAD 2>/dev/null || echo unknown)}" > "$ROOT/$APP/COMMIT"
if [ -n "$UI_DIR" ]; then
    tar -C "$ROOT/opt" -czf "$OUT/turbomc-server-linux-x86_64.tar.gz" "$NAME"
fi

echo "== build deb"
DEB="$OUT/${NAME}_${VERSION}_amd64.deb"
dpkg-deb --build --root-owner-group -Zxz "$ROOT" "$DEB" >/dev/null
echo "$DEB"
