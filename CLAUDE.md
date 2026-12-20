# ntfy-desktop-native

Native tray client for ntfy (ntfy.sh and self-hosted) in Rust, Windows 11 and Linux first.

<!-- Keep this file under 100 lines. Only what the agent cannot find by looking. -->

## Commands

```bash
cargo test                                   # run before reporting anything as done
cargo clippy --all-targets -- -D warnings    # CI fails on warnings
cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings   # Windows-only code compiles too
cargo fmt
cargo build --release
cargo build --release --target x86_64-pc-windows-gnu   # Windows exe via mingw-w64, for manual tests
cargo deb                                    # .deb in target/debian/ (cargo-deb 3.8.0, build the release binary first)
sh tools/make-screenshots.sh                 # docs/screenshots/{en,de}/*.png (debug build + fake server)
node tools/make-social.mjs                   # docs/social-preview.png (needs Chrome)
sh tools/make-icons.sh                       # assets/icon-*.png and icon.ico from docs/icon.svg
```

## Structure

- `src/lib.rs` + modules: pure logic, no GUI, no network I/O, every function tested.
  - `ntfy.rs`: message model with field caps, `LineBuffer` (NDJSON stream parsing), `Backoff`, link and action rules (`is_safe_link`, `is_local_target`, `Action::needs_confirm`).
  - `filter.rs`: whether a message shows a popup (priority, DND, muted topics, quiet hours).
  - `emoji.rs`, `markdown.rs`: ntfy tags to emojis; the small Markdown subset.
  - `config.rs`: TOML settings; `cache.rs`: message history (JSON Lines, trimmed to `history_limit`, default 100); `private.rs`: owner-only files (0600).
  - `popup.rs`: popup window position; `restart.rs`: relaunch arguments and the `--data-path <dir>` parsing; `sound.rs`: sound per priority; `update.rs`: version comparison, release asset URLs and minisign verification of the installer (`PUBLIC_KEY`).
  - `catchup.rs`: backlog detection after a (re)connect (one summary toast); `unread.rs`: unread count per topic; `trayicon.rs`: tray icon pixels for a state and the tooltip text.
  - `download.rs`: attachment file names, `.download` suffix, Mark of the Web content; `preview.rs`: when an image may carry the login, decoding.
- Binary (`src/main.rs` + modules), GUI and I/O:
  - `app.rs`: eframe app (message list, settings with the tabs Server, Notifications, Appearance, General); `App::logic` also runs while hidden.
    - `app/messages.rs`: message list, topic chips, message cards, clear button.
    - `app/settings.rs`: settings view (four tabs), save bar, save and restart.
    - `app/publish.rs`: publish bar and its topic targets.
    - `app/widgets.rs`: small shared widgets (`card`, `section`, `reveal`, `icon_button`, `color_swatch`, ...).
  - `worker.rs`: tokio thread, one task per server, toasts (notify-rust on Linux, tauri-winrt-notification on Windows), downloads, update check, `http` actions.
  - `paths.rs`: config, cache and toast icon locations (OS folders, or `--data-path <dir>` for portable use; credentials stay in the keyring, autostart does not pass it).
  - `autostart.rs`, `secret.rs` (keyring, never the config file), `tray.rs`, `instance.rs`, `i18n.rs` (EN/DE texts, add every new text to both), `icon.rs` (MDI glyph codes), `winapp.rs` (AppUserModelID, Windows only).
  - `theme.rs`: colors, spacing, radii and the emoji font; the only place for design values. Design rules and the tokens they map to: `docs/design.md`.
- Packaging: `installer/ntfy-desktop-native.iss` (Inno Setup, Windows installer), `[package.metadata.deb]` in `Cargo.toml` (.deb), `.github/workflows/` (CI; release on tag `vX.Y.Z`).
- Dev screenshots by hand: `NTFY_SCREENSHOT=/abs/x.ppm [NTFY_THEME=light] [NTFY_DEBUG_TAB=notifications] XDG_CONFIG_HOME=/abs/xdg XDG_DATA_HOME=/abs/xdg-data cargo run` (absolute paths, `directories` ignores relative ones; debug builds only); fake server: `python3 tools/fake_ntfy.py 18080`; convert with `python3 tools/ppm2png.py in.ppm out.png`.

Threads: main thread owns eframe and the tray and never blocks on I/O. The worker talks to the UI only via channels (`UiCommand` to the worker, `WorkerEvent` to the UI followed by `ctx.request_repaint()`).

