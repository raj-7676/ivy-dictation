import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { FloatingCapsule } from './components/FloatingCapsule';
import { CapsuleMode, SettingsConfig, TonePreset } from './types';
import { audioFeedback } from './services/audioFeedback';
import { Desktop, keyLabel } from './utils/platform';

// The always-on-top, system-wide overlay window. Every state transition is
// driven by real events from the Rust backend — the real Alt+Space global
// shortcut, and the real record→transcribe→cleanup→paste pipeline — never
// by browser keydown/keyup or a simulated timer.
export default function CapsuleWindow() {
  const [mode, setMode] = useState<CapsuleMode>('idle');
  const [activeTone, setActiveTone] = useState<TonePreset>('Standard');
  const [activeApp, setActiveApp] = useState<string>('Desktop');
  const [sessionId, setSessionId] = useState<string>('');
  const [pasted, setPasted] = useState<boolean>(true);
  // Real value from Settings, only for display in the "no text field
  // found" message — fetched once since the capsule window has no other
  // reason to hold live settings, and the hotkey rarely changes mid-session.
  const [manualPasteHotkey, setManualPasteHotkey] = useState<string>(keyLabel('Alt + V'));
  const dictationKey = useRef(keyLabel('Alt + Space'));
  const [touchUpStatus, setTouchUpStatus] = useState<'offer' | 'loading' | 'done' | 'clean' | 'error'>('offer');
  const idleTimer = useRef<number | undefined>(undefined);
  const [notice, setNotice] = useState('');
  const [handsFree, setHandsFree] = useState(false);
  // The newest dictation, and whether it's still recording. An earlier dictation can finish while a newer one records
  // (a hold, then a quick double-tap): its result took over the capsule and then hid it mid-recording (Yash, 2026-11-02).
  const latestDictation = useRef(0);
  const recording = useRef(false);

  // A real OS-level hide, not just rendering nothing — WebView2 can leave a
  // faint rectangular background/shadow visible even over fully transparent
  // content while the window itself stays shown (Yash: "the background is
  // in square shape" — the exact issue Friday's own Dynamic Island had
  // until it started actually hiding the window between uses).
  const goIdle = () => {
    setMode('idle');
    void invoke('hide_capsule_window');
  };

  useEffect(() => {
    const loadSettings = () => {
      // Linux's Wayland has no held-back paste key ("" makes the capsule point to History instead).
      Promise.all([invoke<SettingsConfig>('get_settings'), invoke<Desktop>('get_desktop')])
        .then(([s, desktop]) => {
          setManualPasteHotkey(desktop.wayland ? '' : keyLabel(s.manualPasteHotkey));
          dictationKey.current = keyLabel(s.hotkey);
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
    const unlistenDown = listen<{ activeApp: string; tonePreset: TonePreset; dictationId: number }>(
      'ivy://hotkey-down',
      (e) => {
        clearTimeout(idleTimer.current);
        latestDictation.current = e.payload.dictationId;
        recording.current = true;
        setActiveApp(e.payload.activeApp);
        setActiveTone(e.payload.tonePreset);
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
    });
    const unlistenManualPaste = listen<boolean | { pasted: boolean; activeApp?: string }>('ivy://manual-paste', (e) => {
      if (recording.current) return; // Alt + V while recording: it still pastes, the capsule stays on the recording
      clearTimeout(idleTimer.current);
      setMode('manual-pasted');
      if (typeof e.payload === 'object' && e.payload !== null) {
        setPasted(e.payload.pasted);
        if (e.payload.activeApp) setActiveApp(e.payload.activeApp);
      } else {
        setPasted(Boolean(e.payload));
      }
      audioFeedback.playSuccessChime();
      idleTimer.current = window.setTimeout(goIdle, 1800);
    });
    // Fires once, 90s after a real autostart launch — see `setup()` in
    // lib.rs. Never on a manual launch or the first-ever run.
    // Smart eviction moved dictation to CPU because other programs were loading the GPU (gpu_monitor.rs).
    // First Alt+Space after the silent switch (nothing records on it): 3-2-1 while the model loads on CPU, then
    // "Ready · press Alt+Space to dictate".
    const unlistenGpuEvicted = listen('ivy://gpu-evicted', () => {
      clearTimeout(idleTimer.current);
      setMode('notice');
      const key = dictationKey.current;
      [3, 2, 1].forEach((n, i) =>
        window.setTimeout(() => {
          setNotice(`High GPU usage detected · switching to CPU · ${n}`);
        }, i * 1000)
      );
      // "again": that first press recorded nothing (Yash read the old "press Alt + Space to dictate" as wrong, 2026-11-05).
      window.setTimeout(() => setNotice(`Ready · press ${key} again to dictate`), 3000);
      idleTimer.current = window.setTimeout(goIdle, 6000);
    });
    // The hotkey was pressed before the speech model was in place (lib.rs handle_hotkey_down).
    const unlistenNotice = listen<string>('ivy://notice', (e) => {
      clearTimeout(idleTimer.current);
      setNotice(e.payload);
      setMode('notice');
      idleTimer.current = window.setTimeout(goIdle, 3500);
    });
    const unlistenBackgroundReady = listen('ivy://background-ready', () => {
      if (recording.current) return;
      clearTimeout(idleTimer.current);
      setMode('launched');
      idleTimer.current = window.setTimeout(goIdle, 3200);
    });
    const unlistenComplete = listen<{
      dictationId: number;
      success: boolean;
      activeApp: string;
      sessionId: string;
      pasted: boolean;
      /** False after a paste on Linux's Wayland into an app Ivy can't see: Touch Up couldn't check it's still there. */
      touchUp: boolean;
    }>('ivy://dictation-complete', (e) => {
      // An earlier dictation (it still pastes), or a microphone that never opened (its notice follows).
      if (e.payload.dictationId !== latestDictation.current) return;
      clearTimeout(idleTimer.current);
      setActiveApp(e.payload.activeApp);
      setSessionId(e.payload.sessionId);
      setPasted(e.payload.pasted);
      setTouchUpStatus('offer');
      setMode(e.payload.success ? 'pasted' : 'failed');
      if (e.payload.success) audioFeedback.playSuccessChime();
      // A real session to retry against gets more time on screen than a
      // plain "didn't hear anything" with nothing to retry. The held-back
      // case (no text field found) gets real reading time too — it's
      // telling the user a hotkey to remember (Alt+V), not just confirming
      // a paste that already happened, so a quick glance isn't enough.
      const delay = !e.payload.success
        ? e.payload.sessionId ? 7000 : 2500
        : e.payload.pasted ? 1600 : 3000;
      // Touch Up (spell-fix) is only ever offered after a real paste —
      // never for the held-back-text case or a failed dictation. After the normal
      // "Pasted to X" confirmation window, the capsule shows the optional
      // button for a further 7s (Yash: time to let go of the hotkey and read it), then dismisses if unclicked.
      if (e.payload.success && e.payload.pasted && e.payload.touchUp) {
        idleTimer.current = window.setTimeout(() => {
          setMode('touch-up');
          idleTimer.current = window.setTimeout(goIdle, 7000);
        }, delay);
      } else {
        idleTimer.current = window.setTimeout(goIdle, delay);
      }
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
      clearTimeout(idleTimer.current);
    };
  }, []);

  // Retries against the audio already saved for this session — no
  // re-recording. Reuses the 'transcribing' visual for the retry itself.
  const retry = async () => {
    if (!sessionId) return;
    clearTimeout(idleTimer.current);
    setMode('transcribing');
    try {
      const res = await invoke<{ pasted: boolean }>('retry_transcription', { id: sessionId, fromCapsule: true });
      setPasted(res.pasted);
      setMode('pasted');
      idleTimer.current = window.setTimeout(goIdle, 1600);
    } catch {
      setMode('failed');
      idleTimer.current = window.setTimeout(goIdle, 7000);
    }
  };

  const cancel = () => {
    recording.current = false;
    clearTimeout(idleTimer.current);
    setMode('idle');
    void invoke('cancel_dictation');
  };

  // Touch Up: reads the session's own already-pasted transcript, asks the
  // backend to fix misspelled words (spell-check only, never rephrasing, see
  // `spellcheck.rs`), and swaps the pasted text for the result.
  // Never runs automatically; only this explicit click starts it.
  const touchUp = async () => {
    if (!sessionId) return;
    clearTimeout(idleTimer.current);
    setTouchUpStatus('loading');
    try {
      const swapped = await invoke<boolean>('touch_up_transcript', { id: sessionId });
      setTouchUpStatus(swapped ? 'done' : 'clean');
    } catch {
      setTouchUpStatus('error');
    }
    idleTimer.current = window.setTimeout(goIdle, 1800);
  };

  return (
    <FloatingCapsule
      mode={mode}
      activeTone={activeTone}
      activeApp={activeApp}
      handsFreeKey={handsFree && mode === 'recording' ? dictationKey.current : undefined}
      pasted={pasted}
      manualPasteHotkey={manualPasteHotkey}
      canRetry={!!sessionId}
      touchUpStatus={touchUpStatus}
      notice={notice}
      dictationKey={dictationKey.current}
      onRetry={retry}
      onCancel={cancel}
      onTouchUp={touchUp}
    />
  );
}
