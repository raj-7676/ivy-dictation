//! Regression test for live reading. Run it twice, in two processes:
//!
//! 1. Baseline, exactly as the released app transcribes (single-sequence context, normal path):
//!    IVY_LEGACY_CTX=1 IVY_REG_PHASE=baseline cargo test --release --lib live::tests::live_regression -- --ignored --nocapture
//! 2. Live: the recording is fed in at speaking speed, then compared word for word with the baseline:
//!    IVY_REG_PHASE=live (same command)
//!
//! IVY_REG_CLIPS: folder of 16 kHz mono WAVs, searched recursively (default: the app's history audio).
//! IVY_REG_LIST: optional file with one WAV path per line (instead of the folder).
//! IVY_REG_OUT: results folder; results are appended per clip, and a rerun skips clips already done (crash-safe).
//! IVY_REG_PROGRESS: optional Markdown file rewritten after every clip.
//! IVY_MODELS_DIR: folder holding ivy-lite/ (default: src-tauri/models). IVY_REG_SPEED: feed speed (1 = real time).
//! IVY_REG_TAG: name of the live results file. IVY_REG_LIMIT: first N clips only.
//! IVY_THREADS and process affinity emulate a weaker CPU; IVY_LIVE_TOL_GAIN=0 IVY_LIVE_TOL_MEL=0 = exact mode.

use super::*;
use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};

fn read_wav(path: &Path) -> Vec<f32> {
    let mut r = hound::WavReader::open(path).expect("open wav");
    let spec = r.spec();
    assert_eq!(spec.sample_rate, 16_000, "{}", path.display());
    assert_eq!(spec.channels, 1, "{}", path.display());
    match spec.sample_format {
        hound::SampleFormat::Int => r.samples::<i16>().map(|s| s.unwrap() as f32 / i16::MAX as f32).collect(),
        hound::SampleFormat::Float => r.samples::<f32>().map(|s| s.unwrap()).collect(),
    }
}

fn js(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "wav") {
            out.push(p);
        }
    }
}

