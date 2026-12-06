//! Network worker: one tokio thread, one task per server. Talks to the UI only via channels.

use eframe::egui;
use ntfy_desktop_native::config::{Config, Server};
use ntfy_desktop_native::emoji::split_tags;
use ntfy_desktop_native::filter::{NotifySettings, should_notify};
use ntfy_desktop_native::ntfy::{Backoff, LineBuffer, Message, is_safe_link, retry_delay};
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

/// ntfy sends a keepalive every 45 s by default; no data for this long means the link is dead
/// (typical after standby), so we reconnect.
const READ_TIMEOUT: Duration = Duration::from_secs(100);

pub enum WorkerEvent {
    Message {
        /// Base URL of the server it came from.
        server: String,
        msg: Box<Message>,
    },
    Status {
        server: usize,
        connected: bool,
        error: Option<String>,
    },
    /// The user clicked a toast without a click URL.
    ShowWindow,
    /// Result of a `UiCommand::Publish`.
    Published(Result<(), String>),
}

pub enum UiCommand {
    /// Restart all subscriptions with new settings; the map holds the newest known message id
    /// per server URL, so the restart resumes from there.
    Apply(Config, HashMap<String, String>),
    /// Send `message` to `topic` on the server at index `server` of the applied config.
    Publish {
        server: usize,
        topic: String,
        message: String,
    },
}

/// Wraps the UI side of the channel and wakes the UI on every event.
#[derive(Clone)]
struct Ui {
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
    app_name: String,
}

impl Ui {
    fn send(&self, e: WorkerEvent) {
        let _ = self.tx.send(e); // UI gone means we are shutting down
        self.ctx.request_repaint();
    }
}

pub fn spawn(
    cfg: Config,
    since: HashMap<String, String>,
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) -> UnboundedSender<UiCommand> {
    let (cmd_tx, cmd_rx) = unbounded_channel();
    let ui = Ui {
        tx,
        ctx,
        app_name: cfg.app_name.clone(),
    };
    std::thread::Builder::new()
        .name("ntfy-worker".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect(
                    "tokio runtime: only fails if the OS refuses timers/IO, nothing to recover",
                );
            rt.block_on(run(cfg, since, cmd_rx, ui));
        })
        .expect("spawning the worker thread failed");
    cmd_tx
}

async fn run(
    mut cfg: Config,
    mut since: HashMap<String, String>,
    mut cmd_rx: UnboundedReceiver<UiCommand>,
    ui: Ui,
) {
    let client = match reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .user_agent(concat!("ntfy-desktop-native/", env!("CARGO_PKG_VERSION")))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            ui.send(WorkerEvent::Status {
                server: 0,
                connected: false,
                error: Some(e.to_string()),
            });
            return;
        }
    };
    loop {
        let mut tasks = tokio::task::JoinSet::new();
        for (i, server) in cfg.servers.iter().cloned().enumerate() {
            tasks.spawn(subscribe(
                i,
                since.get(&server.url).cloned(),
                server,
                cfg.notify.clone(),
                client.clone(),
                ui.clone(),
            ));
        }
        loop {
            match cmd_rx.recv().await {
                Some(UiCommand::Apply(new, ids)) => {
                    cfg = new;
                    since = ids;
                    tasks.abort_all();
                    break;
                }
                Some(UiCommand::Publish {
                    server,
                    topic,
                    message,
                }) => {
                    // Not in `tasks`: a settings change must not cancel a message in flight.
                    match cfg.servers.get(server) {
                        Some(s) => {
                            tokio::spawn(publish(
                                s.clone(),
                                topic,
                                message,
                                client.clone(),
                                ui.clone(),
                            ));
                        }
                        None => ui.send(WorkerEvent::Published(Err("unknown server".into()))),
                    }
                }
                None => return, // UI closed
            }
        }
    }
}

async fn subscribe(
    idx: usize,
    mut since: Option<String>,
    server: Server,
    notify: NotifySettings,
    client: reqwest::Client,
    ui: Ui,
) {
    let mut backoff = Backoff::default();
    let (secret, store_error) = load_secret(&server.url).await;
    let user = server.username.trim();
    // Shown with 401/403 so a wrong login can be told apart from a missing one.
    let login = match (&secret, &store_error) {
        (_, Some(e)) => format!("credential store error: {e}"),
        (None, None) => "no password or token saved for this server".to_string(),
        (Some(_), None) if user.is_empty() => "sent access token".to_string(),
        (Some(_), None) => format!("sent username \"{user}\" with password"),
    };
    loop {
        let Some(url) = server.stream_url(since.as_deref()) else {
            return; // no topics: nothing to do until settings change
        };
        let req = with_auth(client.get(url), user, secret.as_deref());
        let (mut err, status) = stream_once(
            idx,
            &server.url,
            req,
            &notify,
            &ui,
            &mut since,
            &mut backoff,
        )
        .await;
        if matches!(status, Some(401 | 403)) {
            err = format!("{err} ({login})");
        }
        let delay = retry_delay(status, &mut backoff);
        ui.send(WorkerEvent::Status {
            server: idx,
            connected: false,
            error: Some(err),
        });
        match delay {
            Some(d) => tokio::time::sleep(d).await,
            None => return, // wait for new settings
        }
    }
}

