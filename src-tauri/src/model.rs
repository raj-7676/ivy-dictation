//! Ivy's models, downloaded once each. The speech model: two files (2.4 GB) that ship outside the installer, because NSIS can't hold more than
//! 2 GB and GitHub caps each release file at 2 GB. Setup copies them in when they lie next to it (an offline
//! install); otherwise Ivy downloads them itself on first start, the way apps that fetch their content after
//! install do, with progress in its own window (src/components/ModelDownload.tsx).
//!
//! 16 MB pieces, 24 at a time, so one slow or dropped connection can't stall or kill the rest (a friend's
//! one-connection install died with curl exit 18 at ~570 KB/s, 2026-10-07). Failed pieces are fetched again,
//! finished ones survive a restart (`<file>.part` plus the `<file>.16.pieces` list), and each file must match its
//! pinned SHA-256 before it gets its real name and Ivy loads it.
//!
//! The Grammar and Formal model (2.7 GB, src/rewrite.rs) comes the same way, but only when the user asks for it.

use std::collections::{HashSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri::Emitter;

/// The model files live on the v0.2.6 release: the first one under Ivy's current license (MIT + Commons Clause;
/// the model itself Apache 2.0 + Commons Clause). Older releases were removed (Yash, 2026-10-08). The files
/// themselves are unchanged. A new model means new names, sizes and hashes here AND in
/// src-tauri/installer/hooks.nsh (package-installer.mjs checks both against the real files).
const BASE_URL: &str = "https://github.com/raj-7676/ivy-dictation/releases/download/v0.2.6";
pub const FILES: [(&str, u64, &str); 2] = [
    ("mmproj-ivy-lite-f16.gguf", 641_774_016, "07ed1cc9c96c19aba84354b9135c69332747a98d50363a321bf1418aececfc00"),
    ("ivy-lite-Q8_0.gguf", 1_834_422_208, "da50c4dcfc9bb36baeca3a5dedb742988dbe1058ab282dbb62d8a31be27795ed"),
];
/// One file over GitHub's 2 GB limit, so it lies on Hugging Face, next to the speech model.
pub const REWRITE_FILES: [(&str, u64, &str); 1] =
    [("ivy-rewrite-Q4_K_M.gguf", 2_741_244_320, "74bcde61004bf35a8d1dd97050d123ee196027e1cc700f1faec79c5c15a6e79e")];
/// Small enough that a dropped connection loses little. The list of finished pieces has the size in its name: one of an older
/// Ivy, which counted in 32 MB, must not be taken for it.
const PIECE: u64 = 16 << 20;
/// Connections at the same time. Measured on 2026-12-26 by turns, with both servers (test `download_speed`): 8 got 20 MB/s on
/// average, 24 got 24, on a line that went up and down between 14 and 27.
const WORKERS: usize = 24;
const ROUNDS: u32 = 20;

/// What the window and the capsule show. `state`: checking (only until `check` runs at startup), missing,
/// downloading, retrying, verifying, ready, failed.
#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub state: &'static str,
    pub done: u64,
    pub total: u64,
    /// Bytes per second, smoothed.
    pub speed: f64,
    pub message: String,
}

pub struct Model {
    base_url: &'static str,
    files: &'static [(&'static str, u64, &'static str)],
    /// Its name in messages.
    what: &'static str,
    /// The window hears every change of `status` as this event.
    event: &'static str,
    status: Mutex<Status>,
    running: AtomicBool,
    /// `drop_damaged` has read the files since Ivy started.
    looked: AtomicBool,
}

const fn not_checked() -> Mutex<Status> {
    Mutex::new(Status { state: "checking", done: 0, total: 0, speed: 0.0, message: String::new() })
}

pub static SPEECH: Model = Model {
    base_url: BASE_URL,
    files: &FILES,
    what: "Ivy's speech model",
    event: "ivy://model-download",
    status: not_checked(),
    running: AtomicBool::new(false),
    looked: AtomicBool::new(false),
};

pub static REWRITE: Model = Model {
    base_url: "https://huggingface.co/raj7676/ivy-dictation/resolve/main",
    files: &REWRITE_FILES,
    what: "the Grammar and Formal model",
    event: "ivy://rewrite-download",
    status: not_checked(),
    running: AtomicBool::new(false),
    looked: AtomicBool::new(false),
};

fn simple(state: &'static str, message: impl Into<String>) -> Status {
    Status { state, done: 0, total: 0, speed: 0.0, message: message.into() }
}

/// In place with the right size. Files only get their real name after their hash matched (or setup checked
/// them), so the size is enough here; hashing 2.4 GB at every start would cost seconds.
fn in_place(dir: &Path, name: &str, size: u64) -> bool {
    fs::metadata(dir.join(name)).map(|m| m.len() == size).unwrap_or(false)
}

