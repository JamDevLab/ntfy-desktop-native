//! The eframe app: message list, settings and glue between tray, worker and window.

use crate::i18n::{self, Strings};
use crate::theme;
use crate::tray::{Status, Tray, TrayCmd};
use crate::worker::{UiCommand, WorkerEvent};
use eframe::egui::{self, RichText};
use ntfy_desktop_native::config::{Config, Server};
use ntfy_desktop_native::emoji::split_tags;
use ntfy_desktop_native::ntfy::{Message, is_safe_link};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use tokio::sync::mpsc::UnboundedSender;

/// Messages kept in memory; older ones drop out.
const MAX_MESSAGES: usize = 500;

#[derive(PartialEq)]
enum Tab {
    Messages,
    Settings,
}

/// Settings form state; topics are edited as one comma-separated line per server.
struct Draft {
    cfg: Config,
    topics: Vec<String>,
}

impl Draft {
    fn from(cfg: &Config) -> Self {
        Self {
            topics: cfg.servers.iter().map(|s| s.topics.join(", ")).collect(),
            cfg: cfg.clone(),
        }
    }

    fn to_config(&self) -> Config {
        let mut cfg = self.cfg.clone();
        for (server, line) in cfg.servers.iter_mut().zip(&self.topics) {
            server.url = server.url.trim().to_string();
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
    topic_filter: Option<String>,
    messages: VecDeque<Message>,
    /// Per server: connected, last error.
    status: Vec<(bool, Option<String>)>,
    unread: bool,
    worker: UnboundedSender<UiCommand>,
    events: Receiver<WorkerEvent>,
    tray: Tray,
    tray_rx: Receiver<TrayCmd>,
    quitting: bool,
    /// Frames left in which to force the window hidden (for `--minimized`).
    hide_frames: u8,
}

pub struct Parts {
    pub cfg: Config,
    pub cfg_path: PathBuf,
    pub notice: Option<String>,
    pub worker: UnboundedSender<UiCommand>,
    pub events: Receiver<WorkerEvent>,
    pub tray: Tray,
    pub tray_rx: Receiver<TrayCmd>,
    pub minimized: bool,
}

impl App {
    pub fn new(p: Parts) -> Self {
        Self {
            t: i18n::strings(&p.cfg.language),
            draft: Draft::from(&p.cfg),
            status: vec![(false, None); p.cfg.servers.len()],
            // No topics yet: open settings first.
            tab: if p.cfg.servers.iter().all(|s| s.topics.is_empty()) {
                Tab::Settings
            } else {
                Tab::Messages
            },
            cfg: p.cfg,
            cfg_path: p.cfg_path,
            notice: p.notice,
            topic_filter: None,
            messages: VecDeque::new(),
            unread: false,
            worker: p.worker,
            events: p.events,
            tray: p.tray,
            tray_rx: p.tray_rx,
            quitting: false,
            hide_frames: if p.minimized { 3 } else { 0 },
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
        let _ = self.worker.send(UiCommand::Apply(cfg.clone())); // worker gone only on shutdown
        self.draft = Draft::from(&cfg);
        self.cfg = cfg;
    }

    fn overall_status(&self) -> Status {
        let active: Vec<_> = self
            .cfg
            .servers
            .iter()
            .zip(&self.status)
            .filter(|(s, _)| s.stream_url(None).is_some())
            .collect();
        if active.is_empty() {
            Status::Idle
        } else if active.iter().all(|(_, (ok, _))| *ok) {
            Status::Connected
        } else {
            Status::Offline
        }
    }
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
                TrayCmd::Show => show_window(ctx),
                TrayCmd::ToggleDnd => {
                    let mut cfg = self.cfg.clone();
                    cfg.notify.dnd = !cfg.notify.dnd;
                    self.apply_config(cfg);
                    self.notice = None;
                }
                TrayCmd::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
        while let Ok(ev) = self.events.try_recv() {
            match ev {
                WorkerEvent::Message(msg) => {
                    self.messages.push_front(*msg);
                    self.messages.truncate(MAX_MESSAGES);
                    self.unread |= !focused;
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
                WorkerEvent::ShowWindow => show_window(ctx),
            }
        }
        if focused {
            self.unread = false;
        }
        self.tray.set_state(self.overall_status(), self.unread);

        // Close button hides to tray; only the tray menu quits.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        #[cfg(debug_assertions)]
        debug_screenshot(ui.ctx());
        let t = self.t;
        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(theme::GAP);
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.tab,
                    Tab::Messages,
                    RichText::new(t.messages).size(15.0),
                );
                ui.selectable_value(
                    &mut self.tab,
                    Tab::Settings,
                    RichText::new(t.settings).size(15.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (color, text) = match self.overall_status() {
                        Status::Connected => (theme::OK, t.connected),
                        Status::Offline => (theme::BAD, t.offline),
                        Status::Idle => (theme::muted(ui.visuals().dark_mode), t.idle),
                    };
                    // Status as text and color, never color alone.
                    ui.label(RichText::new(text).color(color));
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.0, color);
                });
            });
            ui.add_space(theme::GAP / 2.0);
        });
        egui::CentralPanel::default().show(ui, |ui| match self.tab {
            Tab::Messages => self.messages_ui(ui),
            Tab::Settings => self.settings_ui(ui),
        });
    }
}

