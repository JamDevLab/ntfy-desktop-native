//! The eframe app: message list, settings and glue between tray, worker and window.

use crate::autostart;
use crate::i18n::{self, Strings};
use crate::icon;
use crate::secret;
use crate::theme;
use crate::tray::{Tray, TrayCmd};
use crate::worker::{UiCommand, WorkerEvent};
use eframe::egui::{self, RichText};
use ntfy_desktop_native::cache::{self, Cache, Entry};
use ntfy_desktop_native::config::{Config, PinOp, Server, WindowGeom, apply_pin_op, split_pinned};
use ntfy_desktop_native::config::{DEFAULT_WINDOW, WindowMode};
use ntfy_desktop_native::emoji::split_tags;
use ntfy_desktop_native::markdown::{self, Block, Span};
use ntfy_desktop_native::ntfy::{PublishOpts, is_http_url, is_safe_link};
use ntfy_desktop_native::popup;
use ntfy_desktop_native::restart;
use ntfy_desktop_native::sound;
use ntfy_desktop_native::trayicon::{self, IconState};
use ntfy_desktop_native::unread::Unread;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::UnboundedSender;

#[derive(PartialEq)]
enum Tab {
    Messages,
    Settings,
}

/// An image preview the user asked for, by attachment URL.
enum Preview {
    Loading,
    Ready(egui::TextureHandle),
    Failed(String),
}

/// Progress of the last attachment download, shown above the list.
enum Download {
    Running(String),
    Done(PathBuf),
    Failed(String, String),
}

#[derive(PartialEq, Clone, Copy)]
enum SettingsTab {
    Server,
    Notifications,
    Appearance,
    General,
}

/// Settings form state; topics are edited as one comma-separated line per server.
struct Draft {
    cfg: Config,
    topics: Vec<String>,
    /// Newly typed password/token per server; empty keeps the stored one.
    secrets: Vec<String>,
    has_secret: Vec<bool>,
}

impl Draft {
    fn from(cfg: &Config) -> Self {
        Self {
            topics: cfg.servers.iter().map(|s| s.topics.join(", ")).collect(),
            secrets: vec![String::new(); cfg.servers.len()],
            has_secret: cfg
                .servers
                .iter()
                .map(|s| matches!(secret::load(&s.url), Ok(Some(_))))
                .collect(),
            cfg: cfg.clone(),
        }
    }

    fn to_config(&self) -> Config {
        let mut cfg = self.cfg.clone();
        for (server, line) in cfg.servers.iter_mut().zip(&self.topics) {
            server.name = server.name.trim().to_string();
            server.url = server.url.trim().to_string();
            server.username = server.username.trim().to_string();
            server.topics = line
                .split(',')
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
        }
        cfg
    }
}

pub struct App {
    cfg: Config,
    cfg_path: PathBuf,
    draft: Draft,
    notice: Option<String>,
    t: &'static Strings,
    tab: Tab,
    settings_tab: SettingsTab,
    topic_filter: Option<String>,
    search: String,
    /// Dropped (textures freed) whenever the window hides.
    previews: HashMap<String, Preview>,
    /// Last result of an `http` action button: label, error if it failed.
    action_result: Option<(String, Option<String>)>,
    /// `http` button aimed at a local or private target, waiting for the user's confirmation.
    pending_action: Option<ntfy_desktop_native::ntfy::Action>,
    /// Publish bar: index into `publish_targets()`, message text, pending flag, last error.
    pub_target: usize,
    pub_text: String,
    pub_sending: bool,
    pub_error: Option<String>,
    /// Advanced send row (title, priority, tags, markdown); its values survive collapsing.
    pub_more: bool,
    pub_opts: PublishOpts,
    messages: VecDeque<Entry>,
    cache: Cache,
    /// Per server: connected, last error.
    status: Vec<(bool, Option<String>)>,
    /// Per settings card: expanded. UI-only, never saved; one entry per `draft.cfg.servers`.
    server_open: Vec<bool>,
    /// Settings (not messages) was showing last frame, and since when (egui clock): the view
    /// fades in after a switch.
    shown_settings: bool,
    view_since: f64,
    /// Arrival time (egui clock) of messages still fading in, by message id. A message that
    /// arrives while the window is hidden is older than the fade by the time it shows.
    fresh: HashMap<String, f64>,
    /// Clear in progress: start time and the topic being cleared (None = all). The cards slide
    /// out and fade, their height collapses, then the messages go.
    clearing: Option<(f64, Option<String>)>,
    download: Option<Download>,
    /// Newer release the worker found: version, release page. Shown until dismissed.
    update: Option<(String, String)>,
    /// Messages that arrived while their topic was not visible; clears when it is viewed focused.
    unread: Unread,
    worker: UnboundedSender<UiCommand>,
    events: Receiver<WorkerEvent>,
    tray: Tray,
    tray_rx: Receiver<TrayCmd>,
    quitting: bool,
    /// Frames left in which to force the window hidden (for `--minimized`).
    hide_frames: u8,
    /// Window mode as of startup (window options can't change at runtime).
    mode: WindowMode,
    /// Name at startup; the window title and tray tooltip only change after a restart.
    app_name: String,
    /// Last known tray icon position in physical pixels.
    tray_rect: Option<popup::Rect>,
    was_focused: bool,
    /// When the popup last hid because it lost focus.
    hidden_at: Option<Instant>,
    /// Popup started visible: move it to the tray corner on the first frame.
    place_on_start: bool,
    /// Topic being given a label, with the text typed so far.
    renaming: Option<(String, String)>,
    /// Last size and position seen while visible, saved when the window hides or quits.
    geom: Option<WindowGeom>,
}

pub struct Parts {
    pub cfg: Config,
    pub cfg_path: PathBuf,
    pub cache: Cache,
    pub messages: VecDeque<Entry>,
    pub notice: Option<String>,
    pub worker: UnboundedSender<UiCommand>,
    pub events: Receiver<WorkerEvent>,
    pub tray: Tray,
    pub tray_rx: Receiver<TrayCmd>,
    pub minimized: bool,
    pub mode: WindowMode,
}

impl App {
    pub fn new(p: Parts) -> Self {
        // Dev only: NTFY_DEBUG_TAB=server|notifications|appearance|general opens that settings sub-tab.
        #[cfg(debug_assertions)]
        let debug_tab = match std::env::var("NTFY_DEBUG_TAB").as_deref() {
            Ok("server") => Some(SettingsTab::Server),
            Ok("notifications") => Some(SettingsTab::Notifications),
            Ok("appearance") => Some(SettingsTab::Appearance),
            Ok("general") => Some(SettingsTab::General),
            _ => None,
        };
        #[cfg(not(debug_assertions))]
        let debug_tab: Option<SettingsTab> = None;
        // Dev only: NTFY_DEBUG_PUBLISH=topic:text sends one message to the first server at start.
        #[cfg(debug_assertions)]
        if let Ok(v) = std::env::var("NTFY_DEBUG_PUBLISH")
            && let Some((topic, message)) = v.split_once(':')
        {
            let _ = p.worker.send(UiCommand::Publish {
                server: 0,
                topic: topic.into(),
                message: message.into(),
                opts: PublishOpts::default(),
            });
        }
        // Dev only: NTFY_DEBUG_DOWNLOAD=url|name downloads that attachment from the first server at start.
        #[cfg(debug_assertions)]
        if let Ok(v) = std::env::var("NTFY_DEBUG_DOWNLOAD")
            && let Some((url, name)) = v.split_once('|')
        {
            let _ = p.worker.send(UiCommand::Download {
                server: p
                    .cfg
                    .servers
                    .first()
                    .map(|s| s.url.clone())
                    .unwrap_or_default(),
                url: url.into(),
                name: name.into(),
            });
        }
        Self {
            t: i18n::strings(&p.cfg.language),
            draft: Draft::from(&p.cfg),
            status: vec![(false, None); p.cfg.servers.len()],
            fresh: HashMap::new(),
            clearing: None,
            download: None,
            // Dev only: NTFY_DEBUG_UPDATE=9.9.9 shows the update notice.
            update: cfg!(debug_assertions)
                .then(|| std::env::var("NTFY_DEBUG_UPDATE").ok())
                .flatten()
                .map(|v| {
                    (
                        v,
                        "https://github.com/JamDevLab/ntfy-desktop-native/releases".into(),
                    )
                }),
            shown_settings: false,
            view_since: f64::NEG_INFINITY,
            server_open: vec![p.cfg.servers.len() <= 1; p.cfg.servers.len()],
            // No topics yet: open settings first.
            tab: if debug_tab.is_some() || p.cfg.servers.iter().all(|s| s.topics.is_empty()) {
                Tab::Settings
            } else {
                Tab::Messages
            },
            app_name: p.cfg.app_name.clone(),
            cfg: p.cfg,
            cfg_path: p.cfg_path,
            notice: p.notice,
            settings_tab: debug_tab.unwrap_or(SettingsTab::Server),
            topic_filter: None,
            search: String::new(),
            previews: HashMap::new(),
            action_result: None,
            pending_action: None,
            pub_target: 0,
            pub_text: String::new(),
            pub_sending: false,
            pub_error: None,
            // Dev only: NTFY_DEBUG_MORE=1 starts with the advanced send rows open.
            pub_more: cfg!(debug_assertions) && std::env::var_os("NTFY_DEBUG_MORE").is_some(),
            pub_opts: PublishOpts::default(),
            messages: p.messages,
            cache: p.cache,
            unread: Unread::default(),
            worker: p.worker,
            events: p.events,
            tray: p.tray,
            tray_rx: p.tray_rx,
            quitting: false,
            hide_frames: if p.minimized { 3 } else { 0 },
            mode: p.mode,
            tray_rect: None,
            was_focused: false,
            hidden_at: None,
            place_on_start: p.mode.borderless() && !p.minimized,
            geom: None,
            renaming: None,
        }
    }

    fn apply_config(&mut self, cfg: Config) {
        self.notice = Some(match cfg.save(&self.cfg_path) {
            Ok(()) => self.t.saved.to_string(),
            Err(e) => format!("{}: {e}", self.t.save_failed),
        });
        self.t = i18n::strings(&cfg.language);
        self.tray.set_dnd(cfg.notify.dnd);
        self.status = vec![(false, None); cfg.servers.len()];
        let _ = self.worker.send(UiCommand::Apply(
            cfg.clone(),
            cache::newest_ids(&self.messages),
        )); // worker gone only on shutdown
        if cache::limit(cfg.history_limit) != self.cache.limit() {
            self.cache.set_limit(cfg.history_limit);
            self.messages.truncate(self.cache.limit());
            self.rewrite_cache();
        }
        self.draft = Draft::from(&cfg);
        self.cfg = cfg;
    }

    fn rewrite_cache(&mut self) {
        if let Err(e) = self.cache.rewrite(&self.messages) {
            eprintln!("message cache: {e}");
        }
    }

    /// Hides to the tray and frees the image textures.
    fn hide_window(&mut self, ctx: &egui::Context) {
        self.save_geometry();
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.previews.clear();
    }

