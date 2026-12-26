# Changelog

[English](CHANGELOG.md) · **Deutsch**

Alle wichtigen Änderungen stehen hier. Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), die Versionsnummern folgen [Semantic Versioning](https://semver.org/lang/de/).

## [Unreleased]

## [1.1.2] - 2026-12-26

### Behoben

- Nachrichten an ein ruhiges Topic gehen nicht mehr verloren, wenn die App beim Senden geschlossen war: Ab der ersten Verbindung zu einem Server weiß sie, wo sie weitermachen muss.
- Eine Nachricht gilt erst als gesendet, wenn der Server sie bestätigt. Bei einer `http://`-Adresse, die auf `https://` umleitet, meldete die App bisher Erfolg, obwohl nichts veröffentlicht wurde.
- Text, den du eintippst, während eine Nachricht noch gesendet wird, wird nicht mehr gelöscht.
- Das Stummschalten eines Topics verwirft keine Einstellungen mehr, die du gerade bearbeitest.
- Eine durch einen Absturz abgeschnittene Zeile im Verlauf reißt die nächste Nachricht nicht mehr mit.
- Nachrichten mit Steuerzeichen, etwa farbige Skriptausgaben, können ihre Benachrichtigung nicht mehr verlieren.
- Legt ein Server direkt nach der Antwort auf, wächst die Pause zwischen den Verbindungsversuchen auf 30 s. Bisher fragte die App jede Sekunde nach.
- Fehlermeldungen nennen die Ursache, zum Beispiel „Connection refused“.
- Die Suche nach Updates läuft wie beschrieben einmal am Tag und nicht mehr zusätzlich nach jeder Änderung der Einstellungen. Ist GitHub nicht erreichbar, versucht die App es nach einer Stunde erneut.
- Downloads mit sehr langen Namen schlagen unter Linux nicht mehr fehl und behalten ihre Dateiendung.
- Die Bild-Schaltfläche erscheint nur noch bei PNG und JPEG, den Formaten, die die App anzeigen kann.
- Das Ergebnis einer Schaltfläche in einer Benachrichtigung ist auch bei leerer Nachrichtenliste zu sehen.
- Der Autostart unter Linux funktioniert auch aus einem Ordner mit `%` im Namen.
- Fehler-, Erfolgs- und Linktexte sind in beiden Designs besser lesbar. Die Zahl der ungelesenen Nachrichten ist auch auf dem ausgewählten Topic sichtbar.
- Einstellungsfelder, Farbfelder und der Serverstatus haben Namen für Screenreader.

### Sicherheit

- Schaltflächen, die `fritz.box`, `speedport.ip` oder Namen mit Endungen wie `.internal`, `.home` und `.corp` aufrufen, fragen jetzt erst nach, wie bei anderen Adressen im Heimnetz. Auch „Bilder automatisch laden“ ruft sie nicht mehr auf.
- Eine Umleitung aus dem Internet ins Heimnetz war schon blockiert, die App meldete aber Erfolg. Jetzt zeigt sie einen Fehler.
- Mehr Dateitypen, die etwas ausführen, installieren oder einbinden, bekommen `.download` angehängt, darunter `.pif`, `.msix`, `.url`, `.iso`, `.deb` und `.py`. Unsichtbare Zeichen, die eine Dateiendung verschleiern, werden entfernt.
- Alle Felder einer Nachricht haben eine Größengrenze. Links und Schaltflächen darüber werden verworfen.
- `serde_json` auf 1.0.157 aktualisiert, das behebt RUSTSEC-2026-0649 und RUSTSEC-2026-0650.

## [1.1.1] - 2026-12-25

### Behoben

- Gelöschte Nachrichten kommen nach einem Neuverbinden nicht zurück, und nach dem Leeren der Liste geht nichts verloren, was offline gesendet wurde.
- Eine fehlerhafte Einstellungsdatei wird nach `config.toml.broken` kopiert, bevor die Standardwerte sie ersetzen.
- Neuer Verbindungsversuch, wenn ein Server die Verbindung annimmt, aber nicht antwortet.
- Ein beschädigtes Byte in der Verlaufsdatei leert nicht mehr den ganzen Verlauf.
- „Nicht stören“ im Tray-Menü verwirft keine Einstellungen mehr, die du gerade bearbeitest.
- Das Leeren der Liste löscht keine Nachrichten mehr, die während der Animation oder bei verstecktem Fenster ankommen.
- Das Update aus der App heraus startet die neue Version mit demselben Ordner aus `--data-path`. Das wirkt ab dem nächsten Update.
- Sehr lange Nachrichten mit vielen Klammern oder Links bremsen das Fenster nicht mehr aus.
- Einstellungen und Verlauf überstehen einen Stromausfall während des Speicherns.

### Sicherheit

- „Bilder automatisch laden“ öffnet von sich aus keine Adressen im Heimnetz mehr, außer Anhänge auf dem ntfy-Server, von dem die Nachricht kam. Andere Bilder dort brauchen einen Klick.

## [1.1.0] - 2026-12-20

### Hinzugefügt

- Weißes Tray-Symbol für dunkle Taskleisten (Einstellungen > Darstellung, standardmäßig aus). Ohne Verbindung wird das Symbol zusätzlich blass.
- Update aus der App: Bei der Windows-Installer-Version hat der Update-Hinweis die Schaltfläche „Installieren und neu starten“. Sie lädt das Setup herunter, prüft die minisign-Signatur und installiert es still. Portable- und Linux-Versionen zeigen weiter nur den Link.

### Behoben

- Installer und Deinstallation beenden jetzt zuerst eine laufende Kopie; bisher konnte sie im Tray weiterlaufen und das Update blockieren.

## [1.0.1] - 2026-12-19

### Behoben

- Ein `min_priority` außerhalb von 1-5 in der `config.toml` stürzt das Einstellungsfenster nicht mehr ab; der Wert wird beim Laden begrenzt.
- Nach dem Übernehmen der Einstellungen laufen die Server-Karten nicht mehr aus dem Takt mit der Serverliste, was beim erneuten Öffnen der Einstellungen zum Absturz führen konnte.
- Ein zweiter Start öffnet keine neue Instanz mehr, wenn der Benutzername Nicht-ASCII-Zeichen enthält (z. B. „Jürgen“).

### Sicherheit

- Weiterleitungen von einer öffentlichen Adresse ins lokale Netz werden bei `http`-Aktionen, Bildvorschauen und Downloads blockiert. Weiterleitungen innerhalb des lokalen Netzes funktionieren weiter.

### Geändert

- Die Lizenz ist jetzt Apache-2.0 (vorher AGPL-3.0-or-later). Die Beitragsvereinbarung (CLA) entfällt. Frühere Releases bleiben unter ihrer Lizenz.

## [1.0.0] - 2026-12-07

### Neu

- Tray-App mit nativen Benachrichtigungen unter Windows (Toasts) und Linux (D-Bus); Schließen des Fensters lässt sie im Tray weiterlaufen, `--minimized` startet versteckt, optional mit dem System starten.
- Abos auf mehrere ntfy-Server und Topics, mit Neuverbindung und Nachholen nach dem Standby; der Verlauf (standardmäßig die letzten 100 Nachrichten, einstellbar unter Einstellungen → Darstellung) bleibt über Neustarts erhalten.
- Anmeldung mit Zugriffstoken oder Benutzername und Passwort, abgelegt im Passwort-Tresor des Systems.
- Benachrichtigungsregeln: Mindest-Priorität, Bitte nicht stören (auch im Tray-Menü), stumme Topics (Rechtsklick auf ein Topic) und Ruhezeiten.
- Ton pro Priorität: ein Systemton, Stille oder eine eigene WAV-Datei, mit Test-Knopf. Eine fehlende oder keine WAV-Datei fällt auf den Standardton zurück.
- Nachrichtenliste mit farbigen Emoji-Tags, Prioritäts-Streifen und -Badges, Markdown, klickbaren Links, Suche, Zähler ungelesener Nachrichten im Tray-Tooltip, einzelne Nachricht löschen, alle oder ein Topic leeren (animiert).
- Prioritätsfarben: jede Nicht-Standard-Priorität hat eine einstellbare Farbe, die sich abschalten lässt.
- Aktionen aus Nachrichten: Knöpfe `view`, `http` und `copy` auf Karten und in Toasts; der Hover-Text zeigt Methode und URL bzw. den zu kopierenden Text.
- Anhänge: Bildvorschau auf Klick (oder automatisch, Einstellungen → Darstellung) und ein Download-Knopf, der im Ordner Downloads speichert (bis 100 MB, überschreibt nie, bereinigter Dateiname, Login nur für den Ursprungsserver) und "Ordner öffnen" anbietet.
- Rechtsklick auf eine Nachricht: "Text kopieren" und, bei Nachrichten mit Klick-Link, "Link kopieren".
- Topics: als Filter-Chips anpinnen (per Ziehen oder Menü sortieren), mit einem Label umbenennen (Emoji erlaubt), stummschalten, optional den Servernamen neben dem Topic zeigen.
- Nachrichten aus der App senden: Topic-Auswahl und Nachrichtenfeld, dazu Titel, Priorität, Tags und Markdown hinter einem Schalter (Strg+Enter sendet im mehrzeiligen Feld). Eigene Nachrichten erscheinen nicht als Toast.
- Fensterstil: normales Fenster, Popup am Tray-Symbol oder rahmenloses Fenster unten rechts angedockt; optionaler Größen-Griff, "Größe zurücksetzen", das Fenster merkt sich Größe und Position.
- Einstellungen in vier Tabs (Server, Benachrichtigungen, Darstellung, Allgemein), die ohne Scrollen passen; ein Zahnrad in der Nachrichtenliste öffnet sie, ein rotes Badge zeigt ein Serverproblem. Optionale Servernamen, einstellbarer App-Name, Sprache (Englisch oder Deutsch), Knopf "Jetzt neu starten".
- Update-Prüfung (Einstellungen → Allgemein, standardmäßig an): einmal am Tag fragt die App GitHub nach dem neuesten Release und zeigt einen Hinweis mit Link und Schließen-Knopf. Es wird nichts heruntergeladen oder installiert.
- Windows-Installer (pro Benutzer, ohne Administratorrechte, optionale Desktop-Verknüpfung, Deinstallation behält deine Daten) und Portable-Zip; Debian/Ubuntu-Paket (`.deb`) mit Desktop-Eintrag und Icons.
- Flaches App-Icon (Glocke in einer Sprechblase) als Exe-Icon, Fenster-, Tray- und Toast-Logo; Material Design Icons für die Oberfläche (Apache-2.0).
- Hell- und Dunkelmodus, dezente Animationen (120 bis 200 ms, keine im Leerlauf) und Design-Richtlinien in `docs/design.md`.
- Nachhol-Zusammenfassung: Nachrichten, die im Standby oder bei geschlossener App verpasst wurden, erscheinen als ein Toast ("N neue Nachrichten während deiner Abwesenheit") statt als ein Toast pro Nachricht; im Verlauf bleiben alle.
- Option "Priorität 5 immer anzeigen" (Einstellungen → Benachrichtigungen): dringende Nachrichten erscheinen trotz Nicht stören und Ruhezeiten; stummgeschaltete Topics bleiben stumm.
- Einstellung für die Verlaufsgröße (Einstellungen → Darstellung): 50 bis 1000 Nachrichten, Standard 100.
- Option `--data-path <Ordner>` für portable Nutzung: Konfiguration, Verlauf und Toast-Symbol liegen in diesem Ordner; „Jetzt neu starten“ behält sie.
- Ungelesen-Zähler pro Topic: Topic-Chips zeigen eine kleine Zahl, die verschwindet, sobald du das Topic (oder „Alle“) bei fokussiertem Fenster ansiehst.
- Tray-Symbol zeigt den Zustand: grau ohne Verbindung, roter Punkt unten rechts bei einem Serverproblem, rotes Abzeichen mit der Zahl ungelesener Nachrichten (1 bis 9, darüber „+“) oben rechts; der Tooltip nennt die Anzahl und jeden Serverfehler.

### Sicherheit

- Links aus Nachrichten öffnen nur, wenn sie `http`, `https` oder `mailto` sind; `file:` und bloße Pfade nie.
- Ein `http`-Aktionsknopf auf `localhost`, ein privates Netz, eine Link-Local- oder CGNAT-Adresse, `*.local`, `*.lan`, `*.home.arpa` oder einen Host ohne Punkt fragt vorher nach (Methode und URL erscheinen in der App; Toast-Knöpfe öffnen dafür das Fenster). Ein öffentlicher Name, der auf eine private Adresse zeigt, wird nicht erkannt.
- Der Server-Login geht nur an den genauen Ursprung des Servers und seinen Pfad `/file/`, nie an andere Hosts in Anhangs-Links oder Weiterleitungen.
- Downloads: Dateinamen werden bereinigt (keine Pfade, Gerätenamen oder verbotenen Zeichen), Dateien mit ausführbaren oder Skript-Endungen bekommen `.download` angehängt, unter Windows die Mark of the Web (`Zone.Identifier`), die Antwort muss binnen 30 s beginnen, und jeder Datenblock hat ein eigenes Zeitlimit.
- Felder von Nachrichten sind begrenzt (Nachricht 16 KB, Titel 1 KB, 20 Tags zu je 64 Bytes, 3 Aktionen), und der Stream-Parser behält das Zeilenlimit von 1 MB bei linearer Suchzeit, damit eine riesige Nachricht die App nicht einfriert.
- Einzelinstanz: unter Linux ersetzt ein Unix-Socket in `$XDG_RUNTIME_DIR` (nur für den Benutzer) den gemeinsamen TCP-Port; unter Windows trägt der Handshake den Benutzernamen, damit die Instanz eines anderen Benutzers nicht für deine gehalten wird.
- Unter Linux werden `config.toml` und `messages.jsonl` nur für den Besitzer lesbar angelegt (0600), auch ihre Temp-Dateien.
- Toast-Text wird unter Linux maskiert, damit eine Nachricht kein Benachrichtigungs-Markup einschleusen kann.
- Release-Builds nutzen `--locked`; `cargo-deb` ist auf eine genaue Version festgelegt.

[Unreleased]: https://github.com/JamDevLab/ntfy-desktop-native/compare/v1.1.2...HEAD
[1.1.2]: https://github.com/JamDevLab/ntfy-desktop-native/compare/v1.1.1...v1.1.2
[1.1.1]: https://github.com/JamDevLab/ntfy-desktop-native/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/JamDevLab/ntfy-desktop-native/releases/tag/v1.1.0
[1.0.1]: https://github.com/JamDevLab/ntfy-desktop-native/releases/tag/v1.0.1
[1.0.0]: https://github.com/JamDevLab/ntfy-desktop-native/releases/tag/v1.0.0
