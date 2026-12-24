import React, { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { Honey, HoneyOptions, HoneyScene } from '../honey';

// Every control of Ivy's window that is on, chosen, filling up or waiting to be pressed is the same honey as the
// overlay (Yash, 2026-12-24: all of it, not one page with and one without). The canvas only paints: the real buttons
// and inputs lie over it, so the keyboard and screen readers work as usual.

const PAD = 14; // room round a control for honey that swings past its place
const PLAIN = '#ff9220'; // instead of honey, without a graphics card

/** Honey on a canvas. `scene` gets the canvas size and says how it lies; it is asked again when `deps` change. */
export function useHoney(scene: (w: number, h: number) => HoneyScene | null, deps: React.DependencyList, options?: HoneyOptions) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const honey = useRef<Honey | null>(null);
  const [drawn, setDrawn] = useState(true);
  const ask = useRef(scene);
  ask.current = scene;
  const show = (still?: boolean) => {
    const c = canvas.current!;
    const zoom = options?.zoom ?? 1;
    honey.current?.scene(ask.current(c.clientWidth / zoom, c.clientHeight / zoom), still);
  };
  useLayoutEffect(() => {
    honey.current = new Honey(canvas.current!, setDrawn, { bare: true, ...options });
    show(true);
    let size = '';
    const sized = new ResizeObserver(() => {
      const c = canvas.current!;
      const next = `${c.clientWidth}x${c.clientHeight}`;
      if (size && size !== next) show(true);
      size = next;
    });
    sized.observe(canvas.current!);
    return () => {
      sized.disconnect();
      honey.current?.destroy();
      honey.current = null;
    };
  }, []);
  useLayoutEffect(() => show(), deps);
  return { canvas, honey, drawn };
}

/** Take hold of the honey and pull it to another place: it stays where it is let go. Nothing is chosen on the way, so
 *  sliding past "24 hours" deletes no recordings. A click without pulling reaches the buttons as before.
 *  `places`: the middle of everything that can be chosen, in canvas pixels, in order. */
export function useHoneyPull<T>(
  honey: React.RefObject<Honey | null>,
  places: () => { id: T; at: number; half: number }[],
  value: T | null,
  onPick: (id: T) => void,
  { down = false, pad = PAD } = {},
) {
  const [over, setOver] = useState<T | null>(null);
  const hold = useRef<{ from: number; grip: number; moved: boolean; to: T | null } | null>(null);
  const along = (e: React.PointerEvent<HTMLElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    return pad + (down ? e.clientY - box.top : e.clientX - box.left);
  };
  const letGo = () => {
    hold.current = null;
    honey.current?.drag(null);
    setOver(null);
  };
  const onPull = {
    onPointerDown: (e: React.PointerEvent<HTMLElement>) => {
      if (e.button !== 0) return;
      const from = along(e);
      const on = places().find((p) => p.id === value);
      // Held where it was taken hold of; started elsewhere, the honey comes to the pointer.
      hold.current = { from, grip: on && Math.abs(from - on.at) <= on.half ? from - on.at : 0, moved: false, to: null };
    },
    onPointerMove: (e: React.PointerEvent<HTMLElement>) => {
      const h = hold.current;
      if (!h) return;
      if (!e.buttons) return letGo();
      const x = along(e);
      if (!h.moved) {
        if (Math.abs(x - h.from) <= 4) return;
        h.moved = true;
        e.currentTarget.setPointerCapture(e.pointerId); // from here on the buttons get no click
      }
      const all = places();
      if (!all.length) return;
      const at = Math.max(all[0].at - 8, Math.min(all[all.length - 1].at + 8, x - h.grip));
      h.to = all.reduce((a, b) => (Math.abs(b.at - at) < Math.abs(a.at - at) ? b : a)).id;
      honey.current?.drag(at);
      setOver(h.to);
    },
    onPointerUp: () => {
      const h = hold.current;
      if (!h) return;
      letGo();
      if (h.moved && h.to !== null && h.to !== value) onPick(h.to);
    },
    onPointerCancel: letGo,
  };
  return { over, onPull };
}