    /// Remembers the window geometry as seen this frame (only called while visible).
    fn track_geometry(&mut self, ctx: &egui::Context) {
        let Some(g) = ctx.input(|i| {
            let v = i.viewport();
            if v.minimized == Some(true) {
                return None; // Windows reports a far off-screen position for minimized windows
            }
            let size = v.inner_rect?.size();
            let pos = v.outer_rect.map(|r| r.min);
            Some(WindowGeom {
                width: size.x.round(),
                height: size.y.round(),
                x: pos.map(|p| p.x.round()),
                y: pos.map(|p| p.y.round()),
            })
        }) else {
            return;
        };
        self.geom = Some(g);
    }

    /// Saves the remembered geometry if it changed; like pins, a view-only setting.
    fn save_geometry(&mut self) {
        let Some(mut g) = self.geom else { return };
        if self.mode.borderless() {
            (g.x, g.y) = (None, None); // placed at the tray icon or the screen corner
        }
        let g = Some(g.clamped());
        let slot = |c: &mut Config| {
            if self.mode.borderless() {
                &mut c.popup_window
            } else {
                &mut c.window
            }
            .clone_from(&g)
        };
        if (if self.mode.borderless() {
            self.cfg.popup_window
        } else {
            self.cfg.window
        }) == g
        {
            return;
        }
        slot(&mut self.cfg);
        slot(&mut self.draft.cfg);
        if let Err(e) = self.cfg.save(&self.cfg_path) {
            eprintln!("window geometry: {e}");
        }
    }

    /// Tray icon rect in points; only the popup mode sticks to it (docked uses the screen corner).
    fn anchor(&self, ppp: f32) -> Option<popup::Rect> {
        self.tray_rect
            .filter(|_| self.mode == WindowMode::Popup)
            .map(|r| popup::Rect {
                x: r.x / ppp,
                y: r.y / ppp,
                w: r.w / ppp,
                h: r.h / ppp,
            })
    }

    /// Where a borderless window of size `win` goes: bottom right of the work area when docked,
    /// else next to the tray icon.
    fn placement(&self, ctx: &egui::Context, win: (f32, f32)) -> (f32, f32) {
        let ppp = ctx.pixels_per_point();
        let screen = ctx
            .input(|i| i.viewport().monitor_size)
            .unwrap_or(egui::vec2(1920.0, 1080.0));
        let screen = (screen.x, screen.y);
        if self.mode == WindowMode::Docked {
            let work = os_work_area(ppp).unwrap_or_else(|| popup::fallback_work_area(screen));
            return popup::docked_position(work, win);
        }
        popup::position(self.anchor(ppp), win, screen)
    }

    /// Back to the default size right now (and in borderless styles back to the anchor), and
    /// forget the saved geometry.
    fn reset_size(&mut self, ctx: &egui::Context) {
        let (w, h) = DEFAULT_WINDOW;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
        if self.mode.borderless() {
            let (x, y) = self.placement(ctx, (w, h));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
        }
        self.geom = None;
        let borderless = self.mode.borderless();
        for c in [&mut self.cfg, &mut self.draft.cfg] {
            if borderless {
                c.popup_window = None;
            } else {
                c.window = None;
            }
        }
        if let Err(e) = self.cfg.save(&self.cfg_path) {
            eprintln!("window geometry: {e}");
        }
    }

    /// Corner of the grip as (top, left), or None when it is off or the window has a frame.
    /// It sits away from the tray icon, so the window grows away from it.
    fn grip_corner(&self, ctx: &egui::Context) -> Option<(bool, bool)> {
        if !(self.mode.borderless() && self.cfg.resize_handle) {
            return None;
        }
        let screen = ctx
            .input(|i| i.viewport().monitor_size)
            .unwrap_or(egui::vec2(1920.0, 1080.0));
        let icon = self.anchor(ctx.pixels_per_point());
        Some(popup::grip_corner(icon, (screen.x, screen.y)))
    }

    /// Runs `add` in a column that leaves a bottom grip's corner free (the header does the
    /// same for a top grip).
    fn beside_grip(ui: &mut egui::Ui, grip: Option<(bool, bool)>, add: impl FnOnce(&mut egui::Ui)) {
        let Some((_, left)) = grip.filter(|g| !g.0) else {
            return add(ui);
        };
        ui.horizontal_top(|ui| {
            if left {
                ui.add_space(theme::GRIP_SIZE);
            }
            ui.vertical(|ui| {
                if !left {
                    ui.set_max_width(ui.available_width() - theme::GRIP_SIZE);
                }
                add(ui);
            });
        });
    }

    /// Corner grip of the borderless window styles (`beside_grip` keeps content out of it).
    fn resize_grip(&self, ctx: &egui::Context, (top, left): (bool, bool)) {
        let rect = ctx.content_rect();
        let size = egui::Vec2::splat(theme::GRIP_SIZE);
        let pos = egui::pos2(
            if left {
                rect.left()
            } else {
                rect.right() - size.x
            },
            if top {
                rect.top()
            } else {
                rect.bottom() - size.y
            },
        );
        use egui::viewport::ResizeDirection::{NorthEast, NorthWest, SouthEast, SouthWest};
        let (dir, cursor) = match (top, left) {
            (true, true) => (NorthWest, egui::CursorIcon::ResizeNwSe),
            (true, false) => (NorthEast, egui::CursorIcon::ResizeNeSw),
            (false, true) => (SouthWest, egui::CursorIcon::ResizeNeSw),
            (false, false) => (SouthEast, egui::CursorIcon::ResizeNwSe),
        };
        egui::Area::new(egui::Id::unique("resize_grip"))
            .fixed_pos(pos)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::drag());
                let color = theme::muted(ui.visuals().dark_mode);
                // Three diagonal strokes pointing into the corner.
                let (cx, cy) = (
                    if left { rect.left() } else { rect.right() },
                    if top { rect.top() } else { rect.bottom() },
                );
                let (sx, sy) = (if left { 1.0 } else { -1.0 }, if top { 1.0 } else { -1.0 });
                for i in 1..=3 {
                    let d = i as f32 * 4.0;
                    ui.painter().line_segment(
                        [
                            egui::pos2(cx + sx * d, cy + sy * 1.5),
                            egui::pos2(cx + sx * 1.5, cy + sy * d),
                        ],
                        egui::Stroke::new(1.0, color),
                    );
                }
                let resp = resp.on_hover_cursor(cursor).on_hover_text(self.t.resize);
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, self.t.resize)
                });
                if resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
                }
            });
    }

    fn show_window(&mut self, ctx: &egui::Context, icon: Option<popup::Rect>) {
        if self.mode.borderless() {
            // A click on the tray icon while the popup is open first takes its focus away
            // (which hides it); that same click must not open it again.
            if self
                .hidden_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(400))
            {
                return;
            }
            self.tray_rect = icon.or(self.tray_rect);
            let win = ctx
                .input(|i| i.viewport().outer_rect)
                .map_or(egui::vec2(DEFAULT_WINDOW.0, DEFAULT_WINDOW.1), |r| r.size());
            let (x, y) = self.placement(ctx, (win.x, win.y));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    /// Whether any server has a problem (offline or error), and the status in words:
    /// per-server errors, "Connecting…", "Connected to n servers" or "No topics".
    fn status_summary(&self) -> (bool, String) {
        let t = self.t;
        let active: Vec<_> = self
            .cfg
            .servers
            .iter()
            .zip(&self.status)
            .filter(|(s, _)| s.stream_url(None).is_some())
            .collect();
        let failed = self.failed_servers();
        if active.is_empty() {
            (false, t.idle.to_string())
        } else if !failed.is_empty() {
            (true, format!("{}: {}", t.offline, failed.join("; ")))
        } else if active.iter().any(|(_, (ok, _))| !ok) {
            (false, t.connecting.to_string())
        } else if active.len() == 1 {
            (false, t.connected_one.to_string())
        } else {
            (
                false,
                t.connected_many.replace("{n}", &active.len().to_string()),
            )
        }
    }

    /// "server: error" for every server that is down with an error.
    fn failed_servers(&self) -> Vec<String> {
        self.cfg
            .servers
            .iter()
            .zip(&self.status)
            .filter(|(s, _)| s.stream_url(None).is_some())
            .filter_map(|(s, (ok, err))| match (ok, err) {
                (false, Some(e)) => Some(format!("{}: {e}", s.display_name())),
                _ => None,
            })
            .collect()
    }

    /// Restarts all subscriptions with the current settings, without saving or touching the draft.
    fn reconnect(&mut self) {
        self.status = vec![(false, None); self.cfg.servers.len()];
        let _ = self.worker.send(UiCommand::Apply(
            self.cfg.clone(),
            cache::newest_ids(&self.messages),
        )); // worker gone only on shutdown
    }

    /// Icon state and tooltip for the tray, from the connection status and the unread count.
    fn tray_state(&self) -> (IconState, String) {
        let active: Vec<_> = self
            .cfg
            .servers
            .iter()
            .zip(&self.status)
            .filter(|(s, _)| s.stream_url(None).is_some())
            .collect();
        let problems = self.failed_servers();
        let unread = self.unread.total();
        let state = IconState {
            grey: active.is_empty() || !active.iter().all(|(_, (ok, _))| *ok),
            problem: !problems.is_empty(),
            unread,
        };
        let unread_line =
            (unread > 0).then(|| self.t.unread_tip.replace("{n}", &unread.to_string()));
        (
            state,
            trayicon::tooltip(&self.app_name, unread_line.as_deref(), &problems),
        )
    }
}