fn show_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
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
        ui.horizontal_wrapped(|ui| {
            if topics.len() > 1 {
                ui.selectable_value(&mut self.topic_filter, None, t.all_topics);
                for topic in &topics {
                    ui.selectable_value(&mut self.topic_filter, Some(topic.to_string()), *topic);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.messages.is_empty() && ui.button(t.clear).clicked() {
                    self.messages.clear();
                }
            });
        });
        let dark = ui.visuals().dark_mode;
        let visible: Vec<&Message> = self
            .messages
            .iter()
            .filter(|m| self.topic_filter.as_ref().is_none_or(|f| *f == m.topic))
            .collect();
        if visible.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                let text = if topics.is_empty() {
                    t.empty_no_topics
                } else {
                    t.empty
                };
                ui.label(RichText::new(text).color(theme::muted(dark)));
            });
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for msg in visible {
                    message_card(ui, msg, t, dark);
                }
            });
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let t = self.t;
        let dark = ui.visuals().dark_mode;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                if let Some(n) = &self.notice {
                    ui.label(RichText::new(n).color(theme::muted(dark)));
                }
                ui.heading(t.servers);
                let mut remove = None;
                let d = &mut self.draft;
                for (i, (server, topics)) in d
                    .cfg
                    .servers
                    .iter_mut()
                    .zip(d.topics.iter_mut())
                    .enumerate()
                {
                    card(ui, dark, |ui| {
                        ui.label(t.server_url);
                        ui.add(
                            egui::TextEdit::singleline(&mut server.url)
                                .desired_width(f32::INFINITY),
                        );
                        ui.label(t.topics_hint);
                        ui.add(
                            egui::TextEdit::singleline(topics)
                                .hint_text("alerts, backups")
                                .desired_width(f32::INFINITY),
                        );
                        if let Some((false, Some(err))) = self.status.get(i) {
                            ui.label(RichText::new(err).color(theme::BAD).small());
                        }
                        if ui.button(t.remove).clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    d.cfg.servers.remove(i);
                    d.topics.remove(i);
                }
                if ui.button(t.add_server).clicked() {
                    d.cfg.servers.push(Server::default());
                    d.topics.push(String::new());
                }

                ui.add_space(theme::GAP);
                ui.heading(t.notifications);
                card(ui, dark, |ui| {
                    let n = &mut d.cfg.notify;
                    ui.checkbox(&mut n.dnd, t.dnd);
                    ui.horizontal(|ui| {
                        ui.label(t.min_priority);
                        let name = |p: u8| format!("{p} ({})", t.priorities[usize::from(p - 1)]);
                        egui::ComboBox::from_id_salt("min_priority")
                            .selected_text(name(n.min_priority))
                            .show_ui(ui, |ui| {
                                for p in 1..=5 {
                                    ui.selectable_value(&mut n.min_priority, p, name(p));
                                }
                            });
                    });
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
                    }
                });

                ui.add_space(theme::GAP);
                ui.horizontal(|ui| {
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
                                ui.selectable_value(&mut d.cfg.language, v.to_string(), label);
                            }
                        });
                });

                ui.add_space(theme::GAP);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(t.save).strong().color(egui::Color32::WHITE),
                        )
                        .fill(theme::ACCENT)
                        .min_size(egui::vec2(120.0, 32.0)),
                    )
                    .clicked()
                {
                    let cfg = self.draft.to_config();
                    self.apply_config(cfg);
                    self.tab = Tab::Messages;
                }
                ui.add_space(theme::GAP * 2.0);
                ui.label(
                    RichText::new(format!(
                        "ntfy-desktop-native {} · {} · © 2026 JamDevLab",
                        env!("CARGO_PKG_VERSION"),
                        t.about
                    ))
                    .small()
                    .color(theme::muted(dark)),
                );
                ui.hyperlink("https://github.com/JamDevLab/ntfy-desktop-native");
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

