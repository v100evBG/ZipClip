//! Uploading to filebin.net. API: https://filebin.net/api

use crate::export::Job;
use serde_json::Value;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

const HOST: &str = "https://filebin.net";

pub struct Uploaded {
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

pub fn upload(file: &Path, name: &str, job: &Job, progress: &(dyn Fn(f64) + Sync)) -> Result<Uploaded, String> {
    let bin = random_bin()?;
    let source = File::open(file).map_err(|e| e.to_string())?;
    let total = source.metadata().map_err(|e| e.to_string())?.len();
    let mut body = Counted { file: source, sent: 0, total, job, progress };
    let sent = agent()
        .post(format!("{HOST}/{bin}/{}", encode(name)))
        .header("Content-Type", "application/octet-stream")
        .header("Content-Length", total.to_string())
        .send(ureq::SendBody::from_reader(&mut body));
    if job.is_cancelled() {
        // The server may have kept part of it.
        let _ = delete(&bin);
        return Err("cancelled".into());
    }
    let mut answer = sent.map_err(|_| "no-connection".to_string())?;
    match answer.status().as_u16() {
        201 => {}
        403 => return Err("upload-refused".into()),
        507 => return Err("upload-full".into()),
        _ => return Err("upload-failed".into()),
    }
    let json: Value = answer.body_mut().read_json().map_err(|_| "upload-failed".to_string())?;
    // The service may tidy up the name, so use the one it reports.
    let stored = json["file"]["filename"].as_str().unwrap_or(name);
    let expires = json["bin"]["expired_at"]
        .as_str()
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.timestamp())
        .unwrap_or_else(|| chrono::Utc::now().timestamp() + 7 * 86_400);
    Ok(Uploaded { url: format!("{HOST}/{bin}/{}", encode(stored)), bin, expires })
}

pub fn delete(bin: &str) -> Result<(), String> {
    let answer = agent().delete(format!("{HOST}/{bin}")).call().map_err(|_| "no-connection".to_string())?;
    match answer.status().as_u16() {
        // Not found means it already expired or was deleted by someone else.
        200 | 404 => Ok(()),
        _ => Err("upload-failed".into()),
    }
}
