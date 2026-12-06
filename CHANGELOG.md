# Changelog

**English** · [Deutsch](CHANGELOG.de.md)

All notable changes are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Tray app with native notifications on Windows and Linux; closing the window keeps it in the tray, `--minimized` starts hidden.
- Subscriptions to several ntfy servers and topics, with reconnect and catch-up after standby.
- Notification rules: minimum priority, do not disturb (also in the tray menu), quiet hours.
- Message list with color emoji tags, priority, links, actions and attachments; light and dark mode.
- English and German interface.
- Login with access token or username and password, stored in the system credential store.
- Optional popup mode next to the tray icon.
- Option to start with the system (hidden in the tray).
- Message history survives restarts (last 500 messages); messages sent while the app was closed are fetched on start.
- Bell logo for the tray (grey when offline, red dot for unread), window, toasts and the Windows exe.
- Configurable app name (window title, tray tooltip, toasts), applied after a restart.
- Settings are split into Server, Notifications and General tabs; the Save button stays visible and nothing needs scrolling.
- Mute notifications per topic: right-click a topic in the message list (muted topics show 🔕).
- Send messages from the app: topic dropdown, message field and Send button below the message list; errors such as 401/403 show inline.

[Unreleased]: https://github.com/JamDevLab/ntfy-desktop-native/commits/main
