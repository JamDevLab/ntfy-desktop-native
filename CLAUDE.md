# ntfy-desktop-native

Native tray client for ntfy (ntfy.sh and self-hosted) in Rust, Windows 11 and Linux first. Profile: none yet (desktop app in Rust; candidate for a new playbook profile, JamDevLab playbook `~/workspace/01-opensource-playbook`). Roadmap and decisions: local `PLAN.md`.

## Commands

```bash
cargo test                                   # run before reporting anything as done
cargo clippy --all-targets -- -D warnings    # CI fails on warnings
cargo fmt
cargo build --release
cargo build --release --target x86_64-pc-windows-gnu   # Windows exe via mingw-w64, for manual tests
```

## Structure

- `src/lib.rs` + modules: pure logic, no GUI, no network I/O, every function tested.
  - `ntfy.rs`: message model, `LineBuffer` (NDJSON stream parsing), `Backoff`.
  - `filter.rs`: whether a message shows a popup (priority, DND, muted topics, quiet hours).
  - `emoji.rs`: ntfy tags to emojis.
  - `config.rs`: TOML settings (servers, topics, username, notification rules, language, popup).
  - `cache.rs`: message history on disk (JSON Lines), loaded at start, trimmed to 500.
  - `popup.rs`: where the popup window goes relative to the tray icon.
- Binary (`src/main.rs` + modules), GUI and I/O:
  - `app.rs`: eframe app (message list, settings); `App::logic` also runs while hidden.
  - `worker.rs`: tokio thread, one task per server, toasts via notify-rust.
  - `autostart.rs`: Run registry value (Windows) or XDG autostart file (Linux).
  - `secret.rs`: passwords/tokens in the OS credential store (keyring), never in the config file.
  - `tray.rs`, `instance.rs` (single instance via localhost port 47913), `i18n.rs` (EN/DE texts).
  - `theme.rs`: colors, spacing, radii and the emoji font; the only place for design values.
  - Design rules (density, 4 px grid, type ramp, radii, contrast) and the tokens they map to: `docs/design.md`.
- Dev screenshots without a screen grabber: `NTFY_SCREENSHOT=.tools/x.ppm [NTFY_THEME=light] XDG_CONFIG_HOME=$PWD/.tools/xdg XDG_DATA_HOME=$PWD/.tools/xdg-data cargo run` (absolute paths, `directories` ignores relative ones) (debug builds only); fake server: `python3 tools/fake_ntfy.py 18080`, convert with `python3 tools/ppm2png.py in.ppm out.png`.

Threads: main thread owns eframe and the tray and never blocks on I/O. The worker talks to the UI only via channels (`UiCommand` to the worker, `WorkerEvent` to the UI followed by `ctx.request_repaint()`).

## Must not break

- Config file `config.toml` in the OS config dir (`de.JamDevLab.ntfy-desktop-native`) and its keys: changing them loses settings.
- Message cache `messages.jsonl` in the OS data dir (`de.JamDevLab.ntfy-desktop-native`): JSON Lines, one `{"server": <url>, "msg": <ntfy message>}` per line, oldest first. Old versions' files must keep loading; broken lines are skipped.
- Credential store entries: service `ntfy-desktop-native`, account = server URL without trailing slash. Changing this loses saved logins.
- Windows AppUserModelID `JamDevLab.NtfyDesktopNative` (registry `HKCU\Software\Classes\AppUserModelId`, `src/winapp.rs`): toasts are grouped and named by it.
- Autostart entries (`src/autostart.rs`): Windows `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `ntfy-desktop-native`, Linux `~/.config/autostart/ntfy-desktop-native.desktop`. Both start the exe with `--minimized`; renaming them leaves orphaned entries on users' machines.
- Icons: `docs/icon.svg` is the single source; `tools/make-icons.sh` regenerates `assets/icon-*.png` and `assets/icon.ico` (committed; embedded via `include_bytes!` and `build.rs` + `assets/app.rc` for the exe icon). Windows toasts read `IconUri` (PNG in the data dir, written by `src/winapp.rs`).
- Config key `app_name` (default "ntfy Desktop Native") is display-only; the AUMID, config dir and binary name stay fixed.
- Single instance (`src/instance.rs`): Unix socket `$XDG_RUNTIME_DIR/ntfy-desktop-native.sock` on Linux, localhost TCP port 47913 on Windows (and Linux without that variable). Handshake `ntfy-desktop-native show <user>` / `ok <user>`. Changing the address or the handshake lets an old and a new version run side by side once.

## Domain rules

- ntfy subscribe API: `GET <server>/<topic1,topic2>/json?since=<last id>`, one JSON object per line; events `open`, `keepalive`, `message`. Priority is 1-5, missing means 3. Spec: https://docs.ntfy.sh/subscribe/api/
- On 401/403 the worker stops retrying until settings change: ntfy rate-limits failed logins and answers 429 for minutes. On 429 it waits at least 60 s (`ntfy::retry_delay`).
- Do not put a total `timeout()` on the streaming reqwest client; time out each chunk read instead, so dead connections after standby are detected.

## Exceptions to the playbook

- No profile fits yet; `.gitignore` and CI are written by hand (Rust).
- Windows cannot be built in this WSL environment: CI runs on `windows-latest`, and the maintainer tests on Windows by hand.
