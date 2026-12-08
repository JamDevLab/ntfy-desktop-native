# Contributing / Mitwirken

**English** · [Deutsch](#deutsch)

## English

Thanks for helping out! For larger changes, please open an issue first so we can agree on the idea.

### Development

- Requirements and build commands: see [Building](README.md#development).
- Keep it small: please don't add libraries unless there is a strong reason.
- Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and `cargo test` before opening a pull request (CI checks all three). Core logic gets a unit test.
- Messages from a server are untrusted input: anything that opens a link, sends a request or writes a file needs a check and a test.
- UI strings: add every new text to `src/i18n.rs` (English and German).
- If your change affects the look, update the screenshots (`sh tools/make-screenshots.sh`, see the README, section Development).
- Add changes to `CHANGELOG.md` (English) and `CHANGELOG.de.md` (German).

### License of contributions

Contributions are accepted under the [Apache License 2.0](LICENSE), see section 5 ("Submission of Contributions"): unless you state otherwise, a contribution you submit is licensed under Apache-2.0 without further terms. You wrote it yourself or have the right to submit it. If you used AI tools, you reviewed the result and say so in the pull request.

## Deutsch

Danke, dass du mithelfen möchtest! Bitte öffne bei größeren Änderungen zuerst ein Issue, damit wir die Idee abstimmen können.

### Entwicklung

- Voraussetzungen und Build-Befehle: siehe [Bauen](README.de.md#entwicklung).
- Klein halten: bitte keine Bibliotheken hinzufügen, außer es gibt einen guten Grund.
- Vor dem Pull Request `cargo fmt`, `cargo clippy --all-targets -- -D warnings` und `cargo test` ausführen (die CI prüft alle drei). Kernlogik bekommt einen Unit-Test.
- Nachrichten vom Server sind nicht vertrauenswürdig: was einen Link öffnet, eine Anfrage sendet oder eine Datei schreibt, braucht eine Prüfung und einen Test.
- Oberflächentexte: jeden neuen Text in `src/i18n.rs` eintragen (Englisch und Deutsch).
- Wenn sich das Aussehen ändert, die Screenshots neu erzeugen (`sh tools/make-screenshots.sh`, siehe README, Abschnitt Entwicklung).
- Änderungen in `CHANGELOG.md` (Englisch) und `CHANGELOG.de.md` (Deutsch) eintragen.

### Lizenz der Beiträge

Beiträge werden unter der [Apache License 2.0](LICENSE) angenommen, siehe Abschnitt 5 („Submission of Contributions“): Sofern du nichts anderes angibst, steht ein eingereichter Beitrag ohne weitere Bedingungen unter Apache-2.0. Du hast ihn selbst geschrieben oder hast das Recht, ihn einzureichen. Wenn du KI-Werkzeuge genutzt hast, hast du das Ergebnis geprüft und kennzeichnest das im Pull Request.