fn read_jsonl(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn append_line(path: &Path, line: &str) {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
    writeln!(f, "{line}").unwrap();
    f.sync_all().ok();
}

#[test]
fn drafts_are_off_by_default() {
    if std::env::var_os("IVY_LIVE_K").is_none() {
        assert_eq!(draft_k(), 0);
    }
}

#[test]
#[ignore]
fn live_regression() {
    let phase = std::env::var("IVY_REG_PHASE").unwrap_or_else(|_| "live".into());
    let models_dir = std::env::var("IVY_MODELS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models"));
    let out_dir = std::env::var("IVY_REG_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target-reg"));
    std::fs::create_dir_all(&out_dir).unwrap();
    let speed: f64 = std::env::var("IVY_REG_SPEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let tag = std::env::var("IVY_REG_TAG").unwrap_or_else(|_| phase.clone());
    let progress = std::env::var("IVY_REG_PROGRESS").ok().map(PathBuf::from);

    let mut clips: Vec<PathBuf> = Vec::new();
    if let Ok(list) = std::env::var("IVY_REG_LIST") {
        clips = std::fs::read_to_string(list).unwrap().lines().map(|l| l.trim()).filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    } else {
        let dir = std::env::var("IVY_REG_CLIPS").map(PathBuf::from).unwrap_or_else(|_| {
            PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join("app.ivy.dictation").join("audio")
        });
        walk(&dir, &mut clips);
        clips.sort();
    }
    if let Ok(n) = std::env::var("IVY_REG_LIMIT") {
        clips.truncate(n.parse().unwrap());
    }
    let name_of = |p: &Path| p.file_name().unwrap().to_string_lossy().to_string();

    // IVY_REG_GPU=1 runs the same test with the engine on the GPU.
    let cpu = std::env::var_os("IVY_REG_GPU").is_none();
    let eng = crate::lite::engine(&models_dir, cpu).expect("engine loads");
    let t = Instant::now();
    warm_up(&eng).expect("warm-up");
    println!("warm-up {} ms", t.elapsed().as_millis());
    let timeout = |n: usize| Duration::from_secs(60 + (n / SR) as u64 * 2);
    let started = Instant::now();

    if phase == "baseline" {
        let out = out_dir.join("baseline.jsonl");
        let done: HashSet<String> = read_jsonl(&out).iter().filter_map(|v| v["clip"].as_str().map(String::from)).collect();
        let todo: Vec<&PathBuf> = clips.iter().filter(|c| !done.contains(&name_of(c))).collect();
        for (k, c) in todo.iter().enumerate() {
            let raw = read_wav(c);
            let normalized = audio::normalize_audio(&raw);
            let t = Instant::now();
            let text = eng.transcribe(&normalized, &[], timeout(raw.len())).unwrap_or_else(|e| format!("<error {e}>"));
            let ms = t.elapsed().as_millis();
            let name = name_of(c);
            let secs = raw.len() as f64 / SR as f64;
            println!("[base {}/{}] {name} {secs:.1}s audio -> {ms} ms: {text}", k + 1, todo.len());
            append_line(&out, &format!("{{\"clip\":{},\"secs\":{secs:.2},\"ms\":{ms},\"text\":{}}}", js(&name), js(&text)));
            if let Some(p) = &progress {
                let _ = std::fs::write(p, format!(
                    "# Regression baseline (today's app)\n\nclip {} of {} done ({} done earlier)\nlast: {name} ({secs:.1} s) in {ms} ms\nrunning for {:.0} min\n",
                    k + 1, todo.len(), done.len(), started.elapsed().as_secs_f64() / 60.0));
            }
        }
        return;
    }

    let base: HashMap<String, (f64, u128, String)> = read_jsonl(&out_dir.join("baseline.jsonl"))
        .iter()
        .map(|v| {
            (
                v["clip"].as_str().unwrap().to_string(),
                (v["secs"].as_f64().unwrap(), v["ms"].as_u64().unwrap() as u128, v["text"].as_str().unwrap().to_string()),
            )
        })
        .collect();
    let out = out_dir.join(format!("{tag}.jsonl"));
    let done: HashSet<String> = read_jsonl(&out).iter().filter_map(|v| v["clip"].as_str().map(String::from)).collect();
    let todo: Vec<&PathBuf> = clips.iter().filter(|c| base.contains_key(&name_of(c)) && !done.contains(&name_of(c))).collect();
    let todo_secs: f64 = todo.iter().map(|c| base[&name_of(c)].0).sum();
    let mut fed_secs = 0.0;

    for (k, c) in todo.iter().enumerate() {
        let name = name_of(c);
        let (secs, base_ms, base_text) = base[&name].clone();
        let raw = read_wav(c);
        let fed = Arc::new(Mutex::new(Some(Vec::<f32>::new())));
        let src = fed.clone();
        let session = LiveSession::start(eng.clone(), Vec::new(), Box::new(move || src.lock().unwrap().clone()));
        // Feed the recording at speaking speed, about 20 ms at a time.
        let t0 = Instant::now();
        let mut pos = 0;
        while pos < raw.len() {
            let due = (t0.elapsed().as_secs_f64() * speed * SR as f64) as usize;
            if due > pos {
                let end = due.min(raw.len());
                fed.lock().unwrap().as_mut().unwrap().extend_from_slice(&raw[pos..end]);
                pos = end;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let t_end = Instant::now();
        // As in the app: the recorder stops and wipes its buffer about 50 ms before `finish` is called.
        *fed.lock().unwrap() = None;
        std::thread::sleep(Duration::from_millis(50));
        let res = session.finish(&raw, timeout(raw.len()));
        let after_ms = t_end.elapsed().as_millis();
        let (text, rep) = match res {
            Ok(r) => r,
            Err(e) => (format!("<error {e}>"), LiveReport::default()),
        };
        let ok = text == base_text;
        fed_secs += secs;
        println!(
            "[{} {}/{}] {name} {secs:.1}s: live {after_ms} ms (wait {} read {} write {}) vs today {base_ms} ms | windows reused {} at end {} restarts {} | drafts {} accepted {}/{} passes {} tokens {}{}",
            if ok { "SAME" } else { "DIFF" }, k + 1, todo.len(),
            rep.wait_ms, rep.read_ms, rep.write_ms, rep.windows_reused, rep.windows_at_end, rep.restarts,
            rep.drafts, rep.accepted, rep.proposed, rep.passes, rep.out_tokens,
            if rep.note.is_empty() { String::new() } else { format!(" | note: {}", rep.note) }
        );
        if !ok {
            println!("    today: {base_text}\n    live:  {text}");
        }
        append_line(&out, &format!(
            "{{\"clip\":{},\"secs\":{secs:.2},\"same\":{ok},\"live_ms\":{after_ms},\"base_ms\":{base_ms},\"wait_ms\":{},\"read_ms\":{},\"write_ms\":{},\"reused\":{},\"at_end\":{},\"restarts\":{},\"drafts\":{},\"accepted\":{},\"proposed\":{},\"passes\":{},\"tokens\":{},\"note\":{},\"text\":{},\"base_text\":{}}}",
            js(&name), rep.wait_ms, rep.read_ms, rep.write_ms, rep.windows_reused, rep.windows_at_end, rep.restarts,
            rep.drafts, rep.accepted, rep.proposed, rep.passes, rep.out_tokens, js(&rep.note), js(&text), js(&base_text)
        ));
        if let Some(p) = &progress {
            let all = read_jsonl(&out);
            let same = all.iter().filter(|v| v["same"].as_bool() == Some(true)).count();
            let live: f64 = all.iter().filter_map(|v| v["live_ms"].as_f64()).sum::<f64>() / 1000.0;
            let today: f64 = all.iter().filter_map(|v| v["base_ms"].as_f64()).sum::<f64>() / 1000.0;
            let left_min = (todo_secs - fed_secs) / speed / 60.0 * 1.15;
            let _ = std::fs::write(p, format!(
                "# Live regression: {tag}\n\nclips done: {} (this run {} of {})\nidentical text: {same} of {}\nwait after release, all clips so far: live {live:.0} s vs today {today:.0} s ({:.1}x faster)\nlast: {name} ({secs:.1} s) beta {after_ms} ms vs today {base_ms} ms, {}\nrunning for {:.0} min, about {left_min:.0} min left\n",
                all.len(), k + 1, todo.len(), all.len(), today / live.max(0.001), if ok { "SAME" } else { "DIFF" },
                started.elapsed().as_secs_f64() / 60.0));
        }
    }
    let all = read_jsonl(&out);
    let same = all.iter().filter(|v| v["same"].as_bool() == Some(true)).count();
    let live: f64 = all.iter().filter_map(|v| v["live_ms"].as_f64()).sum::<f64>() / 1000.0;
    let today: f64 = all.iter().filter_map(|v| v["base_ms"].as_f64()).sum::<f64>() / 1000.0;
    let audio: f64 = all.iter().filter_map(|v| v["secs"].as_f64()).sum();
    println!("\n=== LIVE REGRESSION ({tag}) ===");
    println!("identical text: {same}/{}", all.len());
    println!("audio {audio:.0} s | wait after release: live {live:.1} s total vs today {today:.1} s total ({:.1}x faster)", today / live.max(0.001));
}
