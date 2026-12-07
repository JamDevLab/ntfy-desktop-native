// No console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod autostart;
mod i18n;
mod icon;
mod instance;
mod secret;
mod theme;
mod tray;
#[cfg(windows)]
mod winapp;
mod worker;

use eframe::egui;
use ntfy_desktop_native::cache::{self, Cache};
use ntfy_desktop_native::config::{Config, DEFAULT_WINDOW, MIN_WINDOW, WindowGeom, WindowMode};
use ntfy_desktop_native::restart;
use std::path::PathBuf;

fn config_path() -> PathBuf {
    directories::ProjectDirs::from("de", "JamDevLab", "ntfy-desktop-native")
        .map(|d| d.config_dir().join("config.toml"))
        .unwrap_or_else(|| PathBuf::from("ntfy-desktop-native.toml")) // no home dir: next to the binary
}

fn cache_path() -> PathBuf {
    directories::ProjectDirs::from("de", "JamDevLab", "ntfy-desktop-native")
        .map(|d| d.data_dir().join("messages.jsonl"))
        .unwrap_or_else(|| PathBuf::from("ntfy-desktop-native-messages.jsonl"))
}

fn main() -> eframe::Result {
    let restarted = std::env::args().any(|a| a == restart::FLAG);
    let listener = match instance::acquire(restarted) {
        instance::Start::First(l) => Some(l),
        instance::Start::AlreadyRunning => return Ok(()),
        instance::Start::Unprotected => None,
    };
    // reqwest is built without a default TLS provider; ring cross-compiles without cmake.
    #[expect(
        deprecated,
        reason = "aws-lc-rs would add post-quantum key exchange but needs cmake to cross-build"
    )]
    let provider = rustls::crypto::ring::default_provider();
    let _ = provider.install_default(); // Err only if a provider is already installed

    let minimized = std::env::args().any(|a| a == "--minimized");
    let cfg_path = config_path();
    let (cfg, notice) = match Config::load(&cfg_path) {
        Ok(c) => (c, None),
        Err(e) => (
            Config::default(),
            Some(format!("{}: {e}", i18n::strings("auto").config_broken)),
        ),
    };

    #[cfg(windows)]
    winapp::register(&cfg.app_name);

    let mode = cfg.mode();
    let borderless = mode.borderless();
    let (rgba, size) = tray::logo_rgba(tray::LOGO_64, false, false);
    let saved = if borderless {
        cfg.popup_window
    } else {
        cfg.window
    }
    .map(WindowGeom::clamped);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(&cfg.app_name)
        .with_app_id("ntfy-desktop-native")
        .with_inner_size(saved.map_or([DEFAULT_WINDOW.0, DEFAULT_WINDOW.1], |g| {
            [g.width, g.height]
        }))
        .with_min_inner_size([MIN_WINDOW.0, MIN_WINDOW.1])
        .with_icon(egui::IconData {
            rgba,
            width: size,
            height: size,
        });
    if let Some(WindowGeom {
        x: Some(x),
        y: Some(y),
        ..
    }) = saved.filter(|_| !borderless)
    {
        viewport = viewport.with_position([x, y]);
    }
    if borderless {
        // Borderless, no taskbar button: opens at the tray icon or bottom right instead.
        viewport = viewport
            .with_decorations(false)
            .with_taskbar(false)
            .with_resizable(true); // by the corner grip, see App::resize_grip
    }
    if mode == WindowMode::Popup {
        viewport = viewport.with_always_on_top(); // a docked window stays below others
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "ntfy-desktop-native",
        options,
        // Built here because Windows needs the tray on the thread that runs the event loop.
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            theme::load_fonts(&cc.egui_ctx);
            let t = i18n::strings(&cfg.language);
            let (tray, tray_tx, tray_rx) =
                tray::Tray::new(t, &cfg.app_name, cfg.notify.dnd, cc.egui_ctx.clone())?;
            if let Some(l) = listener {
                instance::listen(l, tray_tx, cc.egui_ctx.clone());
            }
            let (ev_tx, events) = std::sync::mpsc::channel();
            let (cache, messages) = Cache::open(cache_path(), cfg.history_limit);
            let since = cache::newest_ids(&messages);
            let worker = worker::spawn(cfg.clone(), since, ev_tx, cc.egui_ctx.clone());
            Ok(Box::new(app::App::new(app::Parts {
                cfg,
                cfg_path,
                cache,
                messages,
                notice,
                worker,
                events,
                tray,
                tray_rx,
                minimized,
                mode,
            })))
        }),
    )
}
