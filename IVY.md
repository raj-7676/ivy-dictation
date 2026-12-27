# IVY — Offline Voice Transcriber

**Status:** v0.4.1. Real hotkey dictation on Windows with one speech model: Ivy lite (Qwen3-ASR-1.7B fine-tuned by the lab; GPU via Vulkan, or CPU), which hears speech and writes clean text with self-corrections applied. Seven deterministic rulebooks format it. After a dictation, a slider (Original | Grammar | Formal) can rewrite the text with a second, optional model. Everything runs 100% locally. The Android app is in `android/`. **Last updated:** 2026-12-25.

A standalone, fully offline, source-available dictation app (MIT + Commons Clause: free to use, not for sale; public on GitHub). Hold a hotkey, talk, and clean text is pasted into whatever field has focus — the same idea as Wispr Flow, but 100% local and free, with nothing ever leaving the machine.

| | |
|---|---|
| Lives in | `Downloads/IVY_Transcriber` — standalone repo, no Friday/`jarvis_v2` code or dependency |
| License | MIT + Commons Clause (free to use, not for sale); model: Apache 2.0 + Commons Clause |
| Stack | Rust + Tauri v2 + React 19/TypeScript. Windows; the Android app (Kotlin) is separate (§19) |
| Speech & cleanup | Ivy lite: Qwen3-ASR-1.7B fine-tuned (Apache-2.0), one GGUF + mmproj, Vulkan GPU or CPU (§4) |
| Formatting | 7 deterministic rulebooks (<1ms, §8); Grammar and Formal by the optional rewrite model (§9) |
| Network | Only for updates and for downloading a model when asked; dictation makes no network calls |

---

## 0. Session handoff (read first)

Chat history does not persist between sessions. This file is the persistent memory of what has been decided and built.

**Yash's standing rules**
- **Nothing may be a gimmick.** No seeded demo data, no invented numbers, no control that only simulates success. Anything visible is a claim about what the app does, including UI copy, installer text and README.
- **One speech model only** (Yash, 2026-10-06): Ivy lite on every PC, GPU or CPU. Voxtral and Whisper were removed after lite won Yash's blind paragraph test (round 2: lite 14 of 17 paragraphs, Voxtral 3). Never propose 7B+ models or a second speech model. The rewrite model (§9) is not one: it only works on text, after a dictation, when asked.
- **Work on the real app,** not previews or mockups.
- **Animations run at 60 pictures a second or more on every PC,** 45 at the very least (Yash, 2026-12-25). 30 looked "very very laggy". Never lower the rate to save work.
- **Git: commits on a branch are fine, only when Yash says.** Never push to origin without asking.
- **After every change,** build, deploy to both exe locations, and relaunch (§18), so Yash never tests stale code.

**Where things stand (2026-12-27, 0.4.1)**
- **Ivy lite is the only speech engine** (`lite.rs`). Model files: `src-tauri/models/ivy-lite/` (§4). It applies the speaker's self-corrections in its single pass.
- **Live reading** (`live.rs`): the recording is read in 8 s windows while the user still talks, so less is left to do after release (§7).
- **Original | Grammar | Formal** (`rewrite.rs`, §9) replaced Touch Up and the three tones on the Tone screen.
- **Honey** (`src/honey.ts`): one WebGL shader draws every overlay, button, switch and slider (§13).
- **Windows and Android only** (Yash, 2026-12-24). The Linux port and the never released Mac port are out of this branch; the last Linux version is 0.3.1.
- **Performance (where Ivy runs) is the only runtime choice** (Yash, 2026-12-26): Both together, Processor or Graphics card, set by Ivy itself from the times it measured on this PC (§6). On battery Ivy uses the processor.
- **Two channels, same version:** the setup exe on GitHub and the Microsoft Store package (§17).
- **Test suite:** `cargo test --release --lib` (see the verification table).

---

## 1. What Ivy is / isn't

- **Is:** a small background utility. Hotkey down, record, hotkey up, transcribe, clean, paste. 100% offline, works across apps on Windows.
- **Isn't:** a Friday module, a meeting note-taker, or cloud-backed in any way. Macs and Linux aren't supported.

## 2. Interaction flow & hotkeys

- **`Alt+Space`:** hold for push-to-talk (release stops). Double-press (up to a second between the taps) for hands-free recording; the next press stops it. Every session is saved to History.
- **`Alt+V`:** paste the latest transcript into the focused window. Covers both "no text field was detected" and "the app swallowed the auto-paste".
- **No undo key:** `Alt+B` (undo the last paste) was removed in 0.2.0 at Yash's request; the target app's own `Ctrl+Z` does the same.
- **Single Key mode** offers Caps Lock. A bare Right/Left Alt can't be registered (see §5).
- **On battery:** Ivy forces CPU (`GetSystemPowerStatus`), and returns to the configured mode when the charger is plugged back in. The monitor thread sees the change within 2 s, unloads both models and loads the speech model on the other device (`Event::Power`, since 0.4.1; before, the models stayed on the graphics card until the next dictation). A dictation always ends on the device it began on: changing over mid-sentence read everything again, 12.4 s for 28 s of speech.
- **Autostart:** Windows Run key via `tauri-plugin-autostart`. Autostart launches to the tray; a manual launch shows the window.

## 3. Platform, stack, hardware target

- **Rust core, Tauri v2,** WebView2 frontend (Vite + React 19 + Tailwind 4).
- **Windows APIs used:** `GetForegroundWindow`, `SendInput`, `GetSystemPowerStatus`, DXGI.
- **Android** is its own app (`android/`, Kotlin), with smaller models.
- **Hardware rule:** every model and feature must stay usable on a CPU-only, low-RAM PC. Yash's RTX 4060 is the test machine, not the target.

## 4. Models