/// A message this young counts as live (it fades in); older ones are catch-up.
const LIVE_SECS: u64 = 30;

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
        if std::mem::take(&mut self.place_on_start) {
            self.show_window(ctx, None);
        }
        while let Ok(cmd) = self.tray_rx.try_recv() {
            match cmd {
                TrayCmd::Show(icon) => self.show_window(ctx, icon),
                TrayCmd::Settings => {
                    self.tab = Tab::Settings;
                    self.show_window(ctx, None);
                }
                TrayCmd::Reconnect => self.reconnect(),
                TrayCmd::ToggleDnd => {
                    let mut cfg = self.cfg.clone();
                    cfg.notify.dnd = !cfg.notify.dnd;
                    self.apply_config(cfg);
                    self.notice = None;
                }
                TrayCmd::Quit => {
                    self.save_geometry();
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
        let now = ctx.input(|i| i.time);
        self.fresh
            .retain(|_, t0| now - *t0 < f64::from(theme::ANIM_FADE));
        while let Ok(ev) = self.events.try_recv() {
            match ev {
                WorkerEvent::Message { server, msg } => {
                    let entry = Entry { server, msg: *msg };
                    let entry_topic = entry.msg.topic.clone();
                    if let Err(e) = self.cache.append(&entry) {
                        eprintln!("message cache: {e}");
                    }
                    // Only live messages fade in, not the catch-up after start or standby.
                    let unix = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs());
                    if unix.abs_diff(entry.msg.time.max(0) as u64) <= LIVE_SECS {
                        self.fresh.insert(entry.msg.id.clone(), now);
                    }
                    self.messages.push_front(entry);
                    self.messages.truncate(self.cache.limit());
                    if self.cache.needs_compact() {
                        self.rewrite_cache();
                    }
                    let viewing = focused
                        && self.tab == Tab::Messages
                        && self.topic_filter.as_ref().is_none_or(|f| *f == entry_topic);
                    self.unread.arrived(&entry_topic, viewing);
                }
                WorkerEvent::Status {
                    server,
                    connected,
                    error,
                } => {
                    if let Some(s) = self.status.get_mut(server) {
                        *s = (connected, error);
                    }
                }
                WorkerEvent::ShowWindow => self.show_window(ctx, None),
                WorkerEvent::Copy(text) => ctx.copy_text(text),
                WorkerEvent::ConfirmAction(a) => {
                    self.pending_action = Some(a);
                    self.tab = Tab::Messages;
                    self.show_window(ctx, None);
                }
                WorkerEvent::ActionDone { label, result } => {
                    self.action_result = Some((label, result.err()));
                }
                WorkerEvent::Image { url, result } => {
                    // Unknown url: the window hid meanwhile and the request is no longer wanted.
                    if let Some(slot) = self.previews.get_mut(&url) {
                        *slot = match result {
                            Ok((w, h, rgba)) => Preview::Ready(ctx.load_texture(
                                &url,
                                egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba),
                                egui::TextureOptions::LINEAR,
                            )),
                            Err(e) => Preview::Failed(e),
                        };
                    }
                }
                WorkerEvent::Downloaded { name, result } => {
                    self.download = Some(match result {
                        Ok(path) => Download::Done(path),
                        Err(e) => Download::Failed(name, e),
                    });
                }
                WorkerEvent::UpdateAvailable { version, url } => {
                    self.update = Some((version, url));
                }
                WorkerEvent::Published(result) => {
                    self.pub_sending = false;
                    match result {
                        Ok(()) => {
                            self.pub_text.clear();
                            self.pub_error = None;
                            // Show "All" so the sent message is visible whatever topic was selected.
                            self.topic_filter = None;
                        }
                        Err(e) => self.pub_error = Some(e),
                    }
                }
            }
        }
        if focused && self.tab == Tab::Messages {
            self.unread.viewed(self.topic_filter.as_deref());
        }
        if self.mode == WindowMode::Popup && self.was_focused && !focused {
            self.hide_window(ctx);
            self.hidden_at = Some(Instant::now());
        }
        self.was_focused = focused;
        let (icon, tooltip) = self.tray_state();
        self.tray.set_state(icon, tooltip);

        // Close button hides to tray; only the tray menu quits.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_window(ctx);
        }
        // Esc leaves settings, or hides from the messages, unless it is meant for a text field or
        // an open menu (they run later this frame and still see the key; `logic` runs before `ui`,
        // so their state is from last frame).
        if focused
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && !ctx.egui_wants_keyboard_input()
            && !ctx.any_popup_open()
        {
            if self.tab == Tab::Settings {
                self.tab = Tab::Messages;
            } else {
                self.hide_window(ctx);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(debug_assertions)]
        debug_screenshot(ui.ctx());
        self.track_geometry(ui.ctx());
        let grip = self.grip_corner(ui.ctx());
        if let Some(corner) = grip {
            self.resize_grip(ui.ctx(), corner);
        }
        let settings = self.tab == Tab::Settings;
        let now = ui.input(|i| i.time);
        if settings != self.shown_settings {
            self.shown_settings = settings;
            self.view_since = now;
        }
        let fade = ((now - self.view_since) as f32 / theme::ANIM_FADE).clamp(0.0, 1.0);
        if fade < 1.0 {
            ui.ctx().request_repaint();
        }
        match self.tab {
            Tab::Settings => {
                egui::Panel::bottom("save").show(ui, |ui| {
                    ui.set_opacity(fade);
                    Self::beside_grip(ui, grip, |ui| self.save_bar(ui))
                });
            }
            Tab::Messages if !self.publish_targets().is_empty() => {
                egui::Panel::bottom("publish").show(ui, |ui| {
                    ui.set_opacity(fade);
                    Self::beside_grip(ui, grip, |ui| self.publish_bar(ui))
                });
            }
            Tab::Messages => {}
        }
        egui::CentralPanel::default().show(ui, |ui| {
            ui.set_opacity(fade);
            // shortcut: a top grip costs a strip of height in every view, fine as it is off by default.
            if matches!(grip, Some((true, _))) {
                ui.add_space(theme::GRIP_SIZE / 2.0);
            }
            match self.tab {
                Tab::Messages => self.messages_ui(ui),
                Tab::Settings => self.settings_ui(ui),
            }
        });
    }
}

