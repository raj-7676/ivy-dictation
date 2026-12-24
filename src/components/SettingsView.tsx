import React, { useState, useEffect, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { ChevronDown, Check } from 'lucide-react';
import { HoneyButton, HoneySlider, HoneySwitch, HoneyTabs, Keys } from './HoneyControls';
import { SettingsConfig, HardwareMode, HardwareStatus } from '../types';
import { ModeMatrix, modeCombo } from './ModeMatrix';
import { RewriteModel } from './ModelDownload';
import { useEscape } from '../utils/useEscape';

interface SettingsViewProps {
  settings: SettingsConfig;
  onUpdateSettings: (newSettings: Partial<SettingsConfig>) => void;
  onReplayOnboarding?: () => void;
}

const ACCENT_RGB = '255, 146, 32';
// Two choices only (Yash, 2026-10-06). Ctrl + Shift is watched by modifier_hotkey.rs.
const DICTATION_KEYS = ['Alt + Space', 'Ctrl + Shift'];

type UpdateState =
  | { s: 'idle' }
  | { s: 'checking' }
  | { s: 'current'; current: string }
  | { s: 'available'; latest: string }
  | { s: 'downloading'; pct: number }
  | { s: 'error'; msg: string };

/** Ivy goes online here only when the button is pressed (update.rs). */
const UpdatesControl: React.FC = () => {
  const [st, setSt] = useState<UpdateState>({ s: 'idle' });
  // The Microsoft Store build is updated by the Store (store.rs).
  const [fromStore, setFromStore] = useState(false);
  useEffect(() => {
    invoke<boolean>('is_store_app').then(setFromStore).catch(() => {});
  }, []);
  useEffect(() => {
    let off: (() => void) | undefined;
    listen<number>('ivy://update-progress', (e) => setSt({ s: 'downloading', pct: e.payload }))
      .then((f) => (off = f))
      .catch(() => {});
    return () => off?.();
  }, []);
  const check = () => {
    setSt({ s: 'checking' });
    invoke<{ current: string; latest: string; newer: boolean }>('check_for_update')
      .then((r) => setSt(r.newer ? { s: 'available', latest: r.latest } : { s: 'current', current: r.current }))
      .catch((e) => setSt({ s: 'error', msg: `Couldn't check (${e}). Try again later.` }));
  };
  const install = () => {
    setSt({ s: 'downloading', pct: 0 });
    invoke('install_update').catch((e) => setSt({ s: 'error', msg: `Update stopped: ${e}.` }));
  };
  const btn = 'h-9 px-4 rounded-full text-[13px] font-medium transition-colors duration-150';
  if (fromStore)
    return (
      <div className="flex items-center gap-3">
        <span className="text-[12px] text-white/60">Updates automatically from the Microsoft Store</span>
        <button
          onClick={() => void invoke('open_store_page')}
          className={`${btn} text-white/80 bg-white/[0.06] hover:bg-white/[0.12] hover:text-white`}
        >
          Open in Store
        </button>
      </div>
    );
  return (
    <div className="flex items-center gap-3">
      {st.s === 'current' && <span className="text-[12px] text-emerald-400">Up to date (v{st.current})</span>}
      {st.s === 'error' && <span className="text-[12px] text-amber-300 max-w-[220px]">{st.msg}</span>}
      {st.s === 'downloading' && (
        <span className="text-[12px] text-white/70">
          {`Downloading ${st.pct}%… Ivy restarts by itself.`}
        </span>
      )}
      {st.s === 'available' ? (
        <HoneyButton onClick={install}>
          Install v{st.latest}
        </HoneyButton>
      ) : (
        st.s !== 'downloading' && (
          <button
            onClick={check}
            disabled={st.s === 'checking'}
            className={`${btn} text-white/80 bg-white/[0.06] hover:bg-white/[0.12] hover:text-white disabled:opacity-50`}
          >
            {st.s === 'checking' ? 'Checking…' : 'Check for updates'}
          </button>
        )
      )}
    </div>
  );
};

const Row: React.FC<{
  title: string;
  description: string;
  children: React.ReactNode;
}> = ({ title, description, children }) => (
  <div className="flex items-start justify-between gap-6 py-5">
    <div className="min-w-0">
      <div className="text-[15px] font-medium text-white">{title}</div>
      <p className="text-[13px] text-white/65 mt-1 leading-relaxed max-w-lg">{description}</p>
    </div>
    <div className="shrink-0 flex items-center gap-3">{children}</div>
  </div>
);

const SliderRow: React.FC<{
  title: string;
  value: number;
  unit: string;
  min: number;
  max: number;
  minLabel: string;
  maxLabel: string;
  onChange: (value: number) => void;
}> = ({ title, value, unit, min, max, minLabel, maxLabel, onChange }) => (
  <div className="py-5">
    <div className="flex items-baseline justify-between">
      <span className="text-[15px] font-medium text-white">{title}</span>
      <span className="text-[14px] tabular-nums text-white/85">
        {value}
        {unit}
      </span>
    </div>
    <div className="mt-3">
      <HoneySlider label={title} value={value} min={min} max={max} onChange={onChange} />
    </div>
    <div className="flex items-center justify-between mt-1.5 text-[12px] text-white/55">
      <span>{minLabel}</span>
      <span>{maxLabel}</span>
    </div>
  </div>
);

export const SettingsView: React.FC<SettingsViewProps> = ({
  settings,
  onUpdateSettings,
  onReplayOnboarding,
}) => {
  // Which hotkey field is being captured, if any — `null` means neither
  // capture box is open. Shared so only one capture can be active at a time.
  const [micDropdownOpen, setMicDropdownOpen] = useState(false);
  const [mics, setMics] = useState<string[]>([]);
  const [micsBlocked, setMicsBlocked] = useState(false);
  const [pendingModeSwitch, setPendingModeSwitch] = useState<HardwareMode | null>(null);
  const [isRestarting, setIsRestarting] = useState(false);
  useEscape(micDropdownOpen, () => setMicDropdownOpen(false));
  useEscape(!!pendingModeSwitch && !isRestarting, () => setPendingModeSwitch(null));
  const [hardwareStatus, setHardwareStatus] = useState<HardwareStatus>({
    activeEngine: 'cpu',
    configuredMode: settings.hardwareMode || 'gpu',
    gpuName: 'Detecting...',
    gpuUsagePercent: 0,
    vramUsedMb: 0,
    vramTotalMb: 0,
    isEvicted: false,
    onBattery: false,
  });

  const loadHardwareStatus = useCallback(async () => {
    try {
      const status = await invoke<HardwareStatus>('get_hardware_status');
      setHardwareStatus(status);
    } catch {
      // Fallback if command not ready
    }
  }, []);

  useEffect(() => {
    void loadHardwareStatus();
    const interval = setInterval(() => {
      void loadHardwareStatus();
    }, 1000);

    let batteryRef: any = null;
    let handleBatteryChange: (() => void) | null = null;

    if (typeof navigator !== 'undefined' && 'getBattery' in navigator) {
      (navigator as any)
        .getBattery()
        .then((bat: any) => {
          batteryRef = bat;
          handleBatteryChange = () => {
            void loadHardwareStatus();
          };
          bat.addEventListener('chargingchange', handleBatteryChange);
        })
        .catch(() => {});
    }

    return () => {
      clearInterval(interval);
      if (batteryRef && handleBatteryChange) {
        batteryRef.removeEventListener('chargingchange', handleBatteryChange);
      }
    };
  }, [loadHardwareStatus]);

  // Real devices from the OS, via the same cpal host the Rust backend
  // actually records from — not the browser's WebRTC device list, which
  // could name a different device than the one dictation really uses. An
  // empty list means no input device or Windows has blocked mic access for
  // the app, never invented names.
  const loadMics = useCallback(async () => {
    try {
      const names = await invoke<string[]>('list_audio_input_devices');
      setMics(names);
      setMicsBlocked(names.length === 0);
    } catch {
      setMics([]);
      setMicsBlocked(true);
    }
  }, []);

  useEffect(() => {
    void loadMics();
    // Real bug (Yash, 2026-09-23): a newly plugged-in mic didn't show up
    // until the whole app was restarted — this only ever fetched once, on
    // mount. `list_audio_input_devices` itself re-enumerates fresh from
    // cpal every call (no caching on the Rust side), so refetching here is
    // enough — no restart needed. Refresh on window focus (covers "plugged
    // it in, tabbed back to Ivy") and whenever the picker is actually opened.
    const onFocus = () => void loadMics();
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  }, [loadMics]);

  // Windows' own mic privacy prompt appears the first time cpal opens the
  // device, not through a JS permission API — retrying the real list is all
  // there is to "grant access" from this screen.
  const grantMicAccess = () => void loadMics();

  // No process restart: the STT engine already reloads itself in the
  // requested mode on the very next dictation (`stt::engine()` compares
  // the loaded engine's `is_gpu` against the setting and swaps if it
  // differs — see `src-tauri/src/stt.rs`). `apply_hardware_mode` just
  // unloads both engines now so the old one's VRAM/RAM is freed
  // immediately instead of sitting there until that next dictation.
  // A prior version called `restart_app` (kills and relaunches the whole
  // process) here, but Tauri's `app.restart()` races the single-instance
  // plugin's OS mutex on Windows: the new process can see the old one
  // still holding it and just refocus that stale window instead of
  // actually relaunching, so the "restart" sometimes silently did nothing.
  const handleConfirmModeSwitch = async () => {
    if (!pendingModeSwitch) return;
    setIsRestarting(true);
    try {
      // One save only: a second save_settings within 100ms hits the backend
      // rate limit, throws, and skips apply_hardware_mode below.
      onUpdateSettings({ hardwareMode: pendingModeSwitch });
      await invoke('apply_hardware_mode');
    } catch (e) {
      console.error('Failed to apply hardware mode:', e);
    } finally {
      setIsRestarting(false);
      setPendingModeSwitch(null);
    }
  };

  const effectiveMode: HardwareMode = hardwareStatus.onBattery || hardwareStatus.isEvicted ? 'cpu' : settings.hardwareMode || 'gpu';
  const chipStyle = {
    backgroundColor: 'rgba(255,255,255,0.07)',
  };

  return (
    <div id="screen-settings" className="flex-1 flex flex-col h-full overflow-y-auto">
      <header className="px-8 pt-7 pb-2 shrink-0">
        <h1 className="text-[28px] font-semibold tracking-tight text-white/95">Settings</h1>
        <p className="text-[16px] leading-snug text-white/80 mt-2 text-pretty max-w-2xl">How Ivy listens, writes, and pastes.</p>
      </header>

      <div className={`px-8 pb-10 w-full`}>
        <div className="pb-2">
          <h2 className="text-[16px] font-semibold tracking-tight text-white/95 mt-4">Appearance</h2>
        </div>
        <div className="divide-y divide-white/[0.06] mb-2">
          <SliderRow
            title="Glass opacity"
            value={settings.glassOpacity}
            unit="%"
            min={30}
            max={95}
            minLabel="30% (high transparency)"
            maxLabel="95% (nearly solid)"
            onChange={(v) => onUpdateSettings({ glassOpacity: v })}
          />
          {/* On/off, not a slider: Windows Acrylic has one fixed blur strength. Glass opacity above
              sets how much of the blurred desktop shows through. */}
          <Row
            title="Background blur"
            description="Frosted glass: the desktop behind Ivy shows through blurred. Lower Glass opacity to see more of it."
          >
            <HoneySwitch id="background-blur-toggle" label="Background blur" on={settings.glassBlur > 0} onChange={(on) => onUpdateSettings({ glassBlur: on ? 40 : 0 })} />
          </Row>
        </div>
        <div className="divide-y divide-white/[0.06]">
          <Row
            title="Dictation shortcut"
            description="Hold to record, let go to paste. Press twice quickly for hands-free, and once more to stop."
          >
            <HoneyTabs
              label="Dictation shortcut"
              value={settings.hotkey}
              onPick={(hotkey) => onUpdateSettings({ hotkey })}
              items={DICTATION_KEYS.map((key) => ({ id: key, label: key }))}
            />
          </Row>
          <Row
            title="Paste held-back text"
            description={'No text box when you finished speaking? Ivy keeps your words in its own clipboard (your normal clipboard is never touched). Click where you want them and press Alt\u00a0+\u00a0V.'}
          >
            <Keys combo="Alt + V" />
          </Row>
          <Row
            title="Grammar and Formal"
            description="After each paste, a small slider lets you fix the grammar or make the text formal. Formal works in English. It all runs on this PC."
          >
            <RewriteModel />
          </Row>
          <Row title="Microphone" description="The input Ivy records from.">
            {micsBlocked || mics.length === 0 ? (
              <button
                onClick={grantMicAccess}
                className="px-3.5 py-2 rounded-full text-[13px] text-white/85 hover:bg-white/[0.08] transition-colors duration-150"
                style={chipStyle}
              >
                No microphone found. Try again
              </button>
            ) : (
              <div className="relative">
                <button
                  id="mic-select-dropdown"
                  onClick={() => {
                    if (!micDropdownOpen) void loadMics();
                    setMicDropdownOpen(!micDropdownOpen);
                  }}
                  className="flex items-center gap-2.5 px-3.5 py-2 rounded-full text-[13px] text-white/85 hover:bg-white/[0.08] transition-colors duration-150 min-w-[200px] max-w-[320px] justify-between"
                  style={chipStyle}
                >
                  <span className="flex items-center gap-2 truncate">
                    <span className="w-1.5 h-1.5 rounded-full bg-emerald-400 shrink-0" />
                    <span className="truncate">{settings.selectedMic || mics[0]}</span>
                  </span>
                  <ChevronDown className="w-3.5 h-3.5 text-white/55 shrink-0" />
                </button>

                {micDropdownOpen && (
                <>
                <div className="fixed inset-0 z-10" onClick={() => setMicDropdownOpen(false)} />
                <div
                  className="absolute z-20 top-full right-0 mt-1.5 min-w-full rounded-2xl overflow-hidden py-1"
                  style={{
                    backgroundColor: '#1d1916',
                    border: '1px solid rgba(255,255,255,0.1)',
                  }}
                >
                    {mics.map((mic) => (
                      <button
                        key={mic}
                        onClick={() => {
                          onUpdateSettings({ selectedMic: mic, availableMics: mics });
                          setMicDropdownOpen(false);
                        }}
                        className="w-full flex items-center justify-between gap-4 px-3.5 py-2 text-[12px] text-left text-white/80 hover:bg-white/[0.07] transition-colors duration-150 whitespace-nowrap"
                      >
                        <span>{mic}</span>
                        {settings.selectedMic === mic && (
                          <Check className="w-3.5 h-3.5" style={{ color: `rgb(${ACCENT_RGB})` }} />
                        )}
                      </button>
                    ))}
                  </div>
                </>
                )}
              </div>
            )}
          </Row>

          {/* Compute Acceleration (GPU vs CPU) */}
          <div className="py-5 border-t border-white/[0.06]">
            <div className="flex items-start justify-between gap-6 mb-3">
              <div className="min-w-0">
                <div className="text-[15px] font-medium text-white flex items-center gap-2">
                  <span>Where Ivy runs</span>
                  <span
                    className={`inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[12px] font-medium ${
                      hardwareStatus.activeEngine === 'gpu'
                        ? 'text-white/65'
                        : hardwareStatus.activeEngine === 'evicted'
                        ? 'text-amber-300'
                        : 'text-white/65'
                    }`}
                  >
                    <span
                      className={`w-1.5 h-1.5 rounded-full ${
                        hardwareStatus.activeEngine === 'gpu'
                          ? 'bg-emerald-400'
                          : hardwareStatus.activeEngine === 'evicted'
                          ? 'bg-amber-400'
                          : 'bg-white/50'
                      }`}
                    />
                    {hardwareStatus.activeEngine === 'gpu'
                      ? 'GPU Active'
                      : hardwareStatus.activeEngine === 'evicted'
                      ? 'On CPU (GPU busy)'
                      : 'CPU Mode'}
                  </span>
                  {hardwareStatus.onBattery && (
                    <span className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[12px] font-medium text-white/65">
                      On battery, so CPU
                    </span>
                  )}
                </div>
                <p className="text-[13px] text-white/65 mt-1 leading-relaxed max-w-lg">
                  On your graphics card (NVIDIA, AMD or Intel) or on the processor.
                  {hardwareStatus.onBattery && ' Currently on battery, so dictation runs on CPU to save power regardless of the mode below.'}
                </p>
              </div>

            </div>

            <ModeMatrix
              hardwareMode={effectiveMode}
              onPick={setPendingModeSwitch}
              gpuOff={hardwareStatus.onBattery ? 'On battery Ivy uses the CPU' : undefined}
            />

            {/* Live GPU Telemetry pill */}
            <div className="mt-3 flex items-center justify-between px-3.5 py-2 rounded-xl bg-white/[0.045] text-[12px]">
              <div className="flex items-center gap-2 text-white/60 truncate">
                <span className="truncate">{hardwareStatus.gpuName || 'System Graphics Adapter'}</span>
              </div>
              <div className="flex items-center gap-3 shrink-0">
                <span className="text-white/55">Other apps' load:</span>
                <span className="text-white/80 tabular-nums">
                  {hardwareStatus.gpuUsagePercent}%
                </span>
                <div className="w-16 h-1.5 bg-white/10 rounded-full overflow-hidden">
                  <div
                    className={`h-full transition-all duration-300 ${
                      hardwareStatus.gpuUsagePercent >= 90
                        ? 'bg-amber-400'
                        : hardwareStatus.gpuUsagePercent >= 60
                        ? 'bg-orange-400'
                        : 'bg-emerald-400'
                    }`}
                    style={{ width: `${Math.min(100, hardwareStatus.gpuUsagePercent)}%` }}
                  />
                </div>
              </div>
            </div>
          </div>

          {/* Smart VRAM Eviction */}
          <Row
            title="Smart GPU sharing (games, videos & 3D)"
            description={`When other programs keep the GPU at ${settings.vramEvictionThreshold}% or more, Ivy quietly unloads its model in the background (no pop-up) and uses CPU on your next ${settings.hotkey}. It goes back to the GPU once the load has stayed low for a minute.`}
          >
            <HoneySwitch id="smart-vram-eviction-toggle" label="Smart GPU sharing" on={settings.smartVramEviction} onChange={(smartVramEviction) => onUpdateSettings({ smartVramEviction })} />
          </Row>

          {/* VRAM eviction threshold — was persisted, validated (50-100) and
              read by the backend's GPU monitor already, with no way to
              actually change it from its 90% default anywhere in this UI. */}
          {settings.smartVramEviction && (
            <SliderRow
              title="GPU usage limit"
              value={settings.vramEvictionThreshold}
              unit="%"
              min={10}
              max={100}
              minLabel="10% (evict early)"
              maxLabel="100% (evict only when maxed out)"
              onChange={(v) => onUpdateSettings({ vramEvictionThreshold: v })}
            />
          )}

          {/* Launch at Startup */}
          <Row
            title="Start with Windows"
            description="Ivy starts quietly when you sign in. No window opens, only the tray icon and your key are ready."
          >
            <HoneySwitch id="launch-at-startup-toggle" label="Launch at Startup" on={settings.launchAtStartup} onChange={(launchAtStartup) => onUpdateSettings({ launchAtStartup })} />
          </Row>

          <Row
            title="Updates"
            description={`You're on Ivy v${__IVY_VERSION__}. Ivy itself never checks for updates on its own, and never sends anything about you.`}
          >
            <UpdatesControl />
          </Row>

          {/* Replay Onboarding Guide */}
          {onReplayOnboarding && (
            <Row
              title="Setup guide"
              description="Go through the first setup again: your key, a mic test and tips."
            >
              <button
                onClick={onReplayOnboarding}
                className="h-9 px-4 rounded-full text-[13px] font-medium text-white/85 bg-white/[0.07] hover:bg-white/[0.13] hover:text-white transition-colors duration-150"
              >
                Open setup
              </button>
            </Row>
          )}
        </div>

      </div>

      {/* Hardware Switch & Complete Restart Confirmation Popup */}
      {pendingModeSwitch && (
        // No backdrop-blur: on the see-through glass window WebView2 blurred the transparent pixels into white streaks (2026-11-02).
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 animate-in fade-in duration-200">
          <div
            className="w-full max-w-md p-6 rounded-2xl shadow-[0_30px_70px_-15px_rgba(0,0,0,0.95)]"
            style={{
              backgroundColor: '#1d1916',
            }}
          >
            <div className="flex items-center gap-3.5 mb-2">
              <div>
                <h3 className="text-[16px] font-semibold text-white/95 tracking-tight">
                  {pendingModeSwitch === 'gpu' ? 'Run Ivy on the graphics card?' : 'Run Ivy on the processor?'}
                </h3>
              </div>
            </div>

            <div className="mt-3">
              <ul className="mt-1.5 flex flex-col gap-1">
                {modeCombo(pendingModeSwitch).points.map((point) => (
                  <li key={point} className="text-[14px] text-white/75 leading-snug">
                    {point}
                  </li>
                ))}
              </ul>
            </div>

            <p className="mt-4 text-[13px] text-white/65 leading-relaxed">
              No restart needed. Your next dictation already uses it.
            </p>

            <div className="flex items-center justify-end gap-3 mt-6 pt-1">
              <button
                disabled={isRestarting}
                onClick={() => setPendingModeSwitch(null)}
                className="h-10 px-5 rounded-full text-[13px] font-medium text-white/75 hover:text-white hover:bg-white/[0.08] transition-colors disabled:opacity-50"
              >
                Cancel
              </button>
              <HoneyButton disabled={isRestarting} onClick={() => void handleConfirmModeSwitch()}>
                {isRestarting ? 'Switching…' : `Switch to ${pendingModeSwitch.toUpperCase()}`}
              </HoneyButton>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
