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
fn first_highest_is_the_first_of_the_highest() {
    let slow = |s: &[f32]| {
        let (mut id, mut best) = (0, f32::NEG_INFINITY);
        for (i, &x) in s.iter().enumerate() {
            if x > best {
                (id, best) = (i, x);
            }
        }
        id
    };
    let mut r = 7u32;
    for n in [1, 15, 16, 17, 100, 151_936] {
        // Few different values, so that the highest comes several times.
        let mut s: Vec<f32> = (0..n).map(|_| { r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (r >> 26) as f32 - 40.0 }).collect();
        assert_eq!(first_highest(&s), slow(&s), "{n}");
        s[n / 2] = f32::NAN;
        assert_eq!(first_highest(&s), slow(&s), "{n} with a hole");
    }
    assert_eq!(first_highest(&[f32::NEG_INFINITY; 40]), 0);
}

fn try_nudge(eng: &LiteEngine, what: &str) {
    let _g = eng.inference_lock.lock().unwrap();
    if what == "p" {
        unsafe {
            let mut b = sys::llama_batch_init(1, 0, 1);
            *b.token = 198;
            *b.pos = 0;
            *b.n_seq_id = 1;
            *(*b.seq_id) = 1;
            *b.logits = 1;
            b.n_tokens = 1;
            sys::llama_decode(eng.lctx, b);
            sys::llama_get_logits_ith(eng.lctx, 0);
            sys::llama_batch_free(b);
        }
        seq_rm(eng, 1, -1);
        return;
    }
    thread_local!(static BUF: std::cell::Cell<sys::ggml_backend_buffer_t> = const { std::cell::Cell::new(std::ptr::null_mut()) });
    unsafe {
        if BUF.get().is_null() {
            let dev = sys::ggml_backend_dev_by_type(sys::GGML_BACKEND_DEVICE_TYPE_GPU);
            BUF.set(sys::ggml_backend_buft_alloc_buffer(sys::ggml_backend_dev_buffer_type(dev), what.parse::<usize>().unwrap() << 20));
        }
        sys::ggml_backend_buffer_clear(BUF.get(), 0);
    }
}

/// How long one-word passes take on a card that rested: IVY_REG_REST ms, five times.
#[test]
#[ignore]
fn card_wakes_up() {
    let eng = crate::lite::engine(&PathBuf::from(std::env::var("IVY_MODELS_DIR").unwrap()), false).expect("engine loads");
    warm_up(&eng).unwrap();
    let rest = std::env::var("IVY_REG_REST").ok().and_then(|v| v.parse().ok()).unwrap_or(6000);
    for _ in 0..5 {
        std::thread::sleep(Duration::from_millis(rest));
        let t = Instant::now();
        let mut at = Vec::new();
        while t.elapsed() < Duration::from_millis(700) {
            let p = Instant::now();
            try_nudge(&eng, "p");
            at.push(format!("{}@{}", p.elapsed().as_millis(), t.elapsed().as_millis()));
        }
        at.truncate(14);
        println!("ms per pass @ ms since start: {}", at.join(" "));
    }
}

