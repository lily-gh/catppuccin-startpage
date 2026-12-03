//! Narrow, validated URL dispatch to the Zen browser.
//!
//! The frontend can only ask us to open an already-parsed http(s) URL in either
//! private or normal mode. We never accept an executable path or arbitrary CLI
//! flags from web content, and we never shell out — arguments are passed
//! structurally via `Command::arg`, so a URL containing shell metacharacters is
//! just one opaque argument. Private browsing here refers to Zen's browsing
//! mode, not anonymity; we deliberately do not log URLs or search terms.

use std::process::{Command, Stdio};
use url::Url;

/// Parse and validate a URL coming from the WebView.
///
/// Only absolute http/https URLs with a host are accepted. Everything else
/// (mailto:, file:, relative paths, hostless URLs) is rejected so it can never
/// reach the browser spawn.
fn validate_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw).map_err(|_| "Invalid URL".to_owned())?;
    // Require an http/https scheme and a non-empty host. Some `url` versions
    // parse "https:///path" with an empty host (Some("")) rather than None, so
    // check for emptiness explicitly — an empty host must never reach the browser.
    let has_host = url.host_str().is_some_and(|h| !h.is_empty());
    if !matches!(url.scheme(), "http" | "https") || !has_host {
        return Err("Only HTTP and HTTPS URLs are supported".into());
    }
    Ok(url)
}

/// Select the Zen CLI flag for the requested browsing mode.
///
/// `--private-window` is the owner-verified private route. `--new-tab` is the
/// normal route; see the README for its verification status on Firefox-derived
/// browsers (it may be routed to a focused private window).
fn mode_flag(private: bool) -> &'static str {
    if private {
        "--private-window"
    } else {
        "--new-tab"
    }
}

#[cfg(target_os = "macos")]
fn zen_executable() -> &'static str {
    "/Applications/Zen.app/Contents/MacOS/zen"
}

#[cfg(target_os = "linux")]
fn zen_executable() -> &'static str {
    // A GUI-launched process may have a minimal PATH; resolution is left to the
    // OS here and documented as a Linux follow-up.
    "zen"
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn zen_executable() -> &'static str {
    ""
}

/// Spawn Zen for the given URL and mode. Returns once the process has been
/// spawned; we do not block on the browser (a cold launch can take seconds).
///
/// A successful spawn is NOT confirmation that Zen accepted the URL — that must
/// be verified manually.
#[tauri::command]
pub fn open_link(url: String, private: bool) -> Result<(), String> {
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (&url, private);
        return Err("Opening links is not supported on this platform".into());
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let url = validate_url(&url)?;
        let flag = mode_flag(private);
        let mut child = Command::new(zen_executable())
            .arg(flag)
            .arg(url.as_str())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            // Intentionally do not include the URL in the error.
            .map_err(|err| format!("Could not start Zen: {err}"))?;

        // Reap the child on a detached thread so a long-lived browser process
        // does not turn into a zombie and does not block the UI thread.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_and_https() {
        assert!(validate_url("https://github.com").is_ok());
        assert!(validate_url("http://example.com/path?q=1").is_ok());
        assert!(validate_url("https://duckduckgo.com/?q=hello%20world").is_ok());
    }

    #[test]
    fn rejects_unsupported_schemes() {
        assert!(validate_url("mailto:someone@example.com").is_err());
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("ftp://example.com").is_err());
        assert!(validate_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn rejects_relative_and_hostless() {
        assert!(validate_url("/relative/path").is_err());
        assert!(validate_url("not a url").is_err());
        assert!(validate_url("http://").is_err());
    }

    #[test]
    fn host_is_required() {
        // A scheme with an empty authority must not reach the browser.
        assert!(validate_url("http://").is_err());
        assert!(validate_url("https://").is_err());
    }

    #[test]
    fn mode_flag_selects_private_or_normal() {
        assert_eq!(mode_flag(true), "--private-window");
        assert_eq!(mode_flag(false), "--new-tab");
    }

    #[test]
    fn shell_like_url_is_preserved_as_single_value() {
        // Query strings with shell metacharacters survive parsing intact; they
        // are later passed as a single Command::arg, never through a shell.
        let u = validate_url("https://example.com/?q=a%20%26%20b%3B%20rm%20-rf").unwrap();
        assert!(u.as_str().contains("example.com"));
        assert_eq!(u.scheme(), "https");
    }
}
