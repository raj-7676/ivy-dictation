import React, { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { motion } from 'motion/react';
import { ExternalLink, RefreshCw, X } from 'lucide-react';
import { CapsuleMode, TextTone } from '../types';
import { Honey, HoneyScene } from '../honey';

/** What stands in the drop next to a message: a tick, a warning, Ivy's dot, or a countdown number. */
export type BadgeIcon = 'tick' | 'alert' | 'dot' | '1' | '2' | '3';

interface FloatingCapsuleProps {
  mode: CapsuleMode;
  /** Which dictation this is: the clock starts again with each. */
  take?: number;
  activeApp: string;
  /** Set while a double-tap has locked the recording on: the key that finishes it. */
  handsFreeKey?: string;
  /** Real Ctrl+V happened vs. held back: never claim "Pasted" when this is false. */
  pasted?: boolean;
  /** Whether the last failure has a saved recording it can retry against (false: literal silence). */
  canRetry?: boolean;
  /** The shortcut that pastes a held-back transcript. */
  manualPasteHotkey: string;
  /** The version of the text that is in the app now, and the one being written (null: none). */
  tone: TextTone;
  writing: TextTone | null;
  notice?: { text: string; icon: BadgeIcon };
  /** The dictation key ("Alt + Space"), drawn as keycaps in the "Ready" notice. */
  dictationKey?: string;
  onRetry?: () => void;
  /** Shows a "Download" button in the notice. */
  onDownload?: () => void;
  onCancel?: () => void;
  onTone?: (tone: TextTone) => void;
  /** The pointer is over the slider: it stays open. */
  onHold?: (held: boolean) => void;
  /** The pointer is over this tone, or over none (''). */
  onAim?: (tone: TextTone | '') => void;
}

const W = 440; // the window (lib.rs spawn_capsule_window)
const TOP = 14; // room above the pill for droplets
const H = 54;
const TALL = 78; // while listening: honey over the whole width, the time and the app below it (Yash, 2026-12-24)
// Pasted and the slider at once (Yash, 2026-12-25: waiting for "Pasted" to go took too long): the tick's line on top,
// the slider below it. Heights of the pill, of the middle of both rows, and half a tick.
const BOTH = { pill: 104, line: 39, slider: 88, tick: 11 };
const TONES: { id: TextTone; label: string }[] = [
  { id: 'original', label: 'Original' },
  { id: 'grammar', label: 'Grammar' },
  { id: 'formal', label: 'Formal' },
];
const column = (i: number) => W / 2 + (i - 1) * 118;
const EASE = [0.23, 1, 0.32, 1] as const;

const clock = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;

const Icon: React.FC<{ icon: BadgeIcon }> = ({ icon }) => {
  if (icon === 'dot') return <span className="w-2 h-2 rounded-full bg-[#1f0b00]" />;
  if (icon !== 'tick' && icon !== 'alert') return <span className="text-[14px] font-semibold leading-none tabular-nums">{icon}</span>;
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
      <motion.path
        d={icon === 'tick' ? 'M3 8.6 6.6 12 13 4.6' : 'M8 3v5.4M8 12.4v.1'}
        initial={{ pathLength: 0 }}
        animate={{ pathLength: 1 }}
        transition={{ duration: 0.22, delay: 0.12, ease: EASE }}
      />
    </svg>
  );
};

