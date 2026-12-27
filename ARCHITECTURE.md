# Ivy architecture

Ivy is an offline dictation app for Windows built with **Tauri v2** (Rust) and **React 19 / TypeScript**.
The interface runs in Microsoft WebView2 and only shows things and sends commands. Everything else
(microphone, the speech model, formatting, pasting into other apps) runs in the Rust core.

```mermaid
graph TD
    subgraph Frontend["Interface (WebView2, React + TypeScript)"]
        UI_MAIN["Main window (index.html, App.tsx)"]
        UI_CAPSULE["Dictation bar (capsule.html, CapsuleWindow.tsx)"]
    end

    subgraph Bridge["Tauri IPC"]
        INVOKE["invoke() commands"]
        EVENTS["events"]
    end

    subgraph Backend["Rust core (src-tauri/src)"]
        CORE["lib.rs: hotkeys, pipeline, history, settings, paste"]
        AUDIO["audio.rs: microphone (cpal), resampling, quiet-mic boost"]
        LITE["lite.rs: speech model via llama.cpp (Vulkan GPU or CPU)"]
        RULEBOOKS["rulebooks/: deterministic formatting"]
        REWRITE["rewrite.rs: Grammar and Formal, second model"]
        GPU["gpu_monitor.rs: load and memory of the graphics card, power"]
        HOTKEY["modifier_hotkey.rs: Ctrl + Shift hotkey"]
    end

    UI_MAIN --> INVOKE --> CORE
    UI_CAPSULE --> INVOKE
    CORE --> EVENTS --> UI_MAIN
    EVENTS --> UI_CAPSULE
    CORE --> AUDIO
    CORE --> LITE
    CORE --> RULEBOOKS
    CORE --> REWRITE
    CORE --> GPU
    CORE --> HOTKEY
```

## How a dictation flows

1. The hotkey starts recording (`audio.rs`). Audio stays in memory.
2. On release, the silence gate (`rulebooks/hallucinations.rs`, stage A) drops recordings with no voice.
3. `lite.rs` runs Ivy's speech model (Qwen3-ASR-1.7B fine-tuned for dictation, GGUF, through llama.cpp's
   mtmd audio support). It hears the speech and writes clean text, with self-corrections applied, in one pass.
4. The rulebooks format that text: spoken commands, numbers, tech terms, names, wording, typography.
5. `own_words.rs`: the personal dictionary fixes spellings of names and jargon that the model just missed, never an
   ordinary word. Then Snippets replace trigger phrases with their saved text.
6. `lib.rs` pastes through the clipboard, but only if the window you dictated into still has focus. The
   clipboard is marked so Windows leaves it out of clipboard history, and your previous clipboard is restored.
7. The slider (Original, Grammar, Formal) stays up for a few seconds. A pick runs the text Ivy typed through a second
   model (`rewrite.rs`), checks that nothing was added or lost, takes the paste back and pastes the new version.
8. The audio buffer is overwritten with zeros. The recording and transcript are saved in History and
   deleted after 24 hours.

## Files

### Rust core (`src-tauri/`)