impl Model {
    pub fn status(&self) -> Status {
        self.status.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn is_ready(&self) -> bool {
        self.status().state == "ready"
    }

    /// It is wanted and not there yet. Not after a failure: nobody knows when the user tries again.
    pub fn is_coming(&self) -> bool {
        matches!(self.status().state, "queued" | "downloading" | "retrying" | "verifying")
    }

    fn set(&self, app: &tauri::AppHandle, s: Status) {
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = s.clone();
        let _ = app.emit(self.event, s);
    }

    /// It is wanted, and waits for the speech model.
    pub fn queue(&self, app: &tauri::AppHandle) {
        self.set(app, simple("queued", ""));
    }

    /// At startup, before the window loads: "ready" or "missing" from the files on disk, so the window never
    /// guesses. Only "missing" ever shows the download screen (Yash: one time only, never a flash).
    pub fn check(&self, dir: &Path) {
        let state = if self.files.iter().all(|(name, size, _)| in_place(dir, name, *size)) { "ready" } else { "missing" };
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = simple(state, "");
    }

    /// The engine couldn't load it. Damaged files (a failing drive, a power cut) go, so that they can come again: by their size they
    /// look right forever, to setup too. Returns whether any went. Only once, because reading them takes seconds.
    pub fn drop_damaged(&self, app: &tauri::AppHandle, dir: &Path) -> bool {
        if self.looked.swap(true, Ordering::SeqCst) {
            return false;
        }
        let damaged = |(name, size, sha): &&(&str, u64, &str)| File::open(dir.join(name)).is_ok_and(|f| sha256(&f, *size, |_| ()).as_deref() != Ok(*sha));
        let gone = self.files.iter().filter(damaged).filter(|(name, ..)| fs::remove_file(dir.join(name)).is_ok()).count();
        if gone > 0 {
            log::error!("Ivy: {} is damaged", self.what);
            self.set(app, simple("missing", ""));
        }
        gone > 0
    }

    /// After `check`, and from the Try again button: ready if the files are in place, else downloads them on a
    /// background thread. `on_ready` runs once the model is usable, with `true` only right after a download.
    pub fn ensure(&'static self, app: &tauri::AppHandle, dir: PathBuf, on_ready: fn(&tauri::AppHandle, bool)) {
        if self.files.iter().all(|(name, size, _)| in_place(&dir, name, *size)) {
            self.set(app, simple("ready", ""));
            on_ready(app, false);
            return;
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = app.clone();
        std::thread::spawn(move || {
            let result = download(self, &app, &dir);
            self.running.store(false, Ordering::SeqCst);
            match result {
                Ok(()) => {
                    log::info!("Ivy: {} downloaded and checked", self.what);
                    self.set(&app, simple("ready", ""));
                    on_ready(&app, true);
                }
                Err(e) => {
                    log::error!("Ivy: {} didn't download: {e}", self.what);
                    self.set(&app, simple("failed", e));
                }
            }
        });
    }
}

struct Part {
    url: String,
    size: u64,
    file: File,
    /// Indices of the pieces already written, one per line; appended as each piece lands.
    pieces: Mutex<File>,
}

fn download(model: &'static Model, app: &tauri::AppHandle, dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("Couldn't create {}: {e}", dir.display()))?;
    let what = model.what;
    let todo: Vec<_> = model.files.iter().filter(|(name, size, _)| !in_place(dir, name, *size)).collect();
    let total: u64 = todo.iter().map(|(_, size, _)| size).sum();

    let mut parts = Vec::new();
    let mut queue = VecDeque::new();
    let mut have = 0u64;
    for (i, (name, size, _)) in todo.iter().enumerate() {
        let part_path = dir.join(format!("{name}.part"));
        let list_path = dir.join(format!("{name}.16.pieces"));
        let done: HashSet<u64> = fs::read_to_string(&list_path)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .collect();
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&part_path)
            .map_err(|e| format!("Couldn't write {}: {e}", part_path.display()))?;
        let fresh = file.metadata().map(|m| m.len() != *size).unwrap_or(true);
        let done = if fresh { HashSet::new() } else { done };
        if fresh {
            // ponytail: no disk-space check up front; set_len below fails straight away when the drive is too
            // small, before anything is downloaded.
            file.set_len(*size).map_err(|e| match e.raw_os_error() {
                Some(39 | 112) => format!("Not enough free disk space for {what}. It needs {:.1} GB.", total as f64 / 1e9),
                _ => format!("Couldn't write {}: {e}", part_path.display()),
            })?;
        }
        // Emptied first when starting over: an append-only handle can't be truncated on Windows (Access denied).
        if fresh {
            fs::write(&list_path, "").map_err(|e| format!("Couldn't write {}: {e}", list_path.display()))?;
        }
        let pieces = OpenOptions::new().create(true).append(true).open(&list_path)
            .map_err(|e| format!("Couldn't write {}: {e}", list_path.display()))?;
        for p in 0..size.div_ceil(PIECE) {
            if done.contains(&p) {
                have += piece_len(*size, p);
            } else {
                queue.push_back((i, p));
            }
        }
        parts.push(Part { url: format!("{}/{name}", model.base_url), size: *size, file, pieces: Mutex::new(pieces) });
    }

    let parts = Arc::new(parts);
    let done = Arc::new(AtomicU64::new(have));
    let agent = connections(WORKERS)?;

    let progress = Progress::start(model, app.clone(), done.clone(), total);
    let mut last_error = String::new();
    for round in 1..=ROUNDS {
        if queue.is_empty() {
            break;
        }
        if round > 1 {
            let wait = (3 * round).min(30);
            log::warn!("Ivy: {what}, round {round}: {last_error}");
            progress.pause(&format!("Connection dropped. Trying again in {wait} seconds."));
            std::thread::sleep(Duration::from_secs(wait as u64));
            progress.resume();
        }
        let work = Arc::new(Mutex::new(std::mem::take(&mut queue)));
        let failed = Arc::new(Mutex::new((VecDeque::new(), String::new())));
        let workers: Vec<_> = (0..WORKERS)
            .map(|_| {
                let (work, failed, parts, done, agent) = (work.clone(), failed.clone(), parts.clone(), done.clone(), agent.clone());
                std::thread::spawn(move || loop {
                    let Some((i, p)) = work.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else { break };
                    let part = &parts[i];
                    match fetch_piece(&agent, part, p, &done) {
                        Ok(()) => {
                            let _ = writeln!(part.pieces.lock().unwrap_or_else(|e| e.into_inner()), "{p}");
                        }
                        Err(e) => {
                            let mut f = failed.lock().unwrap_or_else(|e| e.into_inner());
                            f.0.push_back((i, p));
                            f.1 = e;
                        }
                    }
                })
            })
            .collect();
        for w in workers {
            let _ = w.join();
        }
        let mut f = failed.lock().unwrap_or_else(|e| e.into_inner());
        queue = std::mem::take(&mut f.0);
        last_error = std::mem::take(&mut f.1);
    }
    progress.stop();
    if !queue.is_empty() {
        log::error!("Ivy: {what}: {last_error}");
        return Err("The download did not finish. Check your internet connection. The finished part is kept.".to_string());
    }

    for (part, (name, size, sha)) in parts.iter().zip(&todo) {
        let part_path = dir.join(format!("{name}.part"));
        let list_path = dir.join(format!("{name}.16.pieces"));
        model.set(app, Status { state: "verifying", done: 0, total: *size, speed: 0.0, message: String::new() });
        let hash = sha256(&part.file, *size, |n| {
            if n % (64 << 20) < (1 << 20) || n == *size {
                model.set(app, Status { state: "verifying", done: n, total: *size, speed: 0.0, message: String::new() });
            }
        })?;
        if hash != *sha {
            let _ = fs::remove_file(&part_path);
            let _ = fs::remove_file(&list_path);
            return Err(format!("{name} arrived damaged and was deleted. Download it again."));
        }
        let _ = part.file.sync_all();
        let final_path = dir.join(name);
        let _ = fs::remove_file(&final_path);
        fs::rename(&part_path, &final_path).map_err(|e| format!("Couldn't finish {name}: {e}"))?;
        let _ = fs::remove_file(&list_path);
        let _ = fs::remove_file(dir.join(format!("{name}.pieces"))); // until 0.4.0
    }
    Ok(())
}

/// Keeps every connection open for the next piece: a new one starts slowly each time.
fn connections(n: usize) -> Result<ureq::Agent, String> {
    Ok(ureq::AgentBuilder::new()
        // Windows' own TLS and certificate store, like curl.exe: antivirus "web shields" that check HTTPS
        // install their own root certificate there, and a built-in list of roots would reject them.
        .tls_connector(Arc::new(native_tls::TlsConnector::new().map_err(|e| e.to_string())?))
        .try_proxy_from_env(true)
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(30))
        .max_idle_connections(2 * n)
        .max_idle_connections_per_host(n)
        .user_agent(concat!("Ivy/", env!("CARGO_PKG_VERSION")))
        .build())
}