impl App {
    fn messages_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let mut topics: Vec<&str> = self
            .cfg
            .servers
            .iter()
            .flat_map(|s| &s.topics)
            .map(String::as_str)
            .collect();
        topics.sort_unstable();
        topics.dedup();
        let no_topics = topics.is_empty();
        let mut toggle_mute = None;
        let (shown, more) = split_pinned(&topics, self.cfg.pinned.as_deref());
        let mut pin_change: Option<Vec<String>> = None;
        let pinned = self.cfg.pinned.as_deref();
        let mut edit = |op: PinOp| pin_change = Some(apply_pin_op(&topics, pinned, op));
        let muted_topics = &self.cfg.notify.muted_topics;
        let cfg = &self.cfg;
        let unread = &self.unread;
        let mut rename = None;
        // Marker as text so mute state is not carried by color alone.
        let label_of = |topic: &str| {
            let name = cfg.display_topic(topic);
            if muted_topics.iter().any(|m| m == topic) {
                format!("{} {name}", icon::BELL_OFF)
            } else {
                name.to_string()
            }
        };
        let (problem, status_text) = self.status_summary();
        let mut open_settings = false;
        // The gear sits at the right edge of the first row; the chips wrap in the space left of it.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            open_settings = gear_button(ui, t, problem, &status_text);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.horizontal_wrapped(|ui| {
                    let sp = ui.spacing_mut();
                    sp.button_padding = theme::CHIP_PAD;
                    sp.interact_size.y = theme::CHIP_HEIGHT;
                    sp.item_spacing = egui::vec2(theme::CHIP_GAP, theme::CHIP_GAP);
                    let chip = |text: String| RichText::new(text).size(theme::CHIP_SIZE);
                    // Hover is painted by `hover_fade` so it can fade; the menu inside keeps egui's.
                    let menu_hover = ui.visuals().widgets.hovered;
                    let hover_fill = theme::hover_fill(ui.visuals().dark_mode);
                    let hovered = &mut ui.visuals_mut().widgets.hovered;
                    hovered.weak_bg_fill = egui::Color32::TRANSPARENT;
                    hovered.bg_stroke = egui::Stroke::NONE;
                    hovered.expansion = 0.0;
                    if !topics.is_empty() {
                        hover_fade(ui, hover_fill, |ui| {
                            let selected = self.topic_filter.is_none();
                            let resp = ui.add(chip_button(
                                selected,
                                chip(t.all_topics.into()),
                                unread.total(),
                            ));
                            if resp.clicked() {
                                self.topic_filter = None;
                            }
                            resp
                        });
                        for (i, topic) in shown.iter().enumerate() {
                            let muted = muted_topics.iter().any(|m| m == topic);
                            let selected = self.topic_filter.as_deref() == Some(topic);
                            let resp = hover_fade(ui, hover_fill, |ui| {
                                ui.add(
                                    chip_button(
                                        selected,
                                        chip(label_of(topic)),
                                        unread.count(topic),
                                    )
                                    .sense(egui::Sense::click_and_drag()),
                                )
                            });
                            if resp.clicked() {
                                self.topic_filter = Some(topic.clone());
                            }
                            resp.dnd_set_drag_payload(topic.clone());
                            if let Some(from) = resp.dnd_hover_payload::<String>()
                                && *from != *topic
                            {
                                ui.painter().rect_stroke(
                                    resp.rect,
                                    egui::CornerRadius::same(theme::CONTROL_RADIUS),
                                    egui::Stroke::new(theme::DROP_STROKE, theme::ACCENT),
                                    egui::StrokeKind::Outside,
                                );
                            }
                            if let Some(from) = resp.dnd_release_payload::<String>() {
                                edit(PinOp::MoveTo(&from, i));
                            }
                            resp.context_menu(|ui| {
                                if ui.button(if muted { t.unmute } else { t.mute }).clicked() {
                                    toggle_mute = Some(topic.clone());
                                    ui.close();
                                }
                                if ui
                                    .button(format!("{} {}", icon::PIN_OFF, t.unpin))
                                    .clicked()
                                {
                                    edit(PinOp::Unpin(topic));
                                    ui.close();
                                }
                                if ui.button(t.rename).clicked() {
                                    rename = Some(topic.clone());
                                    ui.close();
                                }
                                if i > 0 && ui.button(t.move_left).clicked() {
                                    edit(PinOp::MoveTo(topic, i - 1));
                                    ui.close();
                                }
                                if i + 1 < shown.len() && ui.button(t.move_right).clicked() {
                                    edit(PinOp::MoveTo(topic, i + 1));
                                    ui.close();
                                }
                            });
                        }
                        if !more.is_empty() {
                            // Name the selected topic on the button when it is hidden in the menu.
                            let hidden = self.topic_filter.as_ref().filter(|f| more.contains(f));
                            let mut text = chip(match hidden {
                                Some(f) => {
                                    format!("{} {}", cfg.display_topic(f), icon::CHEVRON_DOWN)
                                }
                                None => {
                                    format!("{} ({}) {}", t.more, more.len(), icon::CHEVRON_DOWN)
                                }
                            });
                            // Unread in the menu: the button gets the accent color like a selection.
                            if hidden.is_some() || unread.sum(more.iter().map(String::as_str)) > 0 {
                                text = text.color(theme::ACCENT).strong();
                            }
                            let more_resp = hover_fade(ui, hover_fill, |ui| {
                                ui.menu_button(text, |ui| {
                                    ui.visuals_mut().widgets.hovered = menu_hover;
                                    ui.spacing_mut().item_spacing =
                                        egui::vec2(theme::GAP / 2.0, 2.0);
                                    ui.spacing_mut().button_padding = theme::BUTTON_PAD;
                                    ui.spacing_mut().interact_size.y = theme::CONTROL_HEIGHT;
                                    egui::ScrollArea::vertical()
                                        .max_height(theme::MENU_MAX_HEIGHT)
                                        .show(ui, |ui| {
                                            for topic in &more {
                                                ui.horizontal(|ui| {
                                                    let selected =
                                                        self.topic_filter.as_ref() == Some(topic);
                                                    let size = egui::vec2(
                                                        theme::MENU_WIDTH
                                                            - theme::CONTROL_HEIGHT
                                                            - ui.spacing().item_spacing.x,
                                                        theme::CONTROL_HEIGHT,
                                                    );
                                                    if ui
                                                        .add(
                                                            chip_button(
                                                                selected,
                                                                RichText::new(label_of(topic)),
                                                                unread.count(topic),
                                                            )
                                                            .min_size(size),
                                                        )
                                                        .clicked()
                                                    {
                                                        self.topic_filter = Some(topic.clone());
                                                        ui.close();
                                                    }
                                                    if icon_button(ui, icon::PIN, t.pin).clicked() {
                                                        edit(PinOp::Pin(topic));
                                                        ui.close();
                                                    }
                                                });
                                            }
                                        });
                                })
                                .response
                            });
                            // Wheel over the closed button steps through its topics.
                            if more_resp.hovered() {
                                let dy = ui.input(|i| {
                                    i.events
                                        .iter()
                                        .find_map(|e| match e {
                                            egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                                            _ => None,
                                        })
                                        .unwrap_or(0.0)
                                });
                                if dy != 0.0 {
                                    let pos = self
                                        .topic_filter
                                        .as_ref()
                                        .and_then(|f| more.iter().position(|m| m == f));
                                    let next = match (pos, dy < 0.0) {
                                        (None, _) => 0,
                                        (Some(i), true) => (i + 1).min(more.len() - 1),
                                        (Some(i), false) => i.saturating_sub(1),
                                    };
                                    self.topic_filter = Some(more[next].clone());
                                }
                            }
                        }
                    }
                });
            });
        });
        if open_settings {
            self.tab = Tab::Settings;
        }
        if let Some(topic) = rename {
            let text = self
                .cfg
                .topic_labels
                .get(&topic)
                .cloned()
                .unwrap_or_default();
            self.renaming = Some((topic, text));
        }
        let mut label_change = None;
        if let Some((topic, text)) = &mut self.renaming {
            let resp = ui
                .add(
                    input(text)
                        .hint_text(format!("{topic}: {}", t.rename_hint))
                        .desired_width(f32::INFINITY),
                )
                .on_hover_text(t.rename_help);
            let (esc, enter) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::Escape),
                    i.key_pressed(egui::Key::Enter),
                )
            });
            if enter {
                label_change = Some((topic.clone(), text.trim().to_string()));
            }
            if esc || enter || resp.lost_focus() {
                self.renaming = None;
            } else if !resp.has_focus() {
                resp.request_focus();
            }
        }
        // Clear sits beside the search box: in the wrapping chip row it was squeezed by the chips.
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Always visible so the bar does not jump; clears only the selected topic.
                if icon_button(ui, icon::BROOM, t.clear).clicked() && self.clearing.is_none() {
                    self.clearing = Some((ui.input(|i| i.time), self.topic_filter.clone()));
                }
                ui.add(
                    input(&mut self.search)
                        .hint_text(format!("{} {}", icon::MAGNIFY, t.search_hint))
                        .desired_width(f32::INFINITY),
                );
            });
        });
        if let Some((topic, label)) = label_change {
            // View-only like pins: no worker restart, and the settings draft stays in sync.
            for c in [&mut self.cfg, &mut self.draft.cfg] {
                if label.is_empty() {
                    c.topic_labels.remove(&topic);
                } else {
                    c.topic_labels.insert(topic.clone(), label.clone());
                }
            }
            if let Err(e) = self.cfg.save(&self.cfg_path) {
                self.notice = Some(format!("{}: {e}", self.t.save_failed));
            }
        }
        if let Some(list) = pin_change {
            // View-only setting: save without restarting the subscriptions or resetting the draft.
            self.draft.cfg.pinned = Some(list.clone());
            self.cfg.pinned = Some(list);
            if let Err(e) = self.cfg.save(&self.cfg_path) {
                self.notice = Some(format!("{}: {e}", self.t.save_failed));
            }
        }
        if let Some(topic) = toggle_mute {
            let mut cfg = self.cfg.clone();
            let muted = &mut cfg.notify.muted_topics;
            if let Some(i) = muted.iter().position(|m| *m == topic) {
                muted.remove(i);
            } else {
                muted.push(topic);
            }
            self.apply_config(cfg);
        }
        let now = ui.input(|i| i.time);
        if let Some((t0, topic)) = &self.clearing
            && now - t0 >= f64::from(theme::ANIM_FADE + theme::ANIM_PANEL)
        {
            match topic {
                Some(f) => self.messages.retain(|e| e.msg.topic != *f),
                None => self.messages.clear(),
            }
            self.clearing = None;
            self.rewrite_cache();
        }
        if self.clearing.is_some() {
            ui.ctx().request_repaint(); // only while the animation runs
        }
        let dark = ui.visuals().dark_mode;
        let mut dismissed = None;
        if let Some((version, url)) = &self.update
            && self.cfg.update_check
            && *version != self.cfg.dismissed_update
        {
            card(ui, dark, Some((theme::ACCENT, 0.12)), |ui| {
                ui.horizontal(|ui| {
                    ui.hyperlink_to(t.update_available.replace("{}", version), url);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(t.update_dismiss).clicked() {
                            dismissed = Some(version.clone());
                        }
                    });
                });
            });
        }
        let mut answer = None;
        if let Some(a) = &self.pending_action {
            card(ui, dark, Some((theme::WARN, 0.12)), |ui| {
                ui.label(RichText::new(t.confirm_local_request).strong());
                ui.label(&a.label);
                ui.label(RichText::new(a.request_line()).monospace());
                ui.horizontal(|ui| {
                    if ui.button(t.send).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(t.cancel).clicked() {
                        answer = Some(false);
                    }
                });
            });
        }
        if let Some(yes) = answer
            && let Some(a) = self.pending_action.take()
            && yes
        {
            self.action_result = None;
            let _ = self.worker.send(UiCommand::Http(a));
        }
        let mut close_download = false;
        if let Some(d) = &self.download {
            card(ui, dark, None, |ui| {
                match d {
                    Download::Running(name) => {
                        ui.label(t.downloading.replace("{}", name));
                    }
                    Download::Done(path) => {
                        // The saved name, which may differ from the announced one.
                        let saved = path
                            .file_name()
                            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                        ui.label(
                            RichText::new(t.downloaded.replace("{}", &saved)).color(theme::OK),
                        );
                    }
                    Download::Failed(name, e) => {
                        ui.label(
                            RichText::new(format!("{name}: {} ({e})", t.download_failed))
                                .color(theme::BAD),
                        );
                    }
                }
                if !matches!(d, Download::Running(_)) {
                    ui.horizontal(|ui| {
                        if let Download::Done(path) = d
                            && ui.button(t.open_folder).clicked()
                            && let Some(dir) = path.parent()
                            && let Err(e) = open::that_detached(dir)
                        {
                            eprintln!("cannot open {}: {e}", dir.display());
                        }
                        if ui.button(t.update_dismiss).clicked() {
                            close_download = true;
                        }
                    });
                }
            });
        }
        if close_download {
            self.download = None;
        }
        if let Some(v) = dismissed {
            // View-only like pins: save without restarting the subscriptions.
            self.draft.cfg.dismissed_update = v.clone();
            self.cfg.dismissed_update = v;
            if let Err(e) = self.cfg.save(&self.cfg_path) {
                self.notice = Some(format!("{}: {e}", self.t.save_failed));
            }
        }
        let visible: Vec<&Entry> = self
            .messages
            .iter()
            .filter(|e| self.topic_filter.as_ref().is_none_or(|f| *f == e.msg.topic))
            .filter(|e| e.msg.matches(&self.search))
            .collect();
        if visible.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                let text = if no_topics {
                    t.empty_no_topics
                } else {
                    t.empty
                };
                ui.label(RichText::new(text).color(theme::muted(dark)));
            });
            return;
        }
        if let Some((label, err)) = &self.action_result {
            match err {
                None => {
                    ui.label(RichText::new(format!("{label}: {}", t.action_done)).color(theme::OK))
                }
                Some(e) => ui.label(
                    RichText::new(format!("{label}: {} ({e})", t.action_failed)).color(theme::BAD),
                ),
            };
        }
        let mut fire = None;
        let mut delete = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                // The gap between cards is the spacing alone; a second add_space made it 12.
                ui.spacing_mut().item_spacing.y = theme::CARD_GAP;
                for entry in visible {
                    let mut del = false;
                    let age = self.fresh.get(&entry.msg.id).map(|t0| now - t0);
                    // Clearing: slide right and fade (ANIM_FADE), then the height collapses
                    // (ANIM_PANEL) so the cards below glide up.
                    let clear_t = self
                        .clearing
                        .as_ref()
                        .filter(|(_, topic)| topic.as_ref().is_none_or(|f| *f == entry.msg.topic))
                        .map(|(t0, _)| (now - t0) as f32);
                    let height_id = ui.make_persistent_id(("clear_height", &entry.msg.id));
                    if let Some(el) = clear_t
                        && el >= theme::ANIM_FADE
                    {
                        let k = ((el - theme::ANIM_FADE) / theme::ANIM_PANEL).clamp(0.0, 1.0);
                        let full = ui.data(|d| d.get_temp::<f32>(height_id)).unwrap_or(0.0);
                        let gap = ui.spacing().item_spacing.y;
                        // The gap shrinks with the card, or it would pop away at the end.
                        ui.spacing_mut().item_spacing.y = gap * (1.0 - k);
                        ui.allocate_space(egui::vec2(
                            ui.available_width(),
                            full * (1.0 - egui::emath::easing::quadratic_in_out(k)),
                        ));
                        ui.spacing_mut().item_spacing.y = gap;
                        continue;
                    }
                    let mut rect = ui.available_rect_before_wrap();
                    if let Some(el) = clear_t {
                        let k = egui::emath::easing::quadratic_in(el / theme::ANIM_FADE);
                        rect = rect.translate(egui::vec2(rect.width() * k, 0.0));
                    }
                    let card = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        if let Some(el) = clear_t {
                            ui.set_opacity(1.0 - (el / theme::ANIM_FADE).clamp(0.0, 1.0));
                        }
                        if let Some(age) = age {
                            let fade = (age as f32 / theme::ANIM_FADE).clamp(0.0, 1.0);
                            ui.set_opacity(fade);
                            if fade < 1.0 {
                                ui.ctx().request_repaint();
                            }
                        }
                        message_card(ui, entry, &self.cfg, &self.previews, t, dark, &mut del)
                    });
                    if clear_t.is_some() {
                        ui.data_mut(|d| d.insert_temp(height_id, card.response.rect.height()));
                    }
                    fire = card.inner.or(fire.take());
                    if del {
                        delete = Some((entry.server.clone(), entry.msg.id.clone()));
                    }
                }
            });
        if let Some((server, id)) = delete {
            // Unread is 0 while the user clicks in the focused list, so nothing to adjust.
            if cache::remove(&mut self.messages, &server, &id) {
                self.rewrite_cache();
            }
        }
        if let Some(cmd) = fire {
            match &cmd {
                UiCommand::Http(a) if a.needs_confirm() => {
                    self.pending_action = Some(a.clone());
                    return; // nothing is sent before the user confirms
                }
                UiCommand::FetchImage { url, .. } => {
                    self.previews.insert(url.clone(), Preview::Loading);
                }
                UiCommand::Download { name, .. } => {
                    self.download = Some(Download::Running(name.clone()));
                }
                _ => self.action_result = None,
            }
            let _ = self.worker.send(cmd); // worker gone only on shutdown
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let dark = ui.visuals().dark_mode;
        // One row with the way back and the sub-tabs; tight padding so the longest (German)
        // labels fit at the default width.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::CHIP_GAP;
            ui.spacing_mut().button_padding.x = theme::CHIP_PAD.x;
            if icon_button(ui, icon::ARROW_LEFT, t.messages).clicked() {
                self.tab = Tab::Messages;
            }
            ui.separator();
            for (tab, label) in [
                (SettingsTab::Server, t.tab_server),
                (SettingsTab::Notifications, t.notifications),
                (SettingsTab::Appearance, t.tab_appearance),
                (SettingsTab::General, t.tab_general),
            ] {
                ui.selectable_value(
                    &mut self.settings_tab,
                    tab,
                    RichText::new(label).size(theme::TITLE_SIZE),
                );
            }
        });
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| match self.settings_tab {
                SettingsTab::Server => {
                    section_heading(ui, t.servers);
                    let mut remove = None;
                    let mut forget = None;
                    let d = &mut self.draft;
                    for (i, ((server, topics), secret)) in d
                        .cfg
                        .servers
                        .iter_mut()
                        .zip(d.topics.iter_mut())
                        .zip(d.secrets.iter_mut())
                        .enumerate()
                    {
                        let has_secret = d.has_secret.get(i).copied().unwrap_or(false);
                        let open = &mut self.server_open[i];
                        let (color, state) = server_state(t, server, self.status.get(i));
                        card(ui, dark, None, |ui| {
                            // Own header row: caret, status dot and name; a click toggles the card.
                            let name = server.display_name();
                            // Placeholder so the hover highlight is painted behind the row.
                            let highlight = ui.painter().add(egui::Shape::Noop);
                            let head = ui.scope_builder(
                                egui::UiBuilder::new().sense(egui::Sense::click()),
                                |ui| {
                                    // The whole row width is the click target, not just the content.
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let caret = if *open {
                                            icon::CHEVRON_DOWN
                                        } else {
                                            icon::CHEVRON_RIGHT
                                        };
                                        // Not selectable: selectable labels take the click.
                                        ui.add(egui::Label::new(caret).selectable(false));
                                        let (dot, _) = ui.allocate_exact_size(
                                            egui::Vec2::splat(theme::STATUS_DOT),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            dot.center(),
                                            theme::STATUS_DOT / 2.0,
                                            color,
                                        );
                                        ui.add(
                                            egui::Label::new(RichText::new(&name).strong())
                                                .selectable(false),
                                        );
                                    });
                                },
                            );
                            if head.response.hovered() {
                                ui.painter().set(
                                    highlight,
                                    egui::epaint::RectShape::filled(
                                        head.response.rect.expand(theme::ROW_GAP),
                                        theme::CONTROL_RADIUS,
                                        ui.visuals().widgets.hovered.weak_bg_fill,
                                    ),
                                );
                            }
                            let head = head
                                .response
                                .on_hover_text(state)
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            head.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, true, &name)
                            });
                            if head.clicked() {
                                *open = !*open;
                            }
                            reveal(ui, ("server_card", i), *open, |ui| {
                                ui.label(t.server_name);
                                ui.add(
                                    input(&mut server.name)
                                        .hint_text(t.server_name_hint)
                                        .desired_width(f32::INFINITY),
                                );
                                ui.label(t.server_url);
                                ui.add(input(&mut server.url).desired_width(f32::INFINITY));
                                ui.label(t.topics_hint);
                                ui.add(
                                    input(topics)
                                        .hint_text("alerts, backups")
                                        .desired_width(f32::INFINITY),
                                );
                                ui.label(t.username);
                                ui.add(
                                    input(&mut server.username)
                                        .hint_text(t.username_hint)
                                        .desired_width(f32::INFINITY),
                                );
                                ui.label(t.secret);
                                ui.add(
                                    input(secret)
                                        .password(true)
                                        .hint_text(if has_secret { t.secret_saved } else { "" })
                                        .desired_width(f32::INFINITY),
                                );
                                if let Some((false, Some(err))) = self.status.get(i) {
                                    ui.label(RichText::new(err).color(theme::BAD).small());
                                }
                                ui.horizontal(|ui| {
                                    if ui.button(t.remove).clicked() {
                                        remove = Some(i);
                                    }
                                    if has_secret && ui.button(t.forget_secret).clicked() {
                                        forget = Some(i);
                                    }
                                });
                            });
                        });
                    }
                    if let Some(i) = forget {
                        match secret::delete(&d.cfg.servers[i].url) {
                            Ok(()) => d.has_secret[i] = false,
                            Err(e) => self.notice = Some(format!("{}: {e}", t.secret_failed)),
                        }
                    }
                    if let Some(i) = remove {
                        // The stored secret stays until the user removes it; servers may come back.
                        d.cfg.servers.remove(i);
                        d.topics.remove(i);
                        d.secrets.remove(i);
                        d.has_secret.remove(i);
                        self.server_open.remove(i);
                    }
                    if ui.button(t.add_server).clicked() {
                        d.cfg.servers.push(Server::default());
                        d.topics.push(String::new());
                        d.secrets.push(String::new());
                        d.has_secret.push(false);
                        self.server_open.push(true);
                    }
                }
                SettingsTab::Notifications => {
                    let d = &mut self.draft;
                    section(ui, dark, t.sec_rules, |ui| {
                        let n = &mut d.cfg.notify;
                        ui.checkbox(&mut n.dnd, t.dnd);
                        ui.checkbox(&mut n.urgent_bypass, t.urgent_bypass)
                            .on_hover_text(t.urgent_bypass_hint);
                        settings_grid("rules").show(ui, |ui| {
                            ui.label(t.min_priority);
                            let name =
                                |p: u8| format!("{p} ({})", t.priorities[usize::from(p - 1)]);
                            egui::ComboBox::from_id_salt("min_priority")
                                .selected_text(name(n.min_priority))
                                .show_ui(ui, |ui| {
                                    for p in 1..=5 {
                                        ui.selectable_value(&mut n.min_priority, p, name(p));
                                    }
                                });
                            ui.end_row();
                            let mut on = n.quiet_hours.is_some();
                            ui.checkbox(&mut on, t.quiet_hours);
                            if on {
                                let (mut a, mut b) = n.quiet_hours.unwrap_or((22 * 60, 7 * 60));
                                ui.horizontal(|ui| {
                                    ui.label(t.from);
                                    time_edit(ui, &mut a);
                                    ui.label(t.to);
                                    time_edit(ui, &mut b);
                                });
                                n.quiet_hours = Some((a, b));
                            } else {
                                n.quiet_hours = None;
                                ui.label("");
                            }
                            ui.end_row();
                        });
                    });
                    section(ui, dark, t.sounds, |ui| {
                        let windows = cfg!(windows);
                        let label = |s: &str| {
                            match s {
                                sound::DEFAULT => t.sound_default,
                                sound::SILENT => t.sound_silent,
                                other => other,
                            }
                            .to_string()
                        };
                        settings_grid("sounds").show(ui, |ui| {
                            for p in (1u8..=5).rev() {
                                let i = usize::from(p - 1);
                                let n = &mut d.cfg.notify;
                                let raw = n.sounds.get(i).cloned().unwrap_or_default();
                                let custom = sound::custom_path(&raw).map(str::to_string);
                                let mut chosen = sound::sound_for(&n.sounds, p, windows);
                                if custom.is_some() {
                                    chosen = raw.trim().to_string(); // keep it even if unusable
                                }
                                ui.label(t.priorities[i]);
                                let mut pick = None;
                                egui::ComboBox::from_id_salt(("sound", p))
                                    .width(theme::SOUND_COMBO_WIDTH)
                                    .selected_text(if custom.is_some() {
                                        t.sound_custom.to_string()
                                    } else {
                                        label(&chosen)
                                    })
                                    .show_ui(ui, |ui| {
                                        for &o in sound::options(windows) {
                                            if ui
                                                .selectable_label(
                                                    custom.is_none() && chosen == o,
                                                    label(o),
                                                )
                                                .clicked()
                                            {
                                                pick = Some(o.to_string());
                                            }
                                        }
                                        if ui
                                            .selectable_label(custom.is_some(), t.sound_custom)
                                            .clicked()
                                            && custom.is_none()
                                        {
                                            pick = Some(sound::FILE_PREFIX.to_string());
                                        }
                                    });
                                if icon_button(ui, icon::PLAY, t.sound_test).clicked() {
                                    let _ = self.worker.send(UiCommand::TestSound {
                                        priority: p,
                                        sound: chosen.clone(),
                                    });
                                }
                                ui.end_row();
                                if let Some(path) = &custom {
                                    ui.label("");
                                    let mut text = path.clone();
                                    let bad = !sound::file_usable(path);
                                    let mut edit = input(&mut text).hint_text(t.sound_file_hint);
                                    if bad && !path.is_empty() {
                                        edit = edit.text_color(theme::BAD);
                                    }
                                    let resp = ui.add_sized(
                                        [theme::SOUND_PATH_WIDTH, theme::CONTROL_HEIGHT],
                                        edit,
                                    );
                                    if bad && !path.is_empty() {
                                        resp.on_hover_text(t.sound_file_bad);
                                    }
                                    if text != *path {
                                        pick = Some(format!("{}{text}", sound::FILE_PREFIX));
                                    }
                                    ui.end_row();
                                }
                                if let Some(v) = pick {
                                    n.sounds.resize(5, String::new());
                                    n.sounds[i] = v.clone();
                                    chosen = v;
                                }
                            }
                        });
                        ui.label(
                            RichText::new(t.sound_file_note)
                                .size(theme::META_SIZE)
                                .color(theme::muted(dark)),
                        );
                    });
                }
                SettingsTab::Appearance => {
                    let d = &mut self.draft;
                    let mut reset_size = false;
                    let mut restart = false;
                    section(ui, dark, t.sec_window, |ui| {
                        settings_grid("window").show(ui, |ui| {
                            ui.label(t.window_style).on_hover_text(t.window_style_hint);
                            let mut mode = d.cfg.mode();
                            let name = |m| match m {
                                WindowMode::Normal => t.style_normal,
                                WindowMode::Popup => t.style_popup,
                                WindowMode::Docked => t.style_docked,
                            };
                            egui::ComboBox::from_id_salt("window_style")
                                .selected_text(name(mode))
                                .show_ui(ui, |ui| {
                                    for m in
                                        [WindowMode::Normal, WindowMode::Popup, WindowMode::Docked]
                                    {
                                        ui.selectable_value(&mut mode, m, name(m));
                                    }
                                });
                            if mode != d.cfg.mode() {
                                d.cfg.set_mode(mode);
                            }
                            ui.end_row();
                            if d.cfg.mode() != self.mode {
                                ui.label("");
                                restart |= restart_hint(ui, t, dark);
                                ui.end_row();
                            }
                            ui.label("");
                            ui.checkbox(&mut d.cfg.resize_handle, t.resize_handle)
                                .on_hover_text(t.resize_handle_hint);
                            ui.end_row();
                            ui.label("");
                            if ui.button(t.reset_size).clicked() {
                                reset_size = true;
                            }
                            ui.end_row();
                        });
                    });
                    ui.horizontal(|ui| {
                        section_heading(ui, t.priority_colors);
                        if !d.cfg.priority_colors.is_empty()
                            && icon_button(ui, icon::RESTORE, t.default_colors).clicked()
                        {
                            d.cfg.priority_colors.clear();
                        }
                    });
                    indented(ui, |ui| {
                        // One row per priority: on/off, then a swatch with presets and a picker.
                        settings_grid("priority_colors").show(ui, |ui| {
                            for p in (1u8..=5).rev() {
                                let i = usize::from(p - 1);
                                let current = theme::priority_color(p, &d.cfg.priority_colors);
                                let mut on = current.is_some();
                                let mut c = current.unwrap_or(theme::PRIORITY_COLORS[i]);
                                let mut changed = ui.checkbox(&mut on, t.priorities[i]).changed();
                                if on {
                                    changed |= color_swatch(ui, &mut c);
                                }
                                ui.end_row();
                                if changed {
                                    d.cfg.priority_colors.resize(5, String::new());
                                    d.cfg.priority_colors[i] = if on {
                                        ntfy_desktop_native::config::to_hex([c.r(), c.g(), c.b()])
                                    } else {
                                        "off".into()
                                    };
                                }
                            }
                        });
                    });
                    ui.add_space(theme::GAP * 2.0);
                    section(ui, dark, t.sec_images, |ui| {
                        ui.checkbox(&mut d.cfg.auto_images, t.auto_images)
                            .on_hover_text(t.auto_images_hint);
                        ui.checkbox(&mut d.cfg.show_server, t.show_server);
                        settings_grid("history").show(ui, |ui| {
                            ui.label(t.history_limit)
                                .on_hover_text(t.history_limit_hint);
                            egui::ComboBox::from_id_salt("history_limit")
                                .selected_text(d.cfg.history_limit.to_string())
                                .show_ui(ui, |ui| {
                                    for n in cache::LIMITS {
                                        ui.selectable_value(
                                            &mut d.cfg.history_limit,
                                            n,
                                            n.to_string(),
                                        );
                                    }
                                });
                            ui.end_row();
                        });
                    });
                    if reset_size {
                        self.reset_size(ui.ctx());
                    }
                    if restart {
                        self.restart(ui.ctx());
                    }
                }
                SettingsTab::General => {
                    let d = &mut self.draft;
                    let mut restart = false;
                    section(ui, dark, t.sec_language, |ui| {
                        settings_grid("language").show(ui, |ui| {
                            ui.label(t.language);
                            egui::ComboBox::from_id_salt("language")
                                .selected_text(match d.cfg.language.as_str() {
                                    "en" => "English",
                                    "de" => "Deutsch",
                                    _ => "Auto",
                                })
                                .show_ui(ui, |ui| {
                                    for (v, label) in
                                        [("auto", "Auto"), ("en", "English"), ("de", "Deutsch")]
                                    {
                                        ui.selectable_value(
                                            &mut d.cfg.language,
                                            v.to_string(),
                                            label,
                                        );
                                    }
                                });
                            ui.end_row();
                            ui.label(t.app_name);
                            ui.add(
                                input(&mut d.cfg.app_name).desired_width(theme::SOUND_PATH_WIDTH),
                            );
                            ui.end_row();
                            if d.cfg.app_name != self.app_name {
                                ui.label("");
                                restart |= restart_hint(ui, t, dark);
                                ui.end_row();
                            }
                        });
                    });
                    section(ui, dark, t.sec_startup, |ui| {
                        ui.checkbox(&mut d.cfg.autostart, t.autostart);
                    });
                    section(ui, dark, t.sec_updates, |ui| {
                        ui.checkbox(&mut d.cfg.update_check, t.update_check)
                            .on_hover_text(t.update_check_hint);
                    });
                    if restart {
                        self.restart(ui.ctx());
                    }
                }
            });
    }

    /// (server index, topic, label) for every configured topic; the label names the host
    /// only when several servers are configured.
    fn publish_targets(&self) -> Vec<(usize, String, String)> {
        let several = self
            .cfg
            .servers
            .iter()
            .filter(|s| !s.topics.is_empty())
            .count()
            > 1;
        let mut out = Vec::new();
        for (i, s) in self.cfg.servers.iter().enumerate() {
            let host = s.display_name();
            for t in s.topics.iter().filter(|t| !t.is_empty()) {
                let name = self.cfg.display_topic(t);
                let label = if several {
                    format!("{name} @ {host}")
                } else {
                    name.to_string()
                };
                out.push((i, t.clone(), label));
            }
        }
        out
    }

    fn publish_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let targets = self.publish_targets();
        let sel = self.pub_target.min(targets.len() - 1);
        let mut send = false;
        ui.add_space(theme::GAP / 2.0);
        if let Some(e) = &self.pub_error {
            ui.label(
                RichText::new(format!("{}: {e}", t.send_failed))
                    .small()
                    .color(theme::BAD),
            );
        }
        let open = self.pub_more;
        reveal(ui, "publish_more", open, |ui| {
            let o = &mut self.pub_opts;
            ui.horizontal(|ui| {
                ui.add(
                    input(&mut o.title)
                        .hint_text(t.title_hint)
                        .desired_width(ui.available_width() - theme::PUBLISH_PRIORITY_WIDTH),
                );
                egui::ComboBox::from_id_salt("publish_priority")
                    .width(theme::PUBLISH_PRIORITY_WIDTH - 2.0 * theme::GAP)
                    .selected_text(format!(
                        "{} ({})",
                        o.priority,
                        t.priorities[usize::from(o.priority - 1)]
                    ))
                    .show_ui(ui, |ui| {
                        for p in 1..=5u8 {
                            let name = format!("{p} ({})", t.priorities[usize::from(p - 1)]);
                            ui.selectable_value(&mut o.priority, p, name);
                        }
                    })
                    .response
                    .on_hover_text(t.priority);
            });
            ui.horizontal(|ui| {
                ui.add(
                    input(&mut o.tags)
                        .hint_text(t.tags_hint)
                        .desired_width(ui.available_width() - theme::PUBLISH_MARKDOWN_WIDTH),
                );
                ui.checkbox(&mut o.markdown, t.markdown);
            });
            // Multiline above the bar: Enter is a newline, Ctrl+Enter sends. The key is consumed
            // first, or the text field would insert a newline for it as well.
            let id = ui.make_persistent_id("publish_text");
            if ui.memory(|m| m.has_focus(id))
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter))
            {
                send = true;
            }
            egui::ScrollArea::vertical()
                .max_height(theme::PUBLISH_TEXT_MAX_HEIGHT)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.pub_text)
                            .id(id)
                            .margin(theme::INPUT_MARGIN)
                            .desired_rows(3)
                            .hint_text(t.message_hint_multiline)
                            .desired_width(f32::INFINITY),
                    );
                });
        });
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("publish_topic")
                .width(theme::PUBLISH_TOPIC_WIDTH)
                .selected_text(&targets[sel].2)
                .show_ui(ui, |ui| {
                    for (i, (_, _, label)) in targets.iter().enumerate() {
                        ui.selectable_value(&mut self.pub_target, i, label);
                    }
                });
            // Right to left, so send and toggle sit at the right edge whether or not the text
            // field fills the middle (it moves above the bar while the options are open).
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                send |= ui
                    .add_enabled(
                        !self.pub_sending,
                        egui::Button::new(format!("{} {}", icon::SEND, t.send)),
                    )
                    .clicked();
                let (glyph, hint) = if self.pub_more {
                    (icon::CHEVRON_DOWN, t.hide_options)
                } else {
                    (icon::TUNE, t.more_options)
                };
                if icon_button(ui, glyph, hint).clicked() {
                    self.pub_more = !self.pub_more;
                }
                if !self.pub_more {
                    let edit = ui.add(
                        input(&mut self.pub_text)
                            .hint_text(t.message_hint)
                            .desired_width(f32::INFINITY),
                    );
                    if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        send = true;
                        edit.request_focus();
                    }
                }
            });
        });
        ui.add_space(theme::GAP / 2.0);
        if send && !self.pub_sending && !self.pub_text.trim().is_empty() {
            let (server, topic, _) = targets[sel].clone();
            self.pub_sending = true;
            self.pub_error = None;
            let _ = self.worker.send(UiCommand::Publish {
                server,
                topic,
                message: self.pub_text.clone(),
                opts: self.pub_opts.clone(),
            }); // worker gone only on shutdown
        }
    }

    /// Save button and notice, pinned below the settings so every sub-tab shows them.
    /// Stores the draft (secrets, config file, autostart) and applies it; true if all of it worked.
    fn save(&mut self) -> bool {
        let t = self.t;
        let cfg = self.draft.to_config();
        // Store secrets first: the worker reads them when it restarts on apply.
        let mut errors = Vec::new();
        for (server, secret) in cfg.servers.iter().zip(&self.draft.secrets) {
            if !secret.is_empty()
                && let Err(e) = secret::store(&server.url, secret)
            {
                errors.push(e);
            }
        }
        // Also on unchanged settings: repairs the entry if the exe was moved.
        let autostart = autostart::set(cfg.autostart);
        self.apply_config(cfg);
        if let Err(e) = autostart {
            self.notice = Some(format!("{}: {e}", t.autostart_failed));
        } else if errors.is_empty() {
            self.notice = Some(t.saved.to_string());
        } else {
            self.notice = Some(format!("{}: {}", t.secret_failed, errors.join("; ")));
        }
        self.notice.as_deref() == Some(t.saved)
    }

    /// Saves, starts a new instance of this exe (visible, flagged `--restarted`) and quits.
    /// The new one waits for the single-instance port, which this process frees when it exits.
    fn restart(&mut self, ctx: &egui::Context) {
        let t = self.t;
        if !self.save() {
            return; // the notice says what failed; never restart on unsaved settings
        }
        let started = std::env::current_exe().and_then(|exe| {
            std::process::Command::new(exe)
                .args(restart::args(std::env::args().skip(1)))
                .spawn()
        });
        match started {
            Ok(_) => {
                self.save_geometry();
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.notice = Some(format!("{}: {e}", t.restart_failed)),
        }
    }

    fn save_bar(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        ui.add_space(theme::GAP / 2.0);
        // One line, never wrapped: the link is the app name (not the configurable one).
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.hyperlink_to(
                "ntfy-desktop-native",
                "https://github.com/JamDevLab/ntfy-desktop-native",
            );
            ui.label(
                RichText::new(format!(
                    " {} · © 2026 JamDevLab · AGPL-3.0-or-later",
                    env!("CARGO_PKG_VERSION")
                ))
                .color(theme::muted(ui.visuals().dark_mode)),
            );
        });
        ui.add_space(theme::GAP / 2.0);
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new(t.save).strong().color(theme::ON_ACCENT))
                        .fill(theme::ACCENT)
                        .min_size(egui::vec2(120.0, 32.0)),
                )
                .clicked()
            {
                self.save();
            }
            if let Some(n) = &self.notice {
                ui.label(RichText::new(n).color(theme::muted(ui.visuals().dark_mode)));
            }
        });
        ui.add_space(theme::GAP / 2.0);
    }
}

