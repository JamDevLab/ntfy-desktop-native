//! The only place for colors, spacing and corner radii. Light and dark follow the system.

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Visuals};

pub const ACCENT: Color32 = Color32::from_rgb(0x2f, 0x7d, 0x6d);
pub const OK: Color32 = Color32::from_rgb(0x2e, 0xa0, 0x43);
/// Connecting or nothing to connect to.
pub const WARN: Color32 = Color32::from_rgb(0xe6, 0xa7, 0x00);
/// Popup resize grip (square, in a corner).
pub const GRIP_SIZE: f32 = 16.0;
pub const STATUS_DOT: f32 = 8.0;
/// Text on an accent-filled button.
pub const ON_ACCENT: Color32 = Color32::WHITE;
/// Body (egui Body and Button) and Body Large (headings) of the type ramp; see docs/design.md.
pub const BODY_SIZE: f32 = 14.0;
pub const HEADING_SIZE: f32 = 18.0;
pub const BAD: Color32 = Color32::from_rgb(0xd1, 0x3b, 0x3b);
/// Marker colors for priorities 1-5; only `PRIORITY_ON` ones are shown unless the user turns them on.
pub const PRIORITY_COLORS: [Color32; 5] = [
    Color32::from_rgb(0x8a, 0x8f, 0x94),
    Color32::from_rgb(0x3b, 0x82, 0xc4),
    ACCENT,
    Color32::from_rgb(0xe0, 0x8a, 0x1e),
    Color32::from_rgb(0xd1, 0x3b, 0x3b),
];
/// Quick picks in the color popup, before the free picker.
pub const COLOR_PRESETS: [Color32; 10] = [
    Color32::from_rgb(0x8a, 0x8f, 0x94),
    Color32::from_rgb(0x3b, 0x82, 0xc4),
    ACCENT,
    Color32::from_rgb(0x3f, 0xa3, 0x4d),
    Color32::from_rgb(0xd4, 0xb1, 0x06),
    Color32::from_rgb(0xe0, 0x8a, 0x1e),
    Color32::from_rgb(0xd1, 0x3b, 0x3b),
    Color32::from_rgb(0xc2, 0x40, 0x8c),
    Color32::from_rgb(0x7e, 0x57, 0xc2),
    Color32::from_rgb(0x8d, 0x6e, 0x63),
];
pub const SWATCH_SIZE: egui::Vec2 = egui::vec2(40.0, 20.0);
pub const PRESET_SIZE: f32 = 24.0;
/// Popup width: five presets per row.
pub const PICKER_WIDTH: f32 = 5.0 * PRESET_SIZE + 4.0 * GAP;
pub const PRIORITY_ON: [bool; 5] = [false, false, false, true, true];
/// Background tint of urgent cards and priority badges (share of the marker color).
pub const URGENT_TINT: f32 = 0.08;
pub const BADGE_TINT: f32 = 0.22;

