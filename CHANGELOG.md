# Changelog

**English** · [Deutsch](CHANGELOG.de.md)

All notable changes are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Download button next to an attachment: saves it to the Downloads folder (up to 100 MB, never overwrites, safe file name, login only for the originating server), then offers "Open folder".
- Right-click on a message: "Copy text" (title and message as plain text) and, if the message has a click link, "Copy link".
- Update check (Settings → General, on by default): once a day the app asks GitHub for the latest release and shows a small notice with a link and a dismiss button in the message list. No toast, nothing is downloaded or installed.
- Option "Show server name next to the topic" under Settings → Appearance.
- New flat app icon: a bell inside a speech bubble.
- Debian/Ubuntu package (`.deb`, built with cargo-deb) with desktop entry and icons; the release workflow attaches it.
- Settings are split into four tabs (Server, Notifications, Appearance, General) with grouped cards; the tab bar stays on one line and the way back is an icon button.
- Setting "Load images automatically" (Settings → General): image attachments in view load without clicking "Show image". Off by default.
- Notification sound per priority (Settings → Notifications): pick a system sound or silence for each priority and play a test notification. Defaults are unchanged. Each priority can also use a custom WAV file ("Custom file…", path field; Windows plays it itself with a silent toast, Linux passes it to the desktop). A missing or non-WAV file falls back to the default sound.
- Clearing messages (broom): the cards slide right and fade out, then collapse so the remaining ones glide up.
- Icons are Material Design Icons (outline style) instead of Phosphor.
- Priority colors: high and urgent get a colored stripe and badge, urgent cards a light red tint; under Settings → General each of the five priorities can be turned on or off and given its own color.
- Tray app with native notifications on Windows and Linux; closing the window keeps it in the tray, `--minimized` starts hidden.
- Subscriptions to several ntfy servers and topics, with reconnect and catch-up after standby.
- Notification rules: minimum priority, do not disturb (also in the tray menu), quiet hours.
- Message list with color emoji tags, priority, links, actions and attachments; light and dark mode.
- Message cards are tighter: less padding, 4 px between cards and rows.
- English and German interface.
- Login with access token or username and password, stored in the system credential store.
- Resize handle setting (off by default) for the borderless window styles; it takes its own corner so content never sits under it. "Reset size" restores the default size at once and forgets the saved geometry.
- Window style setting: normal window, popup at the tray icon, or borderless window docked at the bottom right that does not hide when it loses focus. Replaces the popup checkbox; old configs keep working.
- Option to start with the system (hidden in the tray).
- Message history survives restarts (last 500 messages); messages sent while the app was closed are fetched on start.
- Bell logo for the tray (grey when offline, red dot for unread), window, toasts and the Windows exe.
- Configurable app name (window title, tray tooltip, toasts), applied after a restart.
- Settings are split into Server, Notifications and General tabs; the Save button stays visible and nothing needs scrolling.
- Mute notifications per topic: right-click a topic in the message list (muted topics show a bell-slash icon).
- Send messages from the app: topic dropdown, message field and Send button below the message list; errors such as 401/403 show inline.
- Own messages sent from the app no longer pop up as a toast.
- Search field above the message list (title, text and topic).
- The Clear button next to the search field is a broom icon with hover text.
- Unread count in the tray tooltip.
- Gear button at the end of the topic chips opens the settings; a red badge on it marks a server problem, and its hover text gives the status in words (with per-server errors). No tab bar or status dot any more: the message list is the main view, and settings have a back button with the sub-tabs on the same row (Esc also goes back).
- Tray menu: Settings (opens the window on the settings view) and Reconnect.
- Action buttons from ntfy messages (view, http, copy) on cards and in toasts; hover shows the target or the text to copy.
- Messages with Markdown render formatted (headings, lists, bold, italic, code, links).
- Image attachments can be previewed on demand with a "Show image" button.
- Lower memory use: image previews are freed when the window hides, and the emoji font is mapped instead of read into memory.
- Polished message cards: compact rows, priority stripe and consistent spacing.
- Delete a single message: right-click the card and choose Delete.
- Esc hides the window to the tray (unless a text field or menu is open).
- Toasts show Markdown messages as plain text instead of raw markup.
- Bare web addresses in messages are clickable.
- Pin topics: pinned topics show as filter chips (right-click: pin, unpin, move, or drag to reorder), the rest sit in a "More" menu. The Clear button moved next to the search box.
- UI controls use the Phosphor icon font (bundled, MIT) instead of emoji and text symbols; icon-only buttons have a tooltip and an accessible label.
- Compact topic chips (smaller padding and font, also "All"); the "More" menu has a drop-down icon, rows of equal height with a pin icon button, and the selected topic highlighted.
- Copyright line in the About section of the General tab.
- Optional server name (alias) shown in the publish dropdown, the status tooltip and the settings cards instead of the address.
- The window remembers its size and position (and the popup its size), saved when it hides or quits; borderless windows can be resized with an optional corner grip.
- Advanced send: a toggle next to Send reveals title, priority, tags and a Markdown checkbox. Messages are now published through the JSON API. When open, the message field becomes a multiline box above the send row (Enter adds a line, Ctrl+Enter sends).
- Topic labels: right-click a topic chip, "Rename…", to give it a display label (may start with an emoji). Shown on chips, in the More menu, on cards and in the send dropdown; subscriptions and filters keep the real topic name.
- About line in Settings → General with version, copyright and license; the link goes to the project page.
- Design guidelines (`docs/design.md`); spacing, type sizes and corner radii now follow a 4 px grid and the Windows 11 type ramp.
- Server cards in the settings collapse; the header shows the name and status color. With several servers only a newly added one starts open.
- Docked window style sits flush in the bottom right corner of the work area (no gap).
- "Restart now" button next to the restart hints: saves, relaunches the app visibly and quits the old instance.
- Icon buttons (gear, clear, send options, pin) are frameless with larger, centered icons; hover fades in a soft background and the accent color.
- Exactly 4 px between message cards (it was 12 px).
- The "More" menu scrolls with the mouse wheel when it has many topics.
- The send options toggle shows a collapse icon while open ("Hide options"); the bar row stays in place, and the options slide open and closed.
- Subtle animations (120 to 200 ms, none while idle): server cards expand and collapse, new messages fade in, topic chips fade on hover, and the view fades when switching between messages and settings.

[Unreleased]: https://github.com/JamDevLab/ntfy-desktop-native/commits/main
