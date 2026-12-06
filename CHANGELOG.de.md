# Changelog

[English](CHANGELOG.md) · **Deutsch**

Alle wichtigen Änderungen stehen hier. Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), die Versionsnummern folgen [Semantic Versioning](https://semver.org/lang/de/).

## [Unreleased]

### Neu

- Tray-App mit nativen Benachrichtigungen unter Windows und Linux; Schließen lässt sie im Tray, `--minimized` startet versteckt.
- Abos auf mehreren ntfy-Servern und Topics, mit Neuverbindung und Nachholen nach dem Standby.
- Benachrichtigungsregeln: Mindest-Priorität, Bitte nicht stören (auch im Tray-Menü), Ruhezeiten.
- Nachrichtenliste mit farbigen Emoji-Tags, Priorität, Links, Aktionen und Anhängen; Hell- und Dunkelmodus.
- Oberfläche auf Deutsch und Englisch.
- Anmeldung mit Zugriffstoken oder Benutzername und Passwort, gespeichert im Passwort-Tresor des Systems.
- Option, mit dem System zu starten (versteckt im Tray).
- Nachrichtenverlauf bleibt nach einem Neustart erhalten (letzte 500 Nachrichten); während die App geschlossen war gesendete Nachrichten werden beim Start nachgeladen.
- Glocken-Logo für Tray (grau offline, roter Punkt bei Ungelesenem), Fenster, Toasts und die Windows-Exe.
- Einstellbarer App-Name (Fenstertitel, Tray-Tooltip, Toasts), wirksam nach einem Neustart.
- Einstellungen sind in die Reiter Server, Benachrichtigungen und Allgemein aufgeteilt; Speichern bleibt sichtbar und es muss nicht gescrollt werden.
- Benachrichtigungen pro Topic stummschalten: Rechtsklick auf ein Topic in der Nachrichtenliste (stumme Topics zeigen 🔕).
- Nachrichten aus der App senden: Topic-Auswahl, Nachrichtenfeld und Senden-Knopf unter der Nachrichtenliste; Fehler wie 401/403 erscheinen direkt dort.

[Unreleased]: https://github.com/JamDevLab/ntfy-desktop-native/commits/main