const Under: React.FC<{ canvas: React.RefObject<HTMLCanvasElement | null>; over?: boolean }> = ({ canvas, over }) => (
  <canvas
    ref={canvas}
    aria-hidden="true"
    className={`pointer-events-none absolute ${over ? 'z-[1]' : ''}`}
    style={{ left: -PAD, top: -PAD, width: `calc(100% + ${2 * PAD}px)`, height: `calc(100% + ${2 * PAD}px)` }}
  />
);

/** Words the honey flows over: pale below it, and printed on it dark, cut exactly at its edge. So they can be read at
 *  every moment of a pull. The row is `isolate`, its canvas lies at z 1. */
export const Inked: React.FC<{ on: boolean; drawn: boolean; className?: string; children: React.ReactNode }> = ({ on, drawn, className = 'block', children }) => (
  <span className={`relative ${className}`}>
    {children}
    <span
      aria-hidden="true"
      data-ink=""
      className={`absolute inset-0 z-[2] pointer-events-none text-[#1f0b00] ${className}`}
      style={drawn ? undefined : { clip: on ? 'auto' : 'rect(0, 0, 0, 0)' }}
    >
      {children}
    </span>
  </span>
);

type Cut = { pad: number; down: boolean; from: number; to: number; words: { el: HTMLElement; at: number }[] | null };
const cuts = new Map<HTMLElement, Cut>();

/** Cuts the dark words of a row to where the honey lies; `from` and `to` in canvas pixels. All rows together, first
 *  measured and then cut: taking turns would make the browser lay out the page again for every word. */
export const cutInk = (row: HTMLElement | null, pad: number, from: number, to: number, moved: boolean, down = false) => {
  if (!row) return;
  if (!cuts.size) queueMicrotask(cutAll);
  const words = moved || cuts.get(row)?.words === null ? null : inkOf.get(row) ?? null;
  cuts.set(row, { pad, down, from, to, words });
};
const inkOf = new WeakMap<HTMLElement, NonNullable<Cut['words']>>();

const cutAll = () => {
  cuts.forEach((c, row) => {
    if (c.words) return;
    const start = row.getBoundingClientRect();
    c.words = Array.from(row.querySelectorAll<HTMLElement>('[data-ink]'), (el) => {
      const box = el.getBoundingClientRect();
      return { el, at: c.down ? box.top - start.top : box.left - start.left };
    });
    inkOf.set(row, c.words);
  });
  cuts.forEach(({ pad, down, from, to, words }) =>
    words!.forEach(({ el, at }) => {
      const a = from - pad - at;
      const b = a + to - from;
      // Not clip-path: its soft edge cost a 50 ms hitch the first time (measured, 2026-12-24).
      el.style.clip = down ? `rect(${a}px, 999px, ${b}px, -9px)` : `rect(-9px, ${b}px, 999px, ${a}px)`;
    }),
  );
  cuts.clear();
};

const idle = (x: number): HoneyScene => ({ pill: [0, 0], kind: 'drop', x, half: 0, high: 0 });

/** A surface the honey wells up on while `on`, and that gives a little under a press. */
export const HoneyPad: React.FC<{ on: boolean; pressed?: boolean; round?: number }> = ({ on, pressed, round }) => {
  const { canvas, drawn } = useHoney(
    (w, h) => (on ? { pill: [0, 0], kind: 'drop', x: w / 2, half: w / 2 - PAD + (pressed ? 2 : 0), high: h / 2 - PAD - (pressed ? 2.5 : 0), round } : idle(w / 2)),
    [on, pressed, round],
  );
  return (
    <>
      <Under canvas={canvas} />
      {!drawn && on && <span className="absolute inset-0" style={{ backgroundColor: PLAIN, borderRadius: round ?? 999 }} />}
    </>
  );
};

