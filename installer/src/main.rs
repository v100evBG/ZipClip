//! ZipClip Setup: gets the newest ZipClip from GitHub, checks it and installs it.
//! The app starts the same program with `--update`, so there is one way to install.
#![windows_subsystem = "windows"]

mod release;
mod window;

use minisign_verify::{PublicKey, Signature};
use release::Release;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// Only files signed with the matching private key are ever started.
const PUBLIC_KEY: &str = "RWTEe5xgh3J+DcepktrxwJpqzdk7WjZuP4zPw0+Sp2IvAqUflvNefCqD";
const SETUP: &str = "ZipClip-Setup.exe";

#[derive(Clone)]
pub struct Options {
    /// Started from the app to replace an installed version.
    update: bool,
    /// This copy was just downloaded, so it must not replace itself again.
    fresh: bool,
    repo: String,
    /// The app to open again when an update doesn't happen.
    app: Option<PathBuf>,
    bulgarian: bool,
}

pub enum Step {
    Looking,
    Downloading { done: u64, total: u64 },
    Installing,
    Finished(Result<(), String>),
}

pub type Progress = Arc<Mutex<Step>>;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let options = Options {
        update: args.iter().any(|a| a == "--update"),
        fresh: args.iter().any(|a| a == "--fresh"),
        repo: value("--repo").as_deref().and_then(release::repo).unwrap_or_else(|| release::HOME.into()),
        app: value("--app").map(PathBuf::from),
        bulgarian: value("--lang").map_or_else(window::windows_is_bulgarian, |l| l == "bg"),
    };
    loop {
        let progress: Progress = Arc::new(Mutex::new(Step::Looking));
        let (o, p) = (options.clone(), progress.clone());
        std::thread::spawn(move || {
            let result = install(&o, &p);
            *p.lock().unwrap() = Step::Finished(result);
        });
        let error = match window::show(&options, &progress) {
            Some(Ok(())) => return,
            Some(Err(e)) => Some(e),
            None => None, // Cancelled.
        };
        if error.is_some_and(|e| window::ask_retry(&options, &e)) {
            continue;
        }
        if let Some(app) = &options.app {
            let _ = Command::new(app).spawn();
        }
        return;
    }
}

fn install(options: &Options, progress: &Progress) -> Result<(), String> {
    let key = release::secret();
    // The key belongs to the private repository. The public one works without it.
    let key = key.as_deref().filter(|_| options.repo != release::HOME);
    let newest = release::newest(&options.repo, key)?;
    let temp = Temp::new()?;

    if newest.is_newer() && !options.fresh {
        let new = temp.0.join(SETUP);
        fetch(&newest, SETUP, key, &new, progress)?;
        return hand_over(&new);
    }

    let name = format!("ZipClip_{}_x64.exe", newest.version);
    let package = temp.0.join(&name);
    fetch(&newest, &name, key, &package, progress)?;
    *progress.lock().unwrap() = Step::Installing;
    // /S no questions, /UPDATE keeps shortcuts as they are, /R opens ZipClip afterwards.
    let mut run = Command::new(&package);
    run.arg("/S");
    if options.update {
        run.arg("/UPDATE");
    }
    let status = run.arg("/R").status().map_err(|_| "install".to_string())?;
    status.success().then_some(()).ok_or_else(|| "install".into())
}

/// Puts the newer Setup in the place of this one and lets it carry on.
fn hand_over(new: &Path) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|_| "disk".to_string())?;
    // A read-only place such as a USB stick: run a copy instead.
    let next = if self_replace::self_replace(new).is_ok() {
        me
    } else {
        let copy = std::env::temp_dir().join(format!("zipclip-setup-new-{}", std::process::id()));
        std::fs::create_dir_all(&copy).map_err(|_| "disk".to_string())?;
        let copy = copy.join(SETUP);
        std::fs::copy(new, &copy).map_err(|_| "disk".to_string())?;
        copy
    };
    Command::new(next).args(std::env::args().skip(1)).arg("--fresh").spawn().map(|_| ()).map_err(|_| "install".into())
}

/// Downloads one file of a release and keeps it only if its signature is right.
fn fetch(from: &Release, name: &str, key: Option<&str>, to: &Path, progress: &Progress) -> Result<(), String> {
    let note = get(from, &format!("{name}.minisig"), key, |_, _| {})?;
    let data = get(from, name, key, |done, total| *progress.lock().unwrap() = Step::Downloading { done, total })?;
    let note = String::from_utf8(note).map_err(|_| "signature".to_string())?;
    if !signed(&data, &note, name, &from.version) {
        return Err("signature".into());
    }
    std::fs::write(to, data).map_err(|_| "disk".into())
}

fn signed(data: &[u8], note: &str, name: &str, version: &str) -> bool {
    let (Ok(key), Ok(signature)) = (PublicKey::from_base64(PUBLIC_KEY), Signature::decode(note)) else { return false };
    // The signed comment names the file and version, so an old or different file can't be passed off as this one.
    let comment: Vec<&str> = signature.trusted_comment().split('\t').collect();
    comment.contains(&format!("file:{name}").as_str())
        && comment.contains(&format!("version:{version}").as_str())
        && key.verify(data, &signature, false).is_ok()
}

fn get(from: &Release, name: &str, key: Option<&str>, mut step: impl FnMut(u64, u64)) -> Result<Vec<u8>, String> {
    let file = from.json["assets"].as_array().and_then(|a| a.iter().find(|f| f["name"] == name)).ok_or("update-none")?;
    // Private files are only given out by the API address. The other one has no hourly limit.
    let url = file[if key.is_some() { "url" } else { "browser_download_url" }].as_str().ok_or("update-failed")?;
    let mut ask = release::agent(None).get(url).header("Accept", "application/octet-stream");
    if let Some(k) = key {
        ask = ask.header("Authorization", format!("Bearer {k}"));
    }
    let answer = ask.call().map_err(|_| "update-offline".to_string())?;
    if answer.status().as_u16() != 200 {
        return Err("update-failed".into());
    }
    let total = file["size"].as_u64().unwrap_or(0);
    let mut reader = answer.into_body().into_reader();
    let mut data = Vec::with_capacity(total.min(500_000_000) as usize);
    let mut part = vec![0; 128 * 1024];
    loop {
        match reader.read(&mut part) {
            Ok(0) => return Ok(data),
            Ok(n) => data.extend_from_slice(&part[..n]),
            Err(_) => return Err("update-offline".into()),
        }
        step(data.len() as u64, total);
    }
}

/// A private folder for the downloads, removed when the work is over.
struct Temp(PathBuf);

impl Temp {
    fn new() -> Result<Self, String> {
        let path = std::env::temp_dir().join(format!("zipclip-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).map_err(|_| "disk".to_string())?;
        Ok(Self(path))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
