//! Network worker: one tokio thread, one task per server. Talks to the UI only via channels.

use eframe::egui;
use ntfy_desktop_native::catchup;
use ntfy_desktop_native::config::{Config, Server};
use ntfy_desktop_native::download;
use ntfy_desktop_native::emoji::split_tags;
use ntfy_desktop_native::filter::{NotifySettings, should_notify};
use ntfy_desktop_native::ntfy::{
    Action, Backoff, LineBuffer, Message, PublishOpts, is_http_url, is_safe_link, publish_body,
    retry_delay,
};
use ntfy_desktop_native::preview;
use ntfy_desktop_native::sound;
use ntfy_desktop_native::update;
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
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
    /// A toast `copy` button was clicked: put this text on the clipboard (only the UI has one).
    Copy(String),
    /// A toast `http` button aimed at a local or private target was clicked: the UI must show
    /// method and URL and ask before the worker sends anything.
    ConfirmAction(Action),
    /// Result of a `UiCommand::Publish`.
    Published(Result<(), String>),
    /// Result of a `UiCommand::Http`, with the button label.
    ActionDone {
        label: String,
        result: Result<(), String>,
    },
    /// Result of a `UiCommand::Download`: the attachment name and the file it was saved to.
    Downloaded {
        name: String,
        result: Result<std::path::PathBuf, String>,
    },
    /// A newer release exists (version without `v`, release page on github.com).
    UpdateAvailable { version: String, url: String },
    /// The verified installer was started; the UI must quit so it can replace the exe.
    #[cfg(windows)]
    UpdateStarted,
    /// Download, signature check or start of the installer failed.
    #[cfg(windows)]
    UpdateFailed(String),
    /// Result of a `UiCommand::FetchImage`: width, height and RGBA pixels.
    Image {
        url: String,
        result: Result<(usize, usize, Vec<u8>), String>,
    },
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
        opts: PublishOpts,
    },
    /// The user clicked an `http` action button.
    Http(Action),
    /// Download and decode an image attachment; `server` is the base URL it came from.
    FetchImage { server: String, url: String },
    /// Save an attachment to the Downloads folder; `server` is the base URL it came from.
    Download {
        server: String,
        url: String,
        name: String,
    },
    /// Download, verify and run the installer of this version (Windows installs only).
    #[cfg(windows)]
    InstallUpdate(String),
    /// Show a test toast of this priority with this sound (settings preview).
    TestSound { priority: u8, sound: String },
}

/// (topic, text) of messages we sent and have not seen come back yet: no toast for those.
/// Filled before the POST, because the stream can deliver the message before the POST returns.
type Sent = Arc<Mutex<Vec<(String, String)>>>;

fn lock(sent: &Sent) -> std::sync::MutexGuard<'_, Vec<(String, String)>> {
    sent.lock().unwrap_or_else(|e| e.into_inner()) // poisoned only by a panic, and we abort on panic
}

/// Removes the entry if `msg` is one we sent.
fn take_sent(sent: &Sent, msg: &Message) -> bool {
    let text = msg.message.as_deref().unwrap_or("").trim();
    let mut sent = lock(sent);
    let pos = sent.iter().position(|(t, m)| *t == msg.topic && m == text);
    pos.map(|i| sent.remove(i)).is_some()
}

