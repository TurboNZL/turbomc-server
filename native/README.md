# The window, natively (a try-out)

A second window for TurboMC Server, drawn with [egui](https://github.com/emilk/egui), beside the Electron one in `desktop/`.
It uses the same core through the same API (`docs/development/API.md`), so both can be open on the same servers.
It has the server list and each server's page with its console: Start, Stop, Restart, Force stop, commands, the EULA and
Java questions. Import, New and the other tabs are still only in the main window.

```
cargo test                 # what the window knows and does (src/model.rs), with no screen
cargo run --release        # against the installed core; TURBOMC_CORE and TURBOMC_SOCKET override
TURBOMC_SOCKET=/tmp/t.sock tests/fake_core.py &  TURBOMC_SOCKET=/tmp/t.sock cargo run    # against a stand-in
tests/real/run.sh target/release/turbomc-window                                           # against the real core, as CI does
```