| Path | Purpose |
|---|---|
| `src/main.rs` | Entry point. Sets one WebView2 flag (autoplay for the capsule's sounds) and starts `app_lib::run()`. |
| `src/lib.rs` | App setup, tray, hotkeys, the dictation pipeline, IPC commands, settings, History, the paste. |
| `src/lite.rs` | Loads the speech model and transcribes. Picks GPU (Vulkan) or CPU. |
| `src/live.rs` | Transcribes while you are still talking, and gives the speed test its minute of speech. |
| `src/helper.rs` | The small helper model that guesses the next words, which the speech model then checks. |
| `src/audio.rs` | Microphone capture, resampling to 16 kHz, quiet-microphone boost. |
| `src/rulebooks/` | The formatting books (see [RULEBOOKS.md](RULEBOOKS.md)). |
| `src/own_words.rs` | The personal dictionary and Snippets: what counts as a near miss of a taught word, and where a saved text goes. |
| `src/rewrite.rs` | Grammar and Formal: loads the rewrite model on demand, writes, checks the answer, unloads after 5 idle minutes. |
| `src/model.rs` | Downloads both models, checks their SHA-256, resumes after a break, notices a damaged one. |
| `src/pc_test.rs` | Times one minute of speech and a rewrite on the processor and on the graphics card, once per version and driver, and says where Ivy runs best. |
| `src/store.rs`, `src/update.rs` | Whether this is the Microsoft Store version, and the update button of the other one. |
| `src/gpu_monitor.rs` | Watches how busy and how full the graphics card is, so Ivy steps aside for games; battery detection. |
| `src/pretend.rs` | For tests: `IVY_PRETEND_PC` makes Ivy work as on a PC with other memory, another card or a busy one. |
| `src/modifier_hotkey.rs` | The Ctrl + Shift hotkey, which Windows can't register as a normal hotkey. |
| `tauri.conf.json` | Windows, Content Security Policy (local content only), installer settings. |
| `capabilities/main.json`, `capsule.json`, `build.rs` | Which of Ivy's commands each of the two windows may use. A new command goes into `build.rs` and into the list of its window; a test in `lib.rs` compares them. |
| `deny.toml` | Which packages may be in the program (known holes, licences, sources), with a reason for every exception. |
| `installer/hooks.nsh` | Installer steps: bring the helper model, copy the speech model from next to the setup file, ask before deleting data on uninstall. |
| `vendor/llama-cpp-sys-2/` | Vendored llama.cpp bindings with Ivy's patches (search for "IVY PATCH"). |
| `data/en-80k.txt` | Word list that tells English from other languages before Formal (MIT). |
| `tests/fixtures/` | Synthesized test audio (no real voices). |

### Interface (`src/`)

| Path | Purpose |
|---|---|
| `App.tsx` | Main window: views, window controls, settings. |
| `CapsuleWindow.tsx`, `components/FloatingCapsule.tsx` | The dictation bar. |
| `components/HomeView.tsx` | Stats and activity. |
| `components/HistoryView.tsx` | Recent dictations: copy, retry, download the recording, delete. |
| `components/DictionaryView.tsx` | Personal dictionary and Snippets. |
| `components/HoneyControls.tsx`, `honey.ts` | The honey look: one WebGL shader, and every control made with it. |
| `components/SettingsView.tsx` | Hotkey, microphone, Performance, startup. |
| `components/FirstRunView.tsx` | First-run setup wizard with a microphone test. |
| `components/SetupProgress.tsx` | The download and the speed test, beside the setup's steps and in its last one. |
| `components/WhereIvyRuns.tsx` | The Performance choice with this PC's own times and memory, and the speed test. Its picture is six short films and three pictures (`assets/machines`). |
| `components/CardFans.tsx` | The turning fans of the graphics card in that picture: 32 small pictures (`fans.webp`), laid over it in one canvas that the whole app shares. |
| `components/MagnetLoader.tsx` | The setup's progress: magnetic liquid creeps round a ring. A film and a map (`assets/magnet`), laid together in a canvas. |
| `components/MagnetFinale.tsx` | The film at the setup's end: the liquid turns to gold and takes hold of the hardware Ivy recommends. |
| `components/ModelDownload.tsx` | Both models' download status, and the banner on Home. |

### Build and release

| Path | Purpose |
|---|---|
| `scripts/download-models.mjs` | For source builds: downloads the model from the GitHub release and checks its SHA-256. |
| `scripts/machines/` | Renders the films and pictures in `src/assets/magnet` and `src/assets/machines` with Blender 4.5 (`films.py` runs everything). Only needed to change them. |
| `scripts/package-installer.mjs` | Builds the installer and the release folder (setup + model files + `SHA256SUMS.txt`). |
| `.github/workflows/` | CodeQL, Gitleaks, cargo-deny and npm audit, Dependency Review, OpenSSF Scorecard, Clippy and the tests on Windows. |

## IPC commands

The interface calls these with `invoke()`. Commands that take a History `id` check it against a strict
allow-list (letters, digits, `-`, `_`) and confirm any file path stays inside Ivy's own audio folder.

| Command | What it does |
|---|---|
| `get_settings`, `save_settings` | Read and save settings (validated before saving). |
| `get_history`, `delete_history_entry`, `clear_all_history` | History. |
| `retry_transcription`, `extract_audio` | Act on one History entry. |
| `repaste_transcript` | Paste a History entry again (rate-limited, length-capped). |
| `get_user_stats` | Word counts and streaks (numbers only). |
| `start_manual_dictation`, `stop_manual_dictation`, `cancel_dictation` | Dictation from the interface. |
| `pause_ivy`, `resume_ivy`, `get_pause` | Pause Ivy. |
| `set_text_tone`, `warm_rewriter`, `aim_tone` | The slider: swap the pasted text for another version; load the model early, or start writing early. |
| `rewrite_model_status`, `download_rewrite_model` | The optional Grammar and Formal model. |
| `list_audio_input_devices` | Microphones. |
| `where_ivy_runs`, `test_this_pc`, `speed_test` | The Performance choices with their times and the memory they take, run the speed test again, and what it is doing at this moment. |
| `model_status`, `retry_model_download` | The speech model's download. |
| `check_for_update`, `install_update`, `is_store_app`, `open_store_page`, `open_support_page` | Updates and links. |
| `get_hotkey_problem` | Whether another program holds Ivy's shortcut. |
| `minimize_main`, `toggle_maximize_main`, `close_main`, `show_main_window`, `hide_capsule_window`, `set_wizard_active` | Windows. |

## Security and privacy

See [SECURITY.md](SECURITY.md) for the full model. In short: no network calls except the model downloads and **Check for updates**, a strict local-only Content
Security Policy, audio wiped from memory after each dictation, History deleted after 24 hours, and pastes
only into the window you dictated into.
