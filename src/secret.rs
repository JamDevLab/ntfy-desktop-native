//! Server passwords and access tokens in the OS credential store
//! (Windows Credential Manager, Secret Service on Linux), keyed by server URL.

use keyring::{Entry, Error};

const SERVICE: &str = "ntfy-desktop-native";

fn entry(url: &str) -> Result<Entry, String> {
    Entry::new(SERVICE, url.trim().trim_end_matches('/')).map_err(|e| e.to_string())
}

pub fn load(url: &str) -> Result<Option<String>, String> {
    match entry(url)?.get_password() {
        Ok(s) => Ok(Some(s)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

pub fn store(url: &str, secret: &str) -> Result<(), String> {
    // Pasted tokens often carry a trailing newline or space, which the server rejects.
    entry(url)?
        .set_password(secret.trim())
        .map_err(|e| e.to_string())
}

pub fn delete(url: &str) -> Result<(), String> {
    match entry(url)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