/** The main action of a page or window. */
export const HoneyButton: React.FC<React.ButtonHTMLAttributes<HTMLButtonElement> & { large?: boolean }> = ({ large, className = '', children, disabled, ...rest }) => {
  const [pressed, setPressed] = useState(false);
  return (
    <button
      type="button"
      {...rest}
      disabled={disabled}
      onPointerDown={() => setPressed(true)}
      onPointerUp={() => setPressed(false)}
      onPointerLeave={() => setPressed(false)}
      className={`relative shrink-0 rounded-full font-semibold transition-colors duration-200 ${large ? 'h-12 px-7 text-[15px]' : 'h-10 px-5 text-[13px]'} ${
        disabled ? 'bg-white/[0.06] text-white/45' : 'text-[#1f0b00]'
      } ${className}`}
    >
      <HoneyPad on={!disabled} pressed={pressed} />
      <span className="relative flex items-center justify-center gap-2 whitespace-nowrap">{children}</span>
    </button>
  );
};

/** One of a few: the honey lies on the chosen one and flows to the next. */
export function HoneyTabs<T extends string | number>({
  items,
  value,
  onPick,
  label,
  className = 'rounded-full bg-white/[0.06] p-1',
  itemClass = 'h-9 px-4 rounded-full text-[13px] font-medium',
  round,
}: {
  items: { id: T; label: React.ReactNode; disabled?: boolean; title?: string; elementId?: string }[];
  value: T | null;
  onPick: (id: T) => void;
  label: string;
  className?: string;
  itemClass?: string;
  round?: number;
}) {
  const row = useRef<HTMLDivElement>(null);
  const engine = useRef<Honey | null>(null);
  const places = () => {
    const buttons = row.current?.querySelectorAll<HTMLElement>('[role="radio"]');
    return items.flatMap((it, i) => {
      const el = buttons?.[i];
      return el && !it.disabled ? [{ id: it.id, at: PAD + el.offsetLeft + el.offsetWidth / 2, half: el.offsetWidth / 2 }] : [];
    });
  };
  const { over, onPull } = useHoneyPull(engine, places, value, onPick);
  const lit = over ?? value;
  const { canvas, honey, drawn } = useHoney(
    (w) => {
      const el = row.current?.querySelector<HTMLElement>('[data-lit="true"]');
      return el ? { pill: [0, 0], kind: 'drop', x: PAD + el.offsetLeft + el.offsetWidth / 2, half: el.offsetWidth / 2, high: el.offsetHeight / 2, round } : idle(w / 2);
    },
    [lit, items.length, round],
    { onDraw: (from, to, moved) => cutInk(row.current, PAD, from, to, moved) },
  );
  useLayoutEffect(() => void (engine.current = honey.current));
  return (
    <div ref={row} role="radiogroup" aria-label={label} {...onPull} className={`relative isolate flex touch-pan-y ${className}`}>
      <Under canvas={canvas} over />
      {items.map((it) => {
        const on = it.id === lit;
        return (
          <button
            key={it.id}
            data-lit={on}
            id={it.elementId}
            type="button"
            role="radio"
            aria-checked={it.id === value}
            disabled={it.disabled}
            title={it.title}
            onClick={() => it.id !== value && onPick(it.id)}
            style={on && !drawn ? { backgroundColor: PLAIN } : undefined}
            className={`relative whitespace-nowrap transition-colors duration-200 ${itemClass} ${
              it.disabled ? 'text-white/50 cursor-not-allowed' : `text-white/70 hover:text-white ${on ? 'cursor-grab active:cursor-grabbing' : ''}`
            }`}
          >
            <Inked on={on} drawn={drawn}>
              {it.label}
            </Inked>
          </button>
        );
      })}
    </div>
  );
}

