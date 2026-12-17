# Lyrion Minim

A minimal menu bar / system tray client for [Lyrion Music Server](https://lyrion.org) (LMS).

It runs a bundled [Squeezelite](https://github.com/ralph-irving/squeezelite) player
and shows the [Material skin](https://github.com/CDrummond/lms-material)'s
now-playing screen in a small popover window under the tray icon.

## Using it

- **Left-click** the tray icon to show or hide the player.
- **Right-click** (or use *Show Player* on Linux, where tray clicks aren't reported) for the menu:
  - **Player Running**: start or stop the built-in Squeezelite player.
  - **Server**: servers found on your network, *Auto-detect*, *Search Again*, and
    *Other Server…* to enter an address by hand (for example over a VPN).
  - **Start Player on Launch** and **Launch at Login**.
  - **About Lyrion Minim**: version, and links to the project, release notes and issues.
  - **Check for Updates…** and **Check for Updates Automatically** (on by default).
    The app checks GitHub Releases at launch and every 6 hours. When it finds a new
    version, *Update Available* appears at the top of the menu; it never pops up a
    window on its own. The update window shows the release notes and download progress.
    Installing stops the player, replaces the app and restarts it.
    On Linux this works for the AppImage, and for the .deb/.rpm with an admin password
    prompt.
  - **Window**:
    - *Portrait* (440×710, default) or *Landscape* (940×580) size.
    - *Resizable*: drag the edges or the corner grip. The size is remembered as *Custom*.
    - *Floating Window*: the player stays open when you click elsewhere. Drag it by the
      bar along its top edge, and it reopens where you left it.
    - *Opacity*, and *Reset Window* to go back to the defaults.
- **Renaming the player**: do it in LMS or Material like any other player. Minim keeps
  the name across restarts.

Settings live in the OS config directory, for example
`~/Library/Application Support/com.lyrion-minim.app/` on macOS. Logs are in the OS log
directory, for example `~/Library/Logs/com.lyrion-minim.app/`. Settings from 0.2.x
are migrated automatically.

## Target platforms

- macOS (Apple Silicon and Intel, universal binary)
- Windows 10/11
- Linux (x86_64; the tray needs an AppIndicator/StatusNotifier host)

### macOS first launch

The macOS app is *ad-hoc* signed but not notarized: there's no paid Apple Developer
account. macOS will refuse to open it the first time with "Apple could not verify…".
To allow it once:

- **macOS 15 and later:** try to open the app, then go to **System Settings → Privacy &
  Security**, scroll down and click **Open Anyway**.
- **macOS 14 and earlier:** right-click the app in Finder and choose **Open**.
- **Or, any version:** `xattr -dr com.apple.quarantine "/Applications/Lyrion Minim.app"`

macOS will also ask for **Local Network** access, which is needed to find and talk to
your server. Because ad-hoc signatures change with every build, macOS may ask for these
permissions again after an update.

Windows builds are unsigned too, so SmartScreen may warn: choose *More info → Run anyway*.

## Development

Built with [Tauri 2](https://tauri.app). All logic is in Rust (`src-tauri/src/`).
The UI is two static pages in `ui/` (the player shell and the *Other Server…* dialog).
There is no frontend build step and no Node dependency.

| File | Purpose |
|---|---|
| `lib.rs` | App setup, window behaviour, commands |
| `tray.rs` | Tray icon and menu (the settings UI) |
| `player.rs` | Squeezelite process supervision |
| `discovery.rs` | UDP server discovery |
| `server.rs` | Server/Material reachability check |
| `config.rs` | Settings file and migration from 0.2.x |

### Prerequisites

- Rust (via [rustup](https://rustup.rs))
- The Tauri CLI: `cargo install tauri-cli --version '^2' --locked`
- Platform tools ([details](https://tauri.app/start/prerequisites/)):
  - macOS: Xcode Command Line Tools (`xcode-select --install`). Full Xcode is not needed.
  - Windows: Visual Studio Build Tools with "Desktop development with C++".
  - Debian/Ubuntu: `sudo apt install libwebkit2gtk-4.1-dev build-essential libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`

### Commands

```sh
cd src-tauri
cargo tauri dev        # run in development
cargo test             # unit tests
cargo clippy --all-targets -- -D warnings
cargo tauri build      # release bundles in src-tauri/target/release/bundle/
```

### Squeezelite binaries

Prebuilt binaries are in `src-tauri/binaries/`, named
`lyrion-minim-squeezelite-<target-triple>` as Tauri requires. The `lyrion-minim-`
prefix keeps the Linux packages from clashing with a distro `squeezelite` package.
To rebuild the macOS universal binary:

```sh
lipo -create -output lyrion-minim-squeezelite-universal-apple-darwin \
  lyrion-minim-squeezelite-x86_64-apple-darwin lyrion-minim-squeezelite-aarch64-apple-darwin
```

### Icons

All icons come from one generator, `src-tauri/icons/source/generate.js`. After changing
it, run `src-tauri/icons/source/build.sh`, which needs node, `rsvg-convert` (librsvg),
ImageMagick and the Tauri CLI. It writes:

- `icon.icns` for macOS, on Apple's icon grid with a transparent margin and drop shadow.
- `icon.ico` for Windows. The 16 to 32 px sizes use heavier strokes so they stay sharp.
- PNGs for Linux and the Windows Store logos.
- `tray/` icons:
  - macOS: a black template image, which macOS tints to match the menu bar.
  - Windows and Linux: full colour.

### Releasing

Bump `version` in `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml` (and run any
cargo command so `Cargo.lock` follows), write `RELEASE_NOTES.md`, then push to
the `release` branch. CI builds all platforms into a draft GitHub release, along with
signed update bundles and the `latest.json` update manifest. Publish the draft to send it
to installed apps. Every pull request also produces test builds under the workflow run's
*Artifacts*, without update bundles.

Update bundles are signed with a minisign key (separate from macOS code signing). One-time
setup:

```sh
cargo tauri signer generate -w ~/.tauri/lyrion-minim.key   # or: npx @tauri-apps/cli signer generate -w ...
gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/lyrion-minim.key
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD             # the password you chose
```

Put the contents of `~/.tauri/lyrion-minim.key.pub` in `plugins.updater.pubkey` in
`src-tauri/tauri.conf.json`. Keep the private key backed up: installed apps accept only
updates signed with it.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).

## Acknowledgements

- [Lyrion Music Server](https://github.com/LMS-Community)
- [LMS Material skin](https://github.com/CDrummond/lms-material)
- [Squeezelite](https://github.com/ralph-irving/squeezelite) (GPLv3), bundled as a separate program
- [mprisqueeze](https://github.com/jecaro/mprisqueeze), whose discovery code inspired the original version
- [Tauri](https://tauri.app)
- [LMS Forums](https://forums.lyrion.org/forum/)
