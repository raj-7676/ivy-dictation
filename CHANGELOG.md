# Changelog

All notable changes to Ivy. Downloads are on the [Releases page](https://github.com/raj-7676/ivy-dictation/releases).

## 0.4.1 (2026-12-27)

**New**

- **Ivy times your own PC and says what is best for it.** On the first start it writes one minute of recorded speech on your processor and on your graphics card, and does the same with Grammar and Formal if you have them. The setup and **Settings > Performance** show the seconds, how much RAM and graphics memory every option takes, and what other programs use right now, with green, yellow and red marks. The best option is picked for you, and you can pick another: **Both together**, **Processor** or **Graphics card**. The test waits while you dictate and runs again after an update of Ivy or of your graphics driver, or when you press **Run speed test**. This replaces the GPU or CPU switch, the GPU sharing switch and its limit.
- **What is best depends on how you use Ivy.** Only speech to text? With a graphics card of 6 GB or more everything runs there, and nothing is faster. With Grammar and Formal, Ivy weighs their 3 GB too. If you don't need those two, turn them off right where Settings shows the memory they take: no slider after each paste, and 3 GB less in use.
- **Click the processor or the graphics card in the picture to switch.** Liquid gold reaches over in long strands, takes hold of the other one and lets go. It is a film that was rendered beforehand, so it is sharp and smooth on every PC and needs no graphics power.
- **The setup starts at once.** Both intro films are gone. Beside the setup's steps Ivy downloads everything you asked for and then times your PC, while black magnetic liquid creeps round a ring, exactly as far as the work has come. Every step can be opened at any time.
- **Original | Grammar | Formal is there right away,** together with "Pasted to...", and leaves after 3 seconds instead of 7. It stays as long as your pointer is on it.

**Faster and lighter**

- **Long dictations are ready in seconds, also without a graphics card.** Ivy writes your text in parts while you are still talking, so only the last minute is left when you stop. If you correct yourself right where a part ends, Ivy notices and ends it earlier. On an i7-13620H, 2 minutes of speech took 2.2 seconds instead of 16, and 5 minutes 2.8 instead of 37.
- **Almost 3x faster without a graphics card,** on most Intel processors since 2021 and AMD since Ryzen 7000. On an i7-13620H the work for two and a half minutes of speech went from 51 to 18 seconds. Older processors are as fast as before.
- **Your text is there about twice as fast after you let go.** A graphics card falls asleep after a few seconds without work, and every dictation used to wake it first. Ivy now wakes it when you press the key and keeps it awake while you talk, with less than 1% of its time. Ivy also stopped waiting for Windows to close the microphone (0.14 seconds, on every PC). A 24-second dictation on a GeForce RTX 4060: 0.4 seconds instead of 0.95.
- **Ivy writes several words at a time.** A small helper model guesses the next words, and Ivy's speech model checks up to eight of them in one go. Every word is still the speech model's own choice: in 24 real dictations the text was exactly the same. Those dictations (7 minutes of speech) took 10 seconds of work on a GeForce RTX 4060 instead of 16, so the graphics card is free again sooner. Ivy tries it out on your PC when it starts and uses it only where it is faster and the text stays the same.
- **Your graphics card stays free for other programs.** Both of Ivy's models used to lie on it, and on an 8 GB card 7.2 GB were in use, other programs included. With **Both together** Ivy takes next to nothing of the card while it waits and listens, and 3 GB while you use Grammar or Formal. With **Graphics card** everything is there on purpose, 6.3 GB, and Grammar and Formal step aside if another program needs the room.
- **Up to 3.5 GB less RAM.** When Ivy works on the processor, Windows kept each model's file in memory beside Ivy's own copy of it. Speech now takes 3.1 GB instead of 4.5, and together with Grammar and Formal 6.4 GB instead of 9.8.
- **Grammar and Formal are quicker on the processor.** Ivy keeps the model's prepared instructions, so the first pick starts in half the time. It checks several of your own words at once while it writes. And if you used Grammar or Formal last time, Ivy starts writing it right after it types, before you reach for the slider.
- **Other programs stay smooth on small graphics chips.** A chip built into the processor used to work through a whole sentence before it drew anything else. Ivy now hands it small pieces with a gap after each. On an Intel UHD chip an animated page next to Ivy went from 77 to 125 pictures a second, and its longest stop from 0.2 seconds to 0.04. Fast cards lose no time.
- **Charger out, charger in: Ivy moves at once.** On battery Ivy works on the processor. It used to move only at your next dictation, and until then its models stayed on the graphics card. Now it moves about two seconds after the charger does, and the old model keeps working until the new one is ready.
- **Downloads use 24 connections instead of 8,** in smaller pieces, so a quick line is used better and a dropped connection loses less.

**Fixed**

- **Long texts without any commas or full stops.** About a quarter of all longer dictations came out as one endless sentence, often in small letters. Now nearly all of them have proper sentences, with the same words.
- **The personal dictionary changed words that had nothing to do with it.** Whatever looked or sounded a little like a word you taught became that word: with "Yash" and "Notion" in it, "cash" was written as "Yash" and "option" as "Notion", "Windows 10" turned into a taught "Windows 11", and names in email addresses changed too. With 107 taught words, 45 of 7,467 words in real dictations came out wrong; now none. Real near misses ("Flexit" for "Flexyt") are still corrected, about as many as before.
- **A phrase taught in small letters lost its capitals,** also at the start of a sentence, and a full stop behind it could disappear. A word typed again with other capitals now replaces the old spelling.
- **Snippets are found more often.** Ivy's speech model now knows your trigger phrases, and "my wifi password" also works when it is written "my Wi-Fi password". Grammar and Formal leave your saved texts exactly as you saved them.
- **Fields in Ivy's window offered words you had typed before, and turned white.** That came from the browser part of the window, which kept these words, also ones you had removed. It is off, and what it kept is deleted.
- **With several hundred words in the personal dictionary, nothing was written any more.** The model is now told about the newest ones, and Ivy corrects by all of them, as before. That check is also much quicker with a long list: 5,000 words took 3.7 seconds after every dictation.
- **8 to 12 seconds of waiting when the charger moved while you were talking.** Ivy now finishes on the side it began on.
- **Ivy kept its speech model in memory after a cancelled dictation,** or after one stray tap of the key, also when it had stepped aside for a game or was paused. That was up to 3 GB of the graphics card.
- **Ivy could stay on the processor after a game** until it was restarted, if you were dictating in the very moment in which the graphics card was free again. And the first dictation after a pause could be lost while a game was running.
- **"Retry" on a recording froze Ivy's window** until the text was there, 7 seconds for a minute of speech and much longer on a slow PC. "Check for updates" without a good connection and "Clear all" could do the same.
- **The warning about a taken shortcut stayed** until you restarted Ivy, even after the other app was closed. Ivy now takes the shortcut as soon as it is free, and the warning goes away.
- **A slow first dictation after switching between graphics card and processor in Settings.** The model was loaded and thrown out again.
- **History took different dictations for "similar attempts"** and folded them away if they weren't written in Latin letters.
- **A damaged settings file cost you your dictionary, your snippets and your statistics** (after a power cut, for example). It is now put aside instead of overwritten. And a damaged speech model, with which Ivy wrote nothing at all, is noticed and downloaded again.

**Safer, and easier for everybody**

- **Updates are signed.** Ivy installs an update only if its maker signed it. The key isn't at GitHub, so a stolen account isn't enough to send out a bad one.
- **Closer to what Ivy promises about your data:** deleted recordings are overwritten in place, also when you delete a single one; a cancelled recording is wiped from memory too; settings and history survive a power cut in the middle of saving.
- **Ivy asks for less.** It learns the name of the program you dictate into without any access to it, the overlay may use only the few functions it needs, and with Ctrl + Shift as the key Ivy looks at the rest of the keyboard only while one of the two is down.
- **History, dialogs and all fields work with the keyboard and with screen readers,** nothing moves if Windows' animation effects are off, and with very large text (200% in Windows) everything still fits the window.
- **All known security holes in the packages Ivy is built from are closed,** and Windows' protection against misuse of the program itself (Control Flow Guard) is on.

## 0.4.0 (2026-12-25)

- **Original | Grammar | Formal.** Right after Ivy types, a small slider shows for a few seconds. Slide it to Grammar and the mistakes are fixed, or to Formal for a business tone; the text changes in place. Original always brings back exactly what you said. It runs on your PC like everything else, with a second model that Ivy downloads only when you ask (2.7 GB, in Settings). On a GeForce RTX 4060 a sentence takes about a third of a second, on an i7 processor 1 to 4 seconds. Formal works in English. It replaces Touch Up and the old Tone screen.
- **New look.** Every overlay, button, switch and slider is now made of moving honey, and it follows your finger when you drag. It only draws while something moves.
- **Setup shows your keys being pressed**, one by one.
- **Windows and Android only.** Ivy for Linux is no longer made. Version 0.3.1 for Linux stays on the Releases page.
- **Less waiting after you let go.** Ivy now listens and reads along while you are still talking, instead of starting when you stop. On 53 real dictations with a GeForce RTX 4060, the total wait was 1.6x shorter, and about 2x shorter for dictations over a minute. It helps without a graphics card too.
- **Fixed: Ivy was sometimes much slower than usual.** Windows treats a program without an open window as background work and may move it to the processor's slow, power-saving cores. Ivy got slower there, and very slow when those cores were busy. Ivy now asks Windows for normal speed.
- **Fixed: a slow first dictation after a new graphics driver or a fresh install.** The graphics card has to prepare Ivy's programs once, and your first dictation used to wait for that (5 to 9 seconds in our tests). Ivy now does it with a short practice run when it starts.
- **Graphics driver updates while Ivy is running.** Ivy notices the new driver and restarts itself quietly in the background once you aren't using it, so it is ready for the next dictation.
- **Smooth while Ivy works, and so is everything else.** Ivy's model now lets the screen go first on the graphics card. The overlay keeps its full speed while Ivy reads and writes, and a game or video next to it no longer stutters when you dictate (needs "Hardware-accelerated GPU scheduling" in Windows, on by default on most Windows 11 PCs).
- **Smooth on small PCs too.** The overlay keeps 60 pictures a second or more (or all that a slower screen can show), also while a small processor is busy writing your text, and draws nothing at all once it is closed.
- **Fixed: the first dictation into a browser you had just opened wasn't pasted.** Browsers, and apps built like them (WhatsApp, Discord, VS Code), need a moment before they tell Windows where their text box is. Ivy asked once, heard "no text box" and kept your words for Alt + V. It now asks early and asks again.
- **Fixed: your own copied text could get lost** when two pastes came within a second of each other. Ivy borrows the clipboard for a moment and now always gives back what you had on it.
- **Fixed: a very slow PC could lose a long dictation.** In processor mode Ivy gave up after a fixed time, even when it was still writing.
- **Fixed: the first key press after the X did nothing.** Closing a hands-free dictation with the X left Ivy waiting for it to end, so your next press was lost.
- **Fixed: a new recording could lose its overlay** when an earlier dictation was cancelled just before.
- **Fixed: a silent update could leave the old version in place** when Ivy's program file was still in use.
- **Big round numbers are easier to read:** "two hundred seventy million" becomes 270 million and "fifty thousand" becomes 50k. Numbers up to 10,000, phone numbers and IDs stay as digits.
- Your text is pasted first, and History is saved after that.
- When Ivy moves to the CPU because a game needs the graphics card, the overlay now says "Ready · press Alt + Space again to dictate", with the keys drawn as keys.

## Android 1.0.5 (2026-11-17)

- **The X no longer stays on screen.** After dropping the bubble on the X, the X circle could stay behind on every screen (home, app drawer). Fixed.
- **Dragging follows your finger exactly.** The bubble lagged behind a fast finger, so a quick flick at the X often missed. It now tracks your finger's real place on the screen and closes on every flick speed we tried.
- **Dragging from the screen edge no longer goes Back.** A bubble docked at the edge sat in Android's swipe-back zone: dragging it sideways closed the keyboard. That area now belongs to the bubble.
- **Drag to the X right after a dictation.** With the Original | Grammar | Formal slider showing, the bubble could not reach the X. The slider now steps aside while you drag and comes back if you let go elsewhere.
- **Grammar fixes more.** A new rulebook finishes what the small model misses: "they was", "we needs", "I has", "he have", "didn't sent", "the kids was", "said me", "I am agree", "discussed about", "since two years". Words you saved in Dictionary are never touched.
- **Formal always works.** It now uses the desktop app's Professional rules ("I'm gonna" → "I am going to", "yeah" → "yes", "thanks" → "thank you"). If the rewrite model is missing or fails, these rules still give a formal version instead of "Already good".
- **Taps on the slider are never lost.** Tapping Formal while Grammar is still writing used to do nothing; it now happens right after.
- Web addresses like glow.co or google.com no longer get a capital letter after the dot.

## Android 1.0.4 (2026-11-16)

- **Drag the bubble onto the X to close Ivy for that text box.** While you drag the bubble, an X appears at the bottom middle of the screen. Near it, the bubble is pulled onto the X; let go there and Ivy goes away for that box and frees its memory. It comes back when you tap into another text box, or once the keyboard closes or you leave the app. Same as Wispr Flow.

## Android 1.0.3 (2026-11-12)

- **Types in every app (Android 13 and newer).** Ivy now types like a keyboard, at the cursor, without touching your clipboard. Search boxes that only got "Copied, tap to paste" before (Swiggy, Zomato, Blinkit and others) now get the text. In password, PIN, number and phone boxes the bubble stays hidden and Ivy does not listen.
- **Numbers as digits.** "ten thousand rupees" becomes ₹10000, "six hundred plus five hundred" becomes 600 + 500, "seven thirty pm" becomes 7:30 PM, "twenty percent" becomes 20%, "march twenty first" becomes March 21st. Big round amounts keep the word: "five billion dollars" becomes $5 billion.
- **The tone slider (Original, Grammar, Formal) no longer disappears after 6 seconds.** It stays while your text is in the box, also after you type more, and goes when you move to another box. It is narrower, and the recording pill has an X instead of the word Cancel.
- **Faster, and it no longer gets stuck when other apps keep the phone busy.** Ivy now times its engine on your own phone the first time it starts and uses the fastest version for your CPU. On a Galaxy S26 Ultra a 60-second dictation now appears 2 to 4 seconds after you let go (it was 4 to 6). When other apps are busy, Ivy notices that its threads are waiting for the processor and uses fewer of them until the phone is free again. Before, one busy background app could make a 60-second dictation take over a minute to appear.
- **Grammar and Formal** adapt to a busy phone the same way.
- **Uses almost no memory while you are not dictating:** Ivy loads when a text box opens and lets go a minute after you finish (on a CMF Phone 1, from 2.35 GB to about 50 MB when idle).
- **Long dictations** are split into pieces while you talk (4.4 minutes: about 4 seconds after you let go on the S26).
- **Smoother bubble** while Ivy is working (the speech engine no longer takes the time the bubble needs to draw).
- **Nothing you say is lost:** if the speech engine cannot load (for example when the phone is very low on memory), the recording is kept in History and Retry writes it later.
- **Smaller fixes:** cancelling a dictation and starting a new one right away now works; a long dictation on a slow or busy phone is still split into pieces.

## Android 1.0.2 (2026-11-08)

- The model download keeps going in the background when you close the app.

## Android 1.0.1 (2026-11-08)

- **Fixes a crash when opening Ivy for the first time** (1.0.0 stopped on the setup screen on Android 12 and later). Smaller APK (22 MB): unused Firebase libraries removed. The accessibility service no longer claims to be a disability tool.

## Android 1.0.0 (2026-11-08)

- **Ivy for Android.** Hold the floating bubble in any app, talk, and Ivy types what you meant. Fully offline, no account, no tracking. The APK is about 22 MB and is not on the Play Store: get it from the [Releases page](https://github.com/raj-7676/ivy-dictation/releases/tag/android-v1.0.1).
- On first start Ivy downloads its three model files once (about 1.5 GB, from Hugging Face), then never needs the internet. A dropped download resumes.
- Tone slider after each dictation: Original, Grammar, Formal. Um and uh are removed automatically. Source is in [android/](android/).


## 0.3.1 (2026-11-02)

- **Double-tap for hands-free now works the way you actually tap.** Two quick presses of Alt+Space up to a second apart lock the recording on (it was 0.6 s, too tight for a two-key shortcut). The recording starts on your first tap and simply carries on, so the overlay no longer blinks off between taps and nothing you say right away is lost. Tap timing is measured from the real key presses, not from how long Ivy took to react.
- **You can see and hear that hands-free is on**: the overlay says "Hands-free · Alt + Space to finish", with a double pop.
- Tap once and then hold: works as a normal hold (it finishes when you let go) instead of getting stuck hands-free.
- **Ctrl + Shift users too:** a quick double-tap of Ctrl + Shift could miss the second tap. Fixed, with the same timing as Alt + Space.
- **Instant double-taps:** keeping Alt held and tapping Space twice very fast could count as one tap, and the recording was dropped. Ivy now checks the key every 5 ms instead of every 50 ms.
- **Fast fingers:** on a quick second tap, Space often lands a moment before Alt, and Windows then doesn't report Alt + Space at all. Right after a tap, Ivy now watches the keys itself, so both keys down in any order count as the second tap. Outside that moment, Space then Alt (in a game, say) still does nothing.
- **The overlay no longer vanishes during hands-free.** A dictation that was still being written up when you double-tapped again took over the overlay with its own result and then hid it, while the new recording kept going unseen. The overlay now follows only the newest dictation; the earlier one still pastes.
- **A stray tap followed by a quick double-tap** turned hands-free on and straight off again (three taps within a second). A press in the first half second of hands-free now counts as part of the double-tap.

## 0.3.0 (2026-11-02)

- **Gaming-friendly GPU sharing.** When other programs keep the GPU above your limit, Ivy now steps aside silently: no overlay pops up over your game. The next time you press Alt+Space, Ivy shows "High GPU usage detected", loads on the CPU with a short countdown, and tells you when it's ready. It moves back to the GPU only after the load has stayed low for a full minute, so pausing a game doesn't bounce it back and forth.
- **CPU mode really stays off the graphics card** on Windows too (it kept a large buffer there before).
- **Buy me a coffee.** A "Buy me a coffee" link in the sidebar for anyone who wants to support Ivy. Ivy stays free, with no ads.
- **Smarter Touch Up spell-check:** typo fixes follow how people actually mistype (swapped letters first), and common tech words (docker, nodejs, kubernetes …) are no longer "corrected".
- Dictionary, Tone and Settings now use the full window width.
- Fixed: a quick tap of the dictation key hid a notice (such as "Speech model still downloading") the moment you let go.
- Fixed: white streaks behind the GPU/CPU switch and "Clear all" dialogs on the glass window.

## 0.2.9 (2026-10-18)

- **Ivy is coming to the Microsoft Store.** The Store version installs in one step with the speech model included (no download on first start), shows no "Windows protected your PC" warning, and the Store keeps it updated. The download from this page stays too: both are the same Ivy, released on the same day.
- **Linux joins the main release.** The .deb and .rpm packages are now part of every release next to the Windows setup, instead of a separate Linux release.
- **Fixed: Ivy could freeze completely** when you tapped the dictation key twice quickly (the hands-free double-tap). Tested with dozens of double-taps at every speed.
- **Fixed: a paste could get lost in Notepad or Office.** Ivy released keys you weren't holding before pasting, and those apps then opened their menu shortcuts and ate the paste.
- **A blocked microphone now says so.** If Windows' privacy settings block the microphone, Ivy shows "Microphone blocked" and opens the right Windows settings page, instead of silently recording nothing.
- **No browser menu on right-click.** Right-clicking inside Ivy showed Back, Refresh and Print; Refresh reloaded Ivy mid-use. Text boxes keep Cut, Copy and Paste.
- Setup wizard: clearer microphone messages, and the self-correction step shows the clean sentence.

## 0.2.8 (2026-10-09)

- **Fixed: a black window when opening Ivy after a restart.** Ivy starts hidden with Windows; opening it from the Start menu or a shortcut then showed only a black screen, until you minimized and restored it. It now opens normally every time.
- **Fixed: the Close button on the Intro film did nothing.** The title bar sat on top of it and took the click. Close and Esc both work now.
- **Tray "Dictate Now" ends a pause.** It used to start recording while the title bar still said Paused.
- Esc now closes the GPU/CPU dialog, the Clear-all dialog, the History "More options" menu and the microphone list; clicking outside the microphone list closes it too.
- An app can be in only one Tone mode: adding it to a mode takes it out of the others (before, it could sit in two and Casual silently won).
- Dictionary: words are limited to 100 characters as you type (a longer one used to show an error), and "ivy" isn't added again when "IVY" is already there.
- The empty History page shows your real dictation key instead of always "Alt+Space".

## 0.2.7 (2026-10-08)

- **Keep your history longer if you want.** History has a new **Keep for** choice: 24 hours (still the default), 2, 3, 5 or 7 days. It covers both transcripts and recordings. Choosing a shorter time deletes anything older straight away; **Clear all** still deletes everything at once. Thanks to a friend's idea for people who reuse what they dictated.
- **Check for updates** in Settings. Ivy asks GitHub for the latest version only when you press it; if there's a newer one, **Download & install** fetches it, checks its fingerprint, installs it (keeping your data, model and settings) and reopens Ivy. Nothing checks by itself in the background.
- The Setup guide on Home is now one slim line instead of a big card.
- **Intro** button in the title bar, next to Pause: watch Ivy's intro film any time (people who installed offline or updated never saw it). Press Close or Esc to stop it.

## 0.2.6 (2026-10-08)

- **New license: free to use, not for sale.** Ivy is now under the MIT License with the Commons Clause condition, and Ivy's fine-tuned speech model under Apache 2.0 with the same condition. Anyone may use Ivy for free, including at work, change it and share it; nobody may sell it or a paid product built mainly on it. The source code stays public. Earlier releases were withdrawn, and the model now downloads from this release.
- **Intro film on first start.** While Ivy downloads its speech model for the first time, a 74-second film plays full screen, after the launch animation: what Ivy does, how to use it, and why not to skip the setup wizard. It plays once, can't be skipped, and stops the moment you close or minimize Ivy (it carries on where it was when you open Ivy again). When it ends, the setup wizard opens as before. People updating from an earlier version never see it.
- Setup now shows the publisher (Yashvanraj) in Windows' installed apps list. The installer is about 30 MB bigger because of the film.

## 0.2.5 (2026-10-08)

- Ivy now downloads its speech model itself, like other apps that fetch their content after install. Setup is a normal installer again: no command window, done in seconds. On first start Ivy shows a "Getting Ivy ready" screen with the download (size, speed, time left), only that one time; when it's done, the setup wizard opens by itself. It downloads in 32 MB pieces, 8 at a time, picks up after a dropped connection by itself, and keeps what it has if you close it. If it gives up, a **Retry** button carries on where it stopped. The model is checked against its SHA-256 fingerprint before Ivy uses it.
- Dictating before the model is ready shows "Speech model still downloading · 45%" instead of doing nothing.
- The one-line PowerShell install now just fetches and runs the setup file; Ivy downloads the model the same way.
- Offline install is unchanged: put the two model files next to the setup file and Ivy never goes online.

## 0.2.4 (2026-10-07)

- Installing on a slow or unstable connection works now. The 2.4 GB model used to download over one connection, and a drop stopped the install (`curl: (18) end of response with ... bytes missing`). Both the one-line command and setup now download it in 32 MB pieces, 8 at a time, and fetch any failed piece again by themselves. Running them again keeps the finished pieces.
- When setup downloads the model itself, its window now says what it is doing ("Ivy setup: downloading the speech model") instead of showing a bare download meter.

## 0.2.3 (2026-10-07)

- No more intro sound when Windows starts. With launch-at-startup on, Ivy starts hidden, but its intro animation (with sound) still played in the background. The intro now waits until you first open Ivy's window, then plays once.
- The capsule no longer says "Pasted" when there was nowhere to paste. Ivy used to press Ctrl + V in whatever window was in front, even a dock or the desktop. Now it pastes only when the window in front has a text field focused; if Windows can't tell, Ivy pastes as before. Alt + V (paste again) is unchanged.

## 0.2.2 (2026-10-07)

- Ivy now starts on a fresh Windows too. Its speech engine needs Microsoft's Visual C++ runtime, which most PCs have but a fresh Windows doesn't (Ivy then failed with "MSVCP140.dll was not found"). Setup now carries Microsoft's official installer and runs it only when the runtime is missing or too old; Windows asks for permission once. Setup grew from 10 MB to 34 MB.

## 0.2.1 (2026-10-07)

- One-file install: download just `Ivy_0.2.1_x64-setup.exe` and run it. If the speech model isn't next to it, setup downloads it (2.4 GB, with a progress window; run setup again to resume an interrupted download). Updates keep the model you already have.
- Or install with one command in PowerShell: `irm https://raw.githubusercontent.com/raj-7676/ivy-dictation/main/install.ps1 | iex`.
- Every model file, copied or downloaded, is checked against its SHA-256 fingerprint before Ivy uses it.

## 0.2.0 (2026-10-07)

- Alt + B (undo the last paste) is removed. The app you dictated into already undoes a paste with its own Ctrl + Z.
- Your recordings, transcripts and settings now live in Local AppData (`%LOCALAPPDATA%\app.ivy.dictation`) instead of Roaming. On a work PC with a roaming profile, Windows copies Roaming AppData to a server when you sign out; Local AppData never leaves the PC. Ivy moves your existing data over once, the first time it starts.
- "Also delete your Ivy data?" at uninstall now removes everything, including the app log and WebView2's cache.
- History and the capsule show the program you dictated into ("Brave", "Notepad"), never its window title, which could hold a document name or page text. Per-app tones still recognise browser tabs like Gmail.
- The launch-at-startup entry quotes Ivy's path, so a Windows user name with a space can't make Windows look for a different program first.

## 0.1.5 (2026-10-07)

- Snippets now work anywhere in a sentence: "Send it to my email address" types your saved address in place of the trigger. Pick triggers you'd never say by accident; Alt + B undoes a paste.
- Privacy fix: the main window no longer links to Google Fonts. In 0.1.4 this made the window open a connection to fonts.googleapis.com at startup (no text or audio was sent). Ivy's fonts were already bundled, so nothing looks different.
- Security update: Tauri 2.11.6, which fixes GHSA-w28w-mhc8-qvjv (one window could read IPC data meant for another). Both of Ivy's windows only load Ivy's own local code, so this was hard to exploit in Ivy.
- WebView2's optional background traffic (experiment configs, component updates, connection telemetry) is switched off. WebView2 itself still opens one connection to Microsoft at startup that no setting turns off; nothing from Ivy goes through it (see SECURITY.md).
- Your clipboard is safer: a copied image or files now come back after a dictation (before, they were lost), and if you switch windows at the moment of pasting, your old clipboard is restored right away instead of the transcript being left on it.
- The installer no longer asks GPU or CPU; the setup wizard already does (the installer's answer was also being forgotten).
- The greeting follows the clock while Ivy stays open (morning, afternoon, evening, night).
- Alt + B now undoes a paste even if you keep holding Alt after Alt + V.
- Glass opacity and background blur now really work: lower the opacity and the desktop shows through, and "Background blur" (now an on/off switch using Windows' own Acrylic blur) frosts it. Before, a solid layer behind the window hid the desktop, so neither setting changed anything you could see.
- The launch intro is smooth (full refresh rate, no freezes): the model now loads right after it instead of during it. It has a new, quieter sound made for it: a soft fold tap as each piece of the logo lands (I on the left, Y on the right) and a warm chord as it settles. Click the Ivy logo at the top left to replay it.
- The capsule's sound wave is drawn at your screen's full resolution, so it's sharp instead of blurry on scaled displays.
- The main window's edge is a plain thin border now; the orange line along the top and left edges is gone.
- Hardening: every copy of the audio in memory is wiped, settings have size limits, two unused app permissions are removed, and a release build never looks for the model in a build-machine folder.

## 0.1.4 (2026-10-07)

First public release.

- One speech model: Qwen3-ASR-1.7B fine-tuned for dictation. It hears you and writes clean text in one pass, with self-corrections applied. Runs on any Vulkan GPU or on CPU.
- Three tones (Casual, Standard, Professional), with per-app tones.
- Touch Up spell-check, personal dictionary, Snippets.
- Hold-to-talk or hands-free (double-tap), Alt + Space or Ctrl + Shift. Alt + V pastes the last dictation again, Alt + B undoes the last paste.
- Pause (1 to 24 hours), 5-minute dictation cap with a warning.
- Smart GPU sharing: sleeps during full-screen games and videos, moves to CPU when another program keeps the GPU busy.
- Quiet-microphone boost.
- Privacy: no network calls; recordings and transcripts deleted after 24 hours; pastes kept out of Windows clipboard history.
- FitGirl-style installer: setup exe plus the model files in one folder.
