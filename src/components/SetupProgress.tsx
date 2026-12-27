import React, { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Check } from 'lucide-react';
import { HoneyButton } from './HoneyControls';
import { MagnetLoader } from './MagnetLoader';
import { ModelStatus, needsDownload, percent, retryDownload, timeLeft, useModelStatus } from './ModelDownload';
import { FLOOR, NAME, Place, useWhere } from './WhereIvyRuns';

// What Ivy does on the first start: every download, then the speed test (src-tauri/src/pc_test.rs). It shows beside the
// setup's steps, and the last step waits for it (Yash, 2026-12-26: "we really have to make the user wait till
// the process is completed and we have to show him the process"). Everything here is what really happens at that moment.

interface Test {
  on: Place;
  job: 'words' | 'tones';
  /** 0 while the model is being loaded. */
  round: number;
  /** How much of the minute was played, 0 to 1. */
  heard: number;
  /** The stopwatch, from the minute's end. */
  ms: number | null;
  text: string;
}

const AT = { chip: 'Processor', card: 'Graphics card' };
const sec = (ms: number) => `${(ms / 1000).toFixed(1)} s`;
/** How much of the whole the downloads are. Nobody can know: it depends on the internet connection. */
const DOWNLOAD = 0.6;
/** The downloads in GB: speech, then Grammar and Formal. */
const SIZE = [2.5, 2.7];
const got = (s: ModelStatus) =>
  s.state === 'ready' ? 1 : s.state === 'verifying' ? 0.95 + 0.05 * (s.done / (s.total || 1)) : 0.95 * (s.total ? s.done / s.total : 0);

/** What there is to say right now. Null until the backend has answered, so nothing shows by guess. */
export const useSetupProgress = () => {
  const speech = useModelStatus();
  const rewrite = useModelStatus('rewrite_model_status', 'ivy://rewrite-download');
  const where = useWhere();
  const [test, setTest] = useState<Test | null>(null);
  const testing = !!where?.testing;
  useEffect(() => {
    if (!testing) return setTest(null);
    const ask = () => void invoke<Test | null>('speed_test').then(setTest).catch(() => undefined);
    const every = setInterval(ask, 100);
    return () => clearInterval(every);
  }, [testing]);
  const downloaded = useRef(false);
  const begun = useRef(false);
  const most = useRef(0);
  const all = useRef(false);

  if (!where || speech.state === 'checking') return null;
  const loading = needsDownload(speech);
  const coming = ['queued', 'downloading', 'retrying', 'verifying'].includes(rewrite.state);
  const hasCard = where.cardOff !== 'none';
  const words = !!where.cpu[0].ms && (!hasCard || !!where.card[0].ms);
  // Asked for before anything was measured: Grammar and Formal are downloaded and measured with the rest, and Ivy recommends
  // after that. Whoever asks for them later can use Ivy meanwhile.
  all.current ||= !words && (coming || where.canRewrite);
  downloaded.current ||= loading || (all.current && coming);
  const onCard = where.both[1].on === 'card';
  const steps = [where.cpu[0].ms, ...(hasCard ? [where.card[0].ms] : []), ...(all.current ? [where.cpu[1].ms, ...(onCard ? [where.both[1].ms] : [])] : [])];
  const known = steps.filter(Boolean).length;
  // `tried`: the test came to its end without all the numbers (battery, a game, too little memory). Nobody waits for more.
  const busy = loading || (known < steps.length && (testing || !where.tried || (all.current && coming)));
  begun.current ||= busy;

  const round = test?.job === 'words' && !(test.on === 'chip' ? where.cpu : where.card)[0].ms ? (Math.max(0, test.round - 1) + test.heard * 0.85) / 3 : 0;
  const tested = (known + round) / steps.length;
  const parts = [speech, ...(all.current ? [rewrite] : [])];
  const here = parts.reduce((sum, p, i) => sum + got(p) * SIZE[i], 0) / parts.reduce((sum, _, i) => sum + SIZE[i], 0);
  const share = downloaded.current ? DOWNLOAD * (loading || coming ? here : 1) + (1 - DOWNLOAD) * tested : tested;
  // A dictation in between has a test begin again, and a second download makes the way longer. The liquid waits then.
  most.current = busy ? Math.max(most.current, share) : 1;

  /** The download that is going on. */
  const model = loading ? speech : rewrite;
  const [title, detail] =
    loading && model.state === 'failed'
      ? ['Download failed', model.message]
      : !busy
      ? ['Setup is ready', '']
      : !loading && !coming
      ? ['Testing the speed', !test ? 'Starting' : test.job === 'tones' ? `${AT[test.on]}, Grammar and Formal` : `${AT[test.on]}, ${test.round ? `test ${test.round}` : 'loading model'}`]
      : model.state === 'verifying'
      ? ['Verifying download', `${percent(model)}%`]
      : model.state === 'retrying'
      ? ['Reconnecting', model.message]
      : [loading ? 'Downloading speech model' : 'Downloading Grammar and Formal', model.total ? [`${(model.done / 1e9).toFixed(1)} of ${(model.total / 1e9).toFixed(1)} GB`, timeLeft(model)].filter(Boolean).join(', ') : 'Connecting'];

  // Every part of the work, and how far it is.
  const time = (at: Place, ms: [number, number] | null) => (busy && test?.on === at && test.job === 'words' ? (test.ms != null ? sec(test.ms) : 'Testing') : ms ? sec(ms[0]) : '');
  const ready = <Check className="w-4 h-4" aria-label="Ready" />;
  const rows: { name: string; value: React.ReactNode; now: boolean }[] = [{ name: 'Speech model', value: loading ? (speech.total ? `${percent(speech)}%` : '') : ready, now: loading }];
  if (all.current || coming) rows.push({ name: 'Grammar and Formal', value: rewrite.state === 'ready' ? ready : rewrite.total ? `${percent(rewrite)}%` : '', now: !loading && coming });
  rows.push({ name: AT.chip, value: time('chip', where.cpu[0].ms), now: test?.on === 'chip' });
  if (hasCard) rows.push({ name: AT.card, value: time('card', where.card[0].ms), now: test?.on === 'card' });
  const failed = loading && speech.state === 'failed';
  return { where, test: test?.job === 'words' ? test : null, loading: loading || (busy && coming), busy, begun: begun.current, share: most.current, title, detail, rows, failed, flows: busy && !failed && model.state !== 'retrying' };
};
export type Progress = NonNullable<ReturnType<typeof useSetupProgress>>;

