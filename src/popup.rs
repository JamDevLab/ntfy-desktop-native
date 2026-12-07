//! Where the popup window goes: next to the tray icon, inside the screen.
//! All values are in the same unit (egui points), origin top left.

const MARGIN: f32 = 8.0;
/// Room left for the taskbar when the icon position is unknown (Linux trays often don't report it).
const TASKBAR: f32 = 56.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Top-left corner for a window of size `win` (w, h) on a monitor of size `screen` (w, h).
/// With the taskbar at the bottom the window opens above the icon, at the top below it.
pub fn position(icon: Option<Rect>, win: (f32, f32), screen: (f32, f32)) -> (f32, f32) {
    let max_x = (screen.0 - win.0 - MARGIN).max(0.0);
    let max_y = (screen.1 - win.1 - MARGIN).max(0.0);
    let Some(icon) = icon else {
        return (max_x, (screen.1 - win.1 - TASKBAR).max(0.0));
    };
    let x = (icon.x + icon.w / 2.0 - win.0 / 2.0).clamp(MARGIN.min(max_x), max_x);
    let y = if icon.y + icon.h / 2.0 > screen.1 / 2.0 {
        icon.y - win.1 - MARGIN
    } else {
        icon.y + icon.h + MARGIN
    };
    (x, y.clamp(MARGIN.min(max_y), max_y))
}

/// Corner of the popup farthest from the tray icon, as (top, left): where a resize grip fits.
/// Mirrors `position`: the popup opens above a bottom icon and centered on it horizontally.
pub fn grip_corner(icon: Option<Rect>, screen: (f32, f32)) -> (bool, bool) {
    let Some(icon) = icon else {
        return (true, true); // no icon: the popup sits at the bottom right
    };
    (
        icon.y + icon.h / 2.0 > screen.1 / 2.0,
        icon.x + icon.w / 2.0 > screen.0 / 2.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (f32, f32) = (1920.0, 1080.0);
    const WIN: (f32, f32) = (440.0, 640.0);

    #[test]
    fn above_icon_in_bottom_taskbar() {
        // Centered over the icon: 1412 - 220. Above it: 1050 - 640 - 8.
        let icon = Rect {
            x: 1400.0,
            y: 1050.0,
            w: 24.0,
            h: 24.0,
        };
        assert_eq!(position(Some(icon), WIN, SCREEN), (1192.0, 402.0));
    }

    #[test]
    fn clamped_to_right_edge() {
        let icon = Rect {
            x: 1890.0,
            y: 1050.0,
            w: 24.0,
            h: 24.0,
        };
        assert_eq!(position(Some(icon), WIN, SCREEN).0, 1920.0 - 440.0 - 8.0);
    }

    #[test]
    fn below_icon_in_top_bar() {
        let icon = Rect {
            x: 1700.0,
            y: 0.0,
            w: 24.0,
            h: 24.0,
        };
        assert_eq!(position(Some(icon), WIN, SCREEN).1, 32.0);
    }

    #[test]
    fn bottom_right_without_icon() {
        assert_eq!(position(None, WIN, SCREEN), (1472.0, 384.0));
    }

    #[test]
    fn window_larger_than_screen_stays_on_screen() {
        let icon = Rect {
            x: 100.0,
            y: 500.0,
            w: 24.0,
            h: 24.0,
        };
        let (x, y) = position(Some(icon), (900.0, 700.0), (800.0, 600.0));
        assert_eq!((x, y), (0.0, 0.0));
    }

    #[test]
    fn grip_is_away_from_the_icon() {
        let at = |x, y| Rect {
            x,
            y,
            w: 24.0,
            h: 24.0,
        };
        assert_eq!(grip_corner(Some(at(1800.0, 1050.0)), SCREEN), (true, true));
        assert_eq!(grip_corner(Some(at(20.0, 10.0)), SCREEN), (false, false));
        assert_eq!(grip_corner(None, SCREEN), (true, true));
    }
}
