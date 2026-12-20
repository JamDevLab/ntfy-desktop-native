//! The tray icon for a state: the logo, grey and faded while not connected, a red dot at the bottom right
//! for a server problem and a red badge with the unread number at the top right.

const RED: [u8; 3] = [0xd1, 0x3b, 0x3b];
const WHITE: [u8; 3] = [0xff; 3];

/// What the icon shows. Compare it to skip a redundant icon update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconState {
    /// Not connected (or nothing to connect to): grey logo.
    pub grey: bool,
    /// A server reported an error: red dot.
    pub problem: bool,
    /// Unread messages; 0 shows no badge. Only 1 to 9 and "many" can be drawn.
    pub unread: usize,
}

/// 3x5 pixel digits, one row per entry (bit 2 = left column), and a "+" for 10 and more.
const GLYPHS: [[u8; 5]; 11] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
    [0, 2, 7, 2, 0],
];

/// Mixes `color` into pixel `p` with coverage `a` (0 to 1).
fn blend(p: &mut [u8], color: [u8; 3], a: f32) {
    for k in 0..3 {
        p[k] = (color[k] as f32 * a + p[k] as f32 * (1.0 - a)) as u8;
    }
    p[3] = p[3].max((a * 255.0) as u8);
}

/// A disc with a 1 px anti-aliased edge.
fn disc(px: &mut [u8], size: u32, cx: f32, cy: f32, r: f32, color: [u8; 3]) {
    for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let fx = (i as u32 % size) as f32 + 0.5;
        let fy = (i as u32 / size) as f32 + 0.5;
        let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
        let a = (r - d + 1.0).clamp(0.0, 1.0);
        if a > 0.0 {
            blend(p, color, a);
        }
    }
}

/// White glyph centered on (cx, cy), each glyph pixel `scale` device pixels wide.
fn glyph(px: &mut [u8], size: u32, cx: f32, cy: f32, scale: u32, g: &[u8; 5]) {
    let (x0, y0) = (
        (cx - 1.5 * scale as f32).round() as i64,
        (cy - 2.5 * scale as f32).round() as i64,
    );
    for (row, bits) in g.iter().enumerate() {
        for col in 0..3 {
            if bits & (4 >> col) == 0 {
                continue;
            }
            for dy in 0..scale as i64 {
                for dx in 0..scale as i64 {
                    let (x, y) = (
                        x0 + col as i64 * scale as i64 + dx,
                        y0 + row as i64 * scale as i64 + dy,
                    );
                    if (0..size as i64).contains(&x) && (0..size as i64).contains(&y) {
                        let i = (y as usize * size as usize + x as usize) * 4;
                        blend(&mut px[i..i + 4], WHITE, 1.0);
                    }
                }
            }
        }
    }
}

/// Draws the state onto the square RGBA image `px` (`size` x `size`).
pub fn compose(mut px: Vec<u8>, size: u32, state: &IconState) -> Vec<u8> {
    if state.grey {
        for p in px.as_chunks_mut::<4>().0 {
            let l = ((p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10) as u8;
            p[..3].fill(l);
            // Fading too, so the white icon (already grey-free) still shows the state.
            p[3] = (p[3] as u32 * 11 / 20) as u8;
        }
    }
    let s = size as f32;
    if state.problem {
        disc(&mut px, size, s * 0.78, s * 0.78, s * 0.2, RED);
    }
    if state.unread > 0 {
        let (cx, cy) = (s * 0.7, s * 0.3);
        disc(&mut px, size, cx, cy, s * 0.3, RED);
        let g = &GLYPHS[state.unread.min(10)];
        glyph(&mut px, size, cx, cy, (size / 16).max(1), g);
    }
    px
}

/// Tray tooltip: name, unread line and one line per server problem. Windows cuts tooltips at
/// 127 characters, so it is cut a bit earlier with an ellipsis.
pub fn tooltip(app_name: &str, unread: Option<&str>, problems: &[String]) -> String {
    let lines: Vec<&str> = std::iter::once(app_name)
        .chain(unread)
        .chain(problems.iter().map(String::as_str))
        .collect();
    let text = lines.join("\n");
    if text.chars().count() <= 120 {
        return text;
    }
    let mut cut: String = text.chars().take(119).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: u32 = 32;

    fn teal() -> Vec<u8> {
        [0x2f, 0x7d, 0x6d, 0xff].repeat((SIZE * SIZE) as usize)
    }

    fn at(px: &[u8], x: u32, y: u32) -> [u8; 3] {
        let i = ((y * SIZE + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2]]
    }

    fn state(grey: bool, problem: bool, unread: usize) -> IconState {
        IconState {
            grey,
            problem,
            unread,
        }
    }

    #[test]
    fn normal_state_leaves_the_logo_alone() {
        assert_eq!(compose(teal(), SIZE, &state(false, false, 0)), teal());
    }

    #[test]
    fn grey_removes_color() {
        let px = compose(teal(), SIZE, &state(true, false, 0));
        assert!(px.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2]));
        assert!(px.chunks(4).all(|p| p[3] < 0xff), "faded");
    }

    #[test]
    fn problem_is_a_red_dot_at_the_bottom_right() {
        let px = compose(teal(), SIZE, &state(true, true, 0));
        assert_eq!(at(&px, 25, 25), RED);
        assert_ne!(at(&px, 5, 5), RED);
    }

    #[test]
    fn unread_is_a_red_badge_with_a_white_digit_at_the_top_right() {
        let px = compose(teal(), SIZE, &state(false, false, 3));
        assert_eq!(at(&px, 15, 3), RED); // on the badge, away from the digit
        let white = (0..SIZE)
            .flat_map(|y| (0..SIZE).map(move |x| (x, y)))
            .filter(|&(x, y)| at(&px, x, y) == WHITE)
            .count();
        assert!(white > 10, "digit pixels: {white}");
        // many unread still draws something and never panics
        compose(teal(), SIZE, &state(false, true, usize::MAX));
    }

    #[test]
    fn tooltip_lists_unread_and_problems_and_stays_short() {
        assert_eq!(tooltip("App", None, &[]), "App");
        assert_eq!(
            tooltip("App", Some("2 unread"), &["a: down".into()]),
            "App\n2 unread\na: down"
        );
        let long = tooltip("App", None, &["x".repeat(500)]);
        assert_eq!(long.chars().count(), 120);
        assert!(long.ends_with('…'));
    }
}
