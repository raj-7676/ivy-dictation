import React, { useEffect, useLayoutEffect, useRef } from 'react';
import { fansFromFilm, STANDS } from './CardFans';
import { FLOOR, On } from './WhereIvyRuns';

// The end of the setup's wait: the magnet makes one quick round and leaves gold behind, the spikes become arms, and they take
// hold of what Ivy will use.
// One film (scripts/machines/magnet.py) that begins exactly where the loader's film begins, lies over it, and ends in the
// picture of "Choose your hardware": when the gold has arrived, that screen opens and the film glides into it.

const FILMS = import.meta.glob<string>('../assets/magnet/end-*.mp4', { eager: true, import: 'default' });
/** The film's place, in its own measure: 1708.8 x 960, as wide as the panel. The loader is 640 high around RING; the machines'
 *  middle, and one unit of WhereIvyRuns. */
const RING = { x: 854.4, y: 320, high: 640 };
const MACHINES = { x: 854.4, y: 400, unit: 1440 / 9.45 };
/** Both machines are held and stand in their places, in seconds of the film. */
const ARRIVES = 3;
/** So long the film can be shown: with the gold on the card, its fans go on turning after everything else has come to rest. */
const LASTS = 3.7;

/** Both screens mark their panel with data-stage. `go`: the loader is at its first picture. `arrived`: the second screen is open. */
export const MagnetFinale: React.FC<{ on: On; go: boolean; arrived: boolean; onArrive: () => void; onEnd: () => void; rehearsal?: boolean }> = ({ on, go, arrived, onArrive, onEnd, rehearsal }) => {
  const panel = useRef<HTMLDivElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const film = useRef<HTMLVideoElement>(null);
  const from = useRef<{ top: number; height: number; film: string } | null>(null);
  const glided = useRef(false);
  const src = useRef(FILMS[`../assets/magnet/end-${on}.mp4`]); // what it began with, whatever changes meanwhile
  const calls = useRef({ onArrive, onEnd });
  calls.current = { onArrive, onEnd };

  useLayoutEffect(() => {
    const el = panel.current!;
    const root = el.parentElement!;
    const stage = root.querySelector('[data-stage]')!;
    const [r, s] = [root.getBoundingClientRect(), stage.getBoundingClientRect()];
    // The setup's step comes in with a small shift and Windows can zoom: everything is measured against the panel itself.
    const inside = (e: Element) => {
      const b = e.getBoundingClientRect();
      return { x: b.left + b.width / 2 - s.left, y: b.top + b.height / 2 - s.top, width: b.width };
    };
    const place = (at: { x: number; y: number }, point: { x: number; y: number }, k: number) => `translate(${at.x - point.x * k}px, ${at.y - point.y * k}px) scale(${k})`;
    Object.assign(el.style, { left: `${s.left - r.left}px`, top: `${s.top - r.top}px`, width: `${s.width}px` });
    if (!arrived) {
      const ring = inside(stage.firstElementChild!);
      from.current = { top: s.top, height: s.height, film: place(ring, RING, ring.width / RING.high) };
      el.style.height = frame.current!.style.height = `${s.height}px`;
      film.current!.style.transform = from.current.film;
      return;
    }
    const was = from.current!;
    const machines = inside(stage.querySelector('[data-machines]')!);
    const k = machines.width / 9.45 / MACHINES.unit;
    // Where the choices open late, on a slow PC, the glide is shorter, never cut off.
    const duration = Math.max(100, Math.min(600, (LASTS - film.current!.currentTime) * 1000));
    const glide: KeyframeAnimationOptions = { duration, easing: 'cubic-bezier(0.77, 0, 0.175, 1)', fill: 'both' };
    // Heights and not clip-path: a moving rounded clip is one more way of drawing, which the card has to learn in this moment.
    el.animate([{ transform: `translateY(${was.top - s.top}px)`, height: `${was.height}px` }, { transform: 'none', height: `${s.height}px` }], glide);
    // The panel stays solid until it is in its place, or the film would lie over the choices as a dark box.
    const solid = `rgb(${FLOOR})`;
    el.animate([{ backgroundColor: solid }, { backgroundColor: solid, offset: 0.7 }, { backgroundColor: `rgba(${FLOOR},0)` }], { duration, fill: 'both' });
    // Below the machines the film gives way to the numbers.
    frame.current!.animate([{ height: `${was.height}px` }, { height: `${machines.y + 190 * k}px` }], glide);
    film.current!.animate([{ transform: was.film }, { transform: place(machines, MACHINES, k) }], glide).onfinish = () => (glided.current = true);
  }, [arrived]);

  useEffect(() => {
    if (!go) return;
    const v = film.current!;
    if (!src.current || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return calls.current.onEnd();
    let tick = 0;
    let there = false;
    const watch = () => {
      if (v.currentTime >= ARRIVES && !there) {
        there = true;
        calls.current.onArrive();
      }
      // It gives way where it lies exactly over the same picture. Its fans turn on from there.
      if (glided.current && v.currentTime >= STANDS) {
        fansFromFilm(v.currentTime);
        return calls.current.onEnd();
      }
      tick = requestAnimationFrame(watch);
    };
    v.play().then(watch, (e: DOMException) => e.name !== 'AbortError' && calls.current.onEnd());
    // Nobody may get stuck here because of a film that does not start.
    const late = setTimeout(() => !v.currentTime && calls.current.onEnd(), 4000);
    return () => {
      clearTimeout(late);
      cancelAnimationFrame(tick);
    };
  }, [go]);

  return (
    <div ref={panel} aria-hidden="true" className="absolute z-10 rounded-[22px] overflow-hidden pointer-events-none opacity-0 transition-opacity duration-150" style={{ backgroundColor: `rgb(${FLOOR})` }}>
      <div ref={frame} className="relative overflow-hidden">
      <video
        ref={film}
        data-rehearsal={rehearsal}
        src={src.current}
        muted
        playsInline
        disablePictureInPicture
        preload="auto"
        tabIndex={-1}
        onPlaying={() => (panel.current!.style.opacity = '1')}
        onEnded={() => arrived || onEnd()}
        onError={onEnd}
        className="absolute left-0 top-0 w-[1708.8px] h-[960px] max-w-none origin-top-left will-change-transform"
      />
      </div>
    </div>
  );
};