fn card(ui: &mut egui::Ui, dark: bool, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::card_fill(dark))
        .corner_radius(theme::RADIUS)
        .inner_margin(theme::CARD_PAD)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(theme::GAP / 2.0);
}

fn message_card(ui: &mut egui::Ui, msg: &Message, t: &Strings, dark: bool) {
    let (emojis, plain_tags) = split_tags(&msg.tags);
    card(ui, dark, |ui| {
        ui.horizontal(|ui| {
            let title = msg.title.as_deref().unwrap_or(&msg.topic);
            let head = if emojis.is_empty() {
                title.to_string()
            } else {
                format!("{emojis} {title}")
            };
            ui.label(RichText::new(head).strong().size(15.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format_time(msg.time))
                        .small()
                        .color(theme::muted(dark)),
                );
            });
        });
        if let Some(text) = &msg.message {
            ui.label(text);
        }
        ui.horizontal_wrapped(|ui| {
            let muted = theme::muted(dark);
            ui.label(
                RichText::new(format!("#{}", msg.topic))
                    .small()
                    .color(muted),
            );
            if msg.priority != 3 {
                let label = t.priorities[usize::from(msg.priority.clamp(1, 5) - 1)];
                let color = theme::priority_color(msg.priority).unwrap_or(muted);
                ui.label(RichText::new(label).small().strong().color(color));
            }
            for tag in plain_tags {
                ui.label(RichText::new(tag).small().color(muted));
            }
        });
        let links: Vec<(&str, &str)> = msg
            .click
            .iter()
            .map(|u| ("↗", u.as_str()))
            .chain(
                msg.actions
                    .iter()
                    .filter(|a| a.action == "view")
                    .filter_map(|a| Some((a.label.as_str(), a.url.as_deref()?))),
            )
            .chain(
                msg.attachment
                    .iter()
                    .map(|a| (a.name.as_str(), a.url.as_str())),
            )
            .filter(|(_, url)| is_safe_link(url))
            .collect();
        if !links.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for (label, url) in links {
                    let text = if label == "↗" { url } else { label };
                    ui.hyperlink_to(text, url).on_hover_text(url);
                }
            });
        }
        if let Some(a) = &msg.attachment
            && let Some(size) = a.size
        {
            ui.label(
                RichText::new(format!(
                    "{}: {} ({} KB)",
                    t.attachment,
                    a.name,
                    size.div_ceil(1024)
                ))
                .small()
                .color(theme::muted(dark)),
            );
        }
    });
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
