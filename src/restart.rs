//! Restarting the app: the arguments for the new process and the wait for the single-instance port.

use std::time::Duration;

/// Marks a process started by "Restart now": it waits for the old instance to release the port.
pub const FLAG: &str = "--restarted";

/// Command line option: keep config, history and toast icon in this folder instead of the OS
/// folders (portable use). The restart keeps it, because `args` only drops the two flags above.
pub const DATA_PATH: &str = "--data-path";

/// The folder given as `--data-path <dir>` or `--data-path=<dir>` (without the program name).
/// A missing or empty value counts as not given.
pub fn data_path(args: impl IntoIterator<Item = String>) -> Option<std::path::PathBuf> {
    let mut args = args.into_iter();
    while let Some(a) = args.next() {
        let value = if a == DATA_PATH {
            args.next()
        } else {
            a.strip_prefix("--data-path=").map(str::to_string)
        };
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            return Some(v.into());
        }
    }
    None
}

/// Arguments (without the program name) for the new process: the same, but visible, and flagged.
pub fn args(current: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = current
        .into_iter()
        .filter(|a| a != "--minimized" && a != FLAG)
        .collect();
    out.push(FLAG.to_string());
    out
}

/// Calls `f` up to `tries` times, `delay` apart, until it returns `Some`.
pub fn retry<T>(tries: u32, delay: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    for i in 0..tries {
        if let Some(v) = f() {
            return Some(v);
        }
        if i + 1 < tries {
            std::thread::sleep(delay);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_drop_minimized_and_add_the_flag_once() {
        let a = |v: &[&str]| args(v.iter().map(|s| s.to_string()));
        assert_eq!(a(&[]), ["--restarted"]);
        assert_eq!(
            a(&["--minimized", "--foo", "--restarted"]),
            ["--foo", "--restarted"]
        );
    }

    #[test]
    fn data_path_is_found_in_both_forms_and_survives_a_restart() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let p = |a: &[&str]| data_path(v(a));
        assert_eq!(p(&["--data-path", "/x"]), Some("/x".into()));
        assert_eq!(p(&["--minimized", "--data-path=/y"]), Some("/y".into()));
        assert_eq!(p(&["--data-path"]), None);
        assert_eq!(p(&["--data-path="]), None);
        assert_eq!(p(&["--minimized"]), None);
        let again = args(v(&["--data-path", "/x", "--minimized"]));
        assert_eq!(data_path(again), Some("/x".into()));
    }

    #[test]
    fn retry_stops_at_the_first_success_and_gives_up() {
        let mut calls = 0;
        let got = retry(5, Duration::ZERO, || {
            calls += 1;
            (calls == 3).then_some(calls)
        });
        assert_eq!((got, calls), (Some(3), 3));
        let mut calls = 0;
        assert_eq!(
            retry::<()>(4, Duration::ZERO, || {
                calls += 1;
                None
            }),
            None
        );
        assert_eq!(calls, 4);
    }
}
