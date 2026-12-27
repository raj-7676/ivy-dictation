import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { emit, listen } from '@tauri-apps/api/event';
import { BadgeIcon, FloatingCapsule } from './components/FloatingCapsule';
import { CapsuleMode, SettingsConfig, TextTone } from './types';
import { audioFeedback } from './services/audioFeedback';

// The always-on-top, system-wide overlay window. Every state transition is
// driven by real events from the Rust backend — the real Alt+Space global
// shortcut, and the real record→transcribe→cleanup→paste pipeline — never
// by browser keydown/keyup or a simulated timer.
export default function CapsuleWindow() {
  const [mode, setMode] = useState<CapsuleMode>('idle');
  const [activeApp, setActiveApp] = useState<string>('Desktop');
  const [sessionId, setSessionId] = useState<string>('');
  const [pasted, setPasted] = useState<boolean>(true);
  // Real value from Settings, only for display in the "no text field
  // found" message — fetched once since the capsule window has no other
  // reason to hold live settings, and the hotkey rarely changes mid-session.
  const [manualPasteHotkey, setManualPasteHotkey] = useState<string>('Alt + V');
  const dictationKey = useRef('Alt + Space');
  // The slider: which version of the text is in the app, and which one is being written.
  const [tone, setTone] = useState<TextTone>('original');
  const [writing, setWriting] = useState<TextTone | null>(null);
  const wanted = useRef<TextTone | null>(null);
  const held = useRef(false);
  const aim = useRef(0);
  // Everything still to come for what is on screen. Whatever takes over the overlay clears all of it first.
  const timers = useRef<number[]>([]);
  const clear = () => timers.current.splice(0).forEach((t) => clearTimeout(t));
  const later = (then: () => void, ms: number) => void timers.current.push(window.setTimeout(then, ms));
  // What is on screen now, for answers that arrive later (a rewrite, a retry).
  const shown = useRef(mode);
  shown.current = mode;
  const [notice, setNotice] = useState<{ text: string; icon: BadgeIcon; download?: boolean }>({ text: '', icon: 'alert' });
  const [handsFree, setHandsFree] = useState(false);
  // The newest dictation, and whether it's still recording. An earlier dictation can finish while a newer one records
  // (a hold, then a quick double-tap): its result took over the capsule and then hid it mid-recording (Yash, 2026-11-02).
  const latestDictation = useRef(0);
  const [take, setTake] = useState(0);
  const recording = useRef(false);

  // A real OS-level hide, not just rendering nothing — WebView2 can leave a
  // faint rectangular background/shadow visible even over fully transparent
  // content while the window itself stays shown (Yash: "the background is
  // in square shape" — the exact issue Friday's own Dynamic Island had
  // until it started actually hiding the window between uses).
  const goIdle = () => {
    setMode('idle');
    // Once the pill has faded out; a new dictation meanwhile keeps the window.
    later(() => void invoke('hide_capsule_window'), 160);
  };

  useEffect(() => {
    const loadSettings = () => {
      invoke<SettingsConfig>('get_settings')
        .then((s) => {
          setManualPasteHotkey(s.manualPasteHotkey);
          dictationKey.current = s.hotkey;
        })
        .catch(() => {});
    };
    loadSettings();

    // This window is created once at startup and never remounts (it only
    // ever shows/hides), so it re-fetches on a real settings change.
    let unlistenSettings: (() => void) | undefined;
    try {
      listen('ivy://settings-updated', loadSettings)
        .then((f) => {
          unlistenSettings = f;
        })
        .catch(() => {});
    } catch {
      /* no Tauri host */
    }
    return () => unlistenSettings?.();
  }, []);

  useEffect(() => {
    const unlistenDown = listen<{ activeApp: string; dictationId: number }>(
      'ivy://hotkey-down',
      (e) => {
        clear();
        latestDictation.current = e.payload.dictationId;
        setTake(e.payload.dictationId);
        recording.current = true;
        // A rewrite of the last text must not take the overlay back.
        wanted.current = null;
        setWriting(null);
        setActiveApp(e.payload.activeApp);
        setSessionId('');
        setHandsFree(false);
        setMode('recording');
        audioFeedback.playStartBeep();
      }
    );
    // A double-tap locked the recording on (lib.rs route_dictation_press): say so, with a double pop.
    const unlistenHandsFree = listen('ivy://hands-free', () => {
      setHandsFree(true);
      audioFeedback.playStartBeep();
      window.setTimeout(() => audioFeedback.playStartBeep(), 120);
    });
    const unlistenUp = listen('ivy://hotkey-up', () => {
      recording.current = false;
      setMode('transcribing');
    });
    const unlistenCancelled = listen('ivy://dictation-cancelled', () => {
      recording.current = false;
      clear();
      goIdle();
    });
    const unlistenManualPaste = listen<boolean | { pasted: boolean; activeApp?: string }>('ivy://manual-paste', (e) => {
      if (recording.current) return; // Alt + V while recording: it still pastes, the capsule stays on the recording
      clear();
      setMode('manual-pasted');
      if (typeof e.payload === 'object' && e.payload !== null) {
        setPasted(e.payload.pasted);
        if (e.payload.activeApp) setActiveApp(e.payload.activeApp);
      } else {
        setPasted(Boolean(e.payload));
      }
      audioFeedback.playSuccessChime();
      later(goIdle, 1800);
    });
    // Fires once, 90s after a real autostart launch — see `setup()` in
    // lib.rs. Never on a manual launch or the first-ever run.
    // Smart eviction moved dictation to CPU because other programs were loading the GPU (gpu_monitor.rs).
    // First Alt+Space after the silent switch (nothing records on it): 3-2-1 while the model loads on CPU, then
    // "Ready · press Alt+Space to dictate".
    const unlistenGpuEvicted = listen('ivy://gpu-evicted', () => {
      clear();
      setMode('notice');
      [3, 2, 1].forEach((n, i) =>
        later(() => {
          setNotice({ text: 'Your graphics card is busy, switching to the processor', icon: `${n}` as BadgeIcon });
        }, i * 1000)
      );
      // "again": that first press recorded nothing (Yash read the old "press Alt + Space to dictate" as wrong, 2026-11-05).
      later(() => setNotice({ text: 'Ready', icon: 'tick' }), 3000);
      later(goIdle, 6000);
    });
    // The hotkey was pressed before the speech model was in place (lib.rs handle_hotkey_down).
    const unlistenNotice = listen<string>('ivy://notice', (e) => {
      clear();
      setNotice({ text: e.payload, icon: 'alert' });
      setMode('notice');
      later(goIdle, 3500);
    });
    const unlistenBackgroundReady = listen('ivy://background-ready', () => {
      if (recording.current) return;
      clear();
      setMode('launched');
      later(goIdle, 3200);
    });
    const unlistenComplete = listen<{
      dictationId: number;
      success: boolean;
      activeApp: string;
      sessionId: string;
      pasted: boolean;
      rewritable: boolean;
    }>('ivy://dictation-complete', (e) => {
      // An earlier dictation (it still pastes), or a microphone that never opened (its notice follows).
      if (e.payload.dictationId !== latestDictation.current) return;
      clear();
      setActiveApp(e.payload.activeApp);
      setSessionId(e.payload.sessionId);
      setPasted(e.payload.pasted);
      setTone('original');
      setWriting(null);
      wanted.current = null;
      if (e.payload.success) audioFeedback.playSuccessChime();
      // A real session to retry against gets more time on screen than a
      // plain "didn't hear anything" with nothing to retry. The held-back
      // case (no text field found) gets real reading time too — it's
      // telling the user a hotkey to remember (Alt+V), not just confirming
      // a paste that already happened, so a quick glance isn't enough.
      const delay = !e.payload.success
        ? e.payload.sessionId ? 7000 : 2500
        : e.payload.pasted ? 900 : 3000;
      // "Pasted" with Original | Grammar | Formal below it, only after a real paste: never for held-back text or a
      // failed dictation.
      const slider = e.payload.success && e.payload.rewritable;
      held.current = false;
      setMode(slider ? 'tone' : e.payload.success ? 'pasted' : 'failed');
      later(goIdle, slider ? 3000 : delay);
    });
    return () => {
      unlistenDown.then((f) => f());
      unlistenHandsFree.then((f) => f());
      unlistenUp.then((f) => f());
      unlistenCancelled.then((f) => f());
      unlistenManualPaste.then((f) => f());
      unlistenBackgroundReady.then((f) => f());
      unlistenGpuEvicted.then((f) => f());
      unlistenNotice.then((f) => f());
      unlistenComplete.then((f) => f());
      clear();
    };
  }, []);

  // Retries against the audio already saved for this session — no
  // re-recording. Reuses the 'transcribing' visual for the retry itself.
  const retry = async () => {
    if (!sessionId) return;
    clear();
    setMode('transcribing');
    const newest = latestDictation.current;
    const over = () => shown.current !== 'transcribing' || latestDictation.current !== newest; // cancelled, or a new dictation
    try {
      const res = await invoke<{ pasted: boolean }>('retry_transcription', { id: sessionId });
      if (over()) return;
      setPasted(res.pasted);
      setMode('pasted');
      later(goIdle, 1600);
    } catch {
      if (over()) return;
      setMode('failed');
      later(goIdle, 7000);
    }
  };

  const cancel = () => {
    recording.current = false;
    clear();
    goIdle();
    void invoke('cancel_dictation');
  };

  // The slider closes by itself, soon (Yash, 2026-12-26: 7 seconds were "absolutely annoying"), but not while the pointer is
  // on it or a version is being written.
  const stay = () => {
    if (shown.current !== 'tone') return;
    clear();
    if (!held.current && !wanted.current) later(goIdle, 1200);
  };

  // Rewrites the text that was just pasted, in place. "Original" puts the spoken words back. Changing your mind while
  // one is being written goes straight to the newest pick.
  const pickTone = async (next: TextTone) => {
    if (!sessionId || next === (wanted.current ?? tone)) return stay();
    wanted.current = next;
    setWriting(next);
    stay();
    const id = sessionId;
    try {
      await invoke('set_text_tone', { id, tone: next });
      if (wanted.current !== next) return;
      wanted.current = null;
      setTone(next);
      setWriting(null);
      stay();
    } catch (e) {
      if (wanted.current !== next) return;
      wanted.current = null;
      setWriting(null);
      if (shown.current !== 'tone') return;
      clear();
      const download = e === 'needs-download';
      setNotice({ text: download ? 'Grammar and Formal need a 2.7 GB download' : String(e), icon: 'alert', download });
      setMode('notice');
      later(goIdle, download ? 8000 : 3500);
    }
  };

  return (
    <FloatingCapsule
      mode={mode}
      take={take}
      activeApp={activeApp}
      handsFreeKey={handsFree && mode === 'recording' ? dictationKey.current : undefined}
      pasted={pasted}
      manualPasteHotkey={manualPasteHotkey}
      canRetry={!!sessionId}
      tone={tone}
      writing={writing}
      notice={notice}
      dictationKey={dictationKey.current}
      onRetry={retry}
      onDownload={
        notice.download
          ? () => {
              void invoke('download_rewrite_model');
              void invoke('show_main_window');
              void emit('ivy://open-settings'); // the progress is there
              goIdle();
            }
          : undefined
      }
      onCancel={cancel}
      onTone={pickTone}
      onHold={(on) => {
        held.current = on;
        stay();
        if (on) void invoke('warm_rewriter');
      }}
      onAim={(over) => {
        window.clearTimeout(aim.current);
        // Passing over a tone on the way to another one doesn't start it.
        aim.current = window.setTimeout(() => invoke('aim_tone', { id: sessionId ?? '', tone: over }), over ? 120 : 0);
      }}
    />
  );
}