## Release

Set `version` in `Cargo.toml`, date the CHANGELOG sections (`CHANGELOG.md` and `.de.md`), commit `Release X.Y.Z`, tag `vX.Y.Z`. The workflow checks tag against `Cargo.toml`, builds the Windows installer and portable zip, the Linux binary and the `.deb` (all `--locked`), then publishes the release with `SHA256SUMS.txt` and build attestations (globs `ntfy-desktop-native-*`). The installer cannot be built in WSL; only CI runs Inno Setup. CI signs the setup with minisign (secret `MINISIGN_SECRET_KEY`, key with an empty password, fed to `minisign -S` on stdin) and publishes `…-setup.exe.minisig`; the release job fails without the secret and check-version fails while `PUBLIC_KEY` in `src/update.rs` is `PLACEHOLDER`.

## Must not break

- Config file `config.toml` in the OS config dir (`de.JamDevLab.ntfy-desktop-native`) and its keys: changing them loses settings.
- Message cache `messages.jsonl` in the OS data dir (`de.JamDevLab.ntfy-desktop-native`): JSON Lines, one `{"server": <url>, "msg": <ntfy message>}` per line, oldest first. Old versions' files must keep loading; broken lines are skipped.
- Credential store entries: service `ntfy-desktop-native`, account = server URL without trailing slash. Changing this loses saved logins.
- Windows AppUserModelID `JamDevLab.NtfyDesktopNative` (registry `HKCU\Software\Classes\AppUserModelId`, `src/winapp.rs`, also on the installer's Start menu shortcut): toasts are grouped and named by it.
- Installer `AppId` GUID in `installer/ntfy-desktop-native.iss`: it identifies the install for upgrades and the uninstaller. The uninstaller removes the autostart Run value and keeps config and data.
- Autostart entries (`src/autostart.rs`): Windows `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `ntfy-desktop-native`, Linux `~/.config/autostart/ntfy-desktop-native.desktop`. Both start the exe with `--minimized`; renaming them leaves orphaned entries on users' machines.
- Icons: `docs/icon.svg` is the single source; `tools/make-icons.sh` regenerates `assets/icon-*.png` and `assets/icon.ico` (committed; embedded via `include_bytes!` and `build.rs` + `assets/app.rc` for the exe icon). Windows toasts read `IconUri` (PNG in the data dir, written by `src/winapp.rs`).
- Config key `app_name` (default "ntfy Desktop Native") is display-only; the AUMID, config dir and binary name stay fixed.
- Single instance (`src/instance.rs`): Unix socket `$XDG_RUNTIME_DIR/ntfy-desktop-native.sock` on Linux, localhost TCP port 47913 on Windows (and Linux without that variable). Handshake `ntfy-desktop-native show <user>` / `ok <user>`. Changing the address or the handshake lets an old and a new version run side by side once.
- `PUBLIC_KEY` in `src/update.rs` (minisign): installed versions verify updates against it, so changing it breaks updating for them (they need a manual install). The signature asset `ntfy-desktop-native-<version>-windows-x64-setup.exe.minisig` with trusted comment `file:<setup name>` is what the in-app update downloads.
- Release asset names `ntfy-desktop-native-<version>-windows-x64-{setup.exe,portable.zip}`, `ntfy-desktop-native-<version>-linux-x64` and `.deb`: the README and the release notes point to them.

## Domain rules

- ntfy subscribe API: `GET <server>/<topic1,topic2>/json?since=<last id>`, one JSON object per line; events `open`, `keepalive`, `message`. Priority is 1-5, missing means 3. Spec: https://docs.ntfy.sh/subscribe/api/
- On 401/403 the worker stops retrying until settings change: ntfy rate-limits failed logins and answers 429 for minutes. On 429 it waits at least 60 s (`ntfy::retry_delay`).
- Do not put a total `timeout()` on the streaming reqwest client; time out each chunk read instead, so dead connections after standby are detected. Downloads: 30 s only until the response starts.
- Messages are untrusted input: links are limited to http(s) and mailto, an `http` action to a local or private target needs an in-app confirmation, the login goes only to the server's own origin, message fields are capped when parsed.

## Known gaps

- No `cargo audit` or `cargo deny` job in CI yet (needs a SHA-pinned action).
- Windows cannot be built or run in the WSL dev environment: CI runs on `windows-latest`, and the maintainer tests on Windows by hand.