// Purely presentational: CapsuleWindow.tsx owns the state machine, driven by real events from Rust. The pill and the
// honey are one WebGL canvas (honey.ts) that lives as long as the window; the text and buttons lie over it.
export const FloatingCapsule: React.FC<FloatingCapsuleProps> = ({
  mode,
  take,
  activeApp,
  handsFreeKey,
  pasted = true,
  canRetry,
  manualPasteHotkey,
  tone,
  writing,
  notice,
  dictationKey,
  onRetry,
  onDownload,
  onCancel,
  onTone,
  onHold,
  onAim,
}) => {
  const canvas = useRef<HTMLCanvasElement>(null);
  const honey = useRef<Honey | null>(null);
  const row = useRef<HTMLDivElement>(null);
  const uncover = useRef(() => {});
  const [drawn, setDrawn] = useState(true); // false: no WebGL, a plain drop instead
  const [rowWidth, setRowWidth] = useState(0);
  const [seconds, setSeconds] = useState(0);

  useLayoutEffect(() => {
    const h = new Honey(canvas.current!, setDrawn, { onDraw: () => uncover.current() });
    honey.current = h;
    // The recording's own level, so the ribbon only moves when Ivy really hears something.
    let off: (() => void) | undefined;
    try {
      listen<number>('ivy://mic-level', (e) => h.level(e.payload)).then((f) => (off = f)).catch(() => {});
    } catch {
      /* no Tauri host */
    }
    return () => {
      off?.();
      h.destroy();
      honey.current = null;
    };
  }, []);

  useLayoutEffect(() => {
    setSeconds(0); // before anything is painted, or the last clock shows for a moment
    if (mode !== 'recording' && mode !== 'transcribing') return;
    const start = Date.now();
    const timer = setInterval(() => setSeconds(Math.floor((Date.now() - start) / 1000)), 250);
    return () => clearInterval(timer);
  }, [mode, take]);

  const pastedTo = activeApp ? `Pasted to ${activeApp}` : 'Pasted';
  // A message with an icon in the drop, or null for the states with their own layout.
  const badge: { icon: BadgeIcon; text: React.ReactNode } | null =
    mode === 'pasted' || mode === 'manual-pasted'
      ? pasted
        ? { icon: 'tick', text: pastedTo }
        : mode === 'manual-pasted'
        ? { icon: 'alert', text: "Couldn't paste there, copied instead" }
        : { icon: 'alert', text: `Couldn't paste automatically. Press ${manualPasteHotkey} to paste it` }
      : mode === 'launched'
      ? { icon: 'dot', text: 'Ivy is running in the background' }
      : mode === 'failed'
      ? { icon: 'alert', text: canRetry ? 'Audio saved safely' : "Didn't hear anything" }
      : mode === 'notice' && notice
      ? {
          icon: notice.icon,
          text:
            notice.icon === 'tick' && dictationKey ? (
              // The key as real keycaps, so "Alt + Space" can't be misread as the Alt + V paste hint (Yash, 2026-11-05).
              <span className="flex items-center gap-1.5">
                Ready. Press
                {dictationKey.split(' + ').map((k) => (
                  <kbd key={k} className="h-[19px] px-1.5 flex items-center rounded-[5px] bg-white/[0.14] font-sans text-[11px] font-semibold leading-none">
                    {k}
                  </kbd>
                ))}
                again to dictate
              </span>
            ) : (
              notice.text
            ),
        }
      : null;

  useLayoutEffect(() => setRowWidth(row.current?.offsetWidth ?? 0));

  const width = badge ? 48 + rowWidth + 20 : mode === 'tone' ? 378 : 360;
  const left = (W - width) / 2;
  const right = left + width;
  const line = W / 2 - (BOTH.tick * 2 + 8 + rowWidth) / 2; // where the tick and its text begin, both in the middle
  const words = line + BOTH.tick * 2 + 8;
  const at = TONES.findIndex((t) => t.id === (writing ?? tone));
  const listening = mode === 'recording' || mode === 'transcribing';
  const scene: HoneyScene | null =
    mode === 'idle'
      ? null
      : badge
      ? { pill: [width, H], kind: 'drop', x: left + 24, half: 14, high: 14 }
      : mode === 'tone'
      ? { pill: [width, BOTH.pill], kind: 'drop', x: column(at), y: BOTH.slider, half: 49, high: 19, tick: { x: line + BOTH.tick, y: BOTH.line, r: BOTH.tick }, busy: !!writing, words: TONES.map((t, i) => ({ text: t.label, x: column(i) })) }
      : { pill: [width, TALL], kind: mode === 'recording' ? 'voice' : 'work', x: W / 2, half: width / 2 - (mode === 'recording' ? 26 : 62) };
  // A message appears only where the honey has already rolled past, never on top of it.
  uncover.current = () => {
    const h = honey.current;
    const covered = mode === 'tone' ? (h?.cover() ?? 0) + 5 - words : (h?.span()[1] ?? 0) + 4 - (left + 48);
    if (row.current) row.current.style.clipPath = drawn && covered > 0 ? `inset(-8px -8px -8px ${covered}px)` : 'none';
  };
  const key = JSON.stringify(scene);
  useLayoutEffect(() => {
    if ((!badge && mode !== 'tone') || rowWidth) honey.current?.scene(scene);
    uncover.current();
  }, [key]);

  // The new text is in: a splash.
  const wrote = useRef(writing);
  useEffect(() => {
    if (wrote.current && !writing && wrote.current === tone) honey.current?.splash();
    wrote.current = writing;
  }, [writing, tone]);

  const nearest = (x: number) => Math.max(0, Math.min(2, Math.round((x - W / 2) / 118) + 1));
  const drag = useRef<{ from: number; moved: boolean } | null>(null);
  // The slider went away while its drop was held: nobody would let go of it.
  useLayoutEffect(() => {
    if (mode === 'tone' || !drag.current) return;
    drag.current = null;
    honey.current?.drag(null);
  }, [mode]);

  const openApp = () => void invoke('show_main_window');
  // Beside the text, on its line. Only when a hand is free for them: hands-free, or the pointer is on the pill
  // (as circles in the round corners they looked out of place, Yash, 2026-12-24).
  const beside = `absolute top-0 w-6 h-6 flex items-center justify-center text-white/55 hover:text-white group-hover:opacity-100 focus-visible:opacity-100 transition duration-150 ${handsFreeKey ? '' : 'opacity-0'}`;
  // What was there is gone at once: fading out, it would lie under what comes next (Yash, 2026-12-24).
  const fade = {
    initial: { opacity: 0, transform: 'translateX(-6px)' },
    animate: { opacity: 1, transform: 'translateX(0px)', transition: { duration: 0.18, delay: listening ? 0.12 : 0.05, ease: EASE } },
  };

  return (
    <div
      className="group relative w-full h-full select-none overflow-hidden text-white text-left"
      onPointerMove={(e) => mode === 'tone' && honey.current?.look(e.clientX, e.clientY)}
    >
      <canvas ref={canvas} className={`absolute inset-0 w-full h-full ${drawn ? '' : 'invisible'}`} />
      {!drawn && scene && (
        <>
          <div className="absolute rounded-[39px] bg-black border border-[#5a3a12]" style={{ left, top: TOP, width, height: scene.pill[1] }} />
          {scene.tick && (
            <div className="absolute rounded-full bg-[#FFA133]" style={{ left: line, top: BOTH.line - BOTH.tick, width: BOTH.tick * 2, height: BOTH.tick * 2 }} />
          )}
          <div
            className={`absolute rounded-full bg-[#FFA133] transition-[left,width] duration-200 ${scene.kind === 'drop' && !scene.busy ? '' : 'animate-pulse'}`}
            style={{ left: scene.x - scene.half, width: scene.half * 2, top: (scene.y ?? TOP + Math.min(58, scene.pill[1]) / 2) - (scene.high ?? 4), height: (scene.high ?? 4) * 2 }}
          />
        </>
      )}

        {listening && (
          <motion.div key="listening" {...fade} className="absolute inset-0">
            <div className="absolute inset-x-0 flex justify-center text-[13px] font-semibold leading-none whitespace-nowrap" style={{ top: TOP + 49, height: 24 }}>
              <div className="relative flex items-center gap-2">
                {mode === 'recording' ? (
                  <>
                    <span className="tabular-nums">{clock(seconds)}</span>
                    {seconds >= 290 ? (
                      <span className="text-[#FFA133]">{Math.max(0, 300 - seconds)}s left</span>
                    ) : (
                      <span className={`truncate max-w-[220px] leading-tight text-[12px] font-medium ${handsFreeKey ? 'text-[#FFA133]' : 'text-white/60'}`}>
                        {handsFreeKey ? `Hands-free, ${handsFreeKey} to finish` : activeApp}
                      </span>
                    )}
                  </>
                ) : seconds >= 3 ? (
                  'A few more seconds…'
                ) : (
                  'Transcribing…'
                )}
                <button onClick={openApp} title="Open Ivy" className={`${beside} right-full mr-1`}>
                  <ExternalLink className="w-3.5 h-3.5" />
                </button>
                <button onClick={onCancel} title={mode === 'recording' ? 'Cancel recording' : 'Cancel transcription'} className={`${beside} left-full ml-1`}>
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>
          </motion.div>
        )}

        {badge && (
          <motion.div key={mode + (mode === 'notice' && badge.icon === 'tick' ? 'ready' : '')} {...fade} className="absolute inset-0">
            <button onClick={openApp} title="Open Ivy" className="absolute w-7 h-7 flex items-center justify-center text-[#1f0b00]" style={{ left: left + 10, top: TOP + 13 }}>
              <Icon icon={badge.icon} />
            </button>
            <div ref={row} className="absolute w-max flex items-center gap-3 text-[13px] font-semibold" style={{ left: left + 48, top: TOP, height: H, maxWidth: 364 }}>
              <span className="leading-tight line-clamp-2">{badge.text}</span>
              {mode === 'notice' && onDownload && (
                <button
                  onClick={onDownload}
                  className="shrink-0 h-8 px-3 rounded-full bg-[#FFA133] hover:bg-[#ffb55c] text-[#1f0b00] text-[12px] transition-colors duration-150"
                >
                  Download
                </button>
              )}
              {mode === 'failed' && canRetry && (
                <button
                  onClick={onRetry}
                  title="Try the same recording again"
                  className="shrink-0 flex items-center gap-1.5 h-8 px-3 rounded-full bg-[#FFA133] hover:bg-[#ffb55c] text-[#1f0b00] text-[12px] transition-colors duration-150"
                >
                  <RefreshCw className="w-3 h-3" />
                  Try again
                </button>
              )}
            </div>
          </motion.div>
        )}

        {mode === 'tone' && (
          <motion.div key={`pasted${take}`} {...fade} className="absolute inset-0">
            <motion.span
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              transition={{ duration: 0.12, delay: 0.17 }} // once the honey is there to carry it
              className="absolute flex items-center justify-center text-[#1f0b00]"
              style={{ left: line, top: BOTH.line - BOTH.tick, width: BOTH.tick * 2, height: BOTH.tick * 2, scale: 0.85 }}
            >
              <Icon icon="tick" />
            </motion.span>
            <div ref={row} className="absolute w-max max-w-[300px] flex items-center text-[13px] font-semibold" style={{ left: words, top: BOTH.line - 12, height: 24 }}>
              <span className="truncate">{pastedTo}</span>
            </div>
          </motion.div>
        )}

        {mode === 'tone' && (
          <motion.div
            key="tone"
            role="radiogroup"
            aria-label="Rewrite what you just dictated"
            {...fade}
            className="absolute cursor-pointer touch-none"
            style={{ left, top: BOTH.slider - 29, width, height: 58 }}
            onPointerEnter={() => onHold?.(true)}
            onPointerLeave={() => onHold?.(false)}
            onPointerDown={(e) => {
              e.currentTarget.setPointerCapture(e.pointerId);
              drag.current = { from: e.clientX, moved: false };
            }}
            onPointerMove={(e) => {
              const d = drag.current;
              if (!d) return;
              d.moved ||= Math.abs(e.clientX - d.from) > 4;
              if (d.moved) honey.current?.drag(Math.max(column(0) - 8, Math.min(column(2) + 8, e.clientX)));
            }}
            onPointerUp={(e) => {
              if (!drag.current) return;
              drag.current = null;
              honey.current?.drag(null);
              onTone?.(TONES[nearest(e.clientX)].id);
            }}
            onPointerCancel={() => {
              drag.current = null;
              honey.current?.drag(null);
            }}
          >
            {TONES.map((t, i) => (
              <div
                key={t.id}
                role="radio"
                aria-checked={t.id === (writing ?? tone)}
                aria-label={t.label}
                className={`absolute inset-y-0 flex items-center justify-center text-[14px] font-semibold ${drawn ? 'opacity-0' : i === at ? 'text-[#1f0b00]' : 'text-white/70'}`}
                style={{ left: column(i) - left - 59, width: 118 }}
                onPointerEnter={() => onAim?.(t.id)}
                onPointerLeave={() => onAim?.('')}
              >
                {t.label}
              </div>
            ))}
          </motion.div>
        )}
    </div>
  );
};
