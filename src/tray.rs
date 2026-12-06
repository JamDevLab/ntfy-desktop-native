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
    ToggleDnd,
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
    shown: (Status, bool),
}

const GREY: [u8; 3] = [0x8a, 0x8f, 0x8d];
const RED: [u8; 3] = [0xd1, 0x3b, 0x3b];
const ACCENT: [u8; 3] = [0x33, 0x85, 0x74];

/// Filled circle in `color`; with `dot`, a red badge in the top right corner (unread messages).
pub fn icon_rgba(size: u32, color: [u8; 3], dot: bool) -> Vec<u8> {
    let s = size as f32;
    let (r, dot_r, dot_c) = (s / 2.0, s * 0.22, s * 0.78);
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = ((fx - r).powi(2) + (fy - r).powi(2)).sqrt();
            let d_dot = ((fx - dot_c).powi(2) + (fy - (s - dot_c)).powi(2)).sqrt();
            let (c, a) = if dot && d_dot < dot_r + 1.0 {
                (RED, (dot_r - d_dot + 1.0).clamp(0.0, 1.0)) // 1px anti-aliased edge
            } else {
                (color, (r - d).clamp(0.0, 1.0))
            };
            px.extend_from_slice(&[c[0], c[1], c[2], (a * 255.0) as u8]);
        }
    }
    px
}

fn tray_icon(status: Status, unread: bool) -> Result<tray_icon::Icon, tray_icon::BadIcon> {
    let color = if status == Status::Connected {
        ACCENT
    } else {
        GREY
    };
    tray_icon::Icon::from_rgba(icon_rgba(32, color, unread), 32, 32)
}

impl Tray {
    pub fn new(
        t: &Strings,
        dnd: bool,
        ctx: egui::Context,
    ) -> Result<(Self, mpsc::Sender<TrayCmd>, mpsc::Receiver<TrayCmd>), BoxError> {
        let open = MenuItem::new(t.open, true, None);
        let dnd_item = CheckMenuItem::new(t.dnd, true, dnd, None);
        let quit = MenuItem::new(t.quit, true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &dnd_item, &PredefinedMenuItem::separator(), &quit])?;

        let (tx, rx) = mpsc::channel();
        let ids = (open.id().clone(), dnd_item.id().clone(), quit.id().clone());
        let (menu_tx, menu_ctx, out_tx) = (tx.clone(), ctx.clone(), tx.clone());
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let cmd = match &e.id {
                id if *id == ids.0 => TrayCmd::Show(None),
                id if *id == ids.1 => TrayCmd::ToggleDnd,
                id if *id == ids.2 => TrayCmd::Quit,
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
            .with_tooltip("ntfy-desktop-native")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        Ok((
            Self {
                icon,
                dnd: dnd_item,
                shown: (Status::Idle, false),
            },
            out_tx,
            rx,
        ))
    }

    /// Updates the icon only when something changed.
    pub fn set_state(&mut self, status: Status, unread: bool) {
        if self.shown == (status, unread) {
            return;
        }
        self.shown = (status, unread);
        if let Ok(icon) = tray_icon(status, unread) {
            let _ = self.icon.set_icon(Some(icon)); // a failed icon update is cosmetic
        }
    }

    pub fn set_dnd(&self, on: bool) {
        self.dnd.set_checked(on);
    }
}
