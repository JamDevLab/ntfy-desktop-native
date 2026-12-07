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

### Contributor license agreement (CLA)

By submitting a pull request (or any other contribution) you agree to the following. Add this line to the pull request description: **"I agree to the contributor agreement in CONTRIBUTING.md."**

1. **Your own work:** You wrote the contribution yourself or have the right to submit it. It contains no third-party code under a conflicting license. If you used AI tools, you reviewed the result and say so in the pull request.
2. **License to the project:** You grant the project owner (JamDevLab) a worldwide, perpetual, irrevocable, royalty-free, non-exclusive right to use, modify, reproduce, publish and distribute your contribution, **including under license terms other than AGPL-3.0** (including sublicensing and use in versions under a different license).
3. **You keep your copyright.** You may continue to use your contribution freely yourself.
4. **Public under the AGPL:** Your contribution is published with the project under the [AGPL-3.0](LICENSE).
5. **No warranty:** You provide the contribution without warranty. Accepting a contribution creates no claim to payment or publication.
6. **Your employer:** If your employer might have rights to your work, you have their permission.

Contributions without this agreement will not be merged.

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

### Beitragsvereinbarung (CLA)

Mit dem Absenden eines Pull Requests (oder anderer Beiträge) erklärst du dich mit Folgendem einverstanden. Schreibe dazu in die Beschreibung des Pull Requests: **„Ich stimme der Beitragsvereinbarung in CONTRIBUTING.md zu.“**

1. **Eigenes Werk:** Du hast den Beitrag selbst geschrieben oder hast das Recht, ihn einzureichen. Er enthält keinen fremden Code, dessen Lizenz dem widerspricht. Wenn du KI-Werkzeuge genutzt hast, hast du das Ergebnis geprüft und kennzeichnest das im Pull Request.
2. **Lizenz an das Projekt:** Du räumst dem Projektinhaber (JamDevLab) ein weltweites, dauerhaftes, unwiderrufliches, unentgeltliches und einfaches Recht ein, deinen Beitrag zu nutzen, zu ändern, zu vervielfältigen, zu veröffentlichen und weiterzugeben, **auch unter anderen Lizenzbedingungen als der AGPL-3.0** (einschließlich Unterlizenzierung und einer Verwendung in Versionen mit anderer Lizenz).
3. **Dein Urheberrecht bleibt bei dir.** Du darfst deinen Beitrag weiterhin selbst frei verwenden.
4. **Öffentlich unter der AGPL:** Dein Beitrag wird zusammen mit dem Projekt unter der [AGPL-3.0](LICENSE) veröffentlicht.
5. **Keine Gewähr:** Du stellst den Beitrag ohne Gewähr bereit. Aus der Annahme eines Beitrags entsteht kein Anspruch auf Vergütung oder Veröffentlichung.
6. **Dein Arbeitgeber:** Wenn dein Arbeitgeber Rechte an deiner Arbeit haben könnte, hast du seine Erlaubnis.

Beiträge ohne diese Zustimmung werden nicht übernommen.