/// One radius for cards and one for everything inside them (chips, buttons, inputs).
pub const CARD_RADIUS: u8 = 8;
pub const CONTROL_RADIUS: u8 = 4;
pub const GAP: f32 = 8.0;
/// Settings group headings: bold and a step above body, like Windows 11 and GNOME settings.
pub const SECTION_TITLE_SIZE: f32 = 16.0;
/// Settings controls sit this far right of their group heading.
pub const SECTION_INDENT: i8 = 12;
/// Space between rows inside a message card, and between cards.
pub const ROW_GAP: f32 = 4.0;
pub const CARD_GAP: f32 = 4.0;
/// Horizontal room keeps text clear of the priority stripe; vertical is tight.
pub const CARD_PAD: Margin = Margin::symmetric(12, 8);
/// Chips, buttons and inputs share this height.
pub const CONTROL_HEIGHT: f32 = 28.0;
/// Topic filter chips: tighter than buttons so a row of them stays low.
pub const CHIP_PAD: egui::Vec2 = egui::vec2(8.0, 4.0);
pub const CHIP_SIZE: f32 = BODY_SIZE;
pub const CHIP_HEIGHT: f32 = 28.0;
pub const CHIP_GAP: f32 = 4.0;
/// Width of the "More" menu; each row is a topic and a pin button at `CONTROL_HEIGHT`.
pub const MENU_WIDTH: f32 = 200.0;
/// Tallest the "More" menu grows; longer lists scroll with the mouse wheel.
pub const MENU_MAX_HEIGHT: f32 = 240.0;
/// Glyph size of frameless icon buttons; their hit area is `CONTROL_HEIGHT` square.
pub const ICON_SIZE: f32 = 20.0;
/// Fade of hover feedback (icon buttons, chips).
pub const ANIM_HOVER: f32 = 0.1;
/// Panels that open and close (send options, server cards).
pub const ANIM_PANEL: f32 = 0.15;
/// New message cards and the switch between messages and settings.
pub const ANIM_FADE: f32 = 0.2;
pub const BUTTON_PAD: egui::Vec2 = egui::vec2(8.0, 4.0);
pub const INPUT_MARGIN: Margin = Margin::symmetric(8, 4);
pub const TITLE_SIZE: f32 = 14.0;
pub const META_SIZE: f32 = 12.0;
/// Width of the priority stripe on a card's left edge.
/// Outline on a chip while another chip is dragged over it.
pub const DROP_STROKE: f32 = 1.5;
pub const STRIPE_WIDTH: f32 = 4.0;
/// Tallest the multiline message field grows (then it scrolls).
pub const PUBLISH_TEXT_MAX_HEIGHT: f32 = 96.0;
/// Sound choice, wide enough for "Custom file…" in German.
pub const SOUND_COMBO_WIDTH: f32 = 128.0;
/// Path field of a custom notification sound.
pub const SOUND_PATH_WIDTH: f32 = 220.0;
pub const PUBLISH_TOPIC_WIDTH: f32 = 112.0;
/// Room for the priority combo and the Markdown checkbox in the advanced send rows.
pub const PUBLISH_PRIORITY_WIDTH: f32 = 128.0;
pub const PUBLISH_MARKDOWN_WIDTH: f32 = 100.0;

/// Card background per theme.
pub fn card_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x24, 0x28, 0x2b)
    } else {
        Color32::WHITE
    }
}

/// Hover background: a faint wash like Fluent's subtle fill, not a solid gray block.
pub fn hover_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_white_alpha(14)
    } else {
        Color32::from_black_alpha(10)
    }
}

/// State and accent colors as text. The constants above are for fills, dots and stripes, where
/// 3:1 is enough; as text they miss 4.5:1 in one of the themes.
pub fn ok_text(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x56, 0xc2, 0x71)
    } else {
        Color32::from_rgb(0x1d, 0x74, 0x33)
    }
}

pub fn bad_text(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xff, 0x8a, 0x8a)
    } else {
        Color32::from_rgb(0xb5, 0x2b, 0x2b)
    }
}

pub fn accent_text(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x6c, 0xc9, 0xb3)
    } else {
        Color32::from_rgb(0x26, 0x69, 0x5b)
    }
}

pub fn muted(dark: bool) -> Color32 {
    if dark {
        Color32::from_gray(160)
    } else {
        Color32::from_gray(100)
    }
}

/// Card border: egui's default is nearly invisible on the dark card.
pub fn card_stroke(dark: bool) -> Stroke {
    Stroke::new(
        1.0,
        if dark {
            Color32::from_gray(68)
        } else {
            Color32::from_gray(208)
        },
    )
}

fn visuals(dark: bool) -> Visuals {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = if dark {
        Color32::from_rgb(0x17, 0x1a, 0x1c)
    } else {
        Color32::from_rgb(0xf2, 0xf4, 0xf3)
    };
    v.window_fill = v.panel_fill;
    // egui's default text is quite dim; this keeps body text well above WCAG AA contrast.
    v.widgets.noninteractive.fg_stroke.color = if dark {
        Color32::from_gray(215)
    } else {
        Color32::from_gray(35)
    };
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.hyperlink_color = accent_text(dark);
    let r = CornerRadius::same(CONTROL_RADIUS);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = r;
    }
    v.widgets.hovered.weak_bg_fill = v
        .widgets
        .inactive
        .weak_bg_fill
        .lerp_to_gamma(if dark { Color32::WHITE } else { Color32::BLACK }, 0.06);
    v.widgets.hovered.bg_stroke = v.widgets.inactive.bg_stroke;
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.weak_bg_fill = ACCENT;
    v
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_visuals_of(egui::Theme::Dark, visuals(true));
    ctx.set_visuals_of(egui::Theme::Light, visuals(false));
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(GAP, GAP);
        s.spacing.button_padding = BUTTON_PAD;
        s.spacing.window_margin = CARD_PAD;
        s.spacing.interact_size.y = CONTROL_HEIGHT;
        // Nothing below Caption (12): egui's default Small is 9.
        for (style, size) in [
            (egui::TextStyle::Small, META_SIZE),
            (egui::TextStyle::Body, BODY_SIZE),
            (egui::TextStyle::Button, BODY_SIZE),
            (egui::TextStyle::Monospace, META_SIZE),
            (egui::TextStyle::Heading, HEADING_SIZE),
        ] {
            if let Some(f) = s.text_styles.get_mut(&style) {
                f.size = size;
            }
        }
    });
}

