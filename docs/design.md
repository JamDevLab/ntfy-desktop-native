# Design guidelines

The UI should be compact, modern, clear and still informative. These rules adapt Microsoft's Windows 11 / Fluent guidance ([spacing](https://learn.microsoft.com/windows/apps/design/style/spacing), [typography](https://learn.microsoft.com/windows/apps/design/signature-experiences/typography), [geometry](https://learn.microsoft.com/windows/apps/design/signature-experiences/geometry)) and the basics of the [GNOME HIG](https://developer.gnome.org/hig/) (one clear purpose per window, preferences without scrolling, tooltips for icon-only buttons, no meaning by color alone) to a small tray app.

All values live in `src/theme.rs`. This file names the tokens and gives the reason; it holds no second copy of the numbers. Change a value there, never a literal in `app.rs`.

## Principles

1. **Compact density.** A tray popup is glanced at, not studied. Fluent gives 8 epx between controls and 12 between content areas; we stay at 8 and 4.
2. **4 px grid.** Every size, gap and padding is a multiple of 4 (Fluent builds on 4 and 8). Odd values make edges drift when egui snaps to pixels.
3. **Type ramp.** Fluent: Caption 12/16, Body 14/20, Body Strong 14/20 semibold, Body Large 18/24. Text below 12 px regular is illegible, so nothing is smaller than Caption. Sentence case, no italics, no bold beyond one emphasis step.
4. **Radii.** Fluent: 8 for top-level containers (windows, flyouts, dialogs), 4 for in-page controls, 0 where straight edges meet. Cards are in-page containers but large, so they take 8; chips, buttons and inputs take 4.
5. **Icons.** Material Design Icons (bundled font subset, `assets/mdi-subset.ttf`, outline style), one weight, `ICON_SIZE`. An icon-only button is frameless with a `CONTROL_HEIGHT` square hit area, the glyph centered by its ink, and always has hover text and an accessible label (`icon_button`).
6. **Color is a token.** No `Color32` literal outside `theme.rs`. Meaning is never only color: the gear's error badge and the server dots have hover text and an accessible label, priority has a text label next to the stripe.
7. **Contrast.** Text and icons reach WCAG AA (4.5:1 text, 3:1 large text and non-text) in light and dark. Check new colors before adding them.
8. **Settings fit without scrolling** at the default 440 x 640 window, in both languages. If a tab grows, move something out instead of adding a scroll area.

## Rules to tokens

| Rule | Token in `src/theme.rs` |
| --- | --- |
| Grid unit and gap between controls | `GAP`, `ROW_GAP`, `CARD_GAP`, `CHIP_GAP` |
| Padding inside cards, buttons, inputs | `CARD_PAD`, `BUTTON_PAD`, `INPUT_MARGIN`, `CHIP_PAD` |
| Icon glyph size | `ICON_SIZE` |
| Control height | `CONTROL_HEIGHT`, `CHIP_HEIGHT` |
| Body, Body Strong | `BODY_SIZE`, `TITLE_SIZE` (strong, message titles), `CHIP_SIZE` (topic chips) |
| Caption (metadata, hints) | `META_SIZE` |
| Body Large (headings) | `HEADING_SIZE` |
| Radius of cards | `CARD_RADIUS` |
| Radius of controls | `CONTROL_RADIUS` |
| Window and flyout radius (drawn by the OS) | none: borderless windows get the OS corners |
| Status dot (settings cards, gear badge), priority stripe, resize grip | `STATUS_DOT`, `STRIPE_WIDTH`, `GRIP_SIZE` |
| Brand and state colors, text on accent | `ACCENT`, `OK`, `WARN`, `BAD`, `URGENT`, `HIGH`, `ON_ACCENT` |
| State and accent colors as text, per theme | `ok_text()`, `bad_text()`, `accent_text()` |
| Text and surface colors per theme | `muted()`, `card_fill()`, `card_stroke()`, `visuals()` |

## Motion

Motion explains a change, it never decorates. Durations are tokens: `ANIM_HOVER` (hover feedback on icon buttons and chips), `ANIM_PANEL` (send options, server cards: height grows with the content clipped, not squeezed), `ANIM_FADE` (new message cards, switch between messages and settings).

- Subtle and short: 120 to 200 ms, no bounce, no movement beyond the height of the panel itself.
- Never blocks input: a click during an animation acts at once, nothing waits for it to finish.
- No loops. Use `animate_bool_with_time` or a start time compared with the clock; both request repaints only while running, so the idle app stays at 0 % CPU. Never call `request_repaint` unconditionally.
- Only live changes animate: a message fades in only if it arrives while the window is shown, not when history loads or after standby.

## Checking a change

Take screenshots of the messages list and every settings tab in light and dark (`tools/make-screenshots.sh` for the README set, the hook in `CLAUDE.md` for single views), check that the send bar row stays put when the options open, confirm the settings tabs do not scroll, and check the gear's red badge with an unreachable second server.
