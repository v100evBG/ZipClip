//! Finds the newest version on GitHub. Used by both the app and its installer.

use serde_json::Value;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Security::Credentials::{CredFree, CredReadW, CRED_TYPE_GENERIC};

/// Where official versions are published, as "owner/name".
pub const HOME: &str = "v100evBG/ZipClip";

/// Name of the saved GitHub key in Windows Credential Manager.
pub const SECRET: &str = "ZipClip update key";

/// Accepts "owner/name" or a pasted GitHub address.
pub fn repo(text: &str) -> Option<String> {
    let text = text.trim().trim_start_matches("https://").trim_start_matches("www.").trim_start_matches("github.com/");
    let mut parts = text.split('/').map(|p| p.trim_end_matches(".git"));
    let ok = |p: &str| !p.is_empty() && !p.starts_with('.') && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let (owner, name) = (parts.next()?, parts.next()?);
    (ok(owner) && ok(name)).then(|| format!("{owner}/{name}"))
}

fn numbers(version: &str) -> Vec<u32> {
    let core = version.trim_start_matches(['v', 'V']).split(['-', '+']).next().unwrap_or("");
    core.split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

/// The key for a private repository, if one was saved.
pub fn secret() -> Option<String> {
    let mut found = std::ptr::null_mut();
    unsafe {
        CredReadW(&HSTRING::from(SECRET), CRED_TYPE_GENERIC, None, &mut found).ok()?;
        let c = &*found;
        let text = String::from_utf8(std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()).ok();
        CredFree(found as _);
        text
    }
}

pub fn agent(limit: Option<Duration>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_global(limit)
        .user_agent(concat!("ZipClip/", env!("CARGO_PKG_VERSION")))
        .http_status_as_error(false)
        .build()
        .into()
}

pub struct Release {
    pub version: String,
    /// GitHub's full description, with the list of files.
    #[allow(dead_code)] // The app only needs the version.
    pub json: Value,
}

impl Release {
    pub fn is_newer(&self) -> bool {
        numbers(&self.version) > numbers(env!("CARGO_PKG_VERSION"))
    }
}

pub fn newest(repo: &str, key: Option<&str>) -> Result<Release, String> {
    #[allow(unused_mut)]
    let mut api = "https://api.github.com".to_string();
    #[cfg(debug_assertions)] // Lets test builds use a pretend GitHub.
    if let Ok(test) = std::env::var("ZIPCLIP_API") {
        api = test;
    }
    let mut ask = agent(Some(Duration::from_secs(20)))
        .get(format!("{api}/repos/{repo}/releases/latest"))
        .header("Accept", "application/vnd.github+json");
    if let Some(k) = key {
        ask = ask.header("Authorization", format!("Bearer {k}"));
    }
    let mut answer = ask.call().map_err(|_| "update-offline".to_string())?;
    match answer.status().as_u16() {
        200 => {}
        401 => return Err("update-key".into()),
        404 => return Err("update-none".into()),
        _ => return Err("update-failed".into()),
    }
    let json: Value = answer.body_mut().read_json().map_err(|_| "update-failed".to_string())?;
    let version = json["tag_name"].as_str().unwrap_or("").trim_start_matches(['v', 'V']).to_string();
    Ok(Release { version, json })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(numbers("v0.10.0") > numbers("0.9.9"));
        assert!(numbers("1.0.0-beta") == numbers("1.0.0"));
    }

    #[test]
    fn a_pasted_address_works() {
        for good in ["me/app", "https://github.com/me/app", "github.com/me/app.git", "https://github.com/me/app/releases"] {
            assert_eq!(repo(good).as_deref(), Some("me/app"), "{good}");
        }
        for bad in ["", "me", "me/a b", "me/../x"] {
            assert_eq!(repo(bad), None, "{bad}");
        }
    }
}