fn piece_len(size: u64, p: u64) -> u64 {
    PIECE.min(size - p * PIECE)
}

/// One range request, written in place. On failure the piece's bytes come back off the progress count, and
/// the whole piece is fetched again later.
fn fetch_piece(agent: &ureq::Agent, part: &Part, p: u64, done: &AtomicU64) -> Result<(), String> {
    let from = p * PIECE;
    let end = from + piece_len(part.size, p);
    let resp = agent
        .get(&part.url)
        .set("Range", &format!("bytes={from}-{}", end - 1))
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => format!("the server answered {code}"),
            ureq::Error::Transport(t) => t.to_string(),
        })?;
    // 200 would be the whole file from byte 0, not this piece.
    if resp.status() != 206 {
        return Err(format!("the server answered {} instead of a piece", resp.status()));
    }
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 256 << 10];
    let mut pos = from;
    let result = 'piece: loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break if pos == end { Ok(()) } else { Err("the connection closed early".to_string()) },
            Ok(n) if pos + n as u64 > end => break Err("the server sent too much".to_string()),
            Ok(n) => n,
            Err(e) => break Err(e.to_string()),
        };
        let mut chunk = &buf[..n];
        while !chunk.is_empty() {
            let written = part.file.seek_write(chunk, pos);
            match written {
                Ok(w) => {
                    chunk = &chunk[w..];
                    pos += w as u64;
                    done.fetch_add(w as u64, Ordering::Relaxed);
                }
                Err(e) => break 'piece Err(format!("couldn't write to disk: {e}")),
            }
        }
    };
    if result.is_err() {
        done.fetch_sub(pos - from, Ordering::Relaxed);
    }
    result
}

