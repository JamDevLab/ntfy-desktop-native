//! Tray icon and menu. Events go to the UI through a channel plus `request_repaint`,
//! because the UI only runs while it is repainting (also when hidden, via `App::logic`).

use crate::i18n::Strings;
use eframe::egui;
use ntfy_desktop_native::popup;
use std::sync::{Arc, mpsc};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

pub enum TrayCmd {
    /// Show the window; the tray icon rect in physical pixels if the platform reports it.
    Show(Option<popup::Rect>),
    /// Show the window on the settings view.
    Settings,
    ToggleDnd,
    /// Restart all subscriptions with the current settings.
    Reconnect,
    Quit,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Connected,
    Offline,
    Idle,
}

pub struct Tray {
    icon: TrayIcon,
    dnd: CheckMenuItem,
    shown: (Status, usize),
}

const RED: [u8; 3] = [0xd1, 0x3b, 0x3b];

/// Logo PNGs rendered from docs/icon.svg by tools/make-icons.sh.
pub const LOGO_32: &[u8] = include_bytes!("../assets/icon-32.png");
pub const LOGO_64: &[u8] = include_bytes!("../assets/icon-64.png");

/// Decodes an embedded RGBA PNG into (pixels, width, height).
pub fn decode_png(bytes: &[u8]) -> (Vec<u8>, u32, u32) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .expect("embedded logo is a valid PNG");
    let mut px = vec![
        0;
        reader
            .output_buffer_size()
            .expect("logo size fits in memory")
    ];
    let info = reader
        .next_frame(&mut px)
        .expect("embedded logo is a valid PNG");
    px.truncate(info.buffer_size());
    (px, info.width, info.height)
}

/// The logo; grey when `offline`, with a red badge in the top right corner when `dot` (unread).
pub fn logo_rgba(png: &[u8], offline: bool, dot: bool) -> (Vec<u8>, u32) {
    let (mut px, size, _) = decode_png(png);
    if offline {
        for p in px.as_chunks_mut::<4>().0 {
            let l = ((p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10) as u8;
            p[..3].fill(l);
        }
    }
    if dot {
        let s = size as f32;
        let (dot_r, dot_c) = (s * 0.22, s * 0.78);
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (fx, fy) = (
                (i as u32 % size) as f32 + 0.5,
                (i as u32 / size) as f32 + 0.5,
            );
            let d = ((fx - dot_c).powi(2) + (fy - (s - dot_c)).powi(2)).sqrt();
            let a = (dot_r - d + 1.0).clamp(0.0, 1.0); // 1px anti-aliased edge
            for k in 0..3 {
                p[k] = (RED[k] as f32 * a + p[k] as f32 * (1.0 - a)) as u8;
            }
            p[3] = p[3].max((a * 255.0) as u8);
        }
    }
    (px, size)
}

fn tray_icon(status: Status, unread: bool) -> Result<tray_icon::Icon, tray_icon::BadIcon> {
    let (px, size) = logo_rgba(LOGO_32, status != Status::Connected, unread);
    tray_icon::Icon::from_rgba(px, size, size)
}

impl Tray {
    pub fn new(
        t: &Strings,
        app_name: &str,
        dnd: bool,
        ctx: egui::Context,
    ) -> Result<(Self, mpsc::Sender<TrayCmd>, mpsc::Receiver<TrayCmd>), BoxError> {
        let open = MenuItem::new(t.open, true, None);
        let settings = MenuItem::new(t.settings, true, None);
        let dnd_item = CheckMenuItem::new(t.dnd, true, dnd, None);
        let reconnect = MenuItem::new(t.reconnect, true, None);
        let quit = MenuItem::new(t.quit, true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &open,
            &settings,
            &dnd_item,
            &reconnect,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;

        let (tx, rx) = mpsc::channel();
        let [open_id, settings_id, reconnect_id, quit_id] =
            [&open, &settings, &reconnect, &quit].map(|i| i.id().clone());
        let dnd_id = dnd_item.id().clone();
        let (menu_tx, menu_ctx, out_tx) = (tx.clone(), ctx.clone(), tx.clone());
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let cmd = match &e.id {
                id if *id == open_id => TrayCmd::Show(None),
                id if *id == settings_id => TrayCmd::Settings,
                id if *id == dnd_id => TrayCmd::ToggleDnd,
                id if *id == reconnect_id => TrayCmd::Reconnect,
                id if *id == quit_id => TrayCmd::Quit,
                _ => return,
            };
            let _ = menu_tx.send(cmd); // receiver gone means the app is shutting down
            menu_ctx.request_repaint();
        })));
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = e
            {
                // Some Linux trays report no position (all zero): then the popup uses a corner.
                let icon = (rect.size.width > 0).then_some(popup::Rect {
                    x: rect.position.x as f32,
                    y: rect.position.y as f32,
                    w: rect.size.width as f32,
                    h: rect.size.height as f32,
                });
                let _ = tx.send(TrayCmd::Show(icon));
                ctx.request_repaint();
            }
        }));

        let icon = TrayIconBuilder::new()
            .with_icon(tray_icon(Status::Idle, false)?)
            .with_tooltip(app_name)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        Ok((
            Self {
                icon,
                dnd: dnd_item,
                shown: (Status::Idle, 0),
            },
            out_tx,
            rx,
        ))
    }

    /// Updates icon and tooltip only when something changed.
    pub fn set_state(&mut self, status: Status, unread: usize, app_name: &str) {
        if self.shown == (status, unread) {
            return;
        }
        self.shown = (status, unread);
        if let Ok(icon) = tray_icon(status, unread > 0) {
            let _ = self.icon.set_icon(Some(icon)); // a failed icon update is cosmetic
        }
        let tip = if unread > 0 {
            format!("{app_name} ({unread})")
        } else {
            app_name.to_string()
        };
        let _ = self.icon.set_tooltip(Some(tip)); // cosmetic as well
    }

    pub fn set_dnd(&self, on: bool) {
        self.dnd.set_checked(on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_is_grey_and_unread_adds_red_dot() {
        let (grey, size) = logo_rgba(LOGO_32, true, false);
        assert!(grey.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2]));
        let (dotted, _) = logo_rgba(LOGO_32, false, true);
        let i = ((size as f32 * 0.22) as usize * size as usize + (size as f32 * 0.78) as usize) * 4;
        assert_eq!(dotted[i..i + 3], RED);
    }
}
