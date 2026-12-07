//! Single instance via a localhost socket: the first instance listens, a second start asks it
//! to show its window and exits.
// shortcut: a fixed port is shared by all users on one machine; per-user named pipes/sockets if that matters.

use crate::tray::TrayCmd;
use eframe::egui;
use ntfy_desktop_native::restart;
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc::Sender;
use std::time::Duration;

const PORT: u16 = 47913;
const HELLO: &str = "ntfy-desktop-native show\n";
const ACK: &str = "ok\n";

pub enum Start {
    First(TcpListener),
    /// Another instance is running and was asked to show its window.
    AlreadyRunning,
    /// The port belongs to some other program: run without single-instance protection.
    Unprotected,
}

/// `restarted`: the old instance is quitting and may still hold the port for a moment, so retry
/// for ~5 s before treating it as a running instance. It frees the port when its process exits.
pub fn acquire(restarted: bool) -> Start {
    if restarted && let Some(l) = restart::retry(50, Duration::from_millis(100), || bind().ok()) {
        return Start::First(l);
    }
    match bind() {
        Ok(l) => Start::First(l),
        Err(_) if ask_running_instance() => Start::AlreadyRunning,
        Err(_) => Start::Unprotected,
    }
}

fn bind() -> std::io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))
}

fn ask_running_instance() -> bool {
    let timeout = Duration::from_secs(2);
    let Ok(mut s) = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, PORT).into(), timeout) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(timeout));
    if s.write_all(HELLO.as_bytes()).is_err() {
        return false;
    }
    let mut reply = String::new();
    BufReader::new(s).read_line(&mut reply).is_ok() && reply == ACK
}

/// Answers later starts by showing the window.
pub fn listen(listener: TcpListener, tx: Sender<TrayCmd>, ctx: egui::Context) {
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut line = String::new();
            if BufReader::new(&stream).read_line(&mut line).is_ok() && line == HELLO {
                let _ = stream.write_all(ACK.as_bytes());
                let _ = tx.send(TrayCmd::Show(None));
                ctx.request_repaint();
            }
        }
    });
}
