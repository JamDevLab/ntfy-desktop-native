# Changelog

[English](CHANGELOG.md) · **Deutsch**

Alle wichtigen Änderungen stehen hier. Das Format folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), die Versionsnummern folgen [Semantic Versioning](https://semver.org/lang/de/).

## [Unreleased]

### Neu

- Download-Knopf neben einem Anhang: speichert ihn im Ordner Downloads (bis 100 MB, überschreibt nie, bereinigter Dateiname, Login nur für den Ursprungsserver) und bietet danach "Ordner öffnen" an.
- Rechtsklick auf eine Nachricht: "Text kopieren" (Titel und Nachricht als reiner Text) und, wenn die Nachricht einen Klick-Link hat, "Link kopieren".
- Update-Prüfung (Einstellungen → Allgemein, standardmäßig an): einmal am Tag fragt die App bei GitHub nach dem neuesten Release und zeigt in der Nachrichtenliste einen kleinen Hinweis mit Link und Ausblenden-Knopf. Kein Toast, es wird nichts heruntergeladen oder installiert.
- Option „Servername neben dem Topic anzeigen“ unter Einstellungen → Darstellung.
- Neues flaches App-Icon: eine Glocke in einer Sprechblase.
- Paket für Debian/Ubuntu (`.deb`, gebaut mit cargo-deb) mit Desktop-Eintrag und Icons; der Release-Workflow hängt es an.
- Die Einstellungen haben vier Reiter (Server, Benachrichtigungen, Darstellung, Allgemein) mit gruppierten Karten; die Reiterleiste bleibt einzeilig, der Weg zurück ist ein Icon-Button.
- Einstellung "Bilder automatisch laden" (Einstellungen → Allgemein): Bild-Anhänge im sichtbaren Bereich laden ohne Klick auf "Bild anzeigen". Standardmäßig aus.
- Benachrichtigungston pro Priorität (Einstellungen → Benachrichtigungen): pro Priorität einen Systemton oder Stumm wählen und eine Testbenachrichtigung abspielen. Die Voreinstellungen bleiben gleich. Pro Priorität ist auch eine eigene WAV-Datei möglich ("Eigene Datei…", Pfadfeld; Windows spielt sie selbst ab und zeigt den Toast stumm, Linux reicht sie an den Desktop weiter). Fehlt die Datei oder ist sie keine WAV-Datei, wird der Standardton gespielt.
- Beim Leeren (Besen) gleiten die Karten nach rechts und blenden aus, dann klappen sie zusammen und die übrigen rücken sanft nach.
- Symbole stammen jetzt aus Material Design Icons (Outline-Stil) statt aus Phosphor.
- Prioritätsfarben: hoch und dringend bekommen einen farbigen Streifen und ein Etikett, dringende Karten einen leichten Rotton; unter Einstellungen → Allgemein lässt sich jede der fünf Prioritäten einzeln ein- und ausschalten und einfärben.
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
- Benachrichtigungen pro Topic stummschalten: Rechtsklick auf ein Topic in der Nachrichtenliste (stumme Topics zeigen ein durchgestrichenes Glocken-Symbol).
- Nachrichten aus der App senden: Topic-Auswahl, Nachrichtenfeld und Senden-Knopf unter der Nachrichtenliste; Fehler wie 401/403 erscheinen direkt dort.
- Eigene, aus der App gesendete Nachrichten erzeugen keinen Toast mehr.
- Suchfeld über der Nachrichtenliste (Titel, Text und Topic).
- Der Leeren-Button neben dem Suchfeld ist ein Besen-Icon mit Hover-Text.
- Ungelesen-Zähler im Tray-Tooltip.
- Zahnrad am Ende der Topic-Chips öffnet die Einstellungen; ein rotes Abzeichen darauf zeigt ein Serverproblem, der Hover-Text nennt den Status in Worten (mit Fehlern pro Server). Keine Tab-Leiste und kein Status-Punkt mehr: Die Nachrichtenliste ist die Hauptansicht, die Einstellungen haben einen Zurück-Button mit den Unter-Reitern in derselben Zeile (Esc geht ebenfalls zurück).
- Tray-Menü: Einstellungen (öffnet das Fenster direkt in den Einstellungen) und Neu verbinden.
- Aktionsknöpfe aus ntfy-Nachrichten (view, http, copy) auf Karten und in Toasts; Hover zeigt das Ziel oder den zu kopierenden Text.
- Nachrichten mit Markdown werden formatiert dargestellt (Überschriften, Listen, fett, kursiv, Code, Links).
- Bild-Anhänge lassen sich bei Bedarf per Knopf „Bild anzeigen“ als Vorschau laden.
- Weniger Speicherverbrauch: Bildvorschauen werden beim Verstecken des Fensters freigegeben, die Emoji-Schrift wird eingeblendet statt in den Speicher gelesen.
- Überarbeitete Nachrichtenkarten: kompakte Zeilen, Prioritätsstreifen und einheitliche Abstände.
- Einzelne Nachricht löschen: Rechtsklick auf die Karte und Löschen wählen.
- Esc versteckt das Fenster im Tray (außer ein Textfeld oder Menü ist offen).
- Toasts zeigen Markdown-Nachrichten als reinen Text statt mit Markup.
- Einfache Web-Adressen in Nachrichten sind anklickbar.
- Topics anheften: angeheftete Topics erscheinen als Filter-Chips (Rechtsklick: anheften, lösen, verschieben, oder per Drag & Drop sortieren), die übrigen liegen im Menü "Mehr". Der Button "Leeren" sitzt jetzt neben dem Suchfeld.
- Bedienelemente nutzen die Phosphor-Icon-Schrift (mitgeliefert, MIT) statt Emoji und Textsymbolen; reine Icon-Buttons haben Tooltip und Barrierefreiheits-Label.
- Kompaktere Topic-Chips (weniger Padding, kleinere Schrift, auch "Alle"); das Menü "Mehr" hat ein Aufklapp-Symbol, gleich hohe Zeilen mit Pin-Icon-Button und hebt das gewählte Topic hervor.
- Copyright-Zeile im Info-Bereich des Tabs Allgemein.
- Optionaler Servername (Alias), der im Senden-Dropdown, im Status-Tooltip und in den Einstellungs-Karten statt der Adresse erscheint.
- Das Fenster merkt sich Größe und Position (das Popup seine Größe), gespeichert beim Ausblenden oder Beenden; rahmenlose Fenster lassen sich über einen optionalen Eck-Griff in der Größe ändern.
- Erweitertes Senden: ein Schalter neben "Senden" blendet Titel, Priorität, Tags und eine Markdown-Checkbox ein. Nachrichten werden jetzt über die JSON-API veröffentlicht. Aufgeklappt wird das Nachrichtenfeld ein mehrzeiliges Feld über der Sendezeile (Enter fügt eine Zeile ein, Strg+Enter sendet).
- Topic-Bezeichnungen: Rechtsklick auf einen Topic-Chip, "Umbenennen…", vergibt eine Anzeige-Bezeichnung (darf mit einem Emoji beginnen). Sie erscheint auf Chips, im Menü "Mehr", auf Karten und im Senden-Dropdown; Abos und Filter nutzen weiter den echten Topic-Namen.
- Info-Zeile in Einstellungen → Allgemein mit Version, Copyright und Lizenz; der Link führt zur Projektseite.
- Designrichtlinien (`docs/design.md`); Abstände, Schriftgrößen und Eckenradien folgen jetzt einem 4-px-Raster und der Windows-11-Schriftskala.
- Einstellung „Griff zur Größenänderung“ (standardmäßig aus) für die rahmenlosen Fensterstile; er hat eine eigene Ecke, Inhalt liegt nie darunter. „Größe zurücksetzen“ stellt sofort die Standardgröße her und vergisst die gespeicherte Geometrie.
- Einstellung Fensterstil: normales Fenster, Popup am Tray-Symbol oder rahmenloses Fenster unten rechts, das beim Fokusverlust nicht verschwindet. Alte Konfigurationen funktionieren weiter.
- Server-Karten in den Einstellungen sind einklappbar; die Kopfzeile zeigt Namen und Statusfarbe. Bei mehreren Servern startet nur ein neu hinzugefügter aufgeklappt.
- Angedocktes Fenster sitzt bündig in der unteren rechten Ecke des Arbeitsbereichs (kein Abstand).
- Schaltfläche "Jetzt neu starten" neben den Neustart-Hinweisen: speichert, startet die App sichtbar neu und beendet die alte Instanz.
- Icon-Buttons (Zahnrad, Leeren, Sendeoptionen, Anheften) sind rahmenlos mit größeren, zentrierten Icons; beim Überfahren blendet ein dezenter Hintergrund und die Akzentfarbe ein.
- Genau 4 px zwischen Nachrichtenkarten (vorher 12 px).
- Das Menü "Mehr" scrollt mit dem Mausrad, wenn es viele Topics enthält.
- Der Schalter für die Sendeoptionen zeigt im geöffneten Zustand ein Einklapp-Icon ("Optionen ausblenden"); die Leiste bleibt an ihrem Platz, die Optionen gleiten auf und zu.
- Dezente Animationen (120 bis 200 ms, keine im Leerlauf): Server-Karten klappen animiert auf und zu, neue Nachrichten blenden ein, Topic-Chips blenden beim Überfahren ein, und die Ansicht blendet beim Wechsel zwischen Nachrichten und Einstellungen über.

[Unreleased]: https://github.com/JamDevLab/ntfy-desktop-native/commits/main