/** On: the groove fills with honey. */
export const HoneySwitch: React.FC<{ on: boolean; onChange: (on: boolean) => void; label: string; id?: string }> = ({ on, onChange, label, id }) => {
  // Clicked, or its knob pulled across: 0 is off, 1 is on.
  const [pull, setPull] = useState<number | null>(null);
  const from = useRef<number | null>(null);
  const pulled = useRef(false);
  const at = pull ?? (on ? 1 : 0);
  const { canvas, drawn } = useHoney(
    () => {
      const half = at > 0 ? 13 + 10 * at : 0;
      return { pill: [0, 0], kind: 'drop', x: PAD + half, half, high: half && 13, rooted: 420 };
    },
    [at],
  );
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      onPointerDown={(e) => {
        from.current = e.clientX;
        pulled.current = false;
      }}
      onPointerMove={(e) => {
        if (from.current === null || !e.buttons) return;
        const by = e.clientX - from.current;
        if (!pulled.current && Math.abs(by) <= 3) return;
        pulled.current = true;
        e.currentTarget.setPointerCapture(e.pointerId);
        setPull(Math.min(1, Math.max(0, (on ? 1 : 0) + by / 20)));
      }}
      onPointerUp={() => {
        from.current = null;
        setPull(null);
        if (pulled.current && at > 0.5 !== on) onChange(!on);
      }}
      onPointerCancel={() => {
        from.current = null;
        setPull(null);
      }}
      onClick={(e) => {
        if (pulled.current && e.detail) return; // the pull has settled it already; a key press has no detail
        onChange(!on);
      }}
      className="relative w-[46px] h-[26px] rounded-full shrink-0 bg-white/[0.12] touch-pan-y"
      style={on && !drawn ? { backgroundColor: PLAIN } : undefined}
    >
      <Under canvas={canvas} />
      <span
        className={`absolute left-[3px] top-[3px] w-5 h-5 rounded-full duration-200 ease-[cubic-bezier(0.23,1,0.32,1)] ${pull === null ? 'transition-[transform,background-color]' : 'transition-[background-color]'}`}
        style={{ transform: `translateX(${at * 20}px)`, backgroundColor: at > 0.5 ? '#fff6e6' : '#b9b2aa' }}
      />
    </button>
  );
};

/** A groove filled with honey up to `at` (0 to 1): how far a download is, or a slider with a bead to pull. */
export const HoneyFill: React.FC<{ at: number; bead?: boolean; className?: string }> = ({ at, bead, className = '' }) => {
  const share = Math.min(1, Math.max(0, at));
  const { canvas, drawn } = useHoney(
    (w) => {
      const half = (Math.max(bead ? 0 : 12, (w - 2 * PAD - (bead ? 20 : 0)) * share) + (bead ? 10 : 0)) / 2;
      return { pill: [0, 0], kind: 'drop', x: PAD + half, half, high: bead ? 4 : 6, rooted: bead ? 900 : 140, bead: bead ? 10 : undefined };
    },
    [share, bead],
  );
  return (
    <div className={`relative ${bead ? 'h-2' : 'h-3'} rounded-full bg-white/[0.1] ${className}`}>
      <Under canvas={canvas} />
      {!drawn && <span className="absolute inset-y-0 left-0 rounded-full" style={{ width: `${share * 100}%`, backgroundColor: PLAIN }} />}
    </div>
  );
};

export const HoneySlider: React.FC<{ value: number; min: number; max: number; onChange: (v: number) => void; label: string }> = ({ value, min, max, onChange, label }) => (
  <div className="group relative h-6 flex items-center">
    <HoneyFill bead at={(value - min) / (max - min)} className="w-full group-focus-within:outline-2 outline-offset-4 outline-white/40" />
    <input
      type="range"
      aria-label={label}
      min={min}
      max={max}
      value={value}
      onChange={(e) => onChange(Number(e.target.value))}
      className="absolute inset-0 w-full opacity-0 cursor-pointer"
    />
  </div>
);

const Bar: React.FC<{ share: number; delay: number }> = ({ share, delay }) => {
  const [up, setUp] = useState(false);
  useEffect(() => {
    const t = window.setTimeout(() => setUp(true), 60 + delay);
    return () => clearTimeout(t);
  }, []);
  const { canvas, drawn } = useHoney(
    (w, h) => {
      const half = (up ? Math.max(7, (h - PAD) * share) : 2) / 2;
      return { pill: [0, 0], kind: 'drop', x: h - half, half, high: w / 2 - 1, round: 9, rooted: 110 };
    },
    [up, share],
    { down: true },
  );
  return (
    <>
      <canvas ref={canvas} aria-hidden="true" className="absolute left-0 bottom-0 w-full" style={{ height: `calc(100% + ${PAD}px)` }} />
      {!drawn && <span className="absolute inset-x-px bottom-0 rounded-lg" style={{ height: `${Math.max(9, share * 100)}%`, backgroundColor: PLAIN }} />}
    </>
  );
};

