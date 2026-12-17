> **Status (2026-12-16):** implemented on the `tauri-2` branch. The addenda at the end supersede earlier sections: no Vue/TS frontend, settings live in the tray menu, the integrated Rust player is deferred, and the license is GPL-3.0-or-later. The single-arch macOS squeezelite binaries were kept, because `cargo tauri dev` on one Mac architecture needs them.

# Lyrion Minim: Tauri 2 rewrite plan

Target: Tauri **2.13.x** (crate `tauri` 2.13, `@tauri-apps/cli` 2.13.1 as of 2026-12-16).

## What the app does today (v0.2.8, Tauri 1)

- Menu bar / tray app, no dock icon on macOS.
- Clicking the tray icon toggles a borderless, transparent 440x700 window positioned under the icon. The window hides when it loses focus.
- The window is an iframe showing LMS Material's `/now-playing?player=<name>&layout=mobile`.
- It starts a bundled **squeezelite** sidecar (`-n <name> -M SqueezeLite<OS>`).
- It finds the server with UDP broadcast discovery on port 3483 (Rust, `discover.rs`).
- Settings screen (Vue + Vuetify): player name, autostart squeezelite, autodetect server or manual host:port. Saved as JSON in the app config dir.
- Tray menu: Quit, Configuration.

About 550 lines of real code in total: `App.vue` 382, `main.rs` 85, `discover.rs` 58.

## Problems in the current code

### Architecture
1. **The squeezelite process is managed by the webview (JS).** If the webview reloads, crashes, or the app quits any way other than the tray "Quit" item, squeezelite is orphaned and keeps running. It should be a Rust-owned child that is killed on `RunEvent::Exit`.
2. **Config is read and written from JS through broad fs permissions.** It should live in Rust (serde struct, one file) or use `tauri-plugin-store`.
3. **The server check uses the JS http plugin** with a `http://*/Material` scope. A Rust command using `reqwest` with a short timeout removes the need for that permission.
4. **No single-instance guard.** A second launch starts a second squeezelite that uses the same name.

### Bugs and fragility
5. `discover.rs`: `parse_reply(...).unwrap()` panics on any unexpected reply. It assumes NAME comes before JSON. It only takes the first responder. It returns `HashMap<String,String>` (port as a string), while the TS side expects a number.
6. `unwrap()` on every window and tray call in `main.rs`.
7. The sidecar arg validator is `\S+`, but the default player name is `"Lyrion Minim"`, which contains a space. I believe v1 anchors that regex, so the default name would be rejected. This goes away once Rust spawns the process.
8. The player name is not URL-encoded in the iframe URL, so names with `&`, `#` or spaces break it. It also matches the player by **name**. A stable `-m <MAC>` with `player=<MAC>` would be more robust.
9. Hide-on-blur combined with tray-click toggle makes the window flicker or re-open on Windows: blur hides it, then the click shows it again. This needs a short debounce.
10. On Linux, the tray icon does not emit left-click events in Tauri (libappindicator), so the window can't be opened. It needs a "Show" menu item.
11. The `Cmd+Q` accelerator on a tray menu item does nothing and is mac-specific.

### Open GitHub issues the rewrite can fix
- **#22**: the `.deb` installs `/usr/bin/squeezelite`, which collides with Debian's `squeezelite` package. Fix: rename the sidecar to `lyrion-minim-squeezelite` (`externalBin: ["binaries/lyrion-minim-squeezelite"]`).
- **#21**: on macOS the app asks for microphone permission repeatedly. Likely cause: squeezelite's PortAudio probes input devices. To try: add `NSMicrophoneUsageDescription` or an explicit `-o <device>`, and test whether the prompt still appears. This needs a Mac.
- **#11** (bundle names) and **#13** (logo) can be folded into the rewrite.

### Housekeeping
- Stale branches `with-settings` and `add-settings` (Feb 2025) are superseded by main. Delete them.
- Unused template leftovers: `vite.svg`, `vue.svg`, `tauri.svg`, the `os` plugin.
- Separate `x86_64-apple-darwin` and `aarch64-apple-darwin` squeezelite binaries are committed next to the universal one. Only the universal one is needed for the universal build.
- `Cargo.toml` still says `authors = ["you"]`. The package version (0.1.0) is out of sync with the app version (0.2.8).