/// Dev tool for README screenshots and checks without a screen grabber:
/// `NTFY_SCREENSHOT=out.ppm cargo run` saves the window after 3 s and exits.
#[cfg(debug_assertions)]
fn debug_screenshot(ctx: &egui::Context) {
    let Ok(path) = std::env::var("NTFY_SCREENSHOT") else {
        return;
    };
    if std::env::var("NTFY_THEME").as_deref() == Ok("light") {
        ctx.set_theme(egui::ThemePreference::Light);
    }
    if ctx.input(|i| i.time) < 3.0 {
        ctx.request_repaint();
        return;
    }
    ctx.request_screenshot(move |img| {
        let mut out = format!("P6 {} {} 255\n", img.width(), img.height()).into_bytes();
        out.extend(img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b()]));
        if let Err(e) = std::fs::write(&path, out) {
            eprintln!("screenshot {path}: {e}");
        }
        std::process::exit(0);
    });
}

/// "Takes effect after restart" hint with a restart button; true if the button was clicked.
fn restart_hint(ui: &mut egui::Ui, t: &Strings, dark: bool) -> bool {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t.restart_needed)
                .small()
                .color(theme::muted(dark)),
        );
        ui.button(t.restart_now).clicked()
    })
    .inner
}

/// Screen area without the taskbar, in points; None where the OS is not asked (Linux).
#[cfg(windows)]
fn os_work_area(ppp: f32) -> Option<popup::Rect> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `r` is a valid RECT, which is what SPI_GETWORKAREA writes.
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0) };
    (ok != 0).then(|| popup::Rect {
        x: r.left as f32 / ppp,
        y: r.top as f32 / ppp,
        w: (r.right - r.left) as f32 / ppp,
        h: (r.bottom - r.top) as f32 / ppp,
    })
}

