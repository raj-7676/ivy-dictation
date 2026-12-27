import React, { useEffect, useMemo, useState } from 'react';
import { HoneyBars, Keys } from './HoneyControls';
import { ArrowUpRight, ArrowRight } from 'lucide-react';
import { DictationSession, ScreenState, UserStats } from '../types';
import { computeStats, greeting } from '../stats';

interface HomeViewProps {
  sessions: DictationSession[];
  userStats?: UserStats;
  hotkey: string;
  onSelectScreen: (screen: ScreenState) => void;
}


// A real "haven't loaded real stats yet" state, not a guess — `sessions` is
// pruned to the last 1-7 days (History's "Keep for") by the backend's retention purge, so deriving
// totals/streak from it whenever `userStats` hasn't arrived (including
// forever, if that fetch ever fails) can never reproduce a real long-time
// user's actual lifetime numbers. Zero and honest beats plausible and wrong.
const EMPTY_STATS: UserStats = {
  totalWords: 0,
  wordsPerMinute: 0,
  dayStreak: 0,
  lastActiveDate: '',
  totalDurationSec: 0,
  sessionCount: 0,
  dailyWords: {},
};

const Stat: React.FC<{ value: string; label: string; hint?: string }> = ({
  value,
  label,
  hint,
}) => (
  <div>
    <div className="flex items-baseline gap-1.5">
      <span className="wide text-[34px] font-semibold tracking-tight text-white/95 tabular leading-none">
        {value}
      </span>
      {hint && <span className="text-[12px] text-white/55">{hint}</span>}
    </div>
    <div className="text-[12px] text-white/55 mt-2">{label}</div>
  </div>
);

export const HomeView: React.FC<HomeViewProps> = ({ sessions, userStats, hotkey, onSelectScreen }) => {
  const stats = useMemo(() => computeStats(userStats ?? EMPTY_STATS), [userStats]);
  const recent = sessions.slice(0, 4);
  // Ivy stays open in the tray all day, so the greeting must follow the clock, not the first render.
  const [hello, setHello] = useState(() => greeting());
  useEffect(() => {
    const id = setInterval(() => setHello(greeting()), 60_000);
    return () => clearInterval(id);
  }, []);

  return (
    <div id="screen-home" className="flex-1 flex flex-col h-full overflow-y-auto">
      <div className="px-8 pt-7 pb-10 space-y-6">
        <div>
          <h1 className="text-[28px] font-semibold tracking-tight text-white/95">
            {hello}
          </h1>
          <p className="text-[16px] text-white/80 mt-2.5">
            Hold{' '}
            <Keys combo={hotkey} />{' '}
            anywhere and talk. Ivy types it where your cursor is.
          </p>
        </div>

        {/* Stats */}
        <section
          className="rounded-2xl px-7 pt-6 pb-5 bg-white/[0.045]"
        >
          <div className="grid grid-cols-[repeat(3,minmax(max-content,1fr))] max-sm:flex max-sm:flex-wrap gap-6">
            <Stat value={stats.totalWords.toLocaleString()} label="Words dictated" />
            <Stat value={String(stats.wordsPerMinute)} label="Words per minute" />
            <Stat
              value={String(stats.dayStreak)}
              label="Day streak"
              hint={stats.dayStreak > 0 ? 'running' : undefined}
            />
          </div>

          {/* Last 14 days */}
          <div className="mt-8">
            <HoneyBars values={stats.recentDaily.map(({ day, words }) => ({ key: day, value: words, title: `${words} words` }))} />
            <div className="flex items-center justify-between mt-2.5 text-[12px] text-white/55">
              <span>14 days ago</span>
              <span>Today</span>
            </div>
          </div>
        </section>

        {/* Setup guide: one slim line (Yash, 2026-10-08: shorter, not gone) */}
        <button
          id="btn-test-wizard-home"
          onClick={() => onSelectScreen('first-run')}
          className="w-full flex items-center gap-3 px-7 py-3.5 rounded-2xl text-left transition-colors duration-150 bg-white/[0.045] hover:bg-white/[0.08]"
        >
          <span className="text-[13px] text-white/75">
            <span className="font-semibold text-white/90">Setup guide</span>&ensp;Shortcut, tones, privacy, voice test and performance
          </span>
          <ArrowRight className="w-3.5 h-3.5 text-white/55 ml-auto shrink-0" />
        </button>

        {/* Recent */}
        <section className="space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-[16px] font-semibold tracking-tight text-white/95">Recent</h2>
            <button
              onClick={() => onSelectScreen('history')}
              className="flex items-center gap-1 text-[12px] text-white/55 hover:text-white/80 transition-colors duration-150"
            >
              All history
              <ArrowUpRight className="w-3.5 h-3.5" />
            </button>
          </div>

          {recent.length === 0 ? (
            <p className="text-[13px] text-white/55 py-6">
              Nothing yet. Your first dictation shows up here.
            </p>
          ) : (
            <div className="divide-y divide-white/[0.06]">
              {recent.map((session) => (
                <div key={session.id} className="flex gap-5 py-3.5">
                  <div className="w-24 shrink-0 text-[12px] text-white/55 tabular whitespace-nowrap overflow-hidden text-ellipsis">
                    {session.timestamp}
                  </div>
                  <p className="flex-1 min-w-0 text-[13px] text-white/80 truncate">
                    {session.preview}
                  </p>
                  <span className="shrink-0 max-w-40 truncate text-[12px] text-white/55">{session.appTarget}</span>
                </div>
              ))}
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
