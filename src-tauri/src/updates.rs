//! Looks for a newer version on GitHub.

use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

/// Where official versions are published, as "owner/name". Empty until the repository exists.
pub const HOME: &str = "";

#[derive(Serialize)]
pub struct Update {
    pub version: String,
    pub url: String,
}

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

/// None means this is the newest version.
pub fn check(repo: &str, key: Option<&str>) -> Result<Option<Update>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent(concat!("ZipClip/", env!("CARGO_PKG_VERSION")))
        .http_status_as_error(false)
        .build()
        .into();
    let mut ask = agent.get(format!("https://api.github.com/repos/{repo}/releases/latest")).header("Accept", "application/vnd.github+json");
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
    let url = json["html_url"].as_str().unwrap_or("").to_string();
    Ok((numbers(&version) > numbers(env!("CARGO_PKG_VERSION"))).then_some(Update { version, url }))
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