const Retry: React.FC = () => <HoneyButton onClick={retryDownload}>Try again</HoneyButton>;

/** Beside the setup's steps, or as one line above them in a narrow window. */
export const SetupProgress: React.FC<{ p: Progress }> = ({ p: { where, busy, share, title, detail, rows, failed, flows } }) => (
  <>
    <div className="min-[1060px]:hidden w-full max-w-[720px] mx-auto h-10 shrink-0 flex items-center gap-3 text-[14px]">
      <span className="font-semibold text-white">{title}</span>
      <span className="min-w-0 truncate text-white/65 tabular-nums">{detail}</span>
      {failed && <span className="ml-auto"><Retry /></span>}
    </div>
    <aside aria-label="Setup progress" className="max-[1059px]:hidden w-[292px] rounded-[22px] overflow-hidden" style={{ backgroundColor: `rgb(${FLOOR})` }}>
      <MagnetLoader share={share} flows={flows} className="w-[196px] mx-auto mt-3 mb-1" label="absolute inset-0 grid place-items-center text-[20px]" />
      <div className="px-5 pt-1 pb-5 text-[14px]">
        <p role="status" className="font-semibold text-white leading-snug">{title}</p>
        <p className="mt-0.5 min-h-5 leading-snug text-white/65 tabular-nums">{busy ? detail : `Recommended: ${NAME[where.recommended]}`}</p>
        {failed && <div className="mt-3"><Retry /></div>}
        <ul className="mt-3 pt-3 border-t border-white/10 space-y-1.5">
          {rows.map(({ name, value, now }) => (
            <li key={name} className={`h-6 flex items-center justify-between ${now ? 'text-white' : value ? 'text-white/80' : 'text-white/55'}`}>
              {name}
              <span className="tabular-nums font-semibold">{value}</span>
            </li>
          ))}
        </ul>
      </div>
    </aside>
  </>
);

/** The last step, until Ivy knows what to recommend. */
export const SetupWait: React.FC<{ p: Progress; onFull: () => void; onTurn: () => void }> = ({ p: { test, share, title, detail, rows, failed, flows }, onFull, onTurn }) => (
  <div data-stage className="relative w-full rounded-[22px] overflow-hidden" style={{ backgroundColor: `rgb(${FLOOR})` }}>
    <MagnetLoader share={share} flows={flows} onFull={onFull} onTurn={onTurn} className="w-[clamp(180px,39vh,340px)] mx-auto" label="absolute inset-0 grid place-items-center text-[clamp(20px,4.5vh,39px)]" />
    {/* Left and right of the loader, so that it can be large. */}
    <div className="absolute inset-x-6 top-0 h-[clamp(180px,39vh,340px)] pb-1 flex items-end justify-between text-[15px] leading-snug">
      <div className="w-[176px]">
        <p role="status" className="font-semibold text-white">{title}</p>
        <p className="mt-0.5 min-h-5 text-white/65 tabular-nums">{detail}</p>
        {failed && <div className="mt-3"><Retry /></div>}
      </div>
      {!failed && test?.ms != null && (
        <p className="text-right tabular-nums">
          <span className="block text-white/65">Writing</span>
          <span className="wide text-[26px] font-semibold text-white">{sec(test.ms)}</span>
        </p>
      )}
    </div>
    <div className="px-6 pt-2 pb-4">
      <p aria-hidden="true" className="h-6 overflow-hidden flex justify-end whitespace-nowrap text-[15px] text-white/80 [mask-image:linear-gradient(90deg,transparent,#000_90px)]">{test?.text}</p>
      <ul className="mt-1 pt-3 border-t border-white/10 flex text-[14px]">
        {rows.map(({ name, value, now }) => (
          <li key={name} className={`flex-1 ${now ? 'text-white' : value ? 'text-white/80' : 'text-white/55'}`}>
            {name}
            <span className="mt-0.5 h-6 flex items-center tabular-nums font-semibold">{value || 'Waiting'}</span>
          </li>
        ))}
      </ul>
    </div>
  </div>
);
