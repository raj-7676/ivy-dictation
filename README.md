# Ivy

**Talk, and clean text appears wherever your cursor is. Fully offline and free, with all its source code public, for Windows and Android.**

Hold a key, speak naturally, let go. Ivy turns your speech into clean, ready-to-send text and pastes it
into whatever you were typing in: email, chat, documents, code editors, browsers, anything.

Everything happens on your own computer. No account, no subscription, no internet connection, no
cloud. Your voice never leaves your PC.

**[Get Ivy for Windows from the Microsoft Store](https://apps.microsoft.com/detail/9P420N80LXQJ)** (or [download the setup file](https://github.com/raj-7676/ivy-dictation/releases/latest), or run `winget install 9P420N80LXQJ`)

Website: **[raj-7676.github.io/ivy-dictation](https://raj-7676.github.io/ivy-dictation/)**

**[Download Ivy for Android (APK)](https://github.com/raj-7676/ivy-dictation/releases/download/android-v1.0.5-64bit/Ivy-Dictation-1.0.5.apk)** ([details](android/README.md)): about 22 MB; it downloads its speech model (1.5 GB) once on first start, then works with no internet.

Phone runs 32-bit Android (for example Galaxy M13)? Try the [32-bit experimental APK](https://github.com/raj-7676/ivy-dictation/releases/download/android-v1.0.5-32bit/Ivy-Dictation-1.0.5-32bit-experimental.apk). It might not work properly.

![Ivy turning "um, send it Tuesday, no wait, Thursday at 3" into "Send it Thursday at 3 PM."](docs/ivy-teaser.webp)

![Ivy's main window](docs/ivy-main.png)

While you talk, a small bar shows the time and the app you're typing into:

![Ivy's dictation bar](docs/ivy-capsule.png)

Right after it types, a slider can fix the grammar or make the text formal:

![Ivy's slider: Original, Grammar, Formal](docs/ivy-slider.png)

---

## What makes Ivy different

**It writes what you *meant*, not just what you said.**
People change their minds mid-sentence. Most dictation apps type every word, and you fix it by
hand. Ivy understands self-corrections and writes the final version. The kind of thing it handles:

| You say | Ivy types |
|---|---|
| "Let's meet on Tuesday, sorry, I mean Thursday." | Let's meet on Thursday. |
| "Book a table for four, actually make it six." | Book a table for six. |
| "Tell Sam the call is at 3, no wait, 4 PM." | Tell Sam the call is at 4 PM. |
| "Um, so, I I think we should, uh, ship it." | I think we should ship it. |

It also drops fillers (um, uh), removes stutters and repeated words, adds punctuation and capital
letters, and writes numbers, money, times and dates the way you'd type them.

**One small model does all of it.** Ivy's speech model hears and cleans up in a single pass. No
second AI rewrites your text unless you ask for it, so it stays fast and keeps your words. Most offline
dictation apps use a speech model that can only write down the words it heard. Ivy's model writes
text the way a language model does, so it can turn "Tuesday, no wait, Thursday" into "Thursday".

**Truly offline.** Ivy goes online only once: on first start it downloads its speech model from this
repository's release (skip even that by [installing offline](#option-2-download-the-setup-file)). After that
it never goes online again unless you press **Check for updates** or download the Grammar and Formal model, or the
speech model is lost or damaged and has to come again.

**Built for real voices.** The model was trained on many hours of real people speaking (noisy rooms,
cheap microphones, many accents) with human-written transcripts, plus thousands of dictation
paragraphs full of corrections.

---

## Features

- **Hold to talk:** hold **Alt + Space** (or **Ctrl + Shift**, your choice in Settings), speak, release.
- **Hands-free:** double-tap the key to start recording, tap once more to stop. Good for long dictations (up to 5 minutes; a "10 s left" badge warns you).
- **Original | Grammar | Formal:** right after Ivy types, a small slider shows for a few seconds. **Grammar** fixes the
  mistakes, **Formal** makes the text businesslike (English only), and **Original** always brings back what you said. The
  text changes in place. It runs on your PC too, with a second model you can download in Settings (2.7 GB).
- **Personal dictionary:** teach Ivy names, brands and jargon so it spells them your way.
- **Snippets:** save a trigger phrase and the text it stands for (an address, a signature, a template). Say the trigger anywhere in a sentence and Ivy types the saved text in its place.
- **Smart number formatting:** "500 rupees" becomes ₹500. Big round amounts are written the readable way, for example "18 lakhs", "2.5 crores" or "2 million".
- **Quick key:** **Alt + V** pastes your last dictation again. To take a paste back out, use the app's own **Ctrl + Z**.
- **History:** your recent dictations, with their audio, are kept on your PC so you can copy them, retry them or download the recording.
- **Pause:** turn Ivy off for an hour (or up to 24 hours) from the title bar or the tray icon.
- **Finds the best place on your PC:** Ivy times itself on your processor and on your graphics card (NVIDIA, AMD or Intel), shows you the seconds and picks the best. You can pick another any time. On battery it uses only the processor, to save power.
- **Plays nice with games:** when a game or another program works the graphics card hard, or fills its memory, Ivy leaves the card within seconds and dictates on the processor until it calms down.
- **Quiet microphone friendly:** Ivy boosts soft recordings automatically.

## Privacy

- **No internet needed.** Speech recognition and cleanup run entirely on your PC. Ivy only goes online to download its models, and when you press **Check for updates**.
- **Automatic clean-up:** recordings and transcripts are deleted after 24 hours, or after up to 7 days if you choose that in History. **Clear all** in History deletes them immediately.
- **Not saved in your clipboard history:** Ivy's pastes are kept out of Windows' clipboard history (Win + V) and clipboard cloud sync.
- **Memory wiped:** audio in memory is overwritten with zeros once your dictation is done or cancelled.
- **Your stats stay, your words don't:** streaks and word counts are stored as plain numbers, separate from your transcripts.
- **Uninstall asks first:** the uninstaller offers to delete all Ivy data from your PC.

See [SECURITY.md](SECURITY.md) for the security details.

## Good to know

- **English only** for now.
- **Speed depends on your PC.** On a current processor or with a graphics card, a short dictation is ready in
  about half a second. On an older PC without a graphics card, it takes a few seconds.
- **Linux:** no longer made. Version 0.3.1, the last one, stays on the [Releases page](https://github.com/raj-7676/ivy-dictation/releases).
- Ivy downloads a 2.5 GB speech model once, on first start. The Grammar and Formal model (2.7 GB) is optional.

Questions or ideas? Ask in [Discussions](https://github.com/raj-7676/ivy-dictation/discussions).
Found a mistake in what Ivy typed? [Open an issue](https://github.com/raj-7676/ivy-dictation/issues).
Anything else (press, reviews, partnerships): glow.co79@gmail.com. All ways to get help: [SUPPORT.md](SUPPORT.md).

---

## Installing

Pick one of the three ways. All install the same Ivy.

### Microsoft Store (recommended)

Get Ivy from the **[Microsoft Store](https://apps.microsoft.com/detail/9P420N80LXQJ)**. No security warning, and the Store keeps Ivy updated for you.
The speech model is included, so Ivy works offline from the first start.

### Option 1: one command (easiest)

Open **PowerShell** (press Start, type `PowerShell`, press Enter), paste this and press Enter:

```powershell
irm https://raw.githubusercontent.com/raj-7676/ivy-dictation/main/install.ps1 | iex
```

It downloads the latest setup file from this page's releases, checks it against its published checksum,
installs Ivy and starts it, the same as Option 2. You can [read the script](install.ps1) first; it sends
nothing anywhere.

### Option 2: download the setup file

1. From the **[latest release](https://github.com/raj-7676/ivy-dictation/releases/latest)**, download `Ivy_<version>_x64-setup.exe` and run it.
2. Ivy opens with a short setup: pick your key, see how it works, and test your microphone. Meanwhile Ivy
   downloads its speech model (one time only, about 2.5 GB), and shows the progress beside the steps.
   If your internet drops, Ivy carries on by itself; if it gives up, press **Try again**. Nothing already
   downloaded is lost, even if you close Ivy.
3. In the last step Ivy measures your processor and graphics card and recommends the best setting. Then hold
   **Alt + Space** and talk.

**Installing offline?** Also download `ivy-lite-Q8_0.gguf` (1.8 GB) and `mmproj-ivy-lite-f16.gguf` (0.6 GB)
into the **same folder** as the setup file before running it. Setup copies them in and Ivy never goes online.
The model is one model stored as two files, because GitHub allows at most 2 GB per file.
After installing, you can delete the downloaded files.

**"Windows protected your PC"?** Ivy is new and not code-signed yet, so Windows SmartScreen may warn
you. Click **More info**, then **Run anyway**. All the code is here, so anyone can check what it does.

### System requirements

- Windows 10 or 11, 64-bit (tested on Windows 11). Setup takes care of the rest:
  - **Microsoft Edge WebView2** (draws Ivy's window): Windows 11 already has it; on an older Windows 10 setup downloads it once.
  - **Microsoft Visual C++ runtime** (needed by the speech engine): bundled in setup and installed only if your PC doesn't have it yet. Windows then asks for permission once.
  - **The speech model**: downloaded by Ivy on first start, or taken by setup from next to the setup file.
- About 3 GB of free disk space (5 GB while installing), and 2.7 GB more for Grammar and Formal
- A microphone
- A graphics card is optional (NVIDIA, AMD or Intel; every current driver includes Vulkan). Ivy measures your PC and recommends what to run on it.

### How fast is it?

Time from the end of your speech to the finished text, measured on a laptop with an Intel Core i7-13620H processor
(version 0.4.1, no graphics card used):

| Length of speech | Wait |
|---|---|
| 5 seconds | about 0.7 s |
| 30 seconds | about 2 s |
| 1 minute | about 4 s |
| 2 minutes | about 2 s |
| 5 minutes | about 3 s |

Older processors take longer. If yours is slow and you have a graphics card, Ivy uses the card for speech too.
Ivy shows you the times of your own PC in Settings, under **Performance**, with the RAM and the graphics memory each option takes, and says which one is best for it.

---

## Building from source

**Prerequisites:**

- [Rust](https://rustup.rs/) (stable) and the [Tauri v2 prerequisites for Windows](https://v2.tauri.app/start/prerequisites/) (MSVC Build Tools, WebView2)
- [Node.js](https://nodejs.org/) 20.19+ or 22.12+
- CMake, Ninja, and LLVM (for `libclang.dll`) on `PATH`, needed to build the `llama.cpp` bindings. Visual Studio 2022 Build Tools usually ship CMake/Ninja under `...\Common7\IDE\CommonExtensions\Microsoft\CMake\`; LLVM installs with `winget install LLVM.LLVM`.
- The [Vulkan SDK](https://vulkan.lunarg.com/) (sets `VULKAN_SDK`); `llama.cpp` is built with its Vulkan GPU backend.
- Windows' 260-character path limit can break the nested Vulkan shader build. Point Cargo at a short folder first:
  `$env:CARGO_TARGET_DIR = "C:\ivytgt"` (PowerShell) or `set CARGO_TARGET_DIR=C:\ivytgt` (cmd).

```bash
npm install
npm run setup-models   # downloads Ivy's model (~2.4 GB) from the GitHub release, once
npm run tauri dev      # real hotkey, real transcription, dev build
```

To build a release:

```bash
node scripts/build.mjs --no-bundle   # just the app exe, in Cargo's target folder
npm run package-installer            # the full release folder: setup exe, model files, signed checksums
```

`package-installer` signs the checksums, so it needs a key of your own (`npx tauri signer generate -w <file>`, then set
`IVY_SIGN_KEY` to it), and its public half in `src-tauri/src/update.rs`.

Always build through `npm run tauri dev` / `node scripts/build.mjs`. A bare `cargo build` skips Tauri's
pipeline, and the exe will look for the dev server instead of the bundled interface.

Tests: `cargo test --lib -- --test-threads=1` inside `src-tauri`.

More detail: [ARCHITECTURE.md](ARCHITECTURE.md) (how it fits together), [RULEBOOKS.md](RULEBOOKS.md)
(the formatting rules), [IVY.md](IVY.md) (full engineering notes).

---

## License

Ivy is **free for everyone, including at work**, and all of its source code is public. You may use it,
change it and share it. You may **not sell it**: no charging for Ivy, for a changed copy of Ivy, or for a
paid product or service built mainly on it. Legally this is the MIT License with the Commons Clause
condition; see [LICENSE](LICENSE).

The speech model is Ivy's fine-tune of Qwen3-ASR-1.7B (Apache 2.0). The fine-tune follows the same rule as
the app: free to use, not for sale ([LICENSES/IVY-MODEL-LICENSE.txt](LICENSES/IVY-MODEL-LICENSE.txt)).
The Grammar and Formal model is og-tone by the OGrammar project (Apache 2.0); see
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
Credits for the model, libraries and data are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

**Name and logo.** The code is open, but "Ivy", "Ivy Dictation" and the Ivy logo belong to Glow.co. A changed
copy must have its own name and its own icon. Official Ivy comes only from the Microsoft Store, the website and
the Releases page of this repository. See [TRADEMARK.md](TRADEMARK.md).

---

If Ivy saves you some typing, a ⭐ star helps other people find it.
