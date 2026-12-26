# Changelog

**English** · [Deutsch](CHANGELOG.de.md)

All notable changes are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.1.2] - 2026-12-26

### Fixed

- Messages sent to a quiet topic while the app was closed are no longer missed: after the first connection to a server it knows where to resume.
- A message counts as sent only when the server confirms it. With an `http://` address that redirects to `https://`, the app said "sent" although nothing was published.
- Text you type while a message is still being sent is no longer deleted.
- Muting a topic keeps settings you are editing.
- A history line cut off by a crash no longer takes the next message with it.
- Messages with control characters, such as colored script output, no longer risk losing their notification.
- When a server hangs up right after answering, the wait between reconnects grows to 30 s. Before, it was asked every second.
- Error messages name the cause, for example "Connection refused".
- The update check runs once a day as described, no longer after every settings change as well. If GitHub cannot be reached, the app tries again after an hour.
- Downloads with very long names no longer fail on Linux and keep their file extension.
- The image button appears only for PNG and JPEG, the formats the app can show.
- The result of a notification button also shows when the message list is empty.
- Autostart on Linux works from a folder with `%` in its name.
- Error, success and link text is easier to read in both themes. The unread number is visible on the selected topic.
- Settings fields, color fields and the server state have names for screen readers.

### Security

- Buttons that call `fritz.box`, `speedport.ip` or names ending in `.internal`, `.home`, `.corp` and similar now ask first, like other addresses in your home network. "Load images automatically" leaves them alone too.
- A redirect from the internet into your home network was already blocked, but the app reported success. It now shows an error.
- More file types that run, install or mount something get `.download` appended, among them `.pif`, `.msix`, `.url`, `.iso`, `.deb` and `.py`. Invisible characters that disguise a file extension are removed.
- All fields of a message have a size limit. Links and buttons above it are dropped.
- `serde_json` updated to 1.0.157, which fixes RUSTSEC-2026-0649 and RUSTSEC-2026-0650.

## [1.1.1] - 2026-12-25

### Fixed

- Deleted messages no longer come back after a reconnect, and nothing sent while offline is missed after clearing the list.
- A broken settings file is copied to `config.toml.broken` before the defaults replace it.
- Reconnects when a server accepts the connection but does not answer.
- A damaged byte in the history file no longer empties the whole history.
- Switching Do not disturb in the tray menu keeps settings you are editing.
- Clearing the list no longer deletes messages that arrive during the animation or while the window is hidden.
- The in-app update starts the new version with the same `--data-path` folder. This works from the next update on.
- Very long messages with many brackets or links no longer slow down the window.
- Settings and history survive a power cut while they are being saved.

### Security

- "Load images automatically" no longer opens addresses in your home network on its own, except attachments on the ntfy server the message came from. Other images there need a click.

## [1.1.0] - 2026-12-20

### Added

- White tray icon for dark taskbars (Settings > Appearance, off by default). While not connected the icon is also faded.
- Update from the app: with the Windows installer version, the update notice has an "Install and restart" button. It downloads the setup, checks its minisign signature and installs it silently. Portable and Linux builds still only show the link.

### Fixed

- The installer and the uninstaller now end a running copy first; before, it could keep running in the tray and block the update.

## [1.0.1] - 2026-12-19

### Fixed

- A `min_priority` outside 1-5 in `config.toml` no longer crashes the settings window; the value is clamped on load.
- Applying settings no longer leaves the server cards out of step with the server list, which could crash the app when the settings were opened again.
- Starting a second copy no longer opens a new instance when the user name contains non-ASCII characters (e.g. "Jürgen").

### Security

- Redirects from a public address into the local network are blocked for `http` actions, image previews and downloads. Redirects within the local network still work.

### Changed

- The license is now Apache-2.0 (previously AGPL-3.0-or-later). The contributor license agreement (CLA) is dropped. Earlier releases stay under their license.

## [1.0.0] - 2026-12-07

### Added