/// Marker color for a priority. `custom` is the config list (index = priority - 1):
/// "off" hides the marker, "#rrggbb" sets it, anything else keeps the default.
pub fn priority_color(p: u8, custom: &[String]) -> Option<Color32> {
    let i = usize::from(p.clamp(1, 5) - 1);
    match custom.get(i).map(|s| s.trim()) {
        Some("off") => None,
        Some(h) if ntfy_desktop_native::config::parse_hex(h).is_some() => {
            let [r, g, b] = ntfy_desktop_native::config::parse_hex(h)?;
            Some(Color32::from_rgb(r, g, b))
        }
        _ => PRIORITY_ON[i].then_some(PRIORITY_COLORS[i]),
    }
}

/// Material Design Icons subset (bundled) plus color emoji from the system font, so no
/// emoji font needs to be bundled. Without a system one, egui's monochrome emoji font is used.
pub fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Icons live in the private use area, so they never clash with text or emoji.
    fonts.font_data.insert(
        "mdi".into(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/mdi-subset.ttf"
        ))),
    );
    // Fallback only: text comes from the main font, icon codepoints fall through to this one.
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push("mdi".into());
    add_emoji_font(&mut fonts);
    ctx.set_fonts(fonts);
}

fn add_emoji_font(fonts: &mut egui::FontDefinitions) {
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let candidates = [
        format!(r"{windir}\Fonts\seguiemj.ttf"),
        "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf".into(),
        "/usr/share/fonts/noto/NotoColorEmoji.ttf".into(),
        "/usr/share/fonts/google-noto-color-emoji-fonts/NotoColorEmoji.ttf".into(),
        "/System/Library/Fonts/Apple Color Emoji.ttc".into(),
    ];
    // Mapped, not read: only the pages egui actually touches (a few glyphs) become resident.
    let Some(map) = candidates.iter().find_map(|p| {
        let file = std::fs::File::open(p).ok()?;
        // SAFETY: a system font file; if it were truncated while mapped we would crash,
        // the same risk every font loader takes.
        unsafe { memmap2::Mmap::map(&file).ok() }
    }) else {
        return;
    };
    // Leaked on purpose: the font lives as long as the app.
    let bytes: &'static [u8] = Box::leak(Box::new(map));
    fonts.font_data.insert(
        "color-emoji".into(),
        std::sync::Arc::new(egui::FontData::from_static(bytes)),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let list = fonts.families.entry(family).or_default();
        // Right after the main text font: before the bundled monochrome emoji, but letters
        // still come from the text font.
        list.insert(1.min(list.len()), "color-emoji".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f32 {
        let c = egui::Rgba::from(c); // linear, as WCAG wants it
        0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_colors_reach_wcag_aa_on_every_surface() {
        for dark in [true, false] {
            let card = card_fill(dark);
            let surfaces = [
                visuals(dark).panel_fill,
                card,
                card.lerp_to_gamma(ACCENT, 0.12), // update notice
                card.lerp_to_gamma(BAD, URGENT_TINT),
            ];
            for bg in surfaces {
                for fg in [
                    ok_text(dark),
                    bad_text(dark),
                    accent_text(dark),
                    muted(dark),
                ] {
                    let ratio = contrast(fg, bg);
                    assert!(ratio >= 4.5, "{fg:?} on {bg:?}: {ratio}");
                }
            }
        }
        assert!(contrast(ON_ACCENT, ACCENT) >= 4.5);
    }
}