fn sha256(file: &File, size: u64, mut progress: impl FnMut(u64)) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut pos = 0u64;
    while pos < size {
        let read = file.seek_read(&mut buf, pos);
        let n = read.map_err(|e| format!("Couldn't read the download back: {e}"))?;
        if n == 0 {
            return Err("The download is incomplete. Download it again.".to_string());
        }
        hasher.update(&buf[..n]);
        pos += n as u64;
        progress(pos);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Sends the status twice a second while pieces download.
struct Progress {
    stop: Arc<AtomicBool>,
    paused: Arc<Mutex<Option<String>>>,
    thread: std::thread::JoinHandle<()>,
}

impl Progress {
    fn start(model: &'static Model, app: tauri::AppHandle, done: Arc<AtomicU64>, total: u64) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let paused: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let (stop2, paused2) = (stop.clone(), paused.clone());
        let thread = std::thread::spawn(move || {
            let mut prev = done.load(Ordering::Relaxed);
            let mut speed = 0.0;
            while !stop2.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(500));
                let now = done.load(Ordering::Relaxed);
                let message = paused2.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let state = if message.is_some() { "retrying" } else { "downloading" };
                let just_now = now.saturating_sub(prev) as f64 * 2.0;
                speed = match message {
                    Some(_) => 0.0,
                    None if just_now > 3.0 * speed => just_now, // just (re)connected: catch up at once, or the time left starts far too long
                    None => 0.8 * speed + 0.2 * just_now,
                };
                prev = now;
                model.set(&app, Status { state, done: now, total, speed, message: message.unwrap_or_default() });
            }
        });
        Progress { stop, paused, thread }
    }

    fn pause(&self, message: &str) {
        *self.paused.lock().unwrap_or_else(|e| e.into_inner()) = Some(message.to_string());
    }

    fn resume(&self) {
        *self.paused.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Waits for the last report, so nothing it sends can land after the next state.
    fn stop(self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.thread.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How quick a real server sends over that many connections, one number per run, as what is still coming would slow the next one:
    /// `IVY_CONNECTIONS=16 [IVY_REWRITE=1] cargo test --lib --release download_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn download_speed() {
        let n: usize = std::env::var("IVY_CONNECTIONS").ok().and_then(|n| n.parse().ok()).unwrap_or(WORKERS);
        let model = if std::env::var_os("IVY_REWRITE").is_some() { &REWRITE } else { &SPEECH };
        let (name, size, _) = *model.files.last().unwrap();
        let path = std::env::temp_dir().join("ivy-download-speed.part");
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&path).unwrap();
        file.set_len(size).unwrap();
        let list = File::create(path.with_extension("pieces")).unwrap();
        let part = Arc::new(Part { url: format!("{}/{name}", model.base_url), size, file, pieces: Mutex::new(list) });
        let (agent, done, next) = (connections(n).unwrap(), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        for _ in 0..n {
            let (agent, part, done, next) = (agent.clone(), part.clone(), done.clone(), next.clone());
            std::thread::spawn(move || while fetch_piece(&agent, &part, next.fetch_add(1, Ordering::SeqCst) % size.div_ceil(PIECE), &done).is_ok() {});
        }
        std::thread::sleep(Duration::from_secs(4));
        let (a, t) = (done.load(Ordering::SeqCst), std::time::Instant::now());
        std::thread::sleep(Duration::from_secs(10));
        println!("{name}, {n} connections: {:.1} MB/s", (done.load(Ordering::SeqCst) - a) as f64 / t.elapsed().as_secs_f64() / 1e6);
    }
}
