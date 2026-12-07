//! Single instance: the first instance listens, a second start asks it to show its window and
//! exits. Linux uses a Unix socket in `$XDG_RUNTIME_DIR` (private to the user); elsewhere (and
//! without that variable) a localhost TCP port, where the handshake carries the user name so an
//! instance of another user on the same machine is not mistaken for ours.
// shortcut: the user name is no secret, so a hostile local user can still squat the TCP port
// (Windows) and make a second start exit silently; a per-user named pipe would close that.

use crate::tray::TrayCmd;
use eframe::egui;
use ntfy_desktop_native::restart;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc::Sender;
use std::time::Duration;

const PORT: u16 = 47913;

pub enum Listener {
    Tcp(TcpListener),
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixListener),
}

pub enum Start {
    First(Listener),
    /// Another instance is running and was asked to show its window.
    AlreadyRunning,
    /// The address belongs to some other program: run without single-instance protection.
    Unprotected,
}

trait Conn: Read + Write {}
impl<T: Read + Write> Conn for T {}

fn user() -> String {
    ["USER", "USERNAME"]
        .iter()
        .find_map(|k| std::env::var(k).ok())
        .unwrap_or_default()
        .replace(['\r', '\n'], "")
}

fn hello() -> String {
    format!("ntfy-desktop-native show {}\n", user())
}

fn ack() -> String {
    format!("ok {}\n", user())
}

#[cfg(unix)]
fn socket_path() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty())?;
    Some(std::path::Path::new(&dir).join("ntfy-desktop-native.sock"))
}

/// `restarted`: the old instance is quitting and may still hold the address for a moment, so
/// retry for ~5 s before treating it as a running instance.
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

fn bind() -> std::io::Result<Listener> {
    #[cfg(unix)]
    if let Some(path) = socket_path() {
        use std::os::unix::net::{UnixListener, UnixStream};
        // A socket file nobody listens on is left over from a crashed instance.
        if path.exists() && UnixStream::connect(&path).is_err() {
            let _ = std::fs::remove_file(&path);
        }
        return UnixListener::bind(&path).map(Listener::Unix);
    }
    TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)).map(Listener::Tcp)
}

fn connect() -> Option<Box<dyn Conn>> {
    let timeout = Duration::from_secs(2);
    #[cfg(unix)]
    if let Some(path) = socket_path() {
        let s = std::os::unix::net::UnixStream::connect(path).ok()?;
        s.set_read_timeout(Some(timeout)).ok()?;
        return Some(Box::new(s));
    }
    let s = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, PORT).into(), timeout).ok()?;
    s.set_read_timeout(Some(timeout)).ok()?;
    Some(Box::new(s))
}

fn ask_running_instance() -> bool {
    let Some(mut s) = connect() else {
        return false;
    };
    if s.write_all(hello().as_bytes()).is_err() {
        return false;
    }
    let mut reply = String::new();
    BufReader::new(s).read_line(&mut reply).is_ok() && reply == ack()
}

/// Reads the greeting from one client and answers it; true if it was a start of ours.
fn greet(mut stream: impl Conn) -> bool {
    let mut line = String::new();
    // Not buffered over the stream itself: one line, then we answer on the same stream.
    let mut byte = [0u8; 1];
    while line.len() < 256 && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        line.push(byte[0] as char);
        if byte[0] == b'\n' {
            break;
        }
    }
    line == hello() && stream.write_all(ack().as_bytes()).is_ok()
}

/// Answers later starts by showing the window.
pub fn listen(listener: Listener, tx: Sender<TrayCmd>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let timeout = Some(Duration::from_secs(2));
        let serve = |ok: bool| {
            if ok {
                let _ = tx.send(TrayCmd::Show(None));
                ctx.request_repaint();
            }
        };
        match listener {
            Listener::Tcp(l) => {
                for s in l.incoming().flatten() {
                    let _ = s.set_read_timeout(timeout);
                    serve(greet(s));
                }
            }
            #[cfg(unix)]
            Listener::Unix(l) => {
                for s in l.incoming().flatten() {
                    let _ = s.set_read_timeout(timeout);
                    serve(greet(s));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_names_the_user() {
        assert!(hello().starts_with("ntfy-desktop-native show "));
        assert!(hello().ends_with(&format!("{}\n", user())));
        assert_eq!(ack(), format!("ok {}\n", user()));
    }

    #[cfg(unix)]
    #[test]
    fn only_our_greeting_is_answered() {
        use std::os::unix::net::UnixStream;
        let ask = |msg: &str| {
            let (mut client, server) = UnixStream::pair().unwrap();
            client.write_all(msg.as_bytes()).unwrap();
            let ok = greet(server);
            client
                .set_read_timeout(Some(Duration::from_millis(200)))
                .unwrap();
            let mut reply = String::new();
            let _ = BufReader::new(client).read_line(&mut reply);
            (ok, reply)
        };
        assert_eq!(ask(&hello()), (true, ack()));
        assert_eq!(
            ask("ntfy-desktop-native show someone-else
")
            .0,
            user() == "someone-else"
        );
        assert!(!ask("GET / HTTP/1.1\n").0);
    }
}