/// The credential store can block (D-Bus on Linux), so it is read off the async thread.
/// Returns the stored secret and, if reading failed, why.
async fn load_secret(base: &str) -> (Option<String>, Option<String>) {
    let base = base.to_string();
    match tokio::task::spawn_blocking(move || crate::secret::load(&base)).await {
        Ok(Ok(s)) => (s, None),
        Ok(Err(e)) => (None, Some(e)),
        Err(e) => (None, Some(e.to_string())),
    }
}

/// Access token as bearer when there is no username, otherwise basic auth.
fn with_auth(
    req: reqwest::RequestBuilder,
    user: &str,
    secret: Option<&str>,
) -> reqwest::RequestBuilder {
    match secret {
        Some(s) if user.is_empty() => req.bearer_auth(s),
        Some(s) => req.basic_auth(user, Some(s)),
        None => req,
    }
}

/// POSTs the message body to `<server>/<topic>`; it comes back through the subscription.
async fn publish(server: Server, topic: String, message: String, client: reqwest::Client, ui: Ui) {
    let (secret, _) = load_secret(&server.url).await;
    let url = format!("{}/{topic}", server.url.trim().trim_end_matches('/'));
    let req = with_auth(client.post(url), server.username.trim(), secret.as_deref())
        .timeout(Duration::from_secs(15))
        .body(message);
    let result = req
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map(drop)
        .map_err(|e| e.to_string());
    ui.send(WorkerEvent::Published(result));
}

/// Runs one connection until it fails; returns why and the HTTP status, if any.
async fn stream_once(
    idx: usize,
    server: &str,
    req: reqwest::RequestBuilder,
    notify: &NotifySettings,
    ui: &Ui,
    since: &mut Option<String>,
    backoff: &mut Backoff,
) -> (String, Option<u16>) {
    // 60 s margin for clock skew between us and the server.
    let connected_at = chrono::Utc::now().timestamp() - 60;
    let mut resp = match req.send().await.and_then(|r| r.error_for_status()) {
        Ok(r) => r,
        Err(e) => return (e.to_string(), e.status().map(|s| s.as_u16())),
    };
    backoff.reset();
    // A quiet topic has no message id yet; without this, a reconnect after standby would
    // skip everything sent while we were away.
    if since.is_none() {
        *since = Some(connected_at.to_string());
    }
    ui.send(WorkerEvent::Status {
        server: idx,
        connected: true,
        error: None,
    });
    let mut lines = LineBuffer::default();
    loop {
        let chunk = match tokio::time::timeout(READ_TIMEOUT, resp.chunk()).await {
            Err(_) => return ("no data from server (timeout)".into(), None),
            Ok(Err(e)) => return (e.to_string(), None),
            Ok(Ok(None)) => return ("server closed the connection".into(), None),
            Ok(Ok(Some(c))) => c,
        };
        for msg in lines.push(&chunk) {
            *since = Some(msg.id.clone());
            if should_notify(&msg, notify, local_minutes()) {
                show_toast(&msg, ui.clone());
            }
            ui.send(WorkerEvent::Message {
                server: server.to_string(),
                msg: Box::new(msg),
            });
        }
    }
}

fn local_minutes() -> u16 {
    use chrono::Timelike;
    let now = chrono::Local::now();
    (now.hour() * 60 + now.minute()) as u16
}

/// Shows a native notification; a thread waits for the click so the worker never blocks.
fn show_toast(msg: &Message, ui: Ui) {
    let (emojis, _) = split_tags(&msg.tags);
    let title = msg.title.as_deref().unwrap_or(&msg.topic);
    let summary = if emojis.is_empty() {
        title.to_string()
    } else {
        format!("{emojis} {title}")
    };
    let app_name = ui.app_name.clone();
    let body = msg.message.clone().unwrap_or_default();
    let click = msg.click.clone().filter(|u| is_safe_link(u));
    #[cfg(windows)]
    let silent = msg.priority == 1;
    let urgency = match msg.priority {
        5 => notify_rust::Urgency::Critical,
        1 | 2 => notify_rust::Urgency::Low,
        _ => notify_rust::Urgency::Normal,
    };
    std::thread::spawn(move || {
        let mut n = notify_rust::Notification::new();
        n.summary(&summary)
            .body(&body)
            .appname(&app_name)
            .urgency(urgency);
        // Linux needs a "default" action to report body clicks; on Windows it would add a button.
        #[cfg(not(windows))]
        n.action("default", "Open");
        #[cfg(windows)]
        {
            n.app_id(crate::winapp::AUMID);
            // Without a sound name Windows toasts are silent; min priority stays silent like on Android.
            if !silent {
                n.sound_name("Default");
            }
        }
        let handle = match n.show() {
            Ok(h) => h,
            Err(e) => {
                eprintln!("notification failed: {e}");
                return;
            }
        };
        let on_click = move || match &click {
            Some(url) => {
                if let Err(e) = open::that(url) {
                    eprintln!("cannot open {url}: {e}");
                }
            }
            None => ui.send(WorkerEvent::ShowWindow),
        };
        #[cfg(windows)]
        let _ = handle.wait_for_response(|r: &notify_rust::NotificationResponse| {
            if !matches!(r, notify_rust::NotificationResponse::Closed(_)) {
                on_click();
            }
        });
        #[cfg(not(windows))]
        handle.wait_for_action(|action| {
            if action != "__closed" {
                on_click();
            }
        });
    });
}
