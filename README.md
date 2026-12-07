<div align="center">

<img src="docs/icon.svg" width="96" alt="">

# ntfy-desktop-native

### Native ntfy notifications on your desktop

**English** · [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/JamDevLab/ntfy-desktop-native)](https://github.com/JamDevLab/ntfy-desktop-native/releases/latest)
[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue)](LICENSE)
[![CI](https://github.com/JamDevLab/ntfy-desktop-native/actions/workflows/ci.yml/badge.svg)](https://github.com/JamDevLab/ntfy-desktop-native/actions/workflows/ci.yml)

</div>

A small tray app for [ntfy](https://ntfy.sh) on Windows and Linux. It subscribes to your topics on ntfy.sh or your own server, shows native desktop notifications and keeps a chat-style history. Written in Rust without a browser engine, so it stays light compared to Electron-based clients.

> **Status:** early development, no release yet.

## Features

- **Native notifications**: Windows toasts and Linux desktop notifications (D-Bus).
- **Tray first**: closing the window keeps it running in the tray.
- **Reliable stream**: reconnects with backoff and fetches missed messages after standby.
- **Notification rules**: minimum priority, do not disturb, muted topics (right-click a topic) and quiet hours.
- **Login**: access token or username and password; secrets are kept in the system credential store (Windows Credential Manager, Secret Service on Linux), never in the config file.
- **Window style** (optional): a normal window, a borderless popup right above the tray icon that hides when you click elsewhere, or a borderless window docked at the bottom right that stays until Esc or the tray icon.
- **Send messages**: publish to any of your topics from the bottom bar of the message list.
- **Multiple servers**: ntfy.sh and self-hosted servers side by side, topics filterable.
- **Emoji tags in color**: ntfy tags like `warning` show as ⚠️, using the system emoji font.
- **Safe links**: click URLs, actions and attachments open in the browser; only `http`, `https` and `mailto` links are opened.
- **English and German**: follows the system language or set it in Settings.
- **Your own app name**: rename the window, tray tooltip and toasts in Settings.
- **Light and dark mode**: follows the system.

## Privacy

- No ads, no tracking, no analytics. The app only talks to the ntfy servers you configure.

## Quick start

There is no release yet. See [Development](#development) to build it yourself.

On Debian and Ubuntu, once releases exist, install the `.deb` from the release page:

```sh
sudo apt install ./ntfy-desktop-native-linux-x64.deb
```

To build the package yourself: `cargo install cargo-deb && cargo deb` (the file lands in `target/debian/`).

## Development

Requirements: Rust (stable). On Linux the tray icon needs a StatusNotifier host (KDE, most desktops; on GNOME the AppIndicator extension, which Ubuntu ships).

```sh
cargo test
cargo build --release
```

### Releasing

1. Set `version` in `Cargo.toml`.
2. Date the CHANGELOG entry: `## [Unreleased]` becomes `## [X.Y.Z] - YYYY-MM-DD` in `CHANGELOG.md` (and `CHANGELOG.de.md`).
3. Commit `Release X.Y.Z`, then tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`.

The tag starts `.github/workflows/release.yml`, which builds the Windows and Linux binaries and creates the GitHub release with checksums.

## Contributing

Issues and pull requests are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md). Please report security issues privately as described in [SECURITY.md](SECURITY.md).

## AI assistance

This project was developed with the help of AI tools (Claude by Anthropic). The maintainer set the requirements, made the design decisions and reviewed and tested the results. The code is covered by automated tests but has not been independently audited.

## License

ntfy-desktop-native is licensed under the [GNU Affero General Public License v3.0](LICENSE) or later (AGPL-3.0-or-later). Copyright (C) 2026 JamDevLab.

The binary embeds a subset of the [Material Design Icons](https://pictogrammers.com/library/mdi/) font (Pictogrammers, Apache-2.0, see [assets/mdi-LICENSE.txt](assets/mdi-LICENSE.txt)). Rust dependencies (see `Cargo.lock`) keep their own licenses.

### Trademarks

ntfy is a project by Philipp C. Heckel. This project is an independent client and is not affiliated with the ntfy project.
