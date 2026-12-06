// No console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use eframe::egui;
use std::sync::mpsc;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const ACCENT: [u8; 3] = [0x33, 0x85, 0x74];

/// What the tray asks the UI to do.
enum TrayCmd {
    Show,
    Quit,
}

struct App {
    tray_rx: mpsc::Receiver<TrayCmd>,
    quitting: bool,
    /// Frames left in which to force the window hidden (for `--minimized`).
    hide_frames: u8,
    // Dropping the tray icon removes it, so the app keeps it alive.
    _tray: TrayIcon,
}

impl eframe::App for App {
    // Runs even while the window is hidden, after any request_repaint().
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // eframe always shows the window after its first painted frame, ignoring
        // `with_visible(false)`, so hide it again for the first few frames.
        // shortcut: the window may flash for one frame, fine unless users complain.
        if self.hide_frames > 0 {
            self.hide_frames -= 1;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.request_repaint();
        }
        while let Ok(cmd) = self.tray_rx.try_recv() {
            match cmd {
                TrayCmd::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayCmd::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        // Close button hides to tray; only the tray menu quits.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("ntfy-desktop-native");
            ui.label("Spike: close the window, then use the tray to bring it back.");
        });
    }
}

/// A filled circle in the accent color, used for the tray and window icon.
fn icon_rgba(size: u32) -> Vec<u8> {
    let r = size as f32 / 2.0;
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
            let alpha = ((r - d).clamp(0.0, 1.0) * 255.0) as u8; // 1px anti-aliased edge
            px.extend_from_slice(&[ACCENT[0], ACCENT[1], ACCENT[2], alpha]);
        }
    }
    px
}

fn build_tray(
    ctx: egui::Context,
) -> Result<(TrayIcon, mpsc::Receiver<TrayCmd>), Box<dyn std::error::Error + Send + Sync>> {
    let open = MenuItem::new("Open", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    menu.append(&open)?;
    menu.append(&quit)?;

    let (tx, rx) = mpsc::channel();
    let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
    let menu_tx = tx.clone();
    let menu_ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let cmd = if e.id == open_id {
            TrayCmd::Show
        } else if e.id == quit_id {
            TrayCmd::Quit
        } else {
            return;
        };
        let _ = menu_tx.send(cmd); // receiver gone means the app is shutting down
        menu_ctx.request_repaint();
    })));
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = e
        {
            let _ = tx.send(TrayCmd::Show);
            ctx.request_repaint();
        }
    }));

    let tray = TrayIconBuilder::new()
        .with_icon(tray_icon::Icon::from_rgba(icon_rgba(32), 32, 32)?)
        .with_tooltip("ntfy-desktop-native")
        .with_menu_on_left_click(false)
        .with_menu(Box::new(menu))
        .build()?;
    Ok((tray, rx))
}

fn main() -> eframe::Result {
    let minimized = std::env::args().any(|a| a == "--minimized");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ntfy-desktop-native")
            .with_inner_size([420.0, 600.0])
            .with_min_inner_size([320.0, 400.0])
            .with_icon(egui::IconData {
                rgba: icon_rgba(64),
                width: 64,
                height: 64,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "ntfy-desktop-native",
        options,
        // Built here because Windows needs the tray on the thread that runs the event loop.
        Box::new(move |cc| {
            let (tray, tray_rx) = build_tray(cc.egui_ctx.clone())?;
            Ok(Box::new(App {
                tray_rx,
                quitting: false,
                hide_frames: if minimized { 3 } else { 0 },
                _tray: tray,
            }))
        }),
    )
}
