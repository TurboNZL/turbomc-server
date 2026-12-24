#!/bin/sh
# The window against an installed TurboMC Server: import a tiny server, then Start, agree, type and Stop with the mouse and keys.
# Needs: turbomc-server installed, a JDK 21, Xvfb, xdotool, ImageMagick. Argument: the turbomc-window program.
set -eu
window=$(realpath "$1")
here=$(dirname "$(realpath "$0")")
out=$PWD/shots
work=$(mktemp -d)
mkdir -p "$out" "$work/server" "$work/classes"
export TURBOMC_SOCKET=$work/core.sock HOME=$work/home XDG_DATA_HOME=$work/home/data DISPLAY=:93
unset WAYLAND_DISPLAY

javac --release 21 -d "$work/classes" "$here/Server.java"
jar --create --file "$work/server/paper-1.21.4-1.jar" --main-class Server -C "$work/classes" .
printf '#!/bin/sh\njava -Xms128M -Xmx256M -jar paper-1.21.4-1.jar nogui\n' > "$work/server/start.sh"

Xvfb :93 -screen 0 1000x680x24 >/dev/null 2>&1 & x=$!
/opt/turbomc-server/turbomc-server.sh -d "$work/data" --serve >"$out/core.log" 2>&1 & core=$!
for _ in $(seq 1 100); do [ -S "$TURBOMC_SOCKET" ] && break; sleep 0.3; done
python3 "$here/api.py" import "$work/server" "Test server"

"$window" >"$out/window.log" 2>&1 & app=$!
sleep 8
xdotool search --name TurboMC windowfocus
click() { xdotool mousemove "$1" "$2"; sleep 0.5; xdotool click 1; sleep "${3:-1}"; }
shot() { import -window root "$out/$1.png"; }
id=$(python3 "$here/api.py" servers.list | python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["id"])')
console() { python3 "$here/api.py" servers.console "{\"id\":\"$id\",\"max\":200}"; }
state() { python3 "$here/api.py" servers.get "{\"id\":\"$id\"}" | python3 -c 'import json,sys; print(json.load(sys.stdin)["state"])'; }

shot 1-open
click 872 36 2                      # Start
shot 2-start
if [ "$(state)" = stopped ]; then   # the EULA question
  click 375 394 6
fi
shot 3-running
click 500 652; xdotool type --delay 80 "say hello"; xdotool key Return; sleep 3
shot 4-command
failed=0
console | grep -q 'ran: say hello' && echo "command reached the server" || { echo "command did not reach the server"; failed=1; }
click 873 36 5                      # Stop
shot 5-stopped
[ "$(state)" = stopped ] && echo "stopped from the window" || { echo "still $(state)"; failed=1; }
# the window colours lines by these names, so the core must still use them
console | python3 -c 'import json,sys; l={x["level"] for x in json.load(sys.stdin)}; print("levels:", sorted(l)); sys.exit(not {"warn","manager"} <= l)' || { echo "the core's level names are not the ones the window colours"; failed=1; }
kill -0 $app && echo "window still running" || failed=1
ps -o rss= -p $app | awk '{print "window resident memory, software graphics: " int($1/1024) " MiB"}'
kill $app $core $x 2>/dev/null || true
[ $failed = 0 ] || { console; cat "$out/window.log" "$out/core.log"; exit 1; }
