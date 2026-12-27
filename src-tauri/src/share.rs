//! Uploading to a file host and getting the file back.
//! filebin (filebin.net or a server of the same kind): https://filebin.net/api
//! tmpfiles.org: https://tmpfiles.org/api    uguu.me: https://uguu.me/api.html

use crate::export::Job;
use serde_json::Value;
use std::fs::File;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const FILEBIN: &str = "https://filebin.net";
const TMPFILES: &str = "https://tmpfiles.org";
const UGUU: &str = "https://uguu.me";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Service {
    Filebin,
    Tmpfiles,
    Uguu,
}

impl Service {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "filebin" => Some(Self::Filebin),
            "tmpfiles" => Some(Self::Tmpfiles),
            "uguu" => Some(Self::Uguu),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Filebin => "filebin",
            Self::Tmpfiles => "tmpfiles",
            Self::Uguu => "uguu",
        }
    }

    /// The largest file it takes, in bytes. The page shows the same numbers.
    pub fn limit(self) -> Option<u64> {
        match self {
            Self::Filebin => None,
            Self::Tmpfiles => Some(100_000_000),
            Self::Uguu => Some(128 * 1024 * 1024),
        }
    }
}

/// The address of a filebin server as typed in Settings. Empty means filebin.net.
pub fn filebin_host(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(FILEBIN.into());
    }
    let full = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
    let rest = full.strip_prefix("https://").or_else(|| full.strip_prefix("http://")).ok_or("bad-server")?;
    if rest.is_empty() || rest.starts_with('/') || rest.chars().any(|c| c.is_whitespace() || "?#\"<>\\".contains(c)) {
        return Err("bad-server".into());
    }
    Ok(full.trim_end_matches('/').to_string())
}

pub struct Uploaded {
    pub service: Service,
    /// Only filebin has one.
    pub bin: String,
    pub url: String,
    /// Seconds since 1970
    pub expires: i64,
}

/// The bin name is the only thing protecting the file, so it has to be impossible to guess.
fn random_bin() -> Result<String, String> {
    const LETTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|b| LETTERS[*b as usize % LETTERS.len()] as char).collect())
}

fn encode(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

struct Counted<'a> {
    file: File,
    sent: u64,
    total: u64,
    job: &'a Job,
    progress: &'a (dyn Fn(f64) + Sync),
}

impl Read for Counted<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.job.is_cancelled() {
            return Err(std::io::Error::other("cancelled"));
        }
        let n = self.file.read(buf)?;
        self.sent += n as u64;
        (self.progress)(self.sent as f64 / self.total.max(1) as f64);
        Ok(n)
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(120)))
        .user_agent(concat!("ZipClip/", env!("CARGO_PKG_VERSION")))
        .http_status_as_error(false)
        .build()
        .into()
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn refusal(status: u16) -> String {
    match status {
        403 => "upload-refused",
        413 => "too-big-for-host",
        429 | 503 | 507 => "upload-full",
        _ => "upload-failed",
    }
    .into()
}

/// Uploads to filebin at `host`, or to one of the others. `seconds` is how long tmpfiles keeps the file.
pub fn upload(service: Service, host: &str, seconds: u32, file: &Path, name: &str, job: &Job, progress: &(dyn Fn(f64) + Sync)) -> Result<Uploaded, String> {
    let source = File::open(file).map_err(|e| e.to_string())?;
    let total = source.metadata().map_err(|e| e.to_string())?.len();
    if service.limit().is_some_and(|l| total > l) {
        return Err("too-big-for-host".into());
    }
    let body = Counted { file: source, sent: 0, total, job, progress };
    match service {
        Service::Filebin => to_filebin(host, body, name, job),
        Service::Tmpfiles => {
            let seconds = seconds.clamp(60, 172_800);
            let json = form(&format!("{TMPFILES}/api/v1/upload"), "file", &[("expire", seconds.to_string())], body, name, job)?;
            let url = json["data"]["url"].as_str().ok_or("upload-failed")?.replacen("http://", "https://", 1);
            Ok(Uploaded { service, bin: String::new(), url, expires: now() + seconds as i64 })
        }
        Service::Uguu => {
            let json = form(&format!("{UGUU}/upload"), "files[]", &[], body, name, job)?;
            let url = json["files"][0]["url"].as_str().ok_or("upload-failed")?.to_string();
            Ok(Uploaded { service, bin: String::new(), url, expires: now() + 3 * 3600 })
        }
    }
}

