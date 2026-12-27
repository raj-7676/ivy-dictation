import React, { useLayoutEffect, useRef, useState } from 'react';
import { Clock, Settings, ShieldCheck, Home, BookMarked, Coffee } from 'lucide-react';
import { invoke } from '@tauri-apps/api/core';
import { ScreenState } from '../types';
import { Honey } from '../honey';
import { cutInk, Inked, useHoneyPull } from './HoneyControls';
import { IvyWordmark } from './IvyWordmark';

interface SidebarProps {
  currentScreen: ScreenState;
  onSelectScreen: (screen: ScreenState) => void;
  sessionCount: number;
}

const ACCENT_RGB = '255, 146, 32';

type NavId = Extract<ScreenState, 'home' | 'history' | 'dictionary' | 'settings'>;

const NAV: { id: NavId; label: string; icon: typeof Clock }[] = [
  { id: 'home', label: 'Home', icon: Home },
  { id: 'history', label: 'History', icon: Clock },
  { id: 'dictionary', label: 'Dictionary', icon: BookMarked },
  { id: 'settings', label: 'Settings', icon: Settings },
];

const ROW = 42;
const GAP = 4;
/** Room around the rows for honey that swings past its place. */
const PAD = 12;
const PLACES = NAV.map((n, i) => ({ id: n.id, at: PAD + ROW / 2 + i * (ROW + GAP), half: ROW / 2 }));

export const Sidebar: React.FC<SidebarProps> = ({
  currentScreen,
  onSelectScreen,
  sessionCount,
}) => {
  const canvas = useRef<HTMLCanvasElement>(null);
  const nav = useRef<HTMLElement>(null);
  const honey = useRef<Honey | null>(null);
  const [drawn, setDrawn] = useState(true);
  useLayoutEffect(() => {
    honey.current = new Honey(canvas.current!, setDrawn, { bare: true, down: true, onDraw: (from, to, moved) => cutInk(nav.current, PAD, from, to, moved, true) });
    return () => honey.current?.destroy();
  }, []);
  // The same honey as the overlay lies on the open page and flows to the next one, or is pulled there.
  useLayoutEffect(() => {
    const place = PLACES.find((p) => p.id === currentScreen);
    const lay = () => honey.current?.scene(place ? { pill: [0, 0], kind: 'drop', x: place.at, half: place.half, high: Math.max(ROW / 2, nav.current!.clientWidth / 2 - 4) } : null);
    lay();
    window.addEventListener('resize', lay); // it gets narrow, see `aside`
    return () => window.removeEventListener('resize', lay);
  }, [currentScreen]);
  const { over, onPull } = useHoneyPull<ScreenState>(honey, () => PLACES, currentScreen, onSelectScreen, { down: true, pad: PAD });

  return (
    <aside
      id="app-sidebar"
      // Very large text (Windows > Accessibility > Text size) leaves no room for the words: the symbols stay.
      className="w-60 max-sm:w-[66px] shrink-0 h-full flex flex-col justify-between px-3 py-4"
    >
      <div className="space-y-7">
        {/* Main Title Wordmark — Click to open Setup guide */}
        <button
          id="sidebar-top-left-ivy-title"
          type="button"
          onClick={() => onSelectScreen('first-run')}
          className="max-sm:hidden w-full text-left rounded-2xl p-2 select-none hover:bg-white/[0.04] active:scale-[0.98] transition duration-200 cursor-pointer group block"
          title="Click IVY to open Setup guide"
        >
          <div className="transition-transform duration-200 group-hover:scale-[1.02] origin-left">
            <IvyWordmark height={34} glow={false} />
          </div>
          <div className="flex items-center gap-1.5 mt-2 opacity-0 group-hover:opacity-100 transition-opacity duration-200">
            <span
              className="w-1.5 h-1.5 rounded-full"
              style={{
                backgroundColor: `rgb(${ACCENT_RGB})`,
              }}
            />
            <span className="text-[12px] text-white/70 font-medium">
              Setup guide
            </span>
          </div>
        </button>

        {/* Nav */}
        <nav ref={nav} {...onPull} className="relative isolate flex flex-col touch-pan-x" style={{ gap: GAP }}>
        <canvas
          ref={canvas}
          aria-hidden="true"
          className="pointer-events-none absolute z-[1]"
          style={{ left: -PAD, right: -PAD, top: -PAD, width: `calc(100% + ${2 * PAD}px)`, height: NAV.length * (ROW + GAP) + 2 * PAD }}
        />
        {NAV.map(({ id, label, icon: Icon }) => {
          const active = (over ?? currentScreen) === id;
          return (
            <button
              key={id}
              id={`nav-${id}`}
              aria-current={currentScreen === id ? 'page' : undefined}
              onClick={() => onSelectScreen(id)}
              style={{ height: ROW, backgroundColor: active && !drawn ? `rgb(${ACCENT_RGB})` : undefined }}
              className={`relative w-full px-4 max-sm:px-3 rounded-full text-[14px] font-medium text-left transition-colors duration-200 text-white/70 hover:text-white ${
                active ? 'cursor-grab active:cursor-grabbing' : ''
              }`}
            >
              <Inked on={active} drawn={drawn} className="flex items-center gap-3">
                <Icon className="w-[17px] h-[17px] stroke-[1.9]" />
                <span className="max-sm:sr-only">{label}</span>
                {id === 'history' && sessionCount > 0 && <span className="max-sm:hidden ml-auto text-[12px] tabular-nums">{sessionCount}</span>}
              </Inked>
            </button>
          );
        })}
        <button
          id="nav-coffee"
          onClick={() => void invoke('open_support_page')}
          style={{ height: ROW }}
          className="w-full flex items-center px-4 max-sm:px-3 rounded-full text-[14px] font-medium text-left text-white/70 hover:text-white transition-colors duration-150"
        >
          <span className="flex items-center gap-3">
            <Coffee className="w-[17px] h-[17px] stroke-[1.9]" />
            <span className="max-sm:sr-only">Buy me a coffee</span>
          </span>
        </button>
      </nav>
    </div>

      {/* Offline assurance */}
      <div className="px-4 max-sm:px-3 py-2 flex items-center gap-3">
        <ShieldCheck className="w-[17px] h-[17px] text-white/70 shrink-0" />
        <div className="min-w-0 max-sm:sr-only">
          <div className="text-[13px] font-medium text-white/85 leading-none">100% offline</div>
          <div className="text-[12px] text-white/55 mt-1.5 leading-none">Nothing leaves this PC</div>
        </div>
      </div>
    </aside>
  );
};