#[cfg(not(windows))]
fn os_work_area(_ppp: f32) -> Option<popup::Rect> {
    None
}

/// Status dot color and hover text of one server card, same rules as `App::status_summary`.
fn server_state(
    t: &Strings,
    server: &Server,
    status: Option<&(bool, Option<String>)>,
) -> (egui::Color32, String) {
    match status {
        _ if server.stream_url(None).is_none() => (theme::WARN, t.idle.to_string()),
        Some((false, Some(e))) => (theme::BAD, format!("{}: {e}", t.offline)),
        Some((true, _)) => (theme::OK, t.connected_one.to_string()),
        _ => (theme::WARN, t.connecting.to_string()),
    }
}

/// Hour and minute pickers for minutes since midnight.
fn time_edit(ui: &mut egui::Ui, minutes: &mut u16) {
    let (mut h, mut m) = (*minutes / 60, *minutes % 60);
    ui.add(
        egui::DragValue::new(&mut h)
            .range(0..=23)
            .custom_formatter(|v, _| format!("{v:02}")),
    );
    ui.label(":");
    ui.add(
        egui::DragValue::new(&mut m)
            .range(0..=59)
            .speed(0.5)
            .custom_formatter(|v, _| format!("{v:02}")),
    );
    *minutes = h * 60 + m;
}