/// Sends the file the way a web form does, without reading it all into memory first.
fn form(address: &str, field: &str, fields: &[(&str, String)], body: Counted, name: &str, job: &Job) -> Result<Value, String> {
    let edge = format!("----zipclip{}", random_bin()?);
    let mut head = String::new();
    for (key, value) in fields {
        head += &format!("--{edge}\r\nContent-Disposition: form-data; name=\"{key}\"\r\n\r\n{value}\r\n");
    }
    head += &format!("--{edge}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n");
    let tail = format!("\r\n--{edge}--\r\n");
    let length = head.len() as u64 + body.total + tail.len() as u64;
    let mut whole = Cursor::new(head.into_bytes()).chain(body).chain(Cursor::new(tail.into_bytes()));
    let sent = agent()
        .post(address)
        .header("Content-Type", format!("multipart/form-data; boundary={edge}"))
        .header("Content-Length", length.to_string())
        .send(ureq::SendBody::from_reader(&mut whole));
    if job.is_cancelled() {
        return Err("cancelled".into());
    }
    let mut answer = sent.map_err(|_| "no-connection".to_string())?;
    match answer.status().as_u16() {
        200 | 201 => {}
        status => return Err(refusal(status)),
    }
    answer.body_mut().read_json().map_err(|_| "upload-failed".to_string())
}

fn to_filebin(host: &str, mut body: Counted, name: &str, job: &Job) -> Result<Uploaded, String> {
    let bin = random_bin()?;
    let total = body.total;
    let sent = agent()
        .post(format!("{host}/{bin}/{}", encode(name)))
        .header("Content-Type", "application/octet-stream")
        .header("Content-Length", total.to_string())
        .send(ureq::SendBody::from_reader(&mut body));
    if job.is_cancelled() {
        // The server may have kept part of it.
        let _ = remove(&format!("{host}/{bin}"));
        return Err("cancelled".into());
    }
    let mut answer = sent.map_err(|_| "no-connection".to_string())?;
    match answer.status().as_u16() {
        201 => {}
        status => return Err(refusal(status)),
    }
    let json: Value = answer.body_mut().read_json().map_err(|_| "upload-failed".to_string())?;
    // The service may tidy up the name, so use the one it reports.
    let stored = json["file"]["filename"].as_str().unwrap_or(name);
    let expires = json["bin"]["expired_at"]
        .as_str()
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.timestamp())
        .unwrap_or_else(|| now() + 7 * 86_400);
    Ok(Uploaded { service: Service::Filebin, url: format!("{host}/{bin}/{}", encode(stored)), bin, expires })
}

fn remove(bin_address: &str) -> Result<(), String> {
    let answer = agent().delete(bin_address).call().map_err(|_| "no-connection".to_string())?;
    match answer.status().as_u16() {
        // Not found means it already expired or was deleted by someone else.
        200 | 404 => Ok(()),
        _ => Err("upload-failed".into()),
    }
}

/// Deletes a filebin upload, on the server it was sent to.
pub fn delete(url: &str) -> Result<(), String> {
    remove(url.rsplit_once('/').ok_or("upload-failed")?.0)
}

/// The real address of the file behind a tmpfiles.org page.
fn tmpfiles_file(page: &str) -> Result<String, String> {
    let mut answer = agent().get(page).call().map_err(|_| "no-connection".to_string())?;
    let html = answer.body_mut().read_to_string().map_err(|_| "download-gone".to_string())?;
    let start = html.find(&format!("href=\"{TMPFILES}/dl/")).ok_or("download-gone")? + 6;
    let end = html[start..].find('"').ok_or("download-gone")?;
    Ok(html[start..start + end].to_string())
}

/// Saves a shared file into `folder` without ever replacing one that is there.
pub fn download(service: Service, url: &str, name: &str, folder: &Path) -> Result<PathBuf, String> {
    let address = if service == Service::Tmpfiles { tmpfiles_file(url)? } else { url.to_string() };
    let mut ask = agent().get(&address);
    if service == Service::Filebin {
        // filebin shows people a warning page first, and remembers with this cookie that it was seen.
        ask = ask.header("Cookie", "verified=2024-05-24");
    }
    let mut answer = ask.call().map_err(|_| "no-connection".to_string())?;
    let page = answer.headers().get("content-type").and_then(|v| v.to_str().ok()).is_some_and(|v| v.starts_with("text/html"));
    if answer.status().as_u16() != 200 || page {
        return Err("download-gone".into());
    }
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "mp4"));
    let (path, mut out) = (1..1000)
        .find_map(|n| {
            let path = folder.join(if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") });
            let file = File::options().write(true).create_new(true).open(&path).ok()?;
            Some((path, file))
        })
        .ok_or("download-failed")?;
    let copied = std::io::copy(&mut answer.body_mut().with_config().limit(u64::MAX).reader(), &mut out).and_then(|_| out.flush());
    if copied.is_err() {
        drop(out);
        let _ = std::fs::remove_file(&path);
        return Err("download-failed".into());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_server_address_works() {
        assert_eq!(filebin_host("").unwrap(), FILEBIN);
        assert_eq!(filebin_host(" files.example.com/ ").unwrap(), "https://files.example.com");
        assert_eq!(filebin_host("http://192.168.1.5:8080").unwrap(), "http://192.168.1.5:8080");
        for bad in ["ftp://x", "https://", "a b", "https://x.com/?q=1"] {
            assert!(filebin_host(bad).is_err(), "{bad}");
        }
    }
}
