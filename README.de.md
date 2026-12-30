<div align="center">

<img src="docs/icon.svg" width="96" alt="">

# ntfy Desktop Native

### Native ntfy-Benachrichtigungen auf dem Desktop

[English](README.md) · **Deutsch**

[![Release](https://badgen.net/github/tag/JamDevLab/ntfy-desktop-native?label=release)](https://github.com/JamDevLab/ntfy-desktop-native/releases/latest)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue)](LICENSE)
[![CI](https://github.com/JamDevLab/ntfy-desktop-native/actions/workflows/ci.yml/badge.svg)](https://github.com/JamDevLab/ntfy-desktop-native/actions/workflows/ci.yml)

</div>

Eine kleine Tray-App für [ntfy](https://ntfy.sh) unter Windows und Linux. Sie abonniert deine Topics auf ntfy.sh oder deinem eigenen Server, zeigt native Desktop-Benachrichtigungen und hält einen Verlauf im Chat-Stil. In Rust geschrieben, ohne Browser-Engine, daher deutlich schlanker als Electron-Clients.

<p align="center">
  <img src="docs/screenshots/de/messages-dark.png" width="260" alt="Nachrichtenliste, dunkel">
  <img src="docs/screenshots/de/messages-light.png" width="260" alt="Nachrichtenliste, hell">
  <img src="docs/screenshots/de/settings.png" width="260" alt="Einstellungen, Tab Benachrichtigungen">
</p>

## Funktionen

- **Native Benachrichtigungen**: Windows-Toasts und Linux-Desktop-Benachrichtigungen (D-Bus), mit Aktionsknöpfen.
- **Tray zuerst**: Schließen des Fensters lässt die App im Tray weiterlaufen; `--minimized` startet versteckt, eine Option startet sie mit dem System.
- **Stabile Verbindung**: verbindet sich mit Backoff neu und holt nach dem Standby verpasste Nachrichten nach; der Verlauf bleibt über Neustarts erhalten (standardmäßig die letzten 100 Nachrichten, 50 bis 1000 in den Einstellungen).
- **Benachrichtigungsregeln**: Mindest-Priorität, Bitte nicht stören (auch im Tray-Menü), stumme Topics (Rechtsklick auf ein Topic) und Ruhezeiten.
- **Töne pro Priorität**: pro Priorität einen Systemton oder Stille wählen, oder eine eigene WAV-Datei.
- **Anmeldung**: Zugriffstoken oder Benutzername und Passwort; Geheimnisse liegen im Passwort-Tresor des Systems (Windows-Anmeldeinformationsverwaltung, Secret Service unter Linux), nie in der Konfigurationsdatei.
- **Fensterstil**: normales Fenster, rahmenloses Popup direkt über dem Tray-Symbol (schließt sich beim Klick daneben) oder rahmenloses Fenster unten rechts angedockt.
- **Nachrichten senden**: an jedes deiner Topics senden, über die Leiste unten, mit Titel, Priorität, Tags und Markdown.
- **Mehrere Server**: ntfy.sh und eigene Server parallel; Topics anpinnen, umbenennen und stummschalten, Verlauf durchsuchen.
- **Reiche Nachrichten**: farbige Emoji-Tags, Markdown, Prioritätsfarben, klickbare Links, Bildvorschau, Anhänge herunterladen sowie die Aktionen `view`, `http` und `copy`.
- **Vorsicht bei dem, was Nachrichten auslösen können**: nur `http`-, `https`- und `mailto`-Links werden geöffnet; eine `http`-Aktion auf den eigenen Rechner oder das lokale Netz fragt vorher nach; Downloads bekommen sichere Namen, ein Größenlimit und unter Windows die Mark of the Web.
- **Deutsch und Englisch**, Hell- und Dunkelmodus, eigener App-Name.

## Einstellungen

Die Einstellungen haben vier Tabs:

- **Server**: Server (Adresse, optionaler Name, Anmeldung) und ihre Topics.
- **Benachrichtigungen**: Bitte nicht stören, Mindest-Priorität, Ruhezeiten und Töne pro Priorität.
- **Darstellung**: Fensterstil, Größen-Griff, Servername neben dem Topic zeigen, Bilder automatisch laden.
- **Allgemein**: Sprache und App-Name, Prioritätsfarben, mit dem System starten, Update-Prüfung, Info.

## Datenschutz

- Keine Werbung, kein Tracking, keine Analyse. Die App spricht mit den ntfy-Servern, die du einträgst.
- Bilder und Anhänge einer Nachricht können auf anderen Servern liegen, die dann deine IP-Adresse sehen. Die App lädt sie, wenn du klickst, oder von selbst, wenn du „Bilder automatisch laden“ einschaltest (standardmäßig aus).
- Die optionale Update-Prüfung (Einstellungen → Allgemein, standardmäßig an) fragt einmal am Tag GitHub nach dem neuesten Release. Installierte Windows-Versionen können danach den signierten Installer laden (minisign-Signatur wird geprüft) und sich per Klick aktualisieren; andere Versionen zeigen nur einen Link.
- Einstellungen und Nachrichtenverlauf liegen in deinem Benutzerprofil (unter Linux nur für dich lesbar), Passwörter und Tokens im Passwort-Tresor des Systems.

## Schnellstart

Lade das neueste Release von der [Release-Seite](https://github.com/JamDevLab/ntfy-desktop-native/releases/latest) und vergleiche es mit `SHA256SUMS.txt`.

**Windows 11**

- `ntfy-desktop-native-<Version>-windows-x64-setup.exe`: Installer für den aktuellen Benutzer, ohne Administratorrechte. Er legt einen Startmenü-Eintrag an, auf Wunsch eine Desktop-Verknüpfung, und bringt ein Deinstallationsprogramm mit. Einstellungen und Verlauf bleiben bei der Deinstallation erhalten.
- `ntfy-desktop-native-<Version>-windows-x64-portable.zip`: an beliebiger Stelle entpacken und `ntfy-desktop-native.exe` starten.

Die Programmdatei ist nicht code-signiert, deshalb zeigt Windows SmartScreen beim ersten Start eventuell „Der PC wurde durch Windows geschützt“. Wenn du dem Download vertraust (Prüfsumme und Build-Attestierung auf der Release-Seite helfen beim Prüfen), wähle **Weitere Informationen** und dann **Trotzdem ausführen**.

**Debian und Ubuntu**

```sh
sudo apt install ./ntfy-desktop-native-<version>-linux-x64.deb   # Ubuntu 24.04 / Debian 13 or newer
```

Es gibt auch eine einfache Linux-Binary, `ntfy-desktop-native-<version>-linux-x64`. Das Tray-Symbol braucht einen StatusNotifier-Host (KDE und die meisten Desktops; unter GNOME die AppIndicator-Erweiterung, die Ubuntu mitbringt).

Danach öffnest du die Einstellungen, trägst Server und Topics ein und speicherst.

**Portable Nutzung**: Mit `--data-path <Ordner>` starten (zum Beispiel `ntfy-desktop-native.exe --data-path .\data`), dann liegen `config.toml`, der Nachrichtenverlauf und das Toast-Symbol in diesem Ordner statt in deinem Benutzerprofil. „Jetzt neu starten“ und das Update aus der App heraus behalten die Option. Passwörter und Tokens landen weiterhin im Passwort-Tresor des Systems, und der Autostart-Eintrag enthält die Option nicht.

## Entwicklung

Voraussetzungen: Rust (stable). Unter Linux braucht das Tray-Symbol einen StatusNotifier-Host (KDE, die meisten Desktops; unter GNOME die AppIndicator-Erweiterung, die Ubuntu mitbringt).

```sh
cargo test
cargo build --release
cargo install cargo-deb --locked && cargo deb   # .deb in target/debian/
```

Screenshots und Social Preview werden erzeugt, nicht gezeichnet: `sh tools/make-screenshots.sh` (Debug-Build, Fake-Server mit Demo-Daten) und `node tools/make-social.mjs` (braucht Chrome). Das Installer-Skript für Windows ist `installer/ntfy-desktop-native.iss` (Inno Setup 6).

### Release erstellen

1. `version` in `Cargo.toml` setzen.
2. Den CHANGELOG-Eintrag datieren: `## [Unreleased]` wird zu `## [X.Y.Z] - JJJJ-MM-TT` in `CHANGELOG.de.md` (und `CHANGELOG.md`).
3. Mit `Release X.Y.Z` committen, dann taggen und pushen: `git tag vX.Y.Z && git push origin vX.Y.Z`.

Der Tag startet `.github/workflows/release.yml`, der den Windows-Installer und das Portable-Zip, die Linux-Binary und das `.deb` baut und das GitHub-Release mit Prüfsummen und Build-Attestierungen erstellt.

## Mitwirken

Issues und Pull Requests sind willkommen, siehe [CONTRIBUTING.md](CONTRIBUTING.md) und den [Verhaltenskodex](CODE_OF_CONDUCT.md). Sicherheitslücken bitte privat melden, wie in [SECURITY.md](SECURITY.md) beschrieben.

## KI-Unterstützung

Dieses Projekt wurde mit Hilfe von KI-Werkzeugen (Claude von Anthropic) entwickelt. Der Maintainer hat die Anforderungen festgelegt, die Designentscheidungen getroffen und die Ergebnisse geprüft und getestet. Der Code ist durch automatische Tests (`cargo test`) abgedeckt, wurde aber nicht unabhängig geprüft.

## Lizenz

ntfy-desktop-native steht unter der [Apache License 2.0](LICENSE) (Apache-2.0). Copyright (C) 2026 JamDevLab.

Die Binary enthält einen Ausschnitt der Schrift [Material Design Icons](https://pictogrammers.com/library/mdi/) (Pictogrammers, Apache-2.0, siehe [assets/mdi-LICENSE.txt](assets/mdi-LICENSE.txt)). Die Rust-Abhängigkeiten behalten ihre eigenen Lizenzen; alle mitgelieferten Komponenten stehen in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

### Marken

ntfy ist ein Projekt von Philipp C. Heckel. Dieses Projekt ist ein unabhängiger Client und gehört nicht zum ntfy-Projekt.