**Ivy lite (the only engine)**
- **Base:** Qwen3-ASR-1.7B (Qwen, Apache-2.0): Whisper-style audio encoder + Qwen3 decoder. Fine-tuned by the lab (IVY_decision_lab, `train_lite2.py`) to write what the speaker MEANS: self-corrections applied, fillers dropped, numbers in dictation style. Lite v2 = a 50/50 weight blend of lab rounds 1 and 3 (`blend_lora.py`), merged into the base.
- **Files** (`src-tauri/models/ivy-lite/`, git-ignored): `ivy-lite-Q8_0.gguf` (1.83 GB, language model, fine-tune merged in: no LoRA, no runtime switching), `mmproj-ivy-lite-f16.gguf` (0.64 GB, audio encoder + projector). The golden clips (Yash's voice) were deleted on 2026-10-06 for privacy, so `test_lite_golden_set_gpu` and the quiet-mic test skip themselves; a backup of the model is in `D:\Dev\qasr-gguf\ivy-lite2-*`.
- **Runtime:** `llama-cpp-2` + `mtmd` (projector type `QWEN3A`), Vulkan GPU (`n_gpu_layers = 99`) or CPU (`0`).
- **Prompt** (must match training token for token; `instruction_matches_training_prompt_exactly`):
  `<|im_start|>system\n{INSTRUCTION}<|im_end|>\n<|im_start|>user\n{MEDIA_MARKER}<|im_end|>\n<|im_start|>assistant\nlanguage English<asr_text>`
  with `{INSTRUCTION}` = `Write what the speaker means, ready to paste: apply their own corrections, keep every other word.` plus ` Words that may appear: a, b.` when the personal dictionary has words or there are snippets (their triggers).
- **Silence:** outputs EMPTY text for silence or room noise (trained on purpose). Empty means "nothing was said".
- **It can't write from text** (no audio in -> empty out), which is why Grammar and Formal need a model of their own.

**Helper model (optional: without its file Ivy writes one word per pass)**
- `ivy-helper-Q4_K_M.gguf` (207 MB, next to the speech model): [Qwen3-ASR-1.7B-dflash2](https://huggingface.co/wilsonzheng0327/Qwen3-ASR-1.7B-dflash2) (Apache-2.0), a "DFlash2" draft with 5 layers. It reads three of the speech model's layers and guesses the next 7 words in one pass; the speech model checks all of them in one pass of its own (`helper.rs`, `tools/mtmd/ivy-helper.cpp`). About 5 words come out of each pass, and every word is still the speech model's own choice. Inside its block of 8 the helper may only look back (that is how it was trained); llama.cpp's own `dflash.cpp` lets it look both ways, which costs 7% of the words per pass. At start `keep_helper_if_good` (live.rs) keeps it only where it is faster and the practice text stays the same.
- **When it is used:** on a graphics card only if a practice sentence is written faster with it (`keep_helper_if_good`: with and without by turns, two rounds, so that another program on the card slows down both). Once it was slower twice, or changed the text, engines are loaded without it until Ivy restarts (`helper_paid`). On a processor only with VNNI instructions (Intel since 2021, AMD since Zen 4).
- Tests: `IVY_HELPER` = another file, or `0` for none; `IVY_GUESS` = words per guess.

**Rewrite model (optional, §9)**
- `ivy-rewrite-Q4_K_M.gguf` (2.74 GB, based on Qwen3.5-4B, Apache-2.0, see THIRD_PARTY_NOTICES.md). Downloaded from Hugging Face only when the user asks, because it is over GitHub's 2 GB limit for one file. Size and checksum are fixed in `model.rs` (`REWRITE_FILES`).

## 5. Known traps (read before touching related code)

**Paste, focus and keyboard**
- **Alt-modified global hotkeys open the focused app's menu.** `RegisterHotKey` swallows the Space/V/B, so the app sees Alt pressed and released alone. Win11 Notepad and Office then show KeyTips (rows of spaced-out letters) and eat the synthetic `Ctrl+V` that follows. `SendInput` still reports success, so Ivy believed it had pasted. Fix: `suppress_alt_menu()` taps the unassigned VK `0xE8` on every hotkey press while Alt/Win is down (AutoHotkey's `#MenuMaskKey` trick).
- **A shortcut can be taken by another program, for a while.** `register_when_free` asks again every 2 s, takes the key once it is free and clears the warning (`ivy://hotkey-problem`). In the setup the warning lies over the logo and takes no room, or the last step would have to be scrolled. A second copy of Ivy never causes this: single-instance hands over to the first one.
- **A physically held Alt merges into the synthetic keys** (`Ctrl+Alt+V` = `WM_SYSKEYDOWN`, which text boxes ignore). `release_held_modifiers()` waits up to 350ms for release, then sends explicit key-ups. Send `Ctrl`/`V` down/up as one atomic `SendInput` batch.
- **Never steal focus.** Overlays use `SW_SHOWNA` plus `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`. Send the keystroke before showing any confirmation UI.
- **The capsule must not show over the wizard, and must work everywhere else.** `bridge_capsule_show` (the single choke point) hides it only when `WIZARD_ACTIVE` (set by `FirstRunView.tsx` via `set_wizard_active`) **and** the main window is focused. Mount alone isn't enough: closing the window to the tray keeps the wizard mounted.
- **The foreground check is a 300ms poll, not a single snapshot.** A brief flicker from the capsule itself used to count as an app switch. Re-check focus right before the keystroke; the slider's swap can come many seconds after the paste.
- **Explorer/desktop pass foreground checks but discard typing** (`is_explorer_shell`). Elevated windows can't receive injected input at all (UIPI).
- **Restore the clipboard conditionally.** Wait 800ms, then restore only if the clipboard still holds Ivy's text. A short delay races slow apps. Pastes can come closer together than that (dictate, then a tone): `borrow_clipboard`/`return_clipboard` keep the user's own clipboard across them, and only the newest paste gives it back. An older timer once put the previous text back between set and `Ctrl+V`.
- **A browser answers "no text box" for its first ~50 ms.** Chromium apps start describing their page only when first asked (UI Automation). `has_text_focus` is asked at key press and repeated up to 10 times.
- **Slate (Discord) reads the page's selection at most every 100 ms.** `select_pasted` waits 150 ms before the paste, else the new text lands after the old.
- **The no-text-field fallback never touches the real clipboard.** The text waits in `MANUAL_PASTE_TEXT`. Overwriting it once silently destroyed a copied API key.
- **Never open the mic twice.** A WebView2 `getUserMedia` on the same device while cpal records delayed and zeroed Ivy's capture. UI meters use `ivy://mic-level` from Rust's recorder.
- **cpal `Xrun` ("buffer underrun or overrun") is not a failure.** It's WASAPI's DATA_DISCONTINUITY flag and fires on good recordings. Don't build error messages on it.
- **Some mics output zeros for ~400ms after the stream opens** (Yash's Realtek does). Holds shorter than that are silence, and the start of every dictation loses that much audio.
- **`global-hotkey` 0.8 has no VK mapping for bare `AltLeft`/`AltRight`** — a platform limit, so the option was removed. `describe_register_failure()` string-matches the plugin's single error variant so users see an honest message.
- **Time-based hotkey rate limits break double-press.** A 150ms limiter silently swallowed fast taps. The `STARTING_DICTATION` compare-exchange is the real guard.

**Text processing**
- **Unicode byte offsets:** an offset found in a `.to_lowercase()` copy isn't valid in the original string (Turkish İ). Verify the char boundary and the matched text in the original before slicing.
- **Space-gated find/replace rules** (`" cuz "`) never match at the start or end of the utterance. Pad the input with spaces, run the table, then trim.
- **`clean_typography_and_spacing` must not glue a file extension onto the previous word.** `collapse_space_before_period` only pulls a sentence period left.
- **Rules written for spelled-out numbers miss a model's digits.** The currency rule needed a digit path ("500 rupees" → ₹500). "pounds" is excluded because it usually means weight.
- **The dimension rule (`NUM by NUM`, Rule 15) must reject a second token with trailing letters, not just strip them.** "500 by 5pm" used to match as a dimension and silently eat "pm", producing "500x5". Fixed 2026-09-28: it now requires everything before the token's trailing punctuation to be digits.

**Model engine**
- **The lite prompt must match training token for token** (§4). Don't add `<|audio_start|>`/`<|audio_end|>` yourself: mtmd adds them for `QWEN3A`. Tokenize with special-token parsing ON and BOS OFF (Qwen has no BOS).
- **The lite model ignores prompt changes for style:** with an empty or "word for word" instruction it still applies corrections. A verbatim mode would need the base model, not a prompt.
- **llama.cpp vs PyTorch on long audio:** 100-word greedy outputs never match PyTorch word for word (short clips match 60/60), and the 103 paragraph traps swing about ±4. Checked 2026-10-06: not quantisation (F16/BF16 give the same) and not windowing (mtmd's qwen3a already splits audio into 8 s windows like `n_window_infer`). Judge the GGUF on its own scores.
- **Never give the model the pause-squeezed audio** from `prepare_audio`: squeezing pauses dropped the end of long dictations (Task 6 Bug B). Stage A is only the speech/no-speech gate now.
- **The vendored `llama-cpp-sys-2` keeps the `IVY PATCH`** (no Voxtral audio avg-pooling, `tools/mtmd/clip-model.h`). Voxtral is gone, so it no longer matters, but keep it when bumping the crate unless the vendor is replaced.

- **Checking several words at once must add up exactly like one word at a time,** or the text changes. Three places in llama.cpp didn't, all marked `IVY PATCH`: Vulkan rounds a pass of 2-8 words to 8 bits (1.3% of the words changed), adds up larger ones in half precision, and the processor's attention splits its sums for single words once a recording is over 35 s. After a llama.cpp update, compare the texts with and without the helper again (`live_regression`).
- **The audio encoder runs in 8 bits on a processor** (made from the 16-bit file while loading, `clip.cpp`). On 73 LibriSpeech recordings it made 55 word errors of 1,150 instead of 54, and 69 texts were the same. On the graphics card it stays in 16 bits.

**Speed and graphics** (measured on an RTX 4060 laptop and an i7-13620H)
- **Two copies of Ivy don't fit on an 8 GB card.** Windows then keeps moving the models to ordinary memory and back, and everything takes 4-5x longer while the card shows 100%. Quit Ivy before speed tests on the card.
- **Windows may move Ivy to the slow, power-saving cores.** A program without a window in front counts as background work (EcoQoS), and dictation got 1.4x to 100x slower when those cores were busy. `live::opt_out_of_power_throttling` asks for normal speed.
- **A graphics driver update throws away the GPU programs** the driver had built, and the connection made by the old driver is dead for the life of the process. The first dictation then took 5-9 s, or ended Ivy. `warm_up` practises with real speech at start, and `watch_graphics_driver` restarts Ivy out of sight once nothing is going on.
- **The model must not hold up the screen.** `live::let_the_screen_go_first` puts Ivy's GPU work at idle priority (needs hardware-accelerated GPU scheduling), and `small_memory_blocks` takes graphics memory in 16 MB pieces: one 256 MB piece froze the whole screen for 60 to 270 ms.
- **`available_parallelism` ignores processor affinity on Windows.** To try Ivy as a weaker PC, set `IVY_THREADS` as well as the affinity; both models follow it (`lite::threads`).
- **A built-in graphics chip can be far faster than a weak processor.** On two slow cores a 4 s clip took 12.7 s; on the Intel UHD chip beside them 2.0 s, with 3.8 GB of shared memory (2026-12-25).
- **The processor's time limit must be generous.** At 60 s + twice the recording, one slow core came within 2 s of losing a 33 s dictation (§7).

**Rendering, platform and build**
- **Outset `box-shadow` on a transparent DirectComposition surface renders as a hard rectangle** (Skia premultiplication). Use a solid fill, an inset highlight and a 1px border instead.
- **The `TrayIconBuilder::build()` handle must be kept alive** (`app.manage`), or the icon vanishes.
- **`canonicalize()` prepends `\\?\`.** Canonicalize both sides before comparing paths.
- **Quiet microphones went EMPTY** (lite on clips peaking at 0.04-0.06). Peak-normalising to 0.7 (gain max 20x) fixed most (§10). Whatever looks for speech or pauses must work on the sound with that gain: without it, 16 of 23 cuts in ten long recordings went through the middle of a word at a peak of 0.02 (`pause_for_cut`, 2026-12-27). `cpal` doesn't request Windows raw capture mode, so mic-enhancement APOs vary per device.
- **NSIS:**
  - `IntCmp` has no "fall through" placeholder; use the 3-argument form.
  - `System::Int64Op` compares with `=`.
  - NTFS is case-insensitive, so a case-only rename of an output file is the same file.
  - `$PLUGINSDIR` doesn't reliably auto-delete; `RMDir /r` it on every exit path.
- **Build directory & Windows path limit:** Windows' 260-character limit can bite deeply nested CMake Vulkan shader files in `llama-cpp-sys-2` if the repo clone path is deep. Set `CARGO_TARGET_DIR` (e.g. `C:\Users\YASH\Downloads\ivytgt` on Yash's PC) to a short path to stay well below the 260-character ceiling. Deploying from the wrong folder shipped a days-old binary once — always verify target output timestamp.

## 6. Pipeline

hotkey → `audio.rs` capture (own thread) → 16kHz → `normalize_audio` (peak 0.7, max 20x) → Hallucinations stage A (speech gate only) → **lite `transcribe`** (full audio; >120 s split at pauses) → Hallucinations stage B (`clean_asr_text`) → `rulebooks::after_model` (commands, wording, numbers, tech, names, typography) → `own_words.rs` (dictionary, then snippets) → `paste_text` → history/stats → `ivy://dictation-complete`.

**Dictionary and snippets** (`own_words.rs`, 2026-12-27). The model is told the words and gets most right by itself; what follows only repairs near misses. An ordinary word (in the 80,000 of `data/en-80k.txt`, and not written like a name) is never changed, digits must be the same, addresses are left alone. Measured with 107 taught words: of 420 spoken ones 311 are right from the model, 374 after the repair (old code: 374 too, but it also turned 659 of the 80,000 English words into taught ones, and 45 words of 123 real dictations; now 0 and 0). Lab: `magnet/words.py` (real app). For Grammar and Formal, saved texts become `snippet_1` and come back afterwards. The window's own autofill is off in **both** windows: they share the switch, so the last one made decides.

**Performance: where Ivy runs** (`WhereIvyRuns.tsx` in the setup and in Settings; `hardware_mode`: `auto`, `both`, `cpu`, `card`; the old `gpu` is read as `auto`). Both: speech on the processor, Grammar and Formal on the card. Graphics card: everything on the card, 6.3 GB (Yash's plan; on 2026-12-27 he found that it wasn't so on 8 GB). Until the user picks, Ivy goes by its own advice (`pc_test::advice`): the card if a minute of speech takes the processor over 7.5 s and the card is at least a fifth quicker, or if RAM is short and the card has memory of its own. Otherwise by what this user does with Ivy (Yash, 2026-12-27: "We have to recommend based on the particular scenario that user have"): only speech to text, the card from 6 GB on; with Grammar and Formal, the card from 12 GB on (from 6 GB on in a PC with little RAM, under 11 GB as Windows counts it), both from 6 GB on. The processor in all other cases. `why` in `WhereIvyRuns.tsx` says the reason in a sentence. **Turning Grammar and Formal off** (`grammar_and_formal`): no slider and no second model, and no "Both" either, which would be the processor alone. The button is not a row of its own but in a bubble (`TonesNote`) right beside the line whose memory they take, which says how much, what they are for, and that speech to text doesn't need them (Yash, 2026-12-27: "beside the yellow line itself, explaining how and what. So if the user want to turn it off, he can just click that"; the model is iPhone Storage: bar, what is in it, "Enable", "Save 802 MB"). Yellow or red where memory is short, grey otherwise. The bar shows speech paler and their part full, which fades while the pointer is on the button. The same spot turns them on again, and nothing in the panel changes its place between the choices. Picking the recommended choice saves `auto`, so it moves along when the recommendation does. `card_is_off` (no card, battery, busy, failed) overrides every choice for as long as it lasts. In Settings the picture stands beside what is good and what is not about the choice (`Advice`): whom it suits (`suits`), the two times, the RAM and the graphics memory it takes, against what this PC has and what other programs use right now. Green, yellow and red as in games' settings, each with a sign of its own (Yash, 2026-12-27: "you have to tell the user what's best and what's not"). Without the download, Grammar and Formal are "not tested". Three looks were compared; a table of all three options (15 marks, nearly all green) said less than four lines about one. The setup shows the same in one line. "Run speed test" puts the setup's ring in the place of the machines and ticks off the steps.

**What each choice takes** (`needs` in lib.rs, measured on 2026-12-27 with the lab's `magnet/memory.py`, as Task Manager shows it). RAM: speech 3.1 GB, Grammar and Formal 3.3, the window 0.2, the driver 0.3 once the card works. Card: speech 3.3 GB, Grammar and Formal 3.0. Grammar and Formal leave the memory 5 minutes after their last use.

**Both models on one card.** Up to 2026-12-27 Ivy took an 8 GB card for too small, from a measurement two days older, when the models were larger. `both_on_the_card` (rewrite.rs) measures it: on an RTX 4060 with 8 GB both take 6.2 GB, 7.0 of 7.8 GB with everything else, and are as fast as alone (speech 1.06 s for a minute). So from 8 GB on both stay there. They may fill the card to 97% (`BOTH_FULL`); beyond that the model for Grammar and Formal leaves first (`gpu_monitor`), and speech stays. **Taking turns** (`takes_turns`, `clear_card`, `speech_makes_way`, `load_speech` in lib.rs) is for cards under 8 GB, and for a card that is too full right now: speech leaves for a pick and comes back as soon as the overlay is gone, or with the next dictation, which always goes first. Whoever loads one of the two holds `TURN` and waits until the memory of the other is free; `load_speech` also waits for a model of Grammar and Formal that is still on its way to the card. Speech only leaves for a text that will really be rewritten there (`refusal`, `wants_card`). RTX 4060 (lab: `magnet/turns.py <exe> fill`): Grammar 1.1 to 1.4 s for 130 words, 2.5 s if the model has to be loaded first, 2.8 s in turns. On a slow drive, where a turn takes longer than the processor needs, the processor does it (`can_take_turns`).

**The test** (`pc_test.rs`): `live::minute` plays `assets/one-minute.wav` into a live session at four times speaking speed and times the wait after its end, two or three rounds, the middle one counts. The clip sounds like a laptop's microphone in a room (the clean one came out 0.3 s too good), and 0.12 s are added for closing the microphone and pasting. Then `rewrite::measure` times Grammar and Formal on 130 words, with the model in memory and without. Steps: speech on the processor, speech on the card (with a second engine for that time), then both jobs of the rewrite model if it is downloaded. Results are in `pc-test.json` beside the settings, made for one Ivy version, driver version and processor; a result from battery is replaced once the charger is in. A dictation or "Retry" interrupts a step, which then runs again; a pause, and for the card a game, ends it. A step that ended Ivy twice is left out (closing Ivy doesn't count, `leaving`). One that ended with an error is tried once more, at the next start (`failed`), and the card isn't tested any more once its driver was updated under Ivy (`driver_at_start`): that connection is dead, and the card would be written off for it. What changes while the test runs (charger in, game over) has it look once more at the end (`MORE`). While a step runs again, old numbers don't decide whether it may (`can_take_turns`). The step on the card needs 1 GB of free RAM, not 4: a PC that is short of memory is the very one that should know its card. It is left out where speech doesn't fit beside what is on the card (`gpu_monitor::speech_fits`), as on a 4 GB card that also draws the desktop. Other programs estimate from tables (llmfit) or show a class (Handy); SculptForge measures at first start and after driver updates like this. Checked in the real app on 2026-12-26 (i7-13620H, RTX 4060 Laptop; shown / one real minute of the same speech): processor 3.1 / 3.2 s, card 1.2 / 1.0 s, Grammar and Formal on the card 1.3 / 1.3-1.4 s, on the processor 5.7 / 5.8-6.5 s; four small cores 9.3 / 9.7 s. The whole test takes 1 min 45 s to 2 min 30 s, and a dictation in the middle of it was ready in 0.95 s. The test waits for a Grammar and Formal download that was asked for (`Model::is_coming`), also in the middle of a step (Yash, 2026-12-26: "let all the download complete and then start the test").

**Making room for other programs** (``gpu_monitor``, always on). Where Ivy uses the card, or still has to test it (`pc_test::needs_card`): when OTHER programs keep it (Windows ``GPU Engine`` counter, busiest engine, Ivy's own process excluded) at 80% or more for 2 s, or its memory is almost full, Ivy leaves it and works on the processor; back after a minute below 65%. Tested 2026-10-06 (92% load: switched, back 39 s after). A program that only fills the screen changes nothing. Until 2026-11-01 one put Ivy to sleep, with the hotkey off; Yash switched that off (people dictate into full-screen windows) and confirmed on 2026-12-27 that the load is enough. **What frees a model must really free it:** the model lives as long as anybody holds its `Arc`, so a live session never outlives its dictation (`start_live`, `cancel_dictation_internal`). Up to 0.4.0 one stray tap of the key kept 3 GB in use through every pause and every game.

## 7. Speech model (`lite.rs`)

- One `LiteEngine` (cached per GPU/CPU mode; `unload_engine` on a hardware switch or VRAM eviction).
- Greedy decoding, with the helper model's guesses checked up to 8 words at a time (§4), stop at `<|im_end|>`/`<|endoftext|>`, output cap 6 tokens per second of audio + 64, n_ctx 4096.
- A recording that is transcribed in one go is split every 120 s at most, in the longest pause of the last 20 s (`split_long_audio`). A correction spoken across a cut isn't merged (ponytail note in the code).
- Timeout scales with length: CPU 60 s + 20 s per audio second (`processor_limit`), GPU 30 s + 0.5 s per audio second.
- **Which model runs where** (Yash, 2026-12-25): see §6. Alone, the rewrite model goes onto the card only if at least a quarter of it stays free (`rewrite::fits_card`); with "Graphics card" both are there, or take turns on a card under 8 GB (§6).
- **Written in parts** (`PART_SECS` in `live.rs`): after 65 s, the text up to a pause between 40 and 60 s is written while the user goes on talking. If the first words after it correct the last ones before it, the cut moves back to an earlier pause (`cut_a_correction`). What is left after release is never more than about a minute. Processor, real app: 1 min 3.8 s, 2 min 2.2 s (15.8 before), 5 min 2.8 s (36.9 before). Wrong words on joined LibriSpeech recordings: 15 of 242 in parts and 16 in one go, 38 and 36 of 676.
- **Commas and full stops** (`with_capital`, `or_mark` in `live.rs`): the model writes a whole text in the style it begins with. Without a capital or a mark at the start it often wrote none at all: 15 of 60 of Yash's recordings, 7 of 24 one-minute LibriSpeech mixes. The first word now gets its capital form if the model knows one, and until the first mark is written, a mark wins if it is within 1.0 of the best word. 2 of 81 long recordings were left without any, and LibriSpeech stayed at 54 wrong words of 1,150.
- **Live reading** (`live.rs`): while the key is held, each full 8 s window is read into the model's memory. On release only the rest is read, then the text is written. If the final audio differs from what was read, the whole recording is read the normal way. Clips under 8 s gain nothing except the kept system prompt.
- `IVY_LIVE=0` turns live reading off; `live_tests.rs` (`live_regression`) compares both ways on saved recordings.

## 8. Rulebooks (`src/rulebooks/`, RULEBOOKS.md)

**Read RULEBOOKS.md before touching any rule.** Book 2 (disfluency) is gone: lite removes fillers itself.

- **Book 1, Hallucinations, outranks all.** Stage A: no voice → no text. Stage B on the model's text: bag of hallucinations, loops, impossible speaking rate.
- Books 3–8: spoken commands, numbers (digits; big round amounts with the scale word), tech, names and capitals, wording, typography.
- **Laws:** whole words only; never trade a spoken word for another (except the wording book's fixed list); when in doubt leave it as spoken; idempotent; fixed order; std-only and under 1 ms.

## 9. Original | Grammar | Formal (`rewrite.rs`, `set_text_tone`)

- The slider shows for 3 s after every real paste, and 1.2 s after the pointer left it or a version was written (7 s until 0.4.0, which Yash found annoying), together with "Pasted to…" above it (mode `tone`; the `pasted` badge alone is for pastes that cannot be swapped), and stays while the pointer is on it or a version is being written. "Original" always brings back the spoken words. Versions already written are kept for that dictation.
- The model runs in its own llama.cpp context, greedy, and is freed 5 minutes after its last use. It uses the card if the choice says so (§6) and there is room, else the processor. Moving the pointer onto the slider loads it.
- On the CPU three things save time. The prepared instructions are kept next to the model (`grammar.state`, `formal.state`, about 55 MB each, remade by every Ivy version). `write` checks the user's next 3 words along with each word it writes and takes wrong guesses back. And if the last dictation was changed with the slider, `write_ahead` writes the same version of the next one right after the paste.
- The checks at the end of `rewrite.rs` decide whether an answer may stand in for the user's words; a refused answer leaves the text alone. Formal is for English.
- The swap selects exactly the pasted words through UI Automation (`select_pasted`) and pastes over them, after a focus re-check, so text typed before or after stays. Terminals (console windows, xterm.js) get Backspaces; an app that doesn't show its text (Monaco without accessibility, Ace) gets `Ctrl+Z`, where typing after the paste is undone instead. History is updated.
- Times: a sentence takes about 0.3 s on an RTX 4060 and 1-4 s on an i7. On two slow cores: 26 s to load, then 8 s.
- **History titles** use `heuristic_title` (first 4-6 words, no AI).

## 10. Audio capture & gain (`audio.rs`)

- **Capture:** `cpal` on a dedicated thread (COM safety), resampled to 16kHz with `rubato`.
- **Gain:** peak-normalisation to 0.7, gain capped at 20x (Task 7, 2026-10-06). Left alone: true silence (peak < 0.01), already-loud audio (peak ≥ 0.7) and flat noise (peak/RMS < 1.6). It replaced the `dagc` AGC: on the lab's quiet clips peak-normalising recovered 4 of 5 empty outputs (`test_task7_quiet_microphones`).
- **Privacy:** samples are zeroized on every exit path.
- **Guards:** near-silent input (peak below `SILENCE_PEAK_THRESHOLD`) is discarded as silence. Recordings are capped at `MAX_DICTATION_SECS`.
- **Mic hot-plug:** the Settings mic list refetches on window focus and when the dropdown opens. The Rust side re-enumerates on every call.

## 11. Performance

Measured on Yash's RTX 4060 laptop GPU and Intel Core i7 (§23):
- **GPU (Vulkan):** 0.22 s (5 s clip), 0.33 s (15 s), 0.34 s (30 s); a 60 s paragraph 1.5-2.2 s. The speech model takes 3.2 GB of the card since 0.4.1 (3.7 before): no practice run for 30 s of audio (`warmup = false`) and room for 3,072 instead of 4,096 words and pieces.
- **CPU:** 1.95 s (5 s clip), 3.20 s (15 s), 4.88 s (30 s); a 60 s paragraph 11-22 s (about two thirds of it is the audio encoder).
- **0.4.1, whole recordings (nothing read while speaking):** on the graphics card 24 recordings of Yash's (387 s) took 8.4 s with the helper instead of 12.9 s, all texts the same; the card was busy for 8.2 s instead of 12.4 s and used 27% less energy. Read live, 10 recordings gave the same texts at 4.4 words per pass. The built-in Intel UHD chip gains about 6%. On the processor 8 recordings (151 s of speech) took 17.7 s instead of 50.8 s: listening 3.8 s (was 9.1), reading 5.0 s (22.6), writing 8.9 s (19.1). The processor numbers need VNNI instructions; older processors gain only from the faster convolutions.
- **0.4.1, helper looking back only, and sharing the card:** 24 recordings of Yash's (443 s): 15.9 s without the helper, 11.5 s with it as before, 10.0 s now (5.13 words per pass instead of 4.79), all texts the same. `ggml_vk_pace` (ggml-vulkan.cpp, switched on in `share_the_card`, lite.rs) hands the card at most two pieces of work, and one at a time in passes over 20 ms, each as large as the card does in 1.5 to 4 ms. A page beside Ivy on the Intel UHD chip: 77 -> 125 pictures a second, longest stop 195 -> 36 ms, Ivy alone 7% slower; no change on the RTX 4060. Smaller pieces without that limit (`GGML_VK_MAX_NODES_PER_SUBMIT`) changed nothing on either.
- **0.4.1, wait after key release in real use** (Yash's own dictations replayed at speaking speed, RTX 4060; log of the build before in brackets): 16.7 s of speech 0.26 s (0.44), 23.8 s 0.39 s (0.95), 40.4 s 0.58 s (1.36); processor 20.1 s 0.86 s (1.34). Tests that run recordings one right after the other can't show this, because the card never falls asleep in them. What changed: `Awake` in live.rs (card woken at key press, one word's pass a second while talking), `Recorder::stop` hands the recording over before the stream is closed (135 ms), `stop_worker` wakes the reader (0 to 150 ms), `lite::move_engine` (the old engine works until the new one is ready). Test for the charger: `charger_combinations` in live_tests.rs, 20 combinations, all texts the same.

## 12. Paste & clipboard (`lib.rs`)

- **`paste_text(text, target)`:**
  1. Poll the foreground for ≤300ms and require the hotkey-down window.
  2. Store the text in `MANUAL_PASTE_TEXT` (for Alt+V), then set the clipboard.
  3. Wait 60ms, re-check focus, and send `Ctrl+V`.
  4. Record `LAST_PASTE` (the target window, for the slider), then restore the clipboard conditionally after 800ms.
- **No matching window:** the text is held for Alt+V and the real clipboard is left alone. The capsule says "Copied", never "Pasted".
- **`paste_manual_clipboard` (Alt+V):**
  1. Validate the target (not the capsule, main window or Explorer).
  2. Swap the clipboard temporarily, run `release_held_modifiers`, re-check focus.
  3. Send `Ctrl+V`, then restore.
- **The shared hotkey handler** calls `suppress_alt_menu()` on every press (§5).

## 13. Capsule & UI design

- **Main chrome:** dark and flat. Fonts are Unbounded (titles) and Gabarito (everything else). Amber accent `#FF6B00` / `#FFA133`. The logo keeps its real orange and white, never recoloured.
- **Honey** (`src/honey.ts`, `HoneyControls.tsx`): one WebGL1 shader on a small canvas draws the overlay's voice, work, slider and badge states, and every button, switch, tab and slider in the window. It draws only while something moves, 60 to 110 pictures a second, and nothing at all when hidden. Without a usable graphics chip a plain shape is drawn instead.
- **The capsule** is one black pill with honey in it.
  - A compact pill centered on the monitor with the cursor. It is visible only while recording, writing, or offering the slider. Timer and app name sit at the bottom centre.
  - A real cancel (X) purges audio.
  - It is a separate entry point (`capsule.html`, `src/capsule-main.tsx`, `src/CapsuleWindow.tsx` state machine, `FloatingCapsule.tsx` rendering).
- **Settings changes** emit `ivy://settings-updated`, so the long-lived capsule re-reads settings (the manual-paste hotkey it shows).
- **`App.tsx` `handleUpdateSettings`** merges from `settingsRef`, not inside a setState updater. A deferred updater once left the merged value null and silently skipped the save. It saves once: a second `save_settings` within 100ms hits the backend rate limit.
- **WebView2 autoplay** is on (`--autoplay-policy=no-user-gesture-required` in `main.rs`): the capsule plays its sounds without ever being clicked. `RootErrorBoundary` wraps the app.

- **Very large text** (Windows > Accessibility > Text size) makes the window narrow for the page: 560 x 360 at 200 %. Below 640 the sidebar shows only its symbols, and a low window leaves out the setup's wordmark. The lab's `magnet/states.py` opens every page and every step in up to five sizes, with empty, enormous and broken data (111 pictures), and looks for text that is cut off or lies over other text.

## 14. Onboarding wizard (`FirstRunView.tsx`, `StageIndicator.tsx`)

- **It opens at once, with no intro of any kind** (Yash, 2026-12-26). `App.tsx` shows nothing until `get_settings` has answered, so it never flashes for someone who has done it.
- **7 stages:** 1 Shortcut, 2 No text box, 3 Tone, 4 Privacy, 5 Voice test, 6 Self-correction, 7 Performance. Both real-mic stages come late, because the speech model is still downloading in the first ones. Until it is there they say so, and can be skipped.
- **The first setup has to be finished** (Yash, 2026-12-26: "There should be no skip setup because this is required"). There is no button to leave it, the tray's Settings does not leave it either, and it is there again at the next start. A setup that is opened again later has "Close" instead. **Every step can be opened at any time** in the bar at the top, as with Next, also while the model is still downloading.
- **The drawn keys sound** when they are pressed (`keySound.ts`, recordings of real keys), and the shortcut plays the overlay's pop also while there is no model yet.
- **The first start's work shows beside the steps** (`SetupProgress.tsx`): the speech model's download, then Grammar and Formal if it was asked for by then, then the speed test (`pc_test.rs`, `speed_test`). Only what really happens is shown.
- **The last step waits for that work** (Yash, 2026-12-26: "we really have to make the user wait till the process is completed"), then shows the choices with every number. It doesn't wait for numbers that can't come: a test that ended without them (`tried`: battery, a game, a pause, too little memory) counts as done. Grammar and Formal are part of it only if asked for before the first measurement; asked for later, Ivy can be used meanwhile.
- **The ring** (`MagnetLoader.tsx`, picked by Yash, 2026-12-26) shows the share of the work that is done: black magnetic liquid creeps round a steel ring and closes it at 100%, while its spikes follow a small magnet that keeps circling, so something moves from the first second on. The percentage stands in the middle and always says what the picture shows. It never goes back, also when a dictation makes a test begin again, and it slows down while there is no connection. A few small files, rendered once with Blender (`scripts/machines/magnet.py`), are laid together in a canvas: a film without a beginning or an end with all of the liquid in its left half and none in its right half (`loop.mp4`, picture above, transparency below), and a map that says at which progress each pixel is reached (`heights.png`). So the progress is exact and not in steps, and nothing but the ring is painted, on whatever color lies behind it. Beside the steps it turns to gold and rests when everything is done (`done.webp`). If the PC cannot play films, the picture stands still and the progress still moves. Thrown out before: a live 3D floor of honeycomb (it used the graphics card that was being measured), a falling thread of honey ("is this a poop"), a globe, a bottle and a tube that fill with honey and break ("very unimpressive"), and the same liquid on a tower in a dish ("looks like Christmas tree", "something is there on a plate").
- **The ring's end** (`MagnetFinale.tsx`): the magnet makes one quick round and leaves gold behind, the spikes become arms, they take hold of what is recommended (one machine or both), and the ring sinks. Three films, `end-both`, `end-card` and `end-chip` in `assets/magnet`, 1424 x 800, as wide as the panel. It must start in the same moment as 100% (Yash: 5 seconds in between were too long): the loader closes the last bit until its film is at its first picture, which is the first picture of the end (`onTurn`). The film lies exactly over the loader and glides onto the picture of "Choose your hardware", which opens under it. It goes only when that glide is over; a tenth of a second earlier the card jumped by 2 pixels. It comes every time the last step is opened (Yash, 2026-12-26), also when there was nothing to wait for: the ring then closes from 0 in about two seconds. With reduced motion it does not come. **Nothing may load or free a model while it runs** (`hold_still` in lib.rs): the card that draws the window would stop the picture. If the film does not start within 4 seconds, the step goes on without it.
- **"Start using Ivy" comes only after a choice** (Yash, 2026-12-26: whoever sees it earlier clicks it). While Ivy works there is nothing in its place, then "Select an option to continue". Nothing is selected until then; the gold shows what is recommended. Picking the recommended one keeps the setting on `auto`. Without a graphics card there is nothing to choose, and in a setup that is opened again later the choice is made already.
- **Processor and graphics card are films** (`Machines` in `WhereIvyRuns.tsx`, six of them, 1080 x 480, 60 pictures a second). `scripts/machines/magnet.py` makes them and the three stills in the look of the ring's end: arms of liquid gold reach over, grip, crawl and snap, like Venom's symbiote (Yash's wish). A click on a machine picks it. The gold is always on what is picked, also on battery, while another program has the card or while the PC is measured: a click that moves nothing looks broken (Yash, 2026-12-26). The text and the numbers say what runs where at the moment. Without a film for a change the picture changes at once. The floor of every film must stay exactly rgb(29, 26, 23), the panel's color; the stills are see-through.
- **The card's fans turn while the gold is on it** (`CardFans.tsx`; Yash, 2026-12-26). In the setup as long as it is there, in Settings 10 seconds after a click (also on what is chosen already), counted on while another page is open; then, or when the gold leaves, they run out within about 4 seconds. The fans have no gold on them, and the open side below the card's cover is closed with gold: in that gap gold mirrored itself until it was red ("Everything should be golden except the fans"). It is not 3D: `fans.webp` holds 32 pictures of the way from one blade to the next, on the gold card and on the bare one, and a canvas lays the right ones over the picture, with blur. So that arms stay in front of the fans, each switch film has a strip of 144 rows below its picture that says where they are; the page never shows it. Speed and position in the ring's end (`SPEED`, `END` in magnet.py) and in the app (`FULL`, `STANDS`) must stay the same, or the fans jump where the choices take over. There is one canvas for the whole app, made during the setup's first step (`Rehearsal`) and kept: made new, it stopped the picture for about 0.1 seconds in the very moment in which the ring's end hands over, because an `<img>` is unpacked in the window's own thread (`createImageBitmap` is not).
- **Stage 6** says no trigger words are needed (the model applies corrections on GPU and CPU). Success is judged from the real result ("French fries" absent).
- **Stage numbers are positional.** To reorder, map old→new numbers and update every `currentStage === N`, `.add(N)` and `setCurrentStage(N)`.
- **Stage-count claims in copy** must be checked against `StageIndicator.tsx` (it was wrong twice from memory).
- **The sidebar IVY wordmark** reopens the wizard. If everything was measured before, there is no progress panel and no wait.

## 15. Stats & history privacy

- **`history.json` + `audio/*.wav`** (`%LOCALAPPDATA%\app.ivy.dictation`; 0.1.5 and older used Roaming `%APPDATA%`, moved over once at startup by `migrate_roaming_data`): kept for 1 day by default, up to 7 (`history_days`). "Clear History" wipes everything.
- **`stats.json`:** anonymous scalars only (total words, WPM, streak, daily word counts, sessions). Written atomically, never reset by purges, and starting from an honest zero (a fake "motivating" seed was removed).
- **Damaged files** (a power cut, a failing drive): settings and statistics that can't be read are put aside at start as `*.damaged.json` (`put_damaged_aside`), or the next save would write over the dictionary, the snippets and years of counting. Not the history, which must not be kept longer than the user wants. A file that another program holds for a moment is read again for a second before it counts as empty (`load_json`).
- **`HomeView`** shows an empty state until real stats load; it has no fallback math.

## 16. Open-source security suite

- **In the app:** audio zeroization; `is_valid_session_id` (`^[a-zA-Z0-9_-]{1,64}$`) on every session-id command.
- **Docs:** `SECURITY.md` (contact via a contact-only issue, because the old `.local` address was unroutable).
- **CI and scanning:**
  - `.github/dependabot.yml`.
  - Workflows: `security.yml` (cargo-deny by the rules in `src-tauri/deny.toml`, npm audit, then Clippy with every warning as an error and the tests after `npm ci && npm run build`, because `tauri-build` needs `dist/`), `codeql.yml`, `dependency-review.yml`, `scorecard.yml`, `secret-scan.yml`.
  - `.gitleaks.toml`, CODEOWNERS, issue and PR templates.
- **`.gitignore`:**
  - Excludes models, `*.wav` (the synthesized test fixtures and the minute of speech for the PC test are re-included), audio and history. Local tool folders are excluded through `.git/info/exclude`, so they never show up in the repo.
  - `.env.example` was deleted because nothing reads env vars.

## 17. Installer packaging

- **The release is a folder, FitGirl-repack style** (Yash, 2026-10-06): `Ivy_<version>_x64-setup.exe` + `ivy-lite-Q8_0.gguf` (1.83 GB) + `mmproj-ivy-lite-f16.gguf` (0.64 GB). The model can't go inside the exe: NSIS caps the payload at 2 GB and GitHub caps every release file at 2 GB.
- `npm run package-installer` (`scripts/package-installer.mjs`) builds the NSIS installer and assembles `release/Ivy-<version>/`. `npm run checksums` hashes exe + gguf files.
- `src-tauri/installer/hooks.nsh`: brings the helper model (207 MB, inside the setup exe), copies the two model files from next to the setup exe into `$INSTDIR\models\ivy-lite` (warns, non-silent installs only, if they're missing), deletes the model on uninstall, and asks before deleting user data.
- `npm run setup-models` (`scripts/download-models.mjs`) downloads the model from the GitHub release for source builds. They come from the v0.2.6 release (`BASE_URL` in `model.rs`), which must stay online. The helper model comes from the v0.4.1 release, and with every setup file.
- **A damaged model has the right size,** so neither Ivy nor setup would ever fetch it again. If an engine can't load it, Ivy compares its checksum once (`Model::drop_damaged`): the speech model then comes again by itself, and for Grammar and Formal the slider offers the download.

- **Microsoft Store build (MSIX, Yash 2026-10-17)**: `npm run package-msix` (`scripts/package-msix.mjs`) builds the exe (`tauri build --no-bundle`) and packs `release/msix/Ivy-<version>.msix` from `src-tauri/msix/AppxManifest.xml` + `identity.json` (Partner Center > Ivy Dictation > Product identity: `Glow.co.IvyDictation`, publisher display name `Glow.co`, Store ID `9P420N80LXQJ`). Unlike the GitHub setup, the **model is inside the package** (no first-start download) along with the VC++ CRT and OpenMP DLLs. The Store signs it; upload the .msix in Partner Center. Store listing text: `src-tauri/msix/STORE_LISTING.md`. Privacy policy: `docs/privacy.html`.
- Same exe for both channels; `src-tauri/src/store.rs` detects the package at runtime: updates come from the Store only (update.rs refuses; Settings shows "Open in Store"), Launch at startup uses the manifest StartupTask `IvyStartup` (a Run-key write inside a package never reaches Windows), and Windows' microphone consent is requested at launch. A blocked microphone (E_ACCESSDENIED) shows a capsule notice and opens Settings > Privacy > Microphone in both builds.
- Try a build without the Store (Developer Mode on): `Add-AppxPackage -Register release\msix\Ivy-<version>\AppxManifest.xml`, start `shell:AppsFolder\Glow.co.IvyDictation_9sswsmg8pwss6!Ivy`. Remove with `Get-AppxPackage Glow.co.IvyDictation | Remove-AppxPackage`.

## 18. Build, deploy & debugging

- **Prerequisites:** Rust, Node 20.19+ or 22.12+ (Vite 8), MSVC Build Tools, WebView2, CMake + Ninja, LLVM (`winget install LLVM.LLVM`), and the Vulkan SDK (`VULKAN_SDK`).
- **Cargo config & Build Directory:** `.cargo/config.toml` (repo root and `src-tauri/`) sets `CMAKE_GENERATOR = "Ninja"`, `CL`/`_CL_ = "/FS"`. These must be environment variables so the nested `vulkan-shaders-gen` CMake build inherits them; that was the fix for the MSVC `C1041` PDB race. Machine-specific `target-dir` is decoupled from repository configs; on Windows machines, `CARGO_TARGET_DIR` can be set locally to a short path (e.g. `C:\Users\YASH\Downloads\ivytgt` on Yash's PC) to avoid `MAX_PATH` collisions.
- **Build:** `npm run tauri build -- --no-bundle` from the repo root. Never a bare `cargo build` (it skips embedding `dist/`).
- **Deploy:**
  1. Stop `Ivy.exe`/`app.exe` and wait for them to exit.
  2. Copy `$CARGO_TARGET_DIR\release\app.exe` (`C:\Users\YASH\Downloads\ivytgt\release\app.exe` on Yash's machine) to **both** `C:\Users\YASH\Downloads\Ivy.exe` and `C:\Users\YASH\AppData\Local\Ivy\app.exe` (the desktop shortcut target).
  3. Relaunch.
- **Model path:** the dev-installed app has no models folder. `models_dir()` falls back to the compile-time `CARGO_MANIFEST_DIR\models`, so deleting a model under `src-tauri/models` affects the running app immediately.
- **Logs:**
  - `%LOCALAPPDATA%\app.ivy.dictation\debug.log` — per dictation: `lite ok via GPU (Vulkan)/CPU in Xms`, and `settings saved: hardware=…`.
  - `%LOCALAPPDATA%\app.ivy.dictation\logs\Ivy.log` — diagnostic logs, model loading, and fallback telemetry.
  - Read both before guessing. Saved recordings in `audio/` can be replayed through the engine for apples-to-apples comparisons.
- **Tests:** `cargo test --lib -- --test-threads=1` (the lite golden, quiet-mic and benchmark tests load the model on the GPU; run them only when the GPU is free). Model-backed tests skip themselves if the model files are missing. Also run `npx tsc --noEmit`.
- **Another PC on this one:** `IVY_PRETEND_PC=<file>` (`pretend.rs`) tells Ivy how much RAM and graphics memory there is, what other programs use of it, how busy they keep the card, and whether the charger is in. The file is read again all the time, so all of that can change while Ivy runs.
- **Key files:**
  - `src-tauri/src/lib.rs` — commands, pipeline, hotkeys, paste, settings.
  - `lite.rs` — the speech model engine.
  - `own_words.rs` — personal dictionary and snippets.
  - `live.rs` — reading along while the user talks; power and graphics priority. `rewrite.rs` — Grammar and Formal. `model.rs` — model downloads.
  - `audio.rs` — capture and gain.
  - `gpu_monitor.rs` — load and memory of the card, battery. `pc_test.rs` — times this PC and says where Ivy runs best.
  - `src/components/*` — views, wizard, capsule UI.
  - `scripts/download-models.mjs` (`npm run setup-models`) and `scripts/package-installer.mjs`.

## 19. Platforms

- **Windows** is this app. The model must write the same text on both backends it ships, Vulkan and CPU (`model_matches_reference`); a backend can hear differently, as llama.cpp's Voxtral pooling once did.
- **Android** is a separate Kotlin app in `android/`, with its own releases (`android-v…`) and smaller models.
- **Linux and macOS** are not made any more (Yash, 2026-12-24). The old code is in the history before 0.4.0.

## 20. Open items

- **Code signing:** SignPath Foundation is free only for OSI open-source licenses, which MIT + Commons Clause is not (2026-10-08); a paid certificate or Azure Trusted Signing instead.
- **Not tested in 0.4.1:** AMD and Intel-only PCs, a real cheap laptop (only imitated: two slow cores), hardware-accelerated GPU scheduling switched off, a real loss of the graphics card.
- **Lab:** lite v2 sometimes writes a whole chatty paragraph in lowercase without punctuation (Yash round 2 p20). Cause: 44% of the YouTube-subtitle training keys have no punctuation. Lite v2 is the shipped model; further training only if asked.
- **Personal Dictionary for accent mishears** (place names like Gachibowli): supported in the lite prompt (`Words that may appear: ...`).
- **Mic start-up clips ~650ms of every dictation** on Yash's Realtek (§5), measured with `live_mic_capture`: `Recorder::start` takes 200–285ms to open the stream, then the driver sends zeros for a steady ~425ms. Remaining option is keeping the stream open while Ivy runs (mic-in-use indicator stays lit). Yash said 400ms is acceptable if it can't be reduced (2026-09-28).

## 21. Standing lessons

- **Verify against real files, logs and recordings,** not a summary. Several agent reports and this file itself drifted from the code more than once. The code and logs are the truth.
- **Test with Yash's real saved recordings and the model's real output,** not only synthetic fixtures. Fixtures share the code's blind spots.
- **Running the real app catches what reading source misses** (stage counts, garbled onboarding text, paste failures).
- **A control that can't work is worse than no control.** Remove it rather than caveat it.
- **When Yash says "do it properly",** fix the mechanism with a real, published approach, not by tuning constants.
- **Ask before changing a design he has flip-flopped on.** State tradeoffs once, then follow his call. Let real tests settle disagreements.

## 22. How to keep this file updated

- Update §0 (state, test count) and the verification table every session.
- Put general traps in §5, not in a dated changelog.
- When a decision is superseded, rewrite the section. Don't bolt a "superseded by" note onto old text. History of deleted features doesn't belong here unless it teaches a trap.
- Keep §20 honest: remove an item only once it's confirmed by a test, a build, or Yash using the real app.
- Code comments reference sections as `IVY.md §N`. After renumbering, grep the codebase for `IVY.md §` and fix them.

## Verification history (recent)

| Date | `cargo test --lib` (serial) | Notes |
|---|---|---|
| 2026-12-27 (0.4.1, second review) | **83 passed, 0 failed, 13 ignored** (release build) | 23 findings in what was written after the first review, all fixed, each tried in the real app (lab: `magnet/small.py`): small cards where the models take turns, pauses, games and the charger in the middle of the speed test, a new driver. 20 kinds of PCs that aren't there (`pcs.py`), damaged files of every kind (`broken.py`), every page and setup step with extreme data (`states.py`). Ten recordings over 65 s, as they are and as from a quiet microphone: 73 and 67 of 2,192 words different from one go. The helper model comes with setup now. Not tested: AMD, a real slow PC. |
| 2026-12-27 (0.4.1, review) | **80 passed, 0 failed, 12 ignored** (release build) | The whole program by the known standards and scanners, then a second reading of the whole difference (14 findings, all fixed). 97 short recordings: every text the same before and after. Long dictations with a correction at the cut: 3 of 3 right (2 of 3 before). In the real app: rights of both windows, retry, memory after a cancelled dictation, all choices and the speed test, the setup's ending, updates with and without signature. Not tested: AMD, a real slow PC. |
| 2026-12-25 (0.4.1) | **69 passed, 0 failed, 9 ignored** (release build) | Helper model and faster processor engine (§4, §11), charger changes, prepared rewrites. Checked on the card (24 recordings, live 10), on the processor (8 + 73 LibriSpeech recordings), with VNNI switched off (`IVY_NO_VNNI`, as fast as 0.4.0) and on the Intel UHD chip. Installed setup scanned with Defender: clean. Not tested: AMD cards, a real voice round in processor mode. |
| 2026-12-25 (0.4.0) | **65 passed, 0 failed, 5 ignored** (release build) | Slider, honey, live reading, driver watch, Linux and Mac removed. Overlay 72 pictures a second on a 144 Hz screen while speaking and writing; also with everything held to two slow cores. Installed setup scanned with Defender: clean. |
| 2026-12-25 (0.4.0, release) | **65 passed, 0 failed, 5 ignored** | Installed build: paste + every tone exact in 14 web editors (Chrome, Edge), VS Code editor and terminal, console, Windows/rich/WPF boxes; 148 swaps in a minute, 0 wrong, memory flat, own clipboard back. 43 real recordings: 42 the same word for word, 1 differs in a comma. 300 s recording stops itself; 300 s of speech written in 12 s. Kill mid-work, broken data files, uninstall, offline install, 0.3.1 → 0.4.0 update, Store build (staged): ok. Not tested: Word (its licence on the test PC had expired), WACK. |
| 2026-09-24 | 50 passed, 2 failed (Qwen timeouts, parallel) | Moonshine → Whisper large-v3-turbo |
| 2026-09-27 | 53 passed | AI stage rewrite (tagged prompt + examples, `check_ai_faithful`, formatting after AI), Alt-menu paste fix, settings-save race fix |
| 2026-09-27 (late) | **52 passed, 0 failed, 1 ignored** | Silent-drop guard, "no, no" example; repo cleanup (dead code, unused files/deps, stale docs, installer 1.5B → 3B, `package-installer` target dir) |
| 2026-09-28 | **52 passed, 0 failed, 1 ignored** | Dimension-rule fix (§5), wizard capsule suppression (§5/§0); real GPU + Accuracy retest with the 4 sentences |
| 2026-09-28 (later) | `npx tsc --noEmit` clean | Stage 1 hotkey tester fix — shared `matchesSelectedHotkey` across Stages 1/5/6 (§0) |
| 2026-09-28 (latest) | **52 passed, 0 failed, 2 ignored** (+ manual `live_mic_capture`) | Wizard double mic-open removed (`ivy://mic-level`), wizard focus-gated, capsule suppression focus-gated; wrong `stream_error` diagnosis reverted |
| 2026-10-03 | **66 passed, 0 failed, 2 ignored** | Rulebooks rewrite verified. Cold build (`npm run tauri build -- --no-bundle`), `npx tsc --noEmit` clean, deployed to both exe paths & relaunched. |
| 2026-10-03 (Task 2) | **70 passed, 0 failed, 2 ignored** | Voxtral Mini 3B multimodal engine verified (60 golden clips: 98.3% match). Qwen removed. Benchmarks measured. Cold build, tsc clean, deployed to both exe paths. |
| 2026-10-03 (fixes) | **70 passed, 0 failed, 1 ignored** | Patched llama.cpp avgpool bug (vendored `llama-cpp-sys-2`), exact training prompt, long-audio split, length-scaled timeout, single BOS, UTF-8 decode, real benchmark numbers. Golden 59/60 vs regenerated `expected`. Release build, tsc clean. |
| 2026-10-06 (lite-only) | **61 passed, 0 failed, 1 ignored** (57 CPU + 4 lite GPU: golden 60/60, quiet mic 4/5, benchmark) | Antigravity Tasks 5-7 verified (lite golden 60/60, quiet mic 4/5). Voxtral, Whisper, Speed/Accuracy and Summarize removed; tone rulebooks, spell-check Touch Up, lakhs/crores rule, split-release installer. tsc clean. |

---

## 23. Lite engine measurements

### Benchmark (re-measured 2026-10-06, `test_lite_benchmark_measurements`)
RTX 4060 Laptop GPU (8 GB VRAM) and an Intel Core i7 CPU. Real measurements only.

| Engine | Backend | Cold Load | Peak VRAM | 5s Clip (med) | 15s Clip (med) | 30s Clip (med) |
|---|---|---|---|---|---|---|
| **Ivy lite v2** | GPU (Vulkan) | 2.72 s | 3660 MB | **0.22 s** | **0.33 s** | **0.34 s** |
| **Ivy lite v2** | CPU | 1.16 s | 0 MB | **1.95 s** | **3.20 s** | **4.88 s** |

For comparison, the removed Voxtral Mini 3B took 0.60/0.65/0.95 s on GPU and 13.0/13.3/25.3 s on CPU.

### Golden set
60 set-2 clips (`src-tauri/models/ivy-lite/golden.jsonl`, `expected` = llama-server output with the exact prompt, GPU): **Ivy reproduces 60/60** (`test_lite_golden_set_gpu`, asserts ≥ 57). Lab scores for this GGUF: corrections 34/40, normal 19/20; round 1 paragraph traps 76/103, paragraph WER 11.5% (lite v1 76/103, 13.2%; Voxtral 75/103, 13.3%).

### Yash's blind round 2 (20 new paragraphs in his voice, 2026-10-06)
Best version per paragraph: lite v2 9, lite v1 5, Voxtral 3, none right 3. That decided lite-only.
