//! Tray icon and menu. Events go to the UI through a channel plus `request_repaint`,
//! because the UI only runs while it is repainting (also when hidden, via `App::logic`).

use crate::i18n::Strings;
use eframe::egui;
use ntfy_desktop_native::popup;
use ntfy_desktop_native::trayicon::{self, IconState};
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

/// Before the first state arrives: no connection yet.
const IDLE: IconState = IconState {
    grey: true,
    problem: false,
    unread: 0,
};

pub struct Tray {
    icon: TrayIcon,
    dnd: CheckMenuItem,
    white: bool,
    /// What the icon and tooltip show now, so they are only touched when it changes.
    shown: (IconState, String),
}

/// Logo PNGs rendered from docs/icon.svg by tools/make-icons.sh.
pub const LOGO_32: &[u8] = include_bytes!("../assets/icon-32.png");
pub const LOGO_64: &[u8] = include_bytes!("../assets/icon-64.png");
/// White glyph for dark taskbars, rendered from docs/tray-icon.svg.
const WHITE_32: &[u8] = include_bytes!("../assets/tray-white-32.png");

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

/// The logo for this state as (pixels, size).
pub fn logo_rgba(png: &[u8], state: &IconState) -> (Vec<u8>, u32) {
    let (px, size, _) = decode_png(png);
    (trayicon::compose(px, size, state), size)
}

fn tray_icon(state: &IconState, white: bool) -> Result<tray_icon::Icon, tray_icon::BadIcon> {
    let (px, size) = logo_rgba(if white { WHITE_32 } else { LOGO_32 }, state);
    tray_icon::Icon::from_rgba(px, size, size)
}

impl Tray {
    pub fn new(
        t: &Strings,
        app_name: &str,
        dnd: bool,
        white: bool,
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
            // Middle: Ubuntu's AppIndicator host opens the menu on a left click and sends a middle
            // click as SecondaryActivate, so that is the shortcut to the window there.
            if let TrayIconEvent::Click {
                button: MouseButton::Left | MouseButton::Middle,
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
            .with_icon(tray_icon(&IDLE, white)?)
            .with_tooltip(app_name)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        Ok((
            Self {
                icon,
                dnd: dnd_item,
                white,
                shown: (IDLE, app_name.to_string()),
            },
            out_tx,
            rx,
        ))
    }

    /// Updates icon and tooltip, each only when it changed.
    pub fn set_state(&mut self, state: IconState, tooltip: String) {
        if self.shown.0 != state
            && let Ok(icon) = tray_icon(&state, self.white)
        {
            let _ = self.icon.set_icon(Some(icon)); // a failed icon update is cosmetic
        }
        if self.shown.1 != tooltip {
            let _ = self.icon.set_tooltip(Some(tooltip.clone())); // cosmetic as well
        }
        self.shown = (state, tooltip);
    }

    /// Switches between the logo and the white glyph.
    pub fn set_white(&mut self, white: bool) {
        if self.white != white
            && let Ok(icon) = tray_icon(&self.shown.0, white)
        {
            let _ = self.icon.set_icon(Some(icon)); // cosmetic
        }
        self.white = white;
    }

    pub fn set_dnd(&self, on: bool) {
        self.dnd.set_checked(on);
    }
}
