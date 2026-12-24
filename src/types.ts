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
  /** Short auto-generated title, filled in by a background pass after the
   *  dictation has already pasted. Absent until that finishes — fall back
   *  to `preview` as the row headline until it does. */
  title?: string;
}

export type ScreenState = 'home' | 'history' | 'dictionary' | 'settings' | 'first-run';

export type CapsuleMode = 'idle' | 'recording' | 'transcribing' | 'pasted' | 'failed' | 'launched' | 'manual-pasted' | 'tone' | 'notice';

/** The versions of a dictation the overlay's slider switches between, right after a paste. */
export type TextTone = 'original' | 'grammar' | 'formal';

export type HardwareMode = 'gpu' | 'cpu';

export interface HardwareStatus {
  activeEngine: 'gpu' | 'cpu' | 'evicted';
  configuredMode: HardwareMode;
  gpuName: string;
  gpuUsagePercent: number;
  vramUsedMb: number;
  vramTotalMb: number;
  isEvicted: boolean;
  /** True when the machine is genuinely running on battery (AC unplugged),
   *  read from Windows' own power status — not a guess. Dictation forces
   *  CPU whenever this is true, regardless of the configured mode. */
  onBattery: boolean;
}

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
  /** Where Ivy's lite model runs: GPU (graphics card, through Vulkan) or CPU (any PC; no graphics memory). */
  hardwareMode: HardwareMode;
  /** Automatically unload models from VRAM when GPU usage >= threshold (e.g. gaming). */
  smartVramEviction: boolean;
  /** GPU utilization threshold (percentage, e.g. 90) to trigger eviction. */
  vramEvictionThreshold: number;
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

