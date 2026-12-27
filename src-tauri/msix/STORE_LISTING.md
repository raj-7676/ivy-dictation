# Ivy Dictation: Microsoft Store listing

Paste these into Partner Center > Ivy Dictation > submission. Keep them in sync with README.md and the website.

## Properties

- Category: **Productivity** (subcategory: none)
- Privacy policy URL: https://raj-7676.github.io/ivy-dictation/privacy.html
- Website: https://raj-7676.github.io/ivy-dictation/
- Support contact: https://github.com/raj-7676/ivy-dictation/issues
- System requirements: Microphone (required). About 3 GB of free disk space (2.7 GB more for Grammar and Formal). A graphics driver (NVIDIA, AMD or Intel; every current driver includes Vulkan). A graphics card makes Ivy much faster; it also runs on the CPU alone.
- Product declarations: does NOT access, collect or transmit personal information.

## Pricing and availability

- Price: **Free**. Markets: all.

## Age ratings

Questionnaire answers: no violence, no sexual content, no gambling, no user-to-user communication, no purchases, does not share location or personal info. Expected result: rated for everyone (3+).

## Description

Talk, and clean text appears wherever your cursor is.

Hold a key, speak naturally, let go. Ivy turns your speech into clean, ready-to-send text and pastes it into whatever you were typing in: email, chat, documents, code editors, browsers, anything.

It writes what you meant, not just what you said. Say "Let's meet on Tuesday, sorry, I mean Thursday" and Ivy types "Let's meet on Thursday." It also drops fillers like um and uh, removes stutters, adds punctuation and capital letters, and writes numbers, money, times and dates the way you'd type them.

Right after Ivy types, a small slider shows: Original, Grammar, Formal. Slide it to fix the grammar or to get a business tone, and the text changes in place. Original always brings back exactly what you said.

Everything happens on your own computer. No account, no subscription, no cloud. Your voice never leaves your PC.

One small speech model (a fine-tune of Qwen3-ASR-1.7B) hears you and cleans up in a single pass, so it stays fast: about a third of a second for a 15-second dictation on a graphics card, about one second on a recent processor alone.

Free to use, with all of its source code public on GitHub.

## Features (one per line)

- Hold Alt + Space (or Ctrl + Shift), talk, let go: clean text appears in any app
- Understands self-corrections: "Tuesday, sorry, I mean Thursday" becomes "Thursday"
- Drops ums and uhs, removes stutters, adds punctuation
- Original | Grammar | Formal: fix the grammar or make the text formal with one slide, right where it was typed (Formal works in English; one optional 2.7 GB download)
- Numbers typed right: ₹500, 3 PM, 18 lakhs, 2.5 crores, 2 million
- Hands-free mode for dictations up to 5 minutes
- Personal dictionary and snippets for names, jargon and saved text
- 100% offline: no account, no cloud, history deletes itself after 24 hours
- Runs on NVIDIA, AMD or Intel graphics, or on the processor alone: Ivy times your PC and says what is best for it

## What's new in this version (0.4.1, max 1,500 characters)

(The Store goes from 0.3.1 straight to 0.4.1, so this covers both versions.)

- Original | Grammar | Formal: right after Ivy types, a small slider fixes the grammar or makes the text formal, in place. Original brings your words back. It replaces the tones and Touch Up (one optional 2.7 GB download)
- A new look, and a new setup that starts at once
- Ivy times your own PC and says what is best for it: Both together, Processor or Graphics card. Settings > Performance shows the seconds and the memory of each
- Much faster, also without a graphics card: Ivy writes while you are still talking, so long dictations are ready in seconds
- Less RAM, and your graphics card stays free for games and video editing if you want that
- Snippets are found more often, and the dictionary no longer changes words it has nothing to do with
- Fixed: long texts without commas and full stops; nothing written with several hundred words in the dictionary; long waits when the charger was plugged in or out while talking; memory that stayed in use after a cancelled dictation
- Better with the keyboard, screen readers and very large text

## Search terms (max 7)

dictation, speech to text, voice typing, offline, transcription, voice to text, private

## Short description

Offline voice dictation that writes what you meant. Hold a key, talk, and clean text appears in any app.

## Additional testing information (for certification)

Ivy is a desktop voice-dictation app. To test: open Ivy, finish the short setup, then click into any text field (for example Notepad), hold Alt + Space, say a sentence, and release. The text is pasted where the cursor is.

runFullTrust justification: Ivy registers a system-wide dictation hotkey and pastes text into the app the user is typing in, which a sandboxed app cannot do. The speech model ships inside the package and runs locally. The only network connection is a one-time download of the optional Grammar and Formal model from Hugging Face, and only after the user presses Download; no user data is sent.

## Screenshots needed

At least 1 (best 4), 1920x1080 PNG, from the installed Store build: main window, dictation bar over an app, the Original | Grammar | Formal slider, setup wizard.
