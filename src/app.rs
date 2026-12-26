//! The eframe app: message list, settings and glue between tray, worker and window.

mod messages;
mod publish;
mod settings;
mod widgets;
use crate::autostart;
use crate::i18n::{self, Strings};
use crate::icon;
use crate::paths;
use crate::secret;
use crate::theme;
use crate::tray::{Tray, TrayCmd};
use crate::worker::{UiCommand, WorkerEvent};
use eframe::egui::{self, RichText};
use ntfy_desktop_native::cache::{self, Cache, Entry};
use ntfy_desktop_native::config::{Config, PinOp, Server, WindowGeom, apply_pin_op, split_pinned};
use ntfy_desktop_native::config::{DEFAULT_WINDOW, WindowMode};
use ntfy_desktop_native::emoji::split_tags;
use ntfy_desktop_native::filter::NotifySettings;
use ntfy_desktop_native::markdown::{self, Block, Span};
use ntfy_desktop_native::ntfy::{PublishOpts, is_http_url, is_safe_link};
use ntfy_desktop_native::popup;
use ntfy_desktop_native::restart;
use ntfy_desktop_native::sound;
use ntfy_desktop_native::trayicon::{self, IconState};
use ntfy_desktop_native::unread::Unread;
use std::collections::{HashMap, HashSet, VecDeque};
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
    /// The text on its way; the field stays editable meanwhile.
    pub_sent: String,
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
    /// Clear in progress: start time and the ids of the messages being cleared; later ones stay.
    /// The cards slide out and fade, their height collapses, then the messages go.
    clearing: Option<(f64, HashSet<String>)>,
    download: Option<Download>,
    /// Newer release the worker found: version, release page. Shown until dismissed.
    update: Option<(String, String)>,
    /// Running from the installer: the notice offers "Install and restart".
    can_install: bool,
    /// The installer download runs; the error of the last try, if it failed.
    update_busy: bool,
    update_error: Option<String>,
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
            pub_sent: String::new(),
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
            can_install: paths::installed(),
            update_busy: false,
            update_error: None,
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

    /// Saves and applies the settings form, then starts it afresh from the result.
    fn apply_config(&mut self, cfg: Config) {
        self.activate(cfg);
        self.notice.get_or_insert_with(|| self.t.saved.to_string());
        self.draft = Draft::from(&self.cfg);
        // Same length as the draft's servers, or the settings tab indexes out of bounds.
        self.server_open.resize(self.cfg.servers.len(), true);
    }

    /// Changes notification settings from outside the form (tray, topic menu). The same change
    /// goes into the draft, so settings being edited survive it.
    fn apply_notify(&mut self, change: impl Fn(&mut NotifySettings)) {
        change(&mut self.draft.cfg.notify);
        let mut cfg = self.cfg.clone();
        change(&mut cfg.notify);
        self.activate(cfg);
    }

    /// Saves `cfg` and puts it to use; the notice is the error or empty.
    fn activate(&mut self, cfg: Config) {
        let saved = cfg.save(&self.cfg_path);
        self.notice = saved.err().map(|e| format!("{}: {e}", self.t.save_failed));
        self.t = i18n::strings(&cfg.language);
        self.tray.set_dnd(cfg.notify.dnd);
        self.tray.set_white(cfg.tray_white);
        self.status = vec![(false, None); cfg.servers.len()];
        let _ = self
            .worker
            .send(UiCommand::Apply(cfg.clone(), self.cache.seen())); // worker gone only on shutdown
        if cache::limit(cfg.history_limit) != self.cache.limit() {
            self.cache.set_limit(cfg.history_limit);
            self.messages.truncate(self.cache.limit());
            self.rewrite_cache();
        }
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
        let _ = self
            .worker
            .send(UiCommand::Apply(self.cfg.clone(), self.cache.seen())); // worker gone only on shutdown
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
                    let dnd = !self.cfg.notify.dnd;
                    self.apply_notify(|n| n.dnd = dnd);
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
                    // The server sends everything again when it no longer knows the last id.
                    let known = |e: &Entry| e.server == entry.server && e.msg.id == entry.msg.id;
                    if self.messages.iter().any(known) {
                        continue;
                    }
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
                    if connected && let Some(s) = self.cfg.servers.get(server) {
                        // The same 60 s for clock skew as in the worker.
                        let start = chrono::Utc::now().timestamp() - 60;
                        if let Err(e) = self.cache.connected(&s.url, start) {
                            eprintln!("message cache: {e}");
                        }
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
                #[cfg(windows)]
                WorkerEvent::UpdateStarted => {
                    self.save_geometry();
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                #[cfg(windows)]
                WorkerEvent::UpdateFailed(e) => {
                    self.update_busy = false;
                    self.update_error = Some(e);
                }
                WorkerEvent::Published(result) => {
                    self.pub_sending = false;
                    match result {
                        Ok(()) => {
                            if self.pub_text == self.pub_sent {
                                self.pub_text.clear(); // else a new text was typed meanwhile
                            }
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
                // Stacked above the save bar, without a line, so it reads as the page's last row.
                egui::Panel::bottom("about")
                    .show_separator_line(false)
                    .frame(egui::Frame::central_panel(ui.style()))
                    .show(ui, |ui| {
                        ui.set_opacity(fade);
                        Self::beside_grip(ui, grip, Self::about_line)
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