/// The charger moves at every bad moment (Yash's test, 2026-12-25). IVY_COMBO=<gpu|cpu> is where Ivy is at the start,
/// IVY_REG_LIST the recordings, played at speaking speed after a rest in which the card falls asleep. However the model
/// moves, the text must stay the same and the wait short. ("At key release" and "while writing" are slow and can't happen in the app, where the
/// move waits for the dictation; the text must survive it anyway.)
#[test]
#[ignore]
fn charger_combinations() {
    let models = PathBuf::from(std::env::var("IVY_MODELS_DIR").unwrap());
    let start_cpu = std::env::var("IVY_COMBO").unwrap() == "cpu";
    let list = std::fs::read_to_string(std::env::var("IVY_REG_LIST").unwrap()).unwrap();
    let cpu = Arc::new(AtomicBool::new(start_cpu));
    let go = |cpu: &AtomicBool, models: &Path| {
        let t = Instant::now();
        crate::lite::move_engine(models, || cpu.load(Ordering::SeqCst), |e| { warm_up(e).unwrap(); }).unwrap();
        t.elapsed().as_millis()
    };
    let mut bad = 0;
    for clip in list.lines().filter(|l| !l.trim().is_empty()) {
        let raw = read_wav(Path::new(clip.trim()));
        let talk = Duration::from_secs_f64(raw.len() as f64 / SR as f64);
        let mut usual = (String::new(), 0);
        for (when, at) in [("never", None), ("just before the press", Some(-0.4)), ("mid-sentence", Some(0.5)), ("at key release", Some(1.0)), ("while writing", Some(1.02))] {
            cpu.store(start_cpu, Ordering::SeqCst);
            go(&cpu, &models);
            std::thread::sleep(Duration::from_millis(4200));
            let (c, m) = (cpu.clone(), models.clone());
            let mover = |wait: Duration| std::thread::spawn(move || {
                std::thread::sleep(wait);
                c.store(!start_cpu, Ordering::SeqCst);
                go(&c, &m)
            });
            let mover = match at {
                None => None,
                Some(s) if s < 0.0 => {
                    let h = mover(Duration::ZERO);
                    std::thread::sleep(Duration::from_millis(400));
                    Some(h)
                }
                Some(s) => Some(mover(talk.mul_f64(s))),
            };
            let t_press = Instant::now();
            let fed = Arc::new(Mutex::new(Some(Vec::<f32>::new())));
            let src = fed.clone();
            let session = LiveSession::start(crate::lite::loaded().expect("an engine"), Vec::new(), Box::new(move || src.lock().unwrap().clone()));
            let started = t_press.elapsed();
            while t_press.elapsed() < talk {
                let due = ((t_press.elapsed().as_secs_f64() * SR as f64) as usize).min(raw.len());
                let mut f = fed.lock().unwrap();
                let have = f.as_ref().unwrap().len();
                f.as_mut().unwrap().extend_from_slice(&raw[have..due]);
                drop(f);
                std::thread::sleep(Duration::from_millis(20));
            }
            *fed.lock().unwrap() = None;
            let on = if session.engine().is_cpu_mode { "processor" } else { "card" };
            let t = Instant::now();
            let (text, r) = session.finish(&raw, Duration::from_secs(60)).unwrap();
            let ms = t.elapsed().as_millis();
            if at.is_none() {
                usual = (text.clone(), ms);
            }
            let moved = mover.map_or(0, |h| h.join().unwrap());
            let ok = text == usual.0 && started < Duration::from_millis(50) && ms < if at.is_some_and(|s| s >= 1.0) { 2000 } else { usual.1 * 2 + 300 };
            bad += !ok as usize;
            println!("[{}] {:4.1} s speech on the {on}, charger moved {when}: {ms} ms after release (wait {} read {} write {}), text {}, model moved in {moved} ms",
                if ok { "ok" } else { "BAD" }, talk.as_secs_f64(), r.wait_ms, r.read_ms, r.write_ms, if text == usual.0 { "same" } else { "DIFFERENT" });
        }
    }
    assert_eq!(bad, 0);
}

/// With a quiet microphone, soft words were taken for a pause, and a long dictation was cut in the middle of them: 16 of 23 cuts in
/// ten recordings over a minute (2026-12-27).
#[test]
fn a_quiet_microphone_is_cut_where_a_loud_one_is() {
    let minute = read_clip(include_bytes!("../assets/one-minute.wav")).unwrap();
    let peak = minute.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    let [loud, quiet] = [0.7, 0.012].map(|p| minute.iter().map(|s| s * p / peak).collect::<Vec<f32>>());
    let far = |cut: &dyn Fn(&[f32], usize) -> usize| (20..=60).step_by(5).filter(|s| cut(&loud, s * SR).abs_diff(cut(&quiet, s * SR)) > SR / 10).count();
    assert_eq!(far(&|samples, limit| middle(&pause_for_cut(samples, samples, limit))), 0);
    assert!(far(&|samples, limit| middle(&pause_before(samples, limit))) > 2, "this recording doesn't show it");
}

#[test]
fn a_cut_through_a_correction_is_noticed() {
    for (before, after) in [("Send it to Anna.", "No, to Ben."), ("at seven", "Actually, make that eight"), ("Send it to Anna, sorry,", "to Ben."), ("on Monday, I mean", "on Tuesday")] {
        assert!(cut_a_correction(before, after), "{before} | {after}");
    }
    for (before, after) in [("Send it to Anna.", "Nobody else needs it."), ("That is all I know.", "Now the second point."), ("Buy a piano", "and some notes")] {
        assert!(!cut_a_correction(before, after), "{before} | {after}");
    }
}

#[test]
fn a_silent_part_stays_empty() {
    // Two seconds of syllables, then a room.
    let speech: Vec<f32> = (0..2 * SR).map(|i| if i / 1600 % 3 < 2 { (i as f32 * 0.3).sin() * 0.3 } else { 0.0 }).collect();
    let mut x = 1u32;
    let room: Vec<f32> = (0..20 * SR).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); (x >> 16) as f32 / 65536.0 * 0.02 - 0.01 }).collect();
    let whole = [speech.clone(), room.clone()].concat();
    assert!(anyone_speaks(&speech, &whole));
    assert!(!anyone_speaks(&room, &whole));
}

