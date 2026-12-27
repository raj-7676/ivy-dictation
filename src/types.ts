export interface DictationSession {
  id: string;
  preview: string;
  fullTranscript: string;
  /** Display string, e.g. "Today, 2:42 PM". Not parseable — use createdAt. */
  timestamp: string;
  /** Epoch ms, stamped by the Rust backend on insert. 0 for pre-v0.2 entries. */
  createdAt: number;
  duration: string;
  durationSec: number;
  appTarget: string;
  wordsCount: number;
  audioDuration: number;
  /** Absolute path to the saved recording, or "" if none was kept. */
  audioPath: string;
  /** Its first words. Absent for a short one: `preview` is enough then. */
  title?: string;
}

export type ScreenState = 'home' | 'history' | 'dictionary' | 'settings' | 'first-run';

export type CapsuleMode = 'idle' | 'recording' | 'transcribing' | 'pasted' | 'failed' | 'launched' | 'manual-pasted' | 'tone' | 'notice';

/** The versions of a dictation the overlay's slider switches between, right after a paste. */
export type TextTone = 'original' | 'grammar' | 'formal';

/** Where Ivy runs. Both: words on the processor, Grammar and Formal on the graphics card. Auto: the user hasn't chosen, so Ivy
 *  goes by what it measured on this PC. */
export type HardwareMode = 'auto' | 'both' | 'cpu' | 'card';

export interface SettingsConfig {
  hotkey: string;
  personalDictionary: string[];
  /** Say the trigger on its own and Ivy types the text instead. */
  snippets: { trigger: string; text: string }[];
  /** How long history (transcripts + recordings) is kept, 1 to 7 days. */
  historyDays: number;
  selectedMic: string;
  availableMics: string[];
  /** Main window glass background opacity, 30-95 (%). */
  glassOpacity: number;
  /** Main window backdrop blur, 12-50 (px). */
  glassBlur: number;
  hardwareMode: HardwareMode;
  /** The slider after each paste. Off: Ivy only turns speech into text. */
  grammarAndFormal: boolean;
  /** Register Ivy to launch in the background at Windows sign-in (real
   *  registry Run-key entry via the OS, not a simulated switch). */
  launchAtStartup: boolean;
  /** Separate, user-remappable shortcut that pastes a dictation's transcript
   *  when Ivy found no text field to paste into automatically — Ivy never
   *  touches the real clipboard on its own in that case (it could hold
   *  something the user actually meant to keep, like a password or an API
   *  key); this hotkey injects the held-back text on demand instead. */
  manualPasteHotkey: string;
  /** True when user has completed or dismissed the initial onboarding wizard. */
  onboardingCompleted?: boolean;
}

export interface UserStats {
  totalWords: number;
  wordsPerMinute: number;
  dayStreak: number;
  lastActiveDate: string;
  totalDurationSec: number;
  sessionCount: number;
  dailyWords: Record<string, number>;
}