## Recommendation: rewrite, don't migrate

`tauri migrate` would carry the problems above into v2. The app is small, so a clean v2 scaffold plus porting the behaviour takes about the same effort and fixes the architecture.

### New shape

**Rust (`src-tauri/src/`): owns all state and side effects**
```
main.rs / lib.rs   builder, plugins, tray, window events, RunEvent::Exit -> kill squeezelite
config.rs          #[derive(Serialize, Deserialize)] Config { version, player: {name, mac, autostart}, server: {autodetect, host, port} }
                   load/save to app_config_dir()/config.json, defaults, versioned migration
discovery.rs       UDP broadcast, generic TLV parser (no nom), collect all replies for ~2s,
                   returns Vec<Server { name, host, port: u16 }>, no panics
player.rs          Squeezelite child: start/stop/restart/status via tauri-plugin-shell sidecar,
                   held in Mutex<Option<CommandChild>> in app state; log stdout/stderr
server.rs          validate(host, port) -> reqwest HEAD /Material with 2s timeout
commands.rs        #[tauri::command] get_config, save_config, discover, validate_server,
                   player_status, player_start, player_stop
```
Plugins: `shell` (sidecar only, used from Rust), `positioner` (feature `tray-icon`), `single-instance`, and optionally `autostart` (launch at login, a natural fit for a menu bar app).
Crates: `serde`, `serde_json`, `tokio`, `reqwest` (rustls), `thiserror`. Drop `nom` and `anyhow`.

**Frontend: thin, two views**
- Player view: iframe to Material (keeps the rounded, translucent shell).
- Settings view: about 5 fields that call Rust commands. Events from Rust: `player-status`, `show-settings`.
- **Drop Vuetify.** It is a large dependency for one form and is now on v4, which would be another migration. Options:
  - (a) **Vanilla TS + small CSS**. Smallest and no framework churn. **Recommended**: the UI is one form.
  - (b) Keep Vue 3 without Vuetify.
- Strict CSP, with `frame-src http: https:` for the LMS iframe.

**Capabilities (Tauri 2 permission system)**: `core:default`, `core:window:allow-hide/show`, `core:event:default`. No fs, http, or shell permissions in the webview, because Rust does all of that. This is a big security improvement over the v1 allowlist.

**Config (`tauri.conf.json` v2)**: `app.windows` (`transparent`, `decorations:false`, `visible:false`, `skipTaskbar:true`, `alwaysOnTop`), `app.macOSPrivateApi:true` for transparency, `bundle.externalBin: ["binaries/lyrion-minim-squeezelite"]`, identifier `com.lyrion-minim.app` unchanged so existing users' config dir still resolves.

**Config compatibility**: read the existing v1 `config.json` (`fileSpecVersion: 1`) and migrate it to the new struct, so existing users keep their settings.

### CI (`.github/workflows/main.yml`)
- Ubuntu: `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf` (drop 4.0). Use ubuntu-22.04 or 24.04.
- `tauri-apps/tauri-action@v0` supports v2 as is.
- Add a PR workflow: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (discovery parser and config migration unit tests), `tsc --noEmit`.
- Optional: Windows/Linux arm64 builds need extra squeezelite binaries.
- Optional: Apple signing and notarisation, which removes the un-quarantine step in the README. Needs an Apple Developer account ($99/yr).

## Phases