/// IVY_REG_WORDS: a file with what the speech model is told to listen for, one a line.
fn own_words() -> Vec<String> {
    std::env::var("IVY_REG_WORDS").map_or(Vec::new(), |f| std::fs::read_to_string(f).unwrap().lines().map(String::from).collect())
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
    let note = warm_up(&eng).expect("warm-up");
    println!("warm-up {} ms; {note}", t.elapsed().as_millis());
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
            let text = eng.transcribe(&normalized, &own_words(), timeout(raw.len())).unwrap_or_else(|e| format!("<error {e}>"));
            let ms = t.elapsed().as_millis();
            let name = name_of(c);
            let secs = raw.len() as f64 / SR as f64;
            println!("[base {}/{}] {name} {secs:.1}s audio -> {ms} ms: {text}", k + 1, todo.len());
            append_line(&out, &format!("{{\"clip\":{},\"secs\":{secs:.2},\"ms\":{ms},\"text\":{}}}", js(&name), js(&text)));
            if !cpu {
                // A running Ivy leaves a card that others keep over 80% busy for 2 s, so rest between clips.
                let rest = std::env::var("IVY_REG_REST").ok().and_then(|v| v.parse().ok()).unwrap_or(1000.max(ms as u64));
                // IVY_REG_NUDGE=<ms>:<p|MB>: while resting, a one-word pass or a fill of so many MB every so often.
                let nudge = std::env::var("IVY_REG_NUDGE").ok();
                let until = Instant::now() + Duration::from_millis(rest);
                while let Some(left) = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
                    let Some((every, what)) = nudge.as_deref().and_then(|n| n.split_once(':')) else {
                        std::thread::sleep(left);
                        break;
                    };
                    // <ms>+<lead>: without a break in the last `lead` ms, as if the key had been let go then.
                    let (every, lead) = every.split_once('+').unwrap_or((every, "0"));
                    let ms = |v: &str| Duration::from_millis(v.parse().unwrap());
                    if left > ms(lead) {
                        std::thread::sleep((left - ms(lead)).min(ms(every)));
                    }
                    try_nudge(&eng, what);
                }
            }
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
        let session = LiveSession::start(eng.clone(), own_words(), Box::new(move || src.lock().unwrap().clone()));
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
        // As in the app: the recorder wipes its buffer a few ms before `finish` is called.
        *fed.lock().unwrap() = None;
        std::thread::sleep(Duration::from_millis(10));
        let res = session.finish(&raw, timeout(raw.len()));
        let after_ms = t_end.elapsed().as_millis();
        let (text, rep) = match res {
            Ok(r) => r,
            Err(e) => (format!("<error {e}>"), LiveReport::default()),
        };
        let ok = text == base_text;
        fed_secs += secs;
        println!(
            "[{} {}/{}] {name} {secs:.1}s: live {after_ms} ms (wait {} read {} write {}) vs today {base_ms} ms | parts {} moved cuts {} | windows reused {} at end {} restarts {} | drafts {} accepted {}/{} passes {} tokens {}{}",
            if ok { "SAME" } else { "DIFF" }, k + 1, todo.len(),
            rep.wait_ms, rep.read_ms, rep.write_ms, rep.parts, rep.moved_cuts, rep.windows_reused, rep.windows_at_end, rep.restarts,
            rep.drafts, rep.accepted, rep.proposed, rep.passes, rep.out_tokens,
            if rep.note.is_empty() { String::new() } else { format!(" | note: {}", rep.note) }
        );
        if !ok {
            println!("    today: {base_text}\n    live:  {text}");
        }
        append_line(&out, &format!(
            "{{\"clip\":{},\"secs\":{secs:.2},\"same\":{ok},\"live_ms\":{after_ms},\"base_ms\":{base_ms},\"wait_ms\":{},\"read_ms\":{},\"write_ms\":{},\"parts\":{},\"reused\":{},\"at_end\":{},\"restarts\":{},\"drafts\":{},\"accepted\":{},\"proposed\":{},\"passes\":{},\"tokens\":{},\"note\":{},\"text\":{},\"base_text\":{}}}",
            js(&name), rep.wait_ms, rep.read_ms, rep.write_ms, rep.parts, rep.windows_reused, rep.windows_at_end, rep.restarts,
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

#[test]
#[ignore]
fn only_texts() {
    let eng = crate::lite::engine(&PathBuf::from(std::env::var("IVY_MODELS_DIR").unwrap()), false).expect("engine loads");
    println!("{:?}", warm_up(&eng));
    println!("MB {}", crate::gpu_monitor::own_vram_mb());
    let words = own_words();
    for l in std::fs::read_to_string(std::env::var("IVY_REG_LIST").unwrap()).unwrap().lines().filter(|l| !l.trim().is_empty()) {
        let c = read_wav(Path::new(l.trim()));
        let t = Instant::now();
        let text = eng.transcribe(&c, &words, Duration::from_secs(60)).unwrap();
        println!("TEXT {:5.1} s: {} ms: {text}", c.len() as f64 / SR as f64, t.elapsed().as_millis());
    }
    println!("MB {}", crate::gpu_monitor::own_vram_mb());
}
