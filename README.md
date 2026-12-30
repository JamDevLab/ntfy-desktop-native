<div align="center">

<img src="docs/icon.svg" width="96" alt="">

# ntfy Desktop Native

### Native ntfy notifications on your desktop

**English** · [Deutsch](README.de.md)

[![Release](https://badgen.net/github/tag/JamDevLab/ntfy-desktop-native?label=release)](https://github.com/JamDevLab/ntfy-desktop-native/releases/latest)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue)](LICENSE)
[![CI](https://github.com/JamDevLab/ntfy-desktop-native/actions/workflows/ci.yml/badge.svg)](https://github.com/JamDevLab/ntfy-desktop-native/actions/workflows/ci.yml)

</div>

A small tray app for [ntfy](https://ntfy.sh) on Windows and Linux. It subscribes to your topics on ntfy.sh or your own server, shows native desktop notifications and keeps a chat-style history. Written in Rust without a browser engine.

<p align="center">
  <img src="docs/screenshots/en/messages-dark.png" width="260" alt="Message list, dark">
  <img src="docs/screenshots/en/messages-light.png" width="260" alt="Message list, light">
  <img src="docs/screenshots/en/settings.png" width="260" alt="Settings, Notifications tab">
</p>

## Features

- **Native notifications**: Windows toasts and Linux desktop notifications (D-Bus), with action buttons.
- **Tray first**: closing the window keeps it running in the tray; `--minimized` starts hidden, and an option starts it with the system.
- **Reliable stream**: reconnects with backoff and fetches missed messages after standby; the history survives restarts (last 100 messages by default, 50 to 1000 in Settings).
- **Notification rules**: minimum priority, do not disturb (also in the tray menu), muted topics (right-click a topic) and quiet hours.
- **Sounds per priority**: pick a system sound or silence for each priority, or your own WAV file.
- **Login**: access token or username and password; secrets are kept in the system credential store (Windows Credential Manager, Secret Service on Linux), never in the config file.
- **Window style**: a normal window, a borderless popup above the tray icon that hides when you click elsewhere, or a borderless window docked at the bottom right.
- **Send messages**: publish to any of your topics from the bottom bar, with title, priority, tags and Markdown.
- **Multiple servers**: ntfy.sh and self-hosted servers side by side; pin, rename and mute topics, search the history.
- **Rich messages**: color emoji tags, Markdown, priority colors, clickable links, image previews, attachment downloads and `view`, `http` and `copy` actions.
- **Careful with what messages can do**: only `http`, `https` and `mailto` links open; an `http` action aimed at your own computer or network asks first; downloads get safe names, a size cap and the Windows Mark of the Web.
- **English and German**, light and dark mode, your own app name.

## Settings

Settings has four tabs:

- **Server**: servers (address, optional name, login) and their topics.
- **Notifications**: do not disturb, minimum priority, quiet hours and sounds per priority.
- **Appearance**: window style, resize handle, show the server name next to the topic, load images automatically.
- **General**: language and app name, priority colors, start with the system, update check, about.

## Privacy

- No ads, no tracking, no analytics. The app talks to the ntfy servers you configure.
- Images and attachments in a message can be on other servers, which then see your IP address. The app loads them when you click, or on its own if you turn on "Load images automatically" (off by default).
- The optional update check (Settings → General, on by default) asks GitHub for the latest release once a day. Installed Windows copies can then download the signed installer (minisign signature checked) and update on a click; other builds only show a link.
- Settings and message history are stored in your user profile (owner-only permissions on Linux), passwords and tokens in the system credential store.

## Quick start

Download the latest release from the [releases page](https://github.com/JamDevLab/ntfy-desktop-native/releases/latest) and compare it with `SHA256SUMS.txt`.

**Windows 11**

- `ntfy-desktop-native-<version>-windows-x64-setup.exe`: installer for the current user, no admin rights needed. It adds a Start menu entry, optionally a desktop shortcut, and an uninstaller. Your settings and history stay when you uninstall.
- `ntfy-desktop-native-<version>-windows-x64-portable.zip`: unpack anywhere and run `ntfy-desktop-native.exe`.

The executable is not code-signed, so Windows SmartScreen may show "Windows protected your PC" on the first start. If you trust the download (the checksum and the build attestation on the release page let you check it), choose **More info**, then **Run anyway**.

**Debian and Ubuntu**

```sh
sudo apt install ./ntfy-desktop-native-<version>-linux-x64.deb   # Ubuntu 24.04 / Debian 13 or newer
```

There is also a plain Linux binary, `ntfy-desktop-native-<version>-linux-x64`. The tray icon needs a StatusNotifier host (KDE and most desktops; on GNOME the AppIndicator extension, which Ubuntu ships).

Then open Settings, add your server and topics, and save.

**Portable use**: start with `--data-path <folder>` (for example `ntfy-desktop-native.exe --data-path .\data`) to keep `config.toml`, the message history and the toast icon in that folder instead of your user profile. "Restart now" and the in-app update keep the option. Passwords and tokens still go to the system credential store, and the autostart entry does not include the option.

## Development

Requirements: Rust (stable). On Linux the tray icon needs a StatusNotifier host (KDE, most desktops; on GNOME the AppIndicator extension, which Ubuntu ships).

```sh
cargo test
cargo build --release
cargo install cargo-deb --locked && cargo deb   # .deb in target/debian/
```

Screenshots and the social preview are generated, not drawn: `sh tools/make-screenshots.sh` (debug build, fake server with demo data) and `node tools/make-social.mjs` (needs Chrome). The Windows installer script is `installer/ntfy-desktop-native.iss` (Inno Setup 6).

### Releasing

1. Set `version` in `Cargo.toml`.
2. Date the CHANGELOG entry: `## [Unreleased]` becomes `## [X.Y.Z] - YYYY-MM-DD` in `CHANGELOG.md` (and `CHANGELOG.de.md`).
3. Commit `Release X.Y.Z`, then tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`.

The tag starts `.github/workflows/release.yml`, which builds the Windows installer and portable zip, the Linux binary and the `.deb`, and creates the GitHub release with checksums and build attestations.

## Contributing

Issues and pull requests are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md). Please report security issues privately as described in [SECURITY.md](SECURITY.md).

## AI assistance

This project was developed with the help of AI tools (Claude by Anthropic). The maintainer set the requirements, made the design decisions and reviewed and tested the results. The code is covered by automated tests (`cargo test`) but has not been independently audited.

## License

ntfy-desktop-native is licensed under the [Apache License 2.0](LICENSE) (Apache-2.0). Copyright (C) 2026 JamDevLab.

The binary embeds a subset of the [Material Design Icons](https://pictogrammers.com/library/mdi/) font (Pictogrammers, Apache-2.0, see [assets/mdi-LICENSE.txt](assets/mdi-LICENSE.txt)). Rust dependencies keep their own licenses; all bundled components are listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

### Trademarks

ntfy is a project by Philipp C. Heckel. This project is an independent client and is not affiliated with the ntfy project.
