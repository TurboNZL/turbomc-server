# Core API

`turbomc-server --serve` runs the manager with no window (Qt's offscreen platform, no first-run wizard) and listens on a local socket:
`$TURBOMC_SOCKET`, else `$XDG_RUNTIME_DIR/turbomc-server.sock`, else `/tmp/turbomc-server-<uid>.sock`. `-d <dir>` picks the data folder.

One JSON object per line. Request `{"id":1,"method":"servers.list","params":{}}`, answer `{"id":1,"ok":true,"result":...}` or `{"id":1,"ok":false,"error":"text"}`. Anything without an `id` is an event.

| Method | Params | Result |
|---|---|---|
| `hello` | | name, protocol, dataDir |
| `software.list` | | `[{key, name}]` |
| `software.versions` | software, unstable | `[{id, stable, time}]` (answers when the lookup finishes) |
| `servers.list` / `servers.get` | id | server(s): id, name, software, softwareName, version, state, group, path, eula, addons |
| `servers.import.inspect` | path | what is in a server folder you already have: `{error, name, jar, software, version, javaMajor, minMem, maxMem, jvmArgs, script, eula}` (read from the jar name and `start.sh`; changes nothing) |
| `servers.import` | path, name? | `{task}`; links to the folder (nothing is copied), so deleting the server only removes the link |
| `servers.create` | name, software, version, group | `{task}`; progress arrives as `task` events |
| `servers.start` | id | error `eula` (ask the user, then `servers.acceptEula`), `java:<n>:<text>` (no suitable Java), or text |
| `servers.acceptEula` / `servers.stop` / `servers.kill` | id | |
| `servers.command` | id, text | |
| `servers.console` | id, max | `[{level, text}]` |
| `servers.rename` / `servers.delete` | id, name | delete refuses a running server |
| `servers.version.change` | id, software, version, backup (default true) | `{task}`; backs the world up first, then installs; progress as `task` events |
| `servers.properties.get` | id | `[{key, value, description}]` |
| `servers.properties.set` | id, values `{key: value}` | |
| `servers.backups.list` / `.create` / `.restore` / `.delete` | id, label / path | restore backs up the current world first |
| `servers.addons.list` | id | `{folder, items:[{file,title,version,project,size,enabled}]}` for `mods/` (Fabric) or `plugins/` (Paper, Purpur) |
| `servers.addons.search` | id, query, offset | Modrinth search filtered to the server's software and Minecraft version: `{total, items:[{project,title,author,description,downloads}]}` |
| `servers.addons.install` | id, project, title | returns `{task}`; installs the newest compatible release plus required dependencies, checks the hash, emits `addons.changed` |
| `servers.addons.remove` / `.enable` | id, file (, enabled) | server must be stopped; turning off renames to `.jar.disabled` |
| `servers.notes.get` / `.set` | id (, text) | stored as `notes.txt` beside the server folder |
| `servers.worlds.list` | id | folders with a `level.dat`: `[{name,size,active}]`; size includes `_nether` and `_the_end` |
| `servers.worlds.delete` / `.setActive` | id, name | stopped servers only; setActive writes `level-name` |
| `servers.settings.get` / `.set` | id (, minMemory, maxMemory, jvmArgs, javaPath) | memory in MB; empty `javaPath` means automatic |

Events: `console.line {server, text, level}`, `server.state {server, state}` (stopped, starting, running, stopping), `server.exited {server, code, crashed}`, `servers.changed`, `task {task, state: running|done|failed, progress, status, error}`.

Java: each server records the Java it needs when it is installed; the core scans the usual places (`/usr/lib/jvm`, `~/.sdkman`, `~/.jdks`, ...) and picks the exact major version or the next newer one. A per-server Java path override wins.

| `java.list` | | installed Java runtimes `[{path,major}]` |
| `java.install` | major | downloads a Temurin JRE (Adoptium) into `<data>/java/jre-<major>`; only on request |
| `servers.network.get` | id | `{port, addresses:[{name,ip}], running, portFree, upnpOpen, upnpPort, externalIp}` |
| `servers.network.open` / `.close` | id | UPnP port mapping (TCP) on the router, only on request; `TURBOMC_UPNP_URL` skips discovery (testing) |
| `servers.disk.get` | id | `{total, entries:[{name,size}]}` sorted by size, top level of the server folder plus its backups |

Not in the API yet: Quilt and Pumpkin, Windows/macOS specifics.


`--serve --exit-when-idle`: the core quits by itself once no UI is connected and no server is running. The new window passes it when it starts the core, so closing the window never leaves a stray process, and never kills a server that is still running.