1. **Scaffold**: new branch `tauri-2`, `pnpm create tauri-app` (vanilla-ts) template merged into repo, icons and binaries carried over, sidecar renamed. *Builds and shows an empty tray app.*
2. **Rust core**: config, discovery (with unit tests on captured reply bytes), squeezelite lifecycle, validate, commands. *`cargo test` passes.*
3. **Tray and window**: tray menu (Show / Settings / Quit), positioner, toggle with blur debounce, macOS accessory policy, single instance.
4. **Frontend**: settings form and player iframe, wired to commands and events.
5. **Packaging and CI**: updated workflow, PR checks, README.
6. **Manual test on each OS**: tray position, squeezelite appears in LMS, playback, quit kills squeezelite, old config migrated, .deb installs alongside Debian squeezelite (#22), mic prompt (#21).

Rough size: about 600 to 800 lines total including tests.

## Dev tools needed

| Where | What | Size |
|---|---|---|
| Your Mac | Xcode **Command Line Tools** (`xcode-select --install`), **not** full Xcode. Full Xcode is only for iOS. Plus rustup, Node, pnpm | CLT about 1.5 to 2 GB; Rust about 1 to 1.5 GB; `target/` dir 2 to 4 GB |
| Windows (only if building locally) | VS Build Tools "Desktop C++" workload, plus WebView2 (preinstalled on Win 11) | about 6 to 8 GB. CI can do Windows builds instead. |
| Linux / this cloud container | rustup plus `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev build-essential` | about 1.5 GB plus about 3 GB build cache. apt and rustup are both reachable here. |

The container can compile, run `cargo test`, run clippy, and do Linux builds. It **cannot** check tray or window behaviour visually or test macOS/Windows, so phase 6 has to happen on your machines or through CI artifacts.

## Addendum: replacing the squeezelite sidecar

- **Building squeezelite from source: not worth it.** It is C, GPLv3, and depends on PortAudio/ALSA, libFLAC, libmad/mpg123, vorbis, faad, soxr and optionally ffmpeg. Cross-building all of that for Windows and macOS is the painful part. It would still run as a separate process unless linked in, and linking it makes Minim GPLv3. If you want reproducible binaries, download pinned upstream release binaries in CI and check their checksums.
- **Line-by-line port of squeezelite to Rust: no.** Write a fresh player on existing crates instead:
  - `slimproto` 0.1.26 (MIT): protocol codec, discovery, status
  - `symphonia` 0.6 (MPL-2.0): decoders
  - `cpal` 0.18: audio output
  - `rubato`: resampling
  - Reference implementation: GeoffClements/lms-player ("Vibe", GPLv3, ~5k LOC; read it, don't copy it unless Minim goes GPLv3)
- **Plan:** in phase 2, put a `Player` trait in Rust (`start/stop/status/events`). Ship the squeezelite backend first. Add a native backend (phase 7) behind an "experimental" setting. Make it the default once timing and sync are proven.
- **Native backend scope:**
  - Core: HELO/STAT, strm s/p/u/q/f/t, audg, HTTP stream fetch, decode, output.
  - Advertise only the codecs symphonia handles, so LMS transcodes the rest.
  - Hard parts: accurate elapsed time and output latency reporting, sync groups (multi-room), gapless playback and crossfade, device changes, sleep/wake.
  - Estimate: 1.5–3k LOC.

## Addendum: native UI instead of a TS settings screen (decided: GPLv3, integrated player deferred)

Tauri has no native widget toolkit, and the player is a webview anyway. So: put **every toggle in the native tray menu**. Keep one tiny plain-HTML window, used only where text entry is unavoidable.

Tray menu (native `tauri::menu` on all 3 OSes):
```
Show Player                (needed on Linux; no tray left-click there)
─────────
✓ Player running           CheckMenuItem: start/stop squeezelite
Server ▸  ✓ Auto-detect
          ─────────
          ✓ Living Room LMS (192.168.1.10)   discovered servers, check = selected
            Rescan
            Other server…   opens the tiny prompt window
─────────
✓ Start player on launch
✓ Launch at login          tauri-plugin-autostart
─────────
About Lyrion Minim (v0.x)
Quit
```
- **Player name: drop the field.** Pass squeezelite `-N <app_config_dir>/player-name` so a rename made in LMS/Material persists. Default name = the machine's hostname. Pass a stable `-m <MAC>` (generated once, saved in config) and point the iframe at `player=<MAC>`, so renames never break it.
- **"Other server…" window**: about 60 lines of static HTML/JS (host, port, Connect button, error text). Styled with `font: menu; color-scheme: light dark; accent-color: AccentColor`, so it follows the OS theme.
- First run: auto-detect. If nothing is found, open the "Other server…" window.
- **No Vue, Vuetify, Vite or TypeScript.** `frontendDist` points at a static folder (shell page with iframe + prompt page). There is no frontend build step, and the `tauri` CLI comes from `cargo install tauri-cli`. package.json and node_modules go away.