- Tray app with native notifications on Windows (toasts) and Linux (D-Bus); closing the window keeps it in the tray, `--minimized` starts hidden, optional start with the system.
- Subscriptions to several ntfy servers and topics, with reconnect and catch-up after standby; the history (last 100 messages by default, adjustable in Settings → Appearance) survives restarts.
- Login with access token or username and password, stored in the system credential store.
- Notification rules: minimum priority, do not disturb (also in the tray menu), muted topics (right-click a topic) and quiet hours.
- Notification sound per priority: a system sound, silence, or a custom WAV file, with a test button. A missing or non-WAV file falls back to the default sound.
- Message list with color emoji tags, priority stripes and badges, Markdown, clickable links, search, unread count in the tray tooltip, delete a single message, clear all or one topic (animated).
- Priority colors: every non-default priority has a configurable color that can be switched off.
- Actions from messages: `view`, `http` and `copy` buttons on cards and in toasts; the hover text shows method and URL, or the text to copy.
- Attachments: on-demand image preview (or automatic, Settings → Appearance) and a download button that saves to the Downloads folder (up to 100 MB, never overwrites, safe file name, login only for the originating server) and offers "Open folder".
- Right-click on a message: "Copy text" and, for messages with a click link, "Copy link".
- Topics: pin them as filter chips (reorder by drag or menu), rename them with a label (emoji allowed), mute them, optionally show the server name next to the topic.
- Send messages from the app: topic dropdown and message field, plus title, priority, tags and Markdown under a toggle (Ctrl+Enter sends in the multiline box). Own messages do not pop up as a toast.
- Window style: normal window, popup at the tray icon, or borderless window docked at the bottom right; optional resize handle, "Reset size", and the window remembers its size and position.
- Settings in four tabs (Server, Notifications, Appearance, General) that fit without scrolling; a gear on the message list opens them and a red badge marks a server problem. Optional server names, configurable app name, language (English or German), "Restart now" button.
- Update check (Settings → General, on by default): once a day the app asks GitHub for the latest release and shows a notice with a link and a dismiss button. Nothing is downloaded or installed.
- Windows installer (per user, no admin rights, optional desktop shortcut, uninstaller that keeps your data) and a portable zip; Debian/Ubuntu package (`.deb`) with desktop entry and icons.
- Flat app icon (a bell inside a speech bubble) as exe icon, window, tray and toast logo; Material Design Icons for the interface (Apache-2.0).
- Light and dark mode, subtle animations (120 to 200 ms, none while idle) and design guidelines in `docs/design.md`.
- Catch-up summary: messages missed during standby or while the app was closed show as one toast ("N new messages while you were away") instead of one toast each; they all stay in the history.
- Option "Always show priority 5" (Settings → Notifications): urgent messages pop up despite do not disturb and quiet hours; muted topics stay muted.
- History size setting (Settings → Appearance): keep 50 to 1000 messages, default 100.
- `--data-path <folder>` option for portable use: config, history and toast icon live in that folder; "Restart now" keeps it.
- Unread count per topic: topic chips show a small number that clears when you view that topic (or "All") with the window focused.
- Tray icon shows the state: grey while not connected, a red dot at the bottom right for a server problem, a red badge with the unread number (1 to 9, "+" above) at the top right; the tooltip lists the unread count and each server error.

### Security

- Links from messages open only if they are `http`, `https` or `mailto`; `file:` and bare paths never do.
- An `http` action button aimed at `localhost`, a private network, link-local or CGNAT address, `*.local`, `*.lan`, `*.home.arpa` or a host without a dot asks for confirmation first (method and URL shown in the app; toast buttons open the window for it). A public name that resolves to a private address is not detected.
- The server login is sent only to the exact origin of the server and its `/file/` path, never to other hosts in attachment links or redirects.
- Downloads: file names are cleaned (no paths, device names or forbidden characters), files with executable or script extensions get `.download` appended, Windows gets the Mark of the Web (`Zone.Identifier`), the response must start within 30 s, and every chunk has its own timeout.
- Message fields are capped (message 16 KB, title 1 KB, 20 tags of 64 bytes, 3 actions) and the stream parser keeps a 1 MB line limit with linear-time scanning, so one huge message cannot freeze the app.
- Single instance: on Linux a Unix socket in `$XDG_RUNTIME_DIR` (private to the user) replaces the shared TCP port; on Windows the handshake carries the user name so another user's instance is not mistaken for yours.
- On Linux, `config.toml` and `messages.jsonl` are created with owner-only permissions (0600), including their temp files.
- Toast text is escaped on Linux so a message cannot inject notification markup.
- Release builds use `--locked`; `cargo-deb` is pinned to an exact version.

[Unreleased]: https://github.com/JamDevLab/ntfy-desktop-native/compare/v1.1.2...HEAD
[1.1.2]: https://github.com/JamDevLab/ntfy-desktop-native/compare/v1.1.1...v1.1.2
[1.1.1]: https://github.com/JamDevLab/ntfy-desktop-native/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/JamDevLab/ntfy-desktop-native/releases/tag/v1.1.0
[1.0.1]: https://github.com/JamDevLab/ntfy-desktop-native/releases/tag/v1.0.1
[1.0.0]: https://github.com/JamDevLab/ntfy-desktop-native/releases/tag/v1.0.0
