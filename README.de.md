<div align="center">

<img src="docs/icon.svg" width="96" alt="">

# ntfy-desktop-native

### Native ntfy-Benachrichtigungen auf dem Desktop

[English](README.md) · **Deutsch**

[![Release](https://img.shields.io/github/v/release/JamDevLab/ntfy-desktop-native)](https://github.com/JamDevLab/ntfy-desktop-native/releases/latest)
[![License: AGPL-3.0](https://img.shields.io/badge/License-AGPL--3.0-blue)](LICENSE)
[![CI](https://github.com/JamDevLab/ntfy-desktop-native/actions/workflows/ci.yml/badge.svg)](https://github.com/JamDevLab/ntfy-desktop-native/actions/workflows/ci.yml)

</div>

Eine kleine Tray-App für [ntfy](https://ntfy.sh) unter Windows und Linux. Sie abonniert deine Topics auf ntfy.sh oder deinem eigenen Server, zeigt native Desktop-Benachrichtigungen und hält einen Verlauf im Chat-Stil. In Rust geschrieben, ohne Browser-Engine, daher deutlich schlanker als Electron-Clients.

> **Stand:** frühe Entwicklung, noch kein Release.

## Funktionen

- **Native Benachrichtigungen**: Windows-Toasts und Linux-Desktop-Benachrichtigungen (D-Bus).
- **Tray zuerst**: Schließen des Fensters lässt die App im Tray weiterlaufen.
- **Stabile Verbindung**: verbindet sich mit Backoff neu und holt nach dem Standby verpasste Nachrichten nach.
- **Benachrichtigungsregeln**: Mindest-Priorität, Bitte nicht stören, stumme Topics (Rechtsklick auf ein Topic) und Ruhezeiten.
- **Anmeldung**: Zugriffstoken oder Benutzername und Passwort; Geheimnisse liegen im Passwort-Tresor des Systems (Windows-Anmeldeinformationsverwaltung, Secret Service unter Linux), nie in der Konfigurationsdatei.
- **Fensterstil** (optional): normales Fenster, rahmenloses Popup direkt über dem Tray-Symbol (schließt sich beim Klick daneben) oder rahmenloses Fenster unten rechts angedockt (bleibt bis Esc oder Tray-Symbol).
- **Nachrichten senden**: an jedes deiner Topics senden, über die Leiste unter der Nachrichtenliste.
- **Mehrere Server**: ntfy.sh und eigene Server parallel, Topics filterbar.
- **Farbige Emoji-Tags**: ntfy-Tags wie `warning` erscheinen als ⚠️, mit der Emoji-Schrift des Systems.
- **Sichere Links**: Klick-URLs, Aktionen und Anhänge öffnen im Browser; nur `http`-, `https`- und `mailto`-Links werden geöffnet.
- **Deutsch und Englisch**: folgt der Systemsprache oder lässt sich in den Einstellungen festlegen.
- **Eigener App-Name**: Fenster, Tray-Tooltip und Toasts lassen sich in den Einstellungen umbenennen.
- **Hell- und Dunkelmodus**: folgt dem System.

## Datenschutz

- Keine Werbung, kein Tracking, keine Analyse. Die App spricht nur mit den ntfy-Servern, die du einträgst.

## Schnellstart

Noch kein Release. Unter [Entwicklung](#entwicklung) steht, wie du selbst baust.

Unter Debian und Ubuntu installierst du, sobald es Releases gibt, das `.deb` von der Release-Seite:

```sh
sudo apt install ./ntfy-desktop-native-linux-x64.deb
```

Das Paket selbst bauen: `cargo install cargo-deb && cargo deb` (die Datei landet in `target/debian/`).

## Entwicklung

Voraussetzungen: Rust (stable). Unter Linux braucht das Tray-Symbol einen StatusNotifier-Host (KDE, die meisten Desktops; unter GNOME die AppIndicator-Erweiterung, die Ubuntu mitbringt).

```sh
cargo test
cargo build --release
```

### Release erstellen

1. `version` in `Cargo.toml` setzen.
2. Den CHANGELOG-Eintrag datieren: `## [Unreleased]` wird zu `## [X.Y.Z] - JJJJ-MM-TT` in `CHANGELOG.de.md` (und `CHANGELOG.md`).
3. Mit `Release X.Y.Z` committen, dann taggen und pushen: `git tag vX.Y.Z && git push origin vX.Y.Z`.

Der Tag startet `.github/workflows/release.yml`, der die Binaries für Windows und Linux baut und das GitHub-Release mit Prüfsummen erstellt.

## Mitwirken

Issues und Pull Requests sind willkommen, siehe [CONTRIBUTING.md](CONTRIBUTING.md) und den [Verhaltenskodex](CODE_OF_CONDUCT.md). Sicherheitslücken bitte privat melden, wie in [SECURITY.md](SECURITY.md) beschrieben.

## KI-Unterstützung

Dieses Projekt wurde mit Hilfe von KI-Werkzeugen (Claude von Anthropic) entwickelt. Der Maintainer hat die Anforderungen festgelegt, die Designentscheidungen getroffen und die Ergebnisse geprüft und getestet. Der Code ist durch automatische Tests abgedeckt, wurde aber nicht unabhängig geprüft.

## Lizenz

ntfy-desktop-native steht unter der [GNU Affero General Public License v3.0](LICENSE) oder später (AGPL-3.0-or-later). Copyright (C) 2026 JamDevLab.

Die Binary enthält einen Ausschnitt der Schrift [Material Design Icons](https://pictogrammers.com/library/mdi/) (Pictogrammers, Apache-2.0, siehe [assets/mdi-LICENSE.txt](assets/mdi-LICENSE.txt)). Die Rust-Abhängigkeiten (siehe `Cargo.lock`) behalten ihre eigenen Lizenzen.

### Marken

ntfy ist ein Projekt von Philipp C. Heckel. Dieses Projekt ist ein unabhängiger Client und gehört nicht zum ntfy-Projekt.
