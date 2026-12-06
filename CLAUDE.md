# ntfy-desktop-native

Native tray client for ntfy (ntfy.sh and self-hosted) in Rust, Windows 11 and Linux first. Profile: none yet (desktop app in Rust; candidate for a new playbook profile, JamDevLab playbook `~/workspace/01-opensource-playbook`). Roadmap and decisions: local `PLAN.md`.

## Commands

```bash
cargo test                                   # run before reporting anything as done
cargo clippy --all-targets -- -D warnings    # CI fails on warnings
cargo fmt
cargo build --release
```

## Structure

- `src/lib.rs` + modules: pure logic, no GUI, no network I/O, every function tested.
  - `ntfy.rs`: message model, `LineBuffer` (NDJSON stream parsing), `Backoff`.
  - `filter.rs`: whether a message shows a popup (priority, DND, muted topics, quiet hours).
  - `emoji.rs`: ntfy tags to emojis.
- `src/main.rs`: GUI binary (eframe + tray-icon), network worker on its own tokio thread.

Threads: main thread owns eframe and the tray and never blocks on I/O. The worker talks to the UI only via channels (`UiCommand` to the worker, `WorkerEvent` to the UI followed by `ctx.request_repaint()`).

## Must not break

- Config and message cache file names and formats in the user's config dir: changing them loses settings and history.

## Domain rules

- ntfy subscribe API: `GET <server>/<topic1,topic2>/json?since=<last id>`, one JSON object per line; events `open`, `keepalive`, `message`. Priority is 1-5, missing means 3. Spec: https://docs.ntfy.sh/subscribe/api/
- Do not put a total `timeout()` on the streaming reqwest client; time out each chunk read instead, so dead connections after standby are detected.

## Exceptions to the playbook

- No profile fits yet; `.gitignore` and CI are written by hand (Rust).
- Windows cannot be built in this WSL environment: CI runs on `windows-latest`, and the maintainer tests on Windows by hand.