/// Gear that opens the settings. A red badge at its top right marks a server problem; the hover
/// text and the accessible label give the status in words, so color is not the only signal.
/// A topic chip with the unread number (accent colored) after the label, if there is any.
fn chip_button<'a>(selected: bool, label: RichText, unread: usize) -> egui::Button<'a> {
    if unread == 0 {
        return egui::Button::selectable(selected, (label, egui::Atom::grow()));
    }
    let badge = RichText::new(ntfy_desktop_native::unread::badge(unread))
        .size(theme::CHIP_SIZE)
        .color(theme::ACCENT)
        .strong();
    egui::Button::selectable(selected, (label, egui::Atom::grow(), badge))
}

fn gear_button(ui: &mut egui::Ui, t: &Strings, problem: bool, status: &str) -> bool {
    let resp = icon_button(ui, icon::COG, &format!("{}\n{status}", t.settings));
    if problem {
        let center =
            resp.rect.right_top() + egui::vec2(-theme::STATUS_DOT / 2.0, theme::STATUS_DOT / 2.0);
        let painter = ui.painter();
        painter.circle_filled(center, theme::STATUS_DOT / 2.0, theme::BAD);
        painter.circle_stroke(
            center,
            theme::STATUS_DOT / 2.0,
            egui::Stroke::new(1.0, ui.visuals().panel_fill),
        );
    }
    resp.clicked()
}

/// Shows `add` while `open`, growing and shrinking its height over `ANIM_PANEL` with the content
/// clipped (not squeezed), so the rows below slide instead of jumping. Closed costs nothing and
/// repaints stop with the animation. The full height is measured while open and kept in memory.
fn reveal(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    open: bool,
    add: impl FnOnce(&mut egui::Ui),
) {
    let id = ui.make_persistent_id(salt);
    let t = ui.ctx().animate_bool_with_time(id, open, theme::ANIM_PANEL);
    if t <= 0.0 {
        return;
    }
    if t >= 1.0 {
        let height = ui.scope(add).response.rect.height();
        ui.data_mut(|d| d.insert_temp(id, height));
        return;
    }
    let Some(full) = ui.data(|d| d.get_temp::<f32>(id)) else {
        // Never measured: lay it out once unseen so the first frame does not jump.
        let rect = ui.available_rect_before_wrap();
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).invisible());
        add(&mut child);
        ui.data_mut(|d| d.insert_temp(id, child.min_rect().height()));
        ui.ctx().request_repaint();
        return;
    };
    // Panels learn their height from the previous pass, so redo this one or the rows below
    // would trail the animation by a frame.
    if ui.ctx().current_pass_index() == 0 {
        ui.ctx().request_discard("panel height animates");
    }
    let width = ui.available_width();
    let height = full * egui::emath::easing::quadratic_in_out(t);
    // The gap to the next row grows with the panel, or it would pop in at the first frame.
    let gap = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = gap * t;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.spacing_mut().item_spacing.y = gap;
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_size(rect.min, egui::vec2(width, full))),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    add(&mut child);
}

/// Runs `add` (a chip) and paints a hover background behind it that fades with `ANIM_HOVER`;
/// the widget itself must have no hover fill of its own (see the visuals set by the caller).
fn hover_fade(
    ui: &mut egui::Ui,
    fill: egui::Color32,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let slot = ui.painter().add(egui::Shape::Noop);
    let resp = add(ui);
    let t =
        ui.ctx()
            .animate_bool_with_time(resp.id.with("hover"), resp.hovered(), theme::ANIM_HOVER);
    ui.painter().set(
        slot,
        egui::epaint::RectShape::filled(
            resp.rect,
            egui::CornerRadius::same(theme::CONTROL_RADIUS),
            fill.gamma_multiply(t),
        ),
    );
    resp
}

/// Frameless icon-only button: tooltip for sighted users, the same text as accessible label.
/// Hover fades in a soft background and the accent color; keyboard focus draws an outline.
fn icon_button(ui: &mut egui::Ui, glyph: &str, label: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        egui::Vec2::splat(theme::CONTROL_HEIGHT),
        egui::Sense::click(),
    );
    let resp = resp.on_hover_text(label);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let hover = ui.ctx().animate_bool_with_time(
            resp.id.with("hover"),
            resp.hovered(),
            theme::ANIM_HOVER,
        );
        let v = ui.visuals();
        let radius = egui::CornerRadius::same(theme::CONTROL_RADIUS);
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            radius,
            theme::hover_fill(v.dark_mode).gamma_multiply(hover),
        );
        if resp.has_focus() {
            painter.rect_stroke(rect, radius, v.selection.stroke, egui::StrokeKind::Inside);
        }
        let color = v
            .widgets
            .noninteractive
            .fg_stroke
            .color
            .lerp_to_gamma(v.hyperlink_color, hover);
        // Centered by the glyph's ink, not its line box: icon fonts sit off-center in the latter.
        let galley = painter.layout_no_wrap(
            glyph.into(),
            egui::FontId::proportional(theme::ICON_SIZE),
            color,
        );
        let ink_center = galley.rows.first().and_then(|r| {
            let g = r.glyphs.first()?;
            Some(r.pos + g.pos.to_vec2() + g.uv_rect.offset + g.uv_rect.size / 2.0)
        });
        let origin = rect.center()
            - ink_center
                .unwrap_or(galley.size().to_pos2() / 2.0)
                .to_vec2();
        painter.galley(origin, galley, color);
    }
    resp
}

/// Color field: a rounded swatch; clicking opens preset colors and a full picker below them.
/// Returns true when the color changed.
fn color_swatch(ui: &mut egui::Ui, color: &mut egui::Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(theme::SWATCH_SIZE, egui::Sense::click());
    let radius = egui::CornerRadius::same(theme::CONTROL_RADIUS);
    let stroke = if resp.hovered() {
        ui.visuals().widgets.hovered.fg_stroke
    } else {
        ui.visuals().widgets.inactive.bg_stroke
    };
    ui.painter()
        .rect(rect, radius, *color, stroke, egui::StrokeKind::Inside);
    let mut changed = false;
    egui::Popup::from_toggle_button_response(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(theme::PICKER_WIDTH);
                for preset in theme::COLOR_PRESETS {
                    let (r, swatch) = ui.allocate_exact_size(
                        egui::Vec2::splat(theme::PRESET_SIZE),
                        egui::Sense::click(),
                    );
                    let selected = preset == *color;
                    let s = if selected || swatch.hovered() {
                        egui::Stroke::new(2.0, ui.visuals().strong_text_color())
                    } else {
                        egui::Stroke::NONE
                    };
                    ui.painter()
                        .rect(r, radius, preset, s, egui::StrokeKind::Inside);
                    if swatch.clicked() {
                        *color = preset;
                        changed = true;
                    }
                }
            });
            ui.separator();
            changed |= egui::widgets::color_picker::color_picker_color32(
                ui,
                color,
                egui::widgets::color_picker::Alpha::Opaque,
            );
        });
    changed
}

/// Single-line text field at the shared control height.
fn input(text: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .margin(theme::INPUT_MARGIN)
        .min_size(egui::vec2(0.0, theme::CONTROL_HEIGHT))
        .align(egui::Align2::LEFT_CENTER)
}