/// Wraps the UI side of the channel and wakes the UI on every event.
#[derive(Clone)]
struct Ui {
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
    #[cfg(not(windows))]
    app_name: String,
    /// For the catch-up toast text; like `app_name` it is read at start, a change needs a restart.
    language: String,
    sent: Sent,
    /// For toast buttons: they run on their own thread and hand `http` actions back to the worker.
    cmd: UnboundedSender<UiCommand>,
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
        cmd: cmd_tx.clone(),
        tx,
        ctx,
        #[cfg(not(windows))]
        app_name: cfg.app_name.clone(),
        language: cfg.language.clone(),
        sent: Sent::default(),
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
        .redirect(ntfy_desktop_native::ntfy::redirect_policy())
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
    // Kept across `Apply`, or every saved setting and mute would ask GitHub again.
    let mut updates: Option<tokio::task::JoinHandle<()>> = None;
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
        if !cfg.update_check {
            if let Some(u) = updates.take() {
                u.abort();
            }
        } else if updates.is_none() {
            updates = Some(tokio::spawn(update_loop(client.clone(), ui.clone())));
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
                    opts,
                }) => {
                    // Not in `tasks`: a settings change must not cancel a message in flight.
                    match cfg.servers.get(server) {
                        Some(s) => {
                            tokio::spawn(publish(
                                s.clone(),
                                topic,
                                message,
                                opts,
                                client.clone(),
                                ui.clone(),
                            ));
                        }
                        None => ui.send(WorkerEvent::Published(Err("unknown server".into()))),
                    }
                }
                Some(UiCommand::Http(action)) => {
                    // Not in `tasks`, like publish. No login is sent: the URL is not our server.
                    tokio::spawn(http_action(action, client.clone(), ui.clone()));
                }
                Some(UiCommand::FetchImage { server, url }) => {
                    let server = cfg.servers.iter().find(|s| s.url.trim() == server).cloned();
                    tokio::spawn(fetch_image(server, url, client.clone(), ui.clone()));
                }
                Some(UiCommand::Download { server, url, name }) => {
                    let server = cfg.servers.iter().find(|s| s.url.trim() == server).cloned();
                    tokio::spawn(download_attachment(
                        server,
                        url,
                        name,
                        client.clone(),
                        ui.clone(),
                    ));
                }
                #[cfg(windows)]
                Some(UiCommand::InstallUpdate(version)) => {
                    tokio::spawn(install_update(version, client.clone(), ui.clone()));
                }
                Some(UiCommand::TestSound { priority, sound }) => {
                    let mut msg = test_message(priority);
                    let label = crate::i18n::strings(&ui.language).priority;
                    msg.message = Some(format!("{label} {priority}"));
                    show_toast(&msg, ui.clone(), &sound);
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

/// Asks GitHub for the newest release at start and then every 24 h, after an error (offline,
/// rate limit) every hour. Errors are not shown: it is a courtesy, not a feature to fail at.
async fn update_loop(client: reqwest::Client, ui: Ui) {
    loop {
        let release = latest_release(&client).await;
        // Autostart often runs before the network is up; do not lose a whole day to that.
        let hours = if release.is_some() { 24 } else { 1 };
        if let Some(r) = release
            && update::is_newer(env!("CARGO_PKG_VERSION"), &r.version)
        {
            ui.send(WorkerEvent::UpdateAvailable {
                version: r.version,
                url: r.url,
            });
        }
        tokio::time::sleep(Duration::from_secs(hours * 60 * 60)).await;
    }
}

async fn latest_release(client: &reqwest::Client) -> Option<update::Release> {
    let body = client
        .get(update::LATEST_URL)
        .header("User-Agent", "ntfy-desktop-native")
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .text()
        .await
        .ok()?;
    update::parse_release(&body)
}

/// Downloads at most `max` bytes from a 200 answer; each chunk has its own timeout.
#[cfg(windows)]
async fn fetch_capped(client: &reqwest::Client, url: &str, max: usize) -> Result<Vec<u8>, String> {
    let mut resp = tokio::time::timeout(Duration::from_secs(30), client.get(url).send())
        .await
        .map_err(|_| "no response from server (timeout)".to_string())?
        .map_err(why)?;
    if resp.status() != reqwest::StatusCode::OK {
        return Err(format!("download failed: HTTP {}", resp.status()));
    }
    let too_big = || "download too large".to_string();
    if resp.content_length().is_some_and(|n| n > max as u64) {
        return Err(too_big());
    }
    let mut out = Vec::new();
    while let Some(chunk) = tokio::time::timeout(READ_TIMEOUT, resp.chunk())
        .await
        .map_err(|_| "no data from server (timeout)".to_string())?
        .map_err(why)?
    {
        if out.len() + chunk.len() > max {
            return Err(too_big());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Updates an installed copy: downloads the setup and its minisign signature, runs the setup
/// only if the signature is valid for this version, then asks the UI to quit. Nothing that
/// failed verification is ever started; it is not even written to disk.
#[cfg(windows)]
async fn install_update(version: String, client: reqwest::Client, ui: Ui) {
    const MAX_SETUP: usize = 64 * 1024 * 1024;
    let result = async {
        // The version ends up in a URL and a file name: digits and dots only.
        if version.is_empty() || !version.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return Err("invalid version".to_string());
        }
        let sig = fetch_capped(&client, &update::signature_url(&version), 64 * 1024).await?;
        let sig = String::from_utf8(sig).map_err(|_| "invalid signature file".to_string())?;
        let setup = fetch_capped(&client, &update::setup_url(&version), MAX_SETUP).await?;
        update::verify(&setup, &sig, update::PUBLIC_KEY, &version)?;
        let dir = crate::paths::cache_path().with_file_name("updates");
        let _ = tokio::fs::remove_dir_all(&dir).await; // leftovers of earlier updates
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| e.to_string())?;
        let path = dir.join(format!("ntfy-desktop-native-{version}-setup.exe"));
        tokio::fs::write(&path, &setup)
            .await
            .map_err(|e| e.to_string())?;
        std::process::Command::new(&path)
            .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/UPDATE=1"])
            .args(crate::paths::data_path().and_then(|p| {
                // Absolute: the setup starts the new version from another folder.
                let p = std::path::absolute(p).ok()?;
                Some(format!("/DATAPATH={}", p.display()))
            }))
            .spawn()
            .map_err(|e| format!("could not start the installer: {e}"))?;
        Ok(())
    }
    .await;
    ui.send(match result {
        Ok(()) => WorkerEvent::UpdateStarted,
        Err(e) => WorkerEvent::UpdateFailed(e),
    });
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

/// Sends the POST and checks that the server returns the message it published. A 200 alone does
/// not prove it: a 301 (http to https) turns the POST into a GET of the web page.
async fn send_publish(req: reqwest::RequestBuilder) -> Result<(), String> {
    let resp = req.send().await.and_then(|r| r.error_for_status());
    let answer = read_capped(resp.map_err(why)?, 1024 * 1024, "unexpected answer").await?;
    match serde_json::from_slice::<Message>(&answer) {
        Ok(m) if m.event == "message" => Ok(()),
        _ => {
            Err("the server did not confirm the message; check the server address (https?)".into())
        }
    }
}

/// The error with its root cause: reqwest alone only says "error sending request".
fn why(e: reqwest::Error) -> String {
    let e = e.without_url(); // long, and the server is named next to the error anyway
    let mut cause = std::error::Error::source(&e);
    while let Some(next) = cause.and_then(|c| c.source()) {
        cause = Some(next);
    }
    cause.map_or_else(|| e.to_string(), |c| format!("{e}: {c}"))
}

/// Reads a whole body of at most `max` bytes. The announced size can lie, so the limit is
/// enforced while reading as well.
async fn read_capped(
    mut resp: reqwest::Response,
    max: usize,
    too_big: &str,
) -> Result<Vec<u8>, String> {
    if resp.content_length().is_some_and(|n| n > max as u64) {
        return Err(too_big.to_string());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(why)? {
        if bytes.len() + chunk.len() > max {
            return Err(too_big.to_string());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// POSTs the message as JSON to `<server>/`; it comes back through the subscription.
async fn publish(
    server: Server,
    topic: String,
    message: String,
    opts: PublishOpts,
    client: reqwest::Client,
    ui: Ui,
) {
    let (secret, _) = load_secret(&server.url).await;
    let entry = (topic.clone(), message.trim().to_string());
    lock(&ui.sent).push(entry.clone());
    let url = format!("{}/", server.url.trim().trim_end_matches('/'));
    let body = publish_body(&topic, &message, &opts).to_string();
    let req = with_auth(client.post(url), server.username.trim(), secret.as_deref())
        .timeout(Duration::from_secs(15))
        .header("Content-Type", "application/json")
        .body(body);
    let result = send_publish(req).await;
    if result.is_err() {
        let mut sent = lock(&ui.sent);
        if let Some(i) = sent.iter().position(|e| *e == entry) {
            sent.remove(i);
        }
    }
    ui.send(WorkerEvent::Published(result));
}

/// Sends the request of an `http` action button, only ever called after an explicit click.
async fn http_action(a: Action, client: reqwest::Client, ui: Ui) {
    let result = async {
        let method = a.method.as_deref().unwrap_or("POST").to_ascii_uppercase();
        let method = reqwest::Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
        let mut req = client
            .request(method, a.url.as_deref().unwrap_or_default())
            .timeout(Duration::from_secs(15));
        for (k, v) in &a.headers {
            req = req.header(k, v);
        }
        if let Some(body) = &a.body {
            req = req.body(body.clone());
        }
        let resp = req.send().await.and_then(|r| r.error_for_status());
        resp.map(drop).map_err(why)
    }
    .await;
    ui.send(WorkerEvent::ActionDone {
        label: a.label,
        result,
    });
}

/// Downloads an image attachment on request. The server login is sent only if the image is
/// hosted on the server it came from (reqwest drops it again on a redirect to another host).
async fn fetch_image(server: Option<Server>, url: String, client: reqwest::Client, ui: Ui) {
    let result = async {
        if !is_http_url(&url) {
            return Err("not an http(s) link".to_string());
        }
        let mut req = client.get(&url).timeout(Duration::from_secs(30));
        if let Some(s) = server.filter(|s| preview::login_allowed(&s.url, &url)) {
            let (secret, _) = load_secret(&s.url).await;
            req = with_auth(req, s.username.trim(), secret.as_deref());
        }
        let resp = req.send().await.and_then(|r| r.error_for_status());
        let bytes = read_capped(resp.map_err(why)?, preview::MAX_BYTES, "image too large").await?;
        tokio::task::spawn_blocking(move || preview::decode(&bytes))
            .await
            .map_err(|e| e.to_string())?
    }
    .await;
    ui.send(WorkerEvent::Image { url, result });
}

/// Saves an attachment into the Downloads folder, only after an explicit click. The login goes
/// along only to the server the attachment came from, like for previews. The file is written to
/// `<name>.part` and renamed when complete; it is refused or cut off above `download::MAX_BYTES`.
async fn download_attachment(
    server: Option<Server>,
    url: String,
    name: String,
    client: reqwest::Client,
    ui: Ui,
) {
    let result = async {
        if !is_http_url(&url) {
            return Err("not an http(s) link".to_string());
        }
        let dirs = directories::UserDirs::new().ok_or("no home folder")?;
        let dir = dirs
            .download_dir()
            .unwrap_or_else(|| dirs.home_dir())
            .to_path_buf();
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| e.to_string())?;
        let mut req = client.get(&url);
        if let Some(s) = server.filter(|s| preview::login_allowed(&s.url, &url)) {
            let (secret, _) = load_secret(&s.url).await;
            req = with_auth(req, s.username.trim(), secret.as_deref());
        }
        // Total limit only until the response starts; the body has per-chunk timeouts below.
        let mut resp = tokio::time::timeout(Duration::from_secs(30), req.send())
            .await
            .map_err(|_| "no response from server (timeout)".to_string())?
            .and_then(|r| r.error_for_status())
            .map_err(why)?;
        let too_big = || "file too large (limit 100 MB)".to_string();
        if resp
            .content_length()
            .is_some_and(|n| n > download::MAX_BYTES)
        {
            return Err(too_big());
        }
        let safe = download::defuse_risky(&download::sanitize_file_name(&name));
        let path = download::unique_path(&dir, &safe, |p| {
            p.exists() || download::part_path(p).exists()
        });
        let part = download::part_path(&path);
        let copy = async {
            use tokio::io::AsyncWriteExt;
            let mut file = tokio::fs::File::create_new(&part)
                .await
                .map_err(|e| e.to_string())?;
            let mut size = 0u64;
            // The announced size can lie, so the limit is enforced while reading. Each chunk
            // has its own timeout; a total one would cut off big files on slow links.
            while let Some(chunk) = tokio::time::timeout(READ_TIMEOUT, resp.chunk())
                .await
                .map_err(|_| "no data from server (timeout)".to_string())?
                .map_err(why)?
            {
                size += chunk.len() as u64;
                if size > download::MAX_BYTES {
                    return Err(too_big());
                }
                file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            }
            file.flush().await.map_err(|e| e.to_string())?;
            file.sync_all().await.map_err(|e| e.to_string())
        }
        .await;
        match copy {
            // shortcut: a file created between the name check and the rename is overwritten.
            Ok(()) => tokio::fs::rename(&part, &path)
                .await
                .map_err(|e| e.to_string())
                .map(|()| {
                    // Mark of the Web; best effort, FAT/exFAT drives have no streams.
                    #[cfg(windows)]
                    {
                        let mut ads = path.clone().into_os_string();
                        ads.push(":Zone.Identifier");
                        let _ = std::fs::write(ads, download::zone_identifier(&url));
                    }
                    path
                }),
            Err(e) => {
                let _ = tokio::fs::remove_file(&part).await; // partial file must not stay
                Err(e)
            }
        }
    }
    .await;
    ui.send(WorkerEvent::Downloaded { name, result });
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
    let now = chrono::Utc::now().timestamp();
    // 60 s margin for clock skew between us and the server.
    let connected_at = now - 60;
    // Without a limit, a server that accepts the connection but never answers would block forever.
    let answer = match tokio::time::timeout(Duration::from_secs(30), req.send()).await {
        Ok(r) => r,
        Err(_) => return ("no answer from server (timeout)".into(), None),
    };
    let mut resp = match answer.and_then(|r| r.error_for_status()) {
        Ok(r) => r,
        Err(e) => {
            let status = e.status().map(|s| s.as_u16());
            return (why(e), status);
        }
    };
    let started = std::time::Instant::now();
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
    // Messages from the opening burst that would toast; one summary toast if there are several.
    let mut missed: Vec<(Message, String)> = Vec::new();
    let out = loop {
        // While a burst is pending, a short pause in the data means it is over.
        let wait = if missed.is_empty() {
            READ_TIMEOUT
        } else {
            Duration::from_millis(700)
        };
        let chunk = match tokio::time::timeout(wait, resp.chunk()).await {
            Err(_) if !missed.is_empty() => {
                flush_missed(&mut missed, ui);
                continue;
            }
            Err(_) => break ("no data from server (timeout)".into(), None),
            Ok(Err(e)) => break (why(e), None),
            Ok(Ok(None)) => break ("server closed the connection".into(), None),
            Ok(Ok(Some(c))) => c,
        };
        for msg in lines.push(&chunk) {
            *since = Some(msg.id.clone());
            let backlog = catchup::is_backlog(msg.time, now, started.elapsed().as_secs());
            if !backlog {
                flush_missed(&mut missed, ui); // keep the order: backlog first
            }
            if !take_sent(&ui.sent, &msg) && should_notify(&msg, notify, local_minutes()) {
                let sound = sound::sound_for(&notify.sounds, msg.priority, cfg!(windows));
                if backlog {
                    missed.push((msg.clone(), sound));
                } else {
                    show_toast(&msg, ui.clone(), &sound);
                }
            }
            ui.send(WorkerEvent::Message {
                server: server.to_string(),
                msg: Box::new(msg),
            });
        }
    };
    flush_missed(&mut missed, ui);
    backoff.connection_lasted(started.elapsed());
    out
}

/// Shows the collected backlog: one message toasts normally, several get one summary toast
/// (with the loudest sound among them).
fn flush_missed(missed: &mut Vec<(Message, String)>, ui: &Ui) {
    match missed.len() {
        0 => {}
        1 => {
            let (msg, sound) = &missed[0];
            show_toast(msg, ui.clone(), sound);
        }
        n => {
            let (loudest, sound) = missed
                .iter()
                .max_by_key(|(m, _)| m.priority)
                .expect("more than one entry");
            let mut summary = test_message(loudest.priority);
            let title = crate::i18n::strings(&ui.language)
                .missed_toast
                .replace("{n}", &n.to_string());
            summary.title = Some(title);
            summary.topic = catchup::topics_label(missed.iter().map(|(m, _)| m.topic.as_str()));
            summary.message = Some(summary.topic.clone());
            show_toast(&summary, ui.clone(), sound);
        }
    }
    missed.clear();
}

fn local_minutes() -> u16 {
    use chrono::Timelike;
    let now = chrono::Local::now();
    (now.hour() * 60 + now.minute()) as u16
}

/// Shows a native notification; a thread waits for the click so the worker never blocks.
fn show_toast(msg: &Message, ui: Ui, sound: &str) {
    let (emojis, _) = split_tags(&msg.tags);
    let title = msg.title.as_deref().unwrap_or(&msg.topic);
    let summary = if emojis.is_empty() {
        title.to_string()
    } else {
        format!("{emojis} {title}")
    };
    #[cfg(not(windows))]
    let app_name = ui.app_name.clone(); // Windows takes the name from the registered AUMID
    let priority = msg.priority;
    // A custom file we cannot use (test button, file deleted since) plays the default.
    let file = sound::custom_path(sound)
        .filter(|p| sound::file_usable(p))
        .map(str::to_string);
    let sound = if sound::custom_path(sound).is_some() {
        sound::DEFAULT.to_string()
    } else {
        sound.to_string()
    };
    let body = msg.message.clone().unwrap_or_default();
    // Toasts cannot render markdown.
    let body = if msg.content_type.as_deref() == Some("text/markdown") {
        ntfy_desktop_native::markdown::plain_text(&body)
    } else {
        body
    };
    let click = msg.click.as_deref().filter(|u| is_safe_link(u));
    let click = click.map(|u| u.trim().to_string());
    let buttons: Vec<Action> = msg.buttons().into_iter().cloned().collect();
    // Own thread like on Linux: showing goes through COM, keep it off the async worker.
    #[cfg(windows)]
    std::thread::spawn(move || {
        use tauri_winrt_notification::{IconCrop, Sound, Toast};
        // Toasts of an unpackaged app cannot play files: silent toast, we play the WAV.
        let sound = if file.is_some() {
            sound::SILENT
        } else {
            &sound
        };
        if let Some(path) = &file {
            play_wav(path);
        }
        let mut toast = Toast::new(crate::winapp::AUMID)
            .title(&summary)
            .text1(&body)
            .sound(
                (sound != sound::SILENT).then(|| Sound::try_from(sound).unwrap_or(Sound::Default)),
            );
        for (i, a) in buttons.iter().enumerate() {
            toast = toast.add_button(&a.label, &i.to_string());
        }
        toast = toast.on_activated(move |arg| {
            // Buttons carry their index as argument; a click on the body carries none.
            match arg.and_then(|a| a.parse::<usize>().ok()) {
                Some(i) => on_button(buttons.get(i), &ui),
                None => on_click(&click, &ui),
            }
            Ok(())
        });
        if let Some(logo) = crate::paths::logo_path() {
            toast = toast.icon(&logo, IconCrop::Square, "");
        }
        if priority == 5 {
            toast = toast.scenario(tauri_winrt_notification::Scenario::Reminder);
        }
        if let Err(e) = toast.show() {
            eprintln!("notification failed: {e}");
        }
    });
    #[cfg(not(windows))]
    std::thread::spawn(move || {
        let urgency = match priority {
            5 => notify_rust::Urgency::Critical,
            1 | 2 => notify_rust::Urgency::Low,
            _ => notify_rust::Urgency::Normal,
        };
        let mut n = notify_rust::Notification::new();
        // Some servers (KDE) render body markup: a message must not inject links or images.
        n.summary(&summary)
            .body(&ntfy_desktop_native::markdown::escape_markup(&body))
            .appname(&app_name)
            .urgency(urgency)
            // Needed to report body clicks.
            .action("default", crate::i18n::strings(&ui.language).open);
        for (i, a) in buttons.iter().enumerate() {
            n.action(&i.to_string(), &a.label);
        }
        match (&file, sound.as_str()) {
            (Some(path), _) => n.hint(notify_rust::Hint::SoundFile(path.clone())),
            (None, sound::SILENT) => n.hint(notify_rust::Hint::SuppressSound(true)),
            (None, sound::DEFAULT) => &mut n,
            (None, name) => n.sound_name(name),
        };
        match n.show() {
            Ok(handle) => handle.wait_for_action(|action| match action {
                "__closed" => {}
                "default" => on_click(&click, &ui),
                i => on_button(i.parse::<usize>().ok().and_then(|i| buttons.get(i)), &ui),
            }),
            Err(e) => eprintln!("notification failed: {e}"),
        }
    });
}

/// Plays a WAV file without blocking; a new sound cuts the previous one off.
#[cfg(windows)]
fn play_wav(path: &str) {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: `wide` is NUL-terminated and outlives the call; SND_ASYNC with SND_FILENAME
    // makes the system open the file itself, so it does not read our buffer afterwards.
    unsafe {
        PlaySoundW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            SND_FILENAME | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

/// A throwaway message for the sound preview.
fn test_message(priority: u8) -> Message {
    Message {
        id: String::new(),
        time: 0,
        event: "message".into(),
        topic: "test".into(),
        title: Some("Test".into()),
        message: None,
        priority,
        tags: Vec::new(),
        click: None,
        actions: Vec::new(),
        attachment: None,
        content_type: None,
    }
}

/// Toast button clicked: `view` opens the link (checked again), `http` goes to the worker,
/// `copy` goes to the UI.
fn on_button(action: Option<&Action>, ui: &Ui) {
    let Some(a) = action.filter(|a| a.is_usable()) else {
        return;
    };
    if a.action == "http" && a.needs_confirm() {
        ui.send(WorkerEvent::ConfirmAction(a.clone()));
    } else if a.action == "http" {
        let _ = ui.cmd.send(UiCommand::Http(a.clone())); // worker gone only on shutdown
    } else if a.action == "copy" {
        ui.send(WorkerEvent::Copy(a.value.clone().unwrap_or_default()));
    } else if let Some(url) = &a.url
        && let Err(e) = open::that(url.trim())
    {
        eprintln!("cannot open {url}: {e}");
    }
}

/// Toast clicked: open its click URL, or our window.
fn on_click(click: &Option<String>, ui: &Ui) {
    match click {
        Some(url) => {
            if let Err(e) = open::that(url) {
                eprintln!("cannot open {url}: {e}");
            }
        }
        None => ui.send(WorkerEvent::ShowWindow),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_message_is_taken_once() {
        let sent = Sent::default();
        lock(&sent).push(("alerts".into(), "hi".into()));
        let msg: Message = serde_json::from_str(
            r#"{"id":"1","time":1,"event":"message","topic":"alerts","message":"hi\n"}"#,
        )
        .unwrap();
        assert!(take_sent(&sent, &msg));
        assert!(!take_sent(&sent, &msg)); // a second, foreign "hi" toasts again
    }

    /// Answers one request per canned response on 127.0.0.1, then closes. The client reaches it
    /// as example.com, so it counts as a public host.
    fn canned(answers: Vec<&'static str>) -> (reqwest::Client, String) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            for a in answers {
                let (mut s, _) = listener.accept().unwrap();
                let _ = s.read(&mut [0; 4096]);
                let _ = s.write_all(a.as_bytes());
            }
        });
        #[allow(deprecated)] // same provider as in main.rs
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(ntfy_desktop_native::ntfy::redirect_policy())
            .resolve("example.com", addr)
            .build()
            .unwrap();
        (client, format!("http://example.com:{}/", addr.port()))
    }

    fn block_on<T>(f: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(f)
    }

    #[test]
    fn sent_only_when_the_server_returns_the_message() {
        let send = |answers| {
            let (client, url) = canned(answers);
            block_on(send_publish(client.post(url).body("{}")))
        };
        let ok = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n\
            {\"id\":\"a\",\"time\":1,\"event\":\"message\",\"topic\":\"t\"}\n";
        assert_eq!(send(vec![ok]), Ok(()));
        // http to https: the POST becomes a GET and the web page answers 200.
        let moved = "HTTP/1.1 301 Moved\r\nConnection: close\r\nLocation: /app\r\n\r\n";
        let page = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n<html></html>";
        assert!(send(vec![moved, page]).is_err());
    }

    #[test]
    fn a_blocked_redirect_is_an_error_with_its_reason() {
        let (client, url) = canned(vec![
            "HTTP/1.1 302 Found\r\nConnection: close\r\nLocation: http://192.168.1.1/x\r\n\r\n",
        ]);
        let e = why(block_on(client.get(url).send()).unwrap_err());
        assert!(e.contains("local network"), "{e}");
    }
}