/** Columns of honey that rise when the page opens. A day without a word is only its place on the floor. */
export const HoneyBars: React.FC<{ values: { key: React.Key; value: number; title: string }[]; className?: string }> = ({ values, className = 'h-20' }) => {
  const peak = Math.max(1, ...values.map((v) => v.value));
  return (
    <div className={`flex items-end gap-2 ${className}`}>
      {values.map((v, i) => (
        <div key={v.key} title={v.title} className="relative flex-1 h-full">
          {v.value > 0 ? <Bar share={v.value / peak} delay={i * 28} /> : <span className="absolute inset-x-px bottom-0 h-1 rounded-full bg-white/[0.12]" />}
        </div>
      ))}
    </div>
  );
};

/** The overlay's honey, larger: at rest a drop, listening a ribbon that follows the voice, working a rolling drop. */
export const HoneyVoice: React.FC<{ state: 'waiting' | 'listening' | 'transcribing' | 'success' | 'failed' }> = ({ state }) => {
  const { canvas, honey, drawn } = useHoney(
    (w) =>
      state === 'listening'
        ? { pill: [0, 0], kind: 'voice', x: w / 2, half: 104 }
        : state === 'transcribing'
        ? { pill: [0, 0], kind: 'work', x: w / 2, half: 62 }
        : { pill: [0, 0], kind: 'drop', x: w / 2, half: 13, high: 13 },
    [state],
    { zoom: 1.7 },
  );
  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    listen<number>('ivy://mic-level', (e) => honey.current?.level(e.payload))
      .then((f) => (gone ? f() : (off = f)))
      .catch(() => undefined);
    return () => {
      gone = true;
      off?.();
    };
  }, []);
  useEffect(() => {
    if (state === 'success') honey.current?.splash();
  }, [state]);
  const mark = state === 'success' ? 'M3 8.6 6.6 12 13 4.6' : state === 'failed' ? 'M8 3v5.4M8 12.4v.1' : '';
  return (
    <div className="relative w-full h-[92px]">
      <canvas ref={canvas} aria-hidden="true" className="absolute inset-0 w-full h-full" />
      {!drawn && <span className="absolute left-1/2 top-1/2 w-11 h-11 -ml-[22px] -mt-[22px] rounded-full" style={{ backgroundColor: PLAIN }} />}
      {mark && (
        <svg className="absolute left-1/2 top-1/2 -ml-[11px] -mt-[11px] text-[#1f0b00]" width="22" height="22" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
          <path d={mark} />
        </svg>
      )}
    </div>
  );
};

const Keycap: React.FC<{ name: string; large?: boolean; down: boolean }> = ({ name, large, down }) => {
  // A quick tap still shows: the key stays down a moment longer than the finger.
  const [lit, setLit] = useState(down);
  useEffect(() => {
    if (down) return setLit(true);
    const t = setTimeout(() => setLit(false), 320);
    return () => clearTimeout(t);
  }, [down]);
  return (
    <kbd
      className={`relative inline-flex items-center justify-center font-medium ${
        large
          ? `h-16 min-w-20 px-7 rounded-2xl text-[19px] bg-[#322d28] transition-[transform,color,box-shadow] duration-100 ${lit ? 'translate-y-[3px] text-[#1f0b00] shadow-[0_1px_0_#070605]' : 'text-white shadow-[0_4px_0_#070605]'}`
          : 'h-[22px] px-2 rounded-md text-[12px] text-white/90 bg-[#322d28] shadow-[0_2px_0_#070605]'
      }`}
    >
      {large && <HoneyPad on={lit} round={16} />}
      <span className="relative">{name}</span>
    </kbd>
  );
};

/** A shortcut as the keys to press. While a key is held down (`pressed`: all of them, or their names), honey lies on it. */
export const Keys: React.FC<{ combo: string; large?: boolean; pressed?: boolean | string[] }> = ({ combo, large, pressed = false }) => (
  <span className={`inline-flex items-center align-middle ${large ? 'gap-3' : 'gap-1'}`}>
    {combo
      .split('+')
      .map((k) => k.trim())
      .map((k) => (
        <Keycap key={k} name={k} large={large} down={pressed === true || (pressed !== false && pressed.includes(k))} />
      ))}
  </span>
);