/// A small heading and a card below it: one group of settings.
/// Settings group: a heading and its controls indented below it, no frame.
fn section(ui: &mut egui::Ui, _dark: bool, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    section_heading(ui, title);
    indented(ui, add);
    ui.add_space(theme::GAP * 2.0);
}

fn indented(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: theme::SECTION_INDENT,
            ..Default::default()
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn section_heading(ui: &mut egui::Ui, title: &str) {
    ui.label(
        RichText::new(title)
            .size(theme::SECTION_TITLE_SIZE)
            .strong(),
    );
}

/// Two-column grid for label and control, so the controls of a card line up.
fn settings_grid(id: &'static str) -> egui::Grid {
    egui::Grid::new(id).spacing(egui::vec2(theme::GAP * 2.0, theme::ROW_GAP))
}

/// A framed card; `stripe` paints a thin accent bar on its left edge and tints the background
/// by the given share of its color (0 for none).
fn card(
    ui: &mut egui::Ui,
    dark: bool,
    stripe: Option<(egui::Color32, f32)>,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let fill = theme::card_fill(dark);
    let fill = stripe.map_or(fill, |(c, share)| fill.lerp_to_gamma(c, share));
    // The click sense is registered before the content, so buttons inside still win;
    // it lets the caller attach a context menu to the whole card.
    let frame = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
        egui::Frame::new()
            .fill(fill)
            .corner_radius(theme::CARD_RADIUS)
            .inner_margin(theme::CARD_PAD)
            .stroke(theme::card_stroke(dark))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            })
    });
    if let Some((color, _)) = stripe {
        // Inset by the corner radius so the bar sits on the straight part of the edge.
        let r = frame.inner.response.rect;
        let inset = f32::from(theme::CARD_RADIUS);
        let bar = egui::Rect::from_min_max(
            egui::pos2(r.left(), r.top() + inset),
            egui::pos2(r.left() + theme::STRIPE_WIDTH, r.bottom() - inset),
        );
        ui.painter()
            .rect_filled(bar, theme::STRIPE_WIDTH / 2.0, color);
    }
    frame.response
}

/// Returns what the worker should do if the user clicked an `http` action or "show image".
fn message_card(
    ui: &mut egui::Ui,
    entry: &Entry,
    cfg: &Config,
    previews: &HashMap<String, Preview>,
    t: &Strings,
    dark: bool,
    delete: &mut bool,
) -> Option<UiCommand> {
    let msg = &entry.msg;
    let mut fire = None;
    let (emojis, plain_tags) = split_tags(&msg.tags);
    let muted = theme::muted(dark);
    let label = cfg.topic_labels.get(&msg.topic).map(String::as_str);
    let marker = theme::priority_color(msg.priority, &cfg.priority_colors);
    let tint = if msg.priority == 5 {
        theme::URGENT_TINT
    } else {
        0.0
    };
    let response = card(ui, dark, marker.map(|c| (c, tint)), |ui| {
        ui.spacing_mut().item_spacing.y = theme::ROW_GAP;
        // Rows are as tall as their text, not the 28 px of a control.
        ui.spacing_mut().interact_size.y = 0.0;
        let title = msg.title.as_deref().unwrap_or(&msg.topic);
        let head = if emojis.is_empty() {
            title.to_string()
        } else {
            format!("{emojis} {title}")
        };
        let time = egui::WidgetText::from(
            RichText::new(format_time(msg.time))
                .size(theme::META_SIZE)
                .color(muted),
        )
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Body,
        );
        // Reserve the time's width first, so a long title wraps instead of widening the card.
        let title_width = ui.available_width() - time.size().x - ui.spacing().item_spacing.x;
        ui.horizontal_top(|ui| {
            ui.allocate_ui(egui::vec2(title_width, 0.0), |ui| {
                ui.add(
                    egui::Label::new(RichText::new(head).strong().size(theme::TITLE_SIZE)).wrap(),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.label(time);
            });
        });
        if let Some(text) = &msg.message {
            if msg.content_type.as_deref() == Some("text/markdown") {
                markdown_ui(ui, text);
            } else {
                plain_ui(ui, text);
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new({
                    let topic = label.map_or_else(|| format!("#{}", msg.topic), str::to_string);
                    match cfg.servers.iter().find(|s| s.url == entry.server) {
                        Some(s) if cfg.show_server => format!("{topic} · {}", s.display_name()),
                        _ => topic,
                    }
                })
                .size(theme::META_SIZE)
                .color(muted),
            );
            if let Some(color) = marker {
                // A tinted badge: any user color stays readable, the text keeps the text color.
                let label = t.priorities[usize::from(msg.priority.clamp(1, 5) - 1)];
                egui::Frame::new()
                    .fill(theme::card_fill(dark).lerp_to_gamma(color, theme::BADGE_TINT))
                    .corner_radius(theme::CONTROL_RADIUS)
                    .inner_margin(egui::Margin::symmetric(4, 0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(label).size(theme::META_SIZE).strong());
                    });
            }
            for tag in plain_tags {
                ui.label(RichText::new(tag).size(theme::META_SIZE).color(muted));
            }
        });
        if let Some(url) = msg.click.as_deref().filter(|u| is_safe_link(u)) {
            ui.hyperlink_to(format!("{} {url}", icon::OPEN_IN_NEW), url)
                .on_hover_text(url);
        }
        if let Some(a) = &msg.attachment {
            ui.horizontal_wrapped(|ui| {
                let label = match a.size {
                    Some(size) => format!(
                        "{} {} · {} KB",
                        icon::PAPERCLIP,
                        a.name,
                        size.div_ceil(1024)
                    ),
                    None => format!("{} {}", icon::PAPERCLIP, a.name),
                };
                if is_safe_link(&a.url) {
                    ui.hyperlink_to(label, &a.url).on_hover_text(&a.url);
                } else {
                    ui.label(label);
                }
                if is_http_url(&a.url) && icon_button(ui, icon::DOWNLOAD, t.download).clicked() {
                    fire = Some(UiCommand::Download {
                        server: entry.server.clone(),
                        url: a.url.clone(),
                        name: a.name.clone(),
                    });
                }
                if a.is_previewable() && is_http_url(&a.url) {
                    match previews.get(&a.url) {
                        None => {
                            // Only cards in view load, so a long history does not fetch everything.
                            // The worker call goes out once: the map holds Loading/Failed afterwards.
                            let auto = cfg.auto_images && ui.is_rect_visible(ui.cursor());
                            if auto {
                                ui.ctx().request_repaint(); // `fire` keeps one command per frame
                            }
                            if ui.button(t.show_image).clicked() || auto {
                                fire = Some(UiCommand::FetchImage {
                                    server: entry.server.clone(),
                                    url: a.url.clone(),
                                });
                            }
                        }
                        Some(Preview::Loading) => {
                            ui.label(RichText::new(t.image_loading).color(muted));
                        }
                        Some(Preview::Failed(e)) => {
                            ui.label(
                                RichText::new(format!("{}: {e}", t.image_failed)).color(theme::BAD),
                            );
                        }
                        Some(Preview::Ready(_)) => {}
                    }
                }
            });
            if let Some(Preview::Ready(tex)) = previews.get(&a.url)
                && a.is_previewable()
                && is_http_url(&a.url)
            {
                ui.add(egui::Image::new(tex).max_width(ui.available_width()));
            }
        }
        let buttons = msg.buttons();
        if !buttons.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for a in buttons {
                    // The target shows on hover: a label like "Open" could hide a request to any host.
                    let target = match a.action.as_str() {
                        "copy" => a.value.as_deref().unwrap_or(""),
                        _ => a.url.as_deref().unwrap_or("").trim(),
                    };
                    let hover = if a.action == "http" {
                        a.request_line()
                    } else {
                        target.to_string()
                    };
                    if ui.button(&a.label).on_hover_text(hover).clicked() {
                        match a.action.as_str() {
                            "view" => ui.ctx().open_url(egui::OpenUrl::new_tab(target)),
                            "copy" => ui.ctx().copy_text(target.to_string()),
                            _ => fire = Some(UiCommand::Http(a.clone())),
                        }
                    }
                }
            });
        }
    });
    response.context_menu(|ui| {
        if ui.button(t.copy_text).clicked() {
            let body = msg.message.as_deref().unwrap_or("");
            let body = if msg.content_type.as_deref() == Some("text/markdown") {
                markdown::plain_text(body)
            } else {
                body.to_string()
            };
            let text = match msg.title.as_deref().filter(|t| !t.is_empty()) {
                Some(title) => format!("{title}\n{body}"),
                None => body,
            };
            ui.ctx().copy_text(text.trim().to_string());
            ui.close();
        }
        if let Some(url) = msg.click.as_deref().filter(|u| is_safe_link(u))
            && ui.button(t.copy_link).clicked()
        {
            ui.ctx().copy_text(url.trim().to_string());
            ui.close();
        }
        if ui
            .button(format!("{} {}", icon::DELETE, t.delete))
            .clicked()
        {
            *delete = true;
            ui.close();
        }
    });
    fire
}

/// Spans of one block as labels and links in a wrapping row, without gaps between them.
fn spans_ui(ui: &mut egui::Ui, spans: &[Span], heading: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for s in spans {
            let mut text = RichText::new(&s.text);
            if heading {
                text = text.heading().strong();
            }
            if s.bold {
                text = text.strong();
            }
            if s.italic {
                text = text.italics();
            }
            if s.code {
                text = text.code();
            }
            match &s.link {
                Some(url) => ui.hyperlink_to(text, url).on_hover_text(url),
                None => ui.label(text),
            };
        }
    });
}

/// Plain message text with clickable bare URLs; without URLs it is one ordinary label.
fn plain_ui(ui: &mut egui::Ui, text: &str) {
    if !text.contains("http") || markdown::linkify(text).iter().all(|s| s.link.is_none()) {
        ui.label(text);
        return;
    }
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for line in text.lines() {
            spans_ui(ui, &markdown::linkify(line), false);
        }
    });
}

fn markdown_ui(ui: &mut egui::Ui, src: &str) {
    ui.spacing_mut().item_spacing.y = 0.0; // lines of one message sit close together
    for block in markdown::parse(src) {
        match block {
            Block::Heading(spans) => spans_ui(ui, &spans, true),
            Block::Para(spans) => spans_ui(ui, &spans, false),
            Block::Item { marker, spans } => {
                ui.horizontal_top(|ui| {
                    ui.label(marker);
                    ui.vertical(|ui| spans_ui(ui, &spans, false));
                });
            }
        }
    }
}

fn format_time(unix: i64) -> String {
    use chrono::{Local, TimeZone};
    let Some(time) = Local.timestamp_opt(unix, 0).single() else {
        return String::new();
    };
    if time.date_naive() == Local::now().date_naive() {
        time.format("%H:%M").to_string()
    } else {
        time.format("%d.%m. %H:%M").to_string()
    }
}
