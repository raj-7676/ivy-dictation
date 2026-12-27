import React, { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Check, CircleAlert, CircleCheck, CircleDashed, CircleX, Gauge } from 'lucide-react';
import { HardwareMode } from '../types';
import { CardFans, turnFans, wakeFans } from './CardFans';
import { HoneyButton, HoneySwitch, HoneyTabs } from './HoneyControls';
import { MagnetLoader } from './MagnetLoader';
import { percent, useModelStatus } from './ModelDownload';

// Where Ivy runs, in Settings and in the setup: the processor and the graphics card of this PC, with what each does and how
// long it takes here. The seconds are measured on this PC (pc_test.rs), never estimated (Yash, 2026-12-26).

export type Place = 'chip' | 'card';
type Pick = Exclude<HardwareMode, 'auto'>;
/** A job, the machine that does it, and its shortest and longest time in ms if measured. */
interface Work {
  on: Place;
  ms: [number, number] | null;
}
type Works = [words: Work, tones: Work];
/** GB: what Ivy takes at most with each choice, what other programs use right now, and all there is. */
interface Memory extends Record<Pick, number> {
  others: number;
  all: number;
}
export interface Where extends Record<Pick, Works> {
  recommended: Pick;
  cardOff: 'none' | 'broken' | 'battery' | 'busy' | null;
  testing: boolean;
  /** The test ended since Ivy started, with or without all the numbers. */
  tried: boolean;
  doing: [Place, 'words' | 'tones'] | null;
  /** Grammar and Formal are downloaded, and turned on. */
  canRewrite: boolean;
  ram: Memory;
  /** The graphics card's own memory. Null: it has none. */
  vram: Memory | null;
  /** GB that Grammar and Formal take: of the PC's memory, of the card's. */
  tonesGb: [ram: number, card: number];
}

const PICKS: Pick[] = ['both', 'cpu', 'card'];
export const NAME: Record<Pick, string> = { both: 'Both together', cpu: 'Processor', card: 'Graphics card' };
const JOB = { words: 'Speech', tones: 'Grammar and Formal' };

/** `known`: what somebody else has asked already, so there is no empty moment. */
export const useWhere = (known: Where | null = null) => {
  const [where, setWhere] = useState(known);
  useEffect(() => {
    let last = '';
    const load = () =>
      invoke<Where>('where_ivy_runs')
        .then((w) => {
          const now = JSON.stringify(w);
          if (now !== last) setWhere(w);
          last = now;
        })
        .catch(() => undefined);
    void load();
    const every = setInterval(load, 1000);
    return () => clearInterval(every);
  }, []);
  return where;
};

const short = (ms: number) => (ms < 9950 ? (ms / 1000).toFixed(1).replace('.0', '') : `${Math.round(ms / 1000)}`);

/** What the seconds are. The one line above them (Yash, 2026-12-27: "explain him the best and in the most shortest way"). */
const NUMBERS = 'Time for one minute of speech on this PC. Accuracy is the same with every option.';

const gb = (n: number) => (n < 9.95 ? n.toFixed(1).replace('.0', '') : `${Math.round(n)}`);

const speechOf = (w: Where, p: Pick) => w[p][0].ms?.[0] ?? Infinity;

/** Whom a choice is for, in a few words, from what was measured on this PC. */
const suits = (w: Where, pick: Pick): string => {
  if (pick === w.recommended) return 'Best for this PC';
  const onCard = (p: Pick) => w.vram?.[p] ?? 0;
  if (onCard(pick) < onCard(w.recommended)) return pick === 'cpu' ? 'Best for gaming and video editing' : 'Easier on the graphics card';
  return speechOf(w, pick) < speechOf(w, w.recommended) ? 'Fastest on this PC' : 'No faster on this PC';
};

/** MB. A card with less has no room for speech beside other programs (pc_test.rs, `ROOMY_MB` and rewrite.rs, `large_enough`). */
const SMALL = 5600;

/** Why, in a sentence. It goes by how this user uses Ivy, not only by the PC (Yash, 2026-12-27: "We have to recommend based on the
 *  particular scenario that user have"). The rules are in pc_test.rs, `advice`. */
const why = (w: Where, pick: Pick): string => {
  const best = pick === w.recommended;
  const [chip, card] = [speechOf(w, 'cpu'), speechOf(w, 'card')];
  const slow = chip > 7500 && card < chip;
  const own = (w.vram?.all ?? 0) * 1024;
  if (pick === 'cpu') {
    if (w.cardOff === 'none') return 'Ivy found no compatible graphics card in this PC.';
    if (!best) return slow ? 'Uses no graphics memory, but this processor is slow at speech.' : 'Uses no graphics memory at all.';
    if (!w.card[0].ms) return w.tried ? 'The graphics card could not be tested.' : 'The graphics card is not tested yet.';
    if (card >= chip * 0.8) return 'The graphics card is no faster here.';
    if (!w.vram) return 'The graphics chip has no memory of its own.';
    return own < SMALL ? 'The graphics card is too small for Ivy and other programs.' : 'Grammar and Formal are no faster on the graphics card.';
  }
  if (pick === 'both') return slow ? 'Speech is slow on this processor.' : 'Speech runs on the processor. The graphics card is only used when you pick Grammar or Formal.';
  if (!best) return 'Everything runs on the graphics card.';
  if (!w.cpu[0].ms) return 'Speech could not be tested on the processor.';
  if (slow) return 'This processor is slow at speech, and the graphics card is faster.';
  if (own < (w.canRewrite ? 11_000 : SMALL)) return 'This PC has little RAM to spare, and the graphics card has memory of its own.';
  return w.canRewrite ? 'Everything runs on the graphics card, and it has room to spare.' : 'For speech to text alone, nothing is faster, and the graphics card has room to spare.';
};

/** Why Ivy does something else than what is chosen, for now. */
const FOR_NOW: Partial<Record<string, string>> = {
  battery: 'On battery, Ivy uses only the processor. Your selection returns when you plug in.',
  busy: 'Another program needs the graphics card, so Ivy uses only the processor for now.',
  broken: 'The graphics card is not responding, so Ivy uses only the processor for now.',
};

/** In Settings the fans turn for so long after a click, then they run out (Yash, 2026-12-26: "almost 10 seconds"). */
const TURNS = 10_000;

export const FLOOR: [number, number, number] = [29, 26, 23];

/** An animation runs for `ms`: Ivy loads and frees its models after it. On the card that draws the window, they stop the picture. */
export const holdStill = (ms: number) => void invoke('hold_still', { ms }).catch(() => undefined);

/** Which of the two the gold is on. */
export type On = 'chip' | 'card' | 'both';
/** Without Grammar and Formal, or on a card too small for them, "Both" would be the processor alone. */
const hasBoth = (w: Where) => w.canRewrite && w.cardOff !== 'none' && w.both[1].on === 'card';
const choice = (w: Where, mode: HardwareMode): Pick => (w.cardOff === 'none' || (mode === 'both' && !hasBoth(w)) ? 'cpu' : mode === 'auto' ? w.recommended : mode);
/** The gold is always on what is picked. A click that moves nothing looks broken (Yash, 2026-12-26), so it also moves on battery,
 *  while another program has the card, while this PC is measured, and where a small card leaves Grammar and Formal to the
 *  processor. The text and the numbers say what runs where at the moment. */
export const honeyOn = (w: Where, mode: HardwareMode): On => ({ both: 'both', cpu: 'chip', card: 'card' } as const)[choice(w, mode)];
// Rendered once by scripts/machines, in full quality: a film costs no graphics power, and it is sharp and smooth on every PC.
const FILMS = import.meta.glob<string>(['../assets/machines/*.mp4', '../assets/machines/{chip,card,both}.webp'], { eager: true, import: 'default' });
const file = (name: string) => FILMS[`../assets/machines/${name}`];

/** The two machines. When the choice changes, honey reaches over to the other one, takes it and lets go. `size`: how large
 *  one unit of the scene is, in pixels. `turning`: the fans turn as long as the gold is there. `onPick`: a click on a machine. */
const Machines: React.FC<{ on: On; size: number; turning?: boolean; onPick?: (at: Place) => void }> = ({ on, size, turning, onPick }) => {
  // Films lie on top of each other until the newest one plays, so nothing blinks in between.
  const [films, setFilms] = useState<{ id: number; from: On; to: On }[]>([]);
  const shown = useRef<On>(on);
  const [still, setStill] = useState(shown.current);
  const playing = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    const from = shown.current;
    if (from === on) return;
    shown.current = on;
    if (!file(`${from}-${on}.mp4`) || window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      setFilms([]);
      setStill(on);
    } else {
      holdStill(2600);
      setFilms((f) => [...f, { id: (f.at(-1)?.id ?? 0) + 1, from, to: on }]);
    }
  }, [on]);
  const layer = 'absolute inset-0 w-full h-full';
  return (
    <div data-machines className="absolute" style={{ width: 9.45 * size, height: 4.2 * size, left: `calc(50% + ${0.43 * size}px)`, top: `calc(50% - ${0.36 * size}px)`, transform: 'translate(-50%, -50%)' }}>
      <img src={file(`${still}.webp`)} alt="" draggable={false} className={layer} />
      {films.map(({ id, from, to }) => (
        <video
          key={id}
          src={file(`${from}-${to}.mp4`)}
          autoPlay
          muted
          playsInline
          disablePictureInPicture
          tabIndex={-1}
          aria-hidden="true"
          // Below its picture the film has a strip for the fans, which is not for the eye. Not even its first line, so 2 px less.
          className={`${layer} object-cover object-top transition-opacity duration-100 [mask-image:linear-gradient(90deg,transparent,#000_3%,#000_97%,transparent)] [mask-size:100%_calc(100%-2px)] [mask-repeat:no-repeat]`}
          style={{ opacity: 0 }}
          onError={() => {
            setFilms((f) => f.filter((x) => x.id !== id));
            setStill(to);
          }}
          onPlaying={(e) => {
            e.currentTarget.style.opacity = '1';
            playing.current = e.currentTarget;
            wakeFans();
            setTimeout(() => {
              setFilms((f) => f.filter((x) => x.id >= id));
              setStill(to); // shows through at the film's soft edges
            }, 150);
          }}
        />
      ))}
      <CardFans held={on !== 'chip'} always={turning} film={playing} className={layer} />
      {onPick &&
        (['chip', 'card'] as const).map((at) => (
          <button
            key={at}
            type="button"
            // The tabs below do the same for the keyboard and for screen readers.
            tabIndex={-1}
            aria-hidden="true"
            title={on === at ? undefined : `Use ${at === 'chip' ? 'the processor' : 'the graphics card'}`}
            onClick={() => onPick(at)}
            className={`absolute inset-y-0 ${at === 'chip' ? 'left-0 w-[40%]' : 'left-[52%] w-[48%]'} ${on === at ? 'cursor-default' : 'cursor-pointer opacity-0 hover:opacity-100'} transition-opacity duration-200 bg-[radial-gradient(closest-side,rgb(255_170_70/.13),transparent)]`}
            style={on === at ? { opacity: 0 } : undefined}
          />
        ))}
    </div>
  );
};

/** Every number there is: a line for each job, and each time under the machine it was measured on. What the choice uses is bright.
 *  For the setup. Both lines are always there: without their download, Grammar and Formal are "Not tested" (Yash, 2026-12-27). */
const Numbers: React.FC<{ where: Where; now: Pick; measuring: boolean }> = ({ where, now, measuring }) => {
  const { cardOff, doing, canRewrite, testing } = where;
  const value = (at: Place, job: 'words' | 'tones') => {
    if (at === 'card' && cardOff === 'none') return job === 'words' ? 'No graphics card' : '';
    if (testing && doing?.[0] === at && doing[1] === job) return 'Testing';
    // Alone on the card, Grammar and Formal are quicker than taking turns with speech there.
    const onCard = [where[now], where.both, where.card].find((w) => w[1].on === 'card');
    if (at === 'card' && job === 'tones' && !onCard) return 'Not enough memory';
    const { ms } = (at === 'chip' ? where.cpu : job === 'words' ? where.card : onCard!)[job === 'words' ? 0 : 1];
    return ms ? `${short(ms[0])} s` : testing && (canRewrite || job === 'words') ? '' : 'Not tested';
  };
  return (
    <table className="pointer-events-none absolute inset-x-0 bottom-3 w-full table-fixed text-[15px] max-sm:text-[12px] leading-7">
      <caption className="sr-only">Measured on this PC</caption>
      <colgroup><col className="w-[23%]" /><col className="w-[23%]" /><col className="w-[48%]" /><col /></colgroup>
      <thead className="sr-only"><tr><td /><th>Processor</th><th>Graphics card</th></tr></thead>
      <tbody>
        {(['words', 'tones'] as const).map((job, i) => (
          <tr key={job}>
            <th scope="row" className="pl-6 max-sm:pl-3 text-left font-medium whitespace-nowrap text-white/75">{JOB[job]}</th>
            {(['chip', 'card'] as const).map((at) => {
              const text = value(at, job);
              const isTime = /^\d/.test(text);
              const used = isTime && !measuring && where[now][i].on === at;
              return (
                <td key={at} className={`text-center tabular-nums whitespace-nowrap transition-colors duration-300 ${used ? 'text-white' : 'text-white/55'} ${isTime ? 'text-[17px] font-semibold' : ''}`}>
                  {text}
                </td>
              );
            })}
            <td />
          </tr>
        ))}
      </tbody>
    </table>
  );
};

type Rate = 'good' | 'okay' | 'bad';
/** Green, yellow and red, as games mark their settings (Yash, 2026-12-27), and a sign for whoever can't tell them apart. */
const RATES: Record<Rate, { ink: string; bar: string; Icon: typeof Check; says: string }> = {
  good: { ink: 'text-[#69d58c]', bar: 'bg-[#69d58c]', Icon: CircleCheck, says: 'Good' },
  okay: { ink: 'text-[#f5d04f]', bar: 'bg-[#f5d04f]', Icon: CircleAlert, says: 'Acceptable' },
  bad: { ink: 'text-[#ff7a6b]', bar: 'bg-[#ff7a6b]', Icon: CircleX, says: 'Poor' },
};
const upTo = (x: number, good: number, okay: number): Rate => (x <= good ? 'good' : x <= okay ? 'okay' : 'bad');

/** Whether the user wants Grammar and Formal. */
interface Tones {
  on: boolean;
  onChange: (on: boolean) => void;
}

/** One thing that is good about a choice, or not. */
const Fact: React.FC<{ rate: Rate | null; more?: string; children: React.ReactNode; meter?: React.ReactNode; aside?: React.ReactNode }> = ({ rate, more, children, meter, aside }) => {
  const { Icon, ink, says } = rate ? RATES[rate] : { Icon: CircleDashed, ink: 'text-white/45', says: '' };
  return (
    <li className="relative">
      <div className="flex items-start gap-2.5">
        <Icon role={says ? 'img' : undefined} aria-label={says || undefined} aria-hidden={!says} strokeWidth={2.4} className={`w-[18px] h-[18px] mt-px shrink-0 ${ink}`} />
        <div>
          {children}
          {more && <span className="block text-[13px] text-white/60">{more}</span>}
          {meter}
        </div>
      </div>
      {aside}
    </li>
  );
};

/** How full the memory is with Ivy in it, as games show it before a setting is taken. `tones`: how much of that is Grammar and
 *  Formal. `leaving`: the pointer is on the button that turns them off, and their part shows what would be free. */
const Meter: React.FC<{ need: number; tones: number; of: Memory; rate: Rate; leaving: boolean }> = ({ need, tones, of: { others, all }, rate, leaving }) => {
  const part = 'transition-[width,background-color,opacity] duration-700 ease-[cubic-bezier(0.23,1,0.32,1)]';
  const wide = (gb: number) => ({ width: `${(gb / all) * 100}%` });
  const speech = Math.min(need - tones, all - others);
  return (
    <span aria-hidden="true" className="mt-2 flex w-[272px] h-[9px] rounded-full overflow-hidden bg-white/[0.1]">
      <span className={`bg-white/30 ${part}`} style={wide(others)} />
      {/* Speech is paler where both are there, then a gap, then the part that can go. */}
      <span className={`${RATES[rate].bar} ${part} ${tones ? 'opacity-50' : ''}`} style={wide(speech)} />
      <span className={`${RATES[rate].bar} ${part} bg-clip-content ${tones && speech > 0 ? 'pl-[2px]' : ''} ${leaving ? '!opacity-20 !duration-200' : ''}`} style={wide(Math.min(tones, all - others - speech))} />
    </span>
  );
};

/** Beside the line that Grammar and Formal make longer: what takes the memory, what it is for, and the button that ends it, all in
 *  one place (Yash, 2026-12-27: "beside the yellow line itself, explaining how and what. So if the user want to turn it off, he can
 *  just click that"). As iPhone Storage does it: the bar, what is in it, "Enable", "Save 802 MB". It stays where it is when they are
 *  off, so a click on the same spot brings them back. */
const TonesNote: React.FC<{ rate: Rate; gb: string; shared: boolean; tones: Tones; onAim: (leaving: boolean) => void }> = ({ rate, gb: takes, shared, tones: { on, onChange }, onAim }) => {
  const s = useModelStatus('rewrite_model_status', 'ivy://rewrite-download');
  const failed = s.state === 'failed';
  const missing = failed || s.state === 'missing';
  const loading = !missing && s.state !== 'ready' && s.state !== 'checking';
  const warns = on && !missing && !loading && rate !== 'good';
  const paper = warns ? (rate === 'bad' ? '#38211d' : '#383019') : '#2b2723';
  const button = `h-8 px-3.5 shrink-0 rounded-full text-[13px] font-semibold whitespace-nowrap transition-colors duration-200 ${
    warns ? (rate === 'bad' ? 'bg-[#ff7a6b] text-[#2a0a06] hover:bg-[#ff9488]' : 'bg-[#f5d04f] text-[#241c00] hover:bg-[#ffe07a]') : 'bg-white/[0.12] text-white hover:bg-white/[0.2]'
  }`;
  const turn = (to: boolean) => {
    onAim(false);
    onChange(to);
  };
  const [title, text] = !on
    ? ['Grammar and Formal are off', `${missing ? '' : `That saves ${takes} GB. `}They correct your text after a paste.`]
    : failed
    ? ['Download failed', s.message]
    : missing
    ? ['Grammar and Formal are optional', 'They correct your text after a paste. A 2.7 GB download.']
    : loading
    ? [`Downloading Grammar and Formal: ${percent(s)}%`, 'They correct your text after a paste.']
    : [shared ? 'Grammar and Formal share it with speech' : `Grammar and Formal take ${takes} GB of it`, 'They correct your text after a paste. Not needed for plain speech to text.'];
  return (
    <div
      className="pointer-events-auto max-w-[420px] mt-3 rounded-2xl py-3 pl-4 pr-3.5 flex items-center gap-4 whitespace-normal transition-colors duration-500 @min-[740px]:absolute @min-[740px]:left-[352px] @min-[740px]:top-1/2 @min-[740px]:-translate-y-1/2 @min-[740px]:mt-0 @min-[740px]:w-[392px]"
      style={{ backgroundColor: paper }}
    >
      {/* It points at the bar. Not where it stands below it, in a narrow window. */}
      <span aria-hidden="true" className="absolute -left-[5px] top-1/2 -mt-[6px] w-3 h-3 rotate-45 rounded-[2px] transition-colors duration-500 @max-[740px]:hidden" style={{ backgroundColor: paper }} />
      <div className="relative flex-1">
        <div className="text-[14px] font-semibold text-white">{title}</div>
        <p className="mt-0.5 text-[13px] leading-[18px] text-white/70 text-pretty">
          {text}
          {on && missing && <button type="button" onClick={() => turn(false)} className="ml-1.5 underline underline-offset-2 decoration-white/40 text-white/85 hover:text-white">Don't offer them</button>}
        </p>
      </div>
      {on && missing ? (
        <button type="button" onClick={() => void invoke('download_rewrite_model')} className={button}>{failed ? 'Try again' : 'Download'}</button>
      ) : on && loading ? null : (
        <button
          type="button"
          aria-label={`Turn ${on ? 'off' : 'on'} Grammar and Formal`}
          onClick={() => turn(!on)}
          onPointerEnter={() => on && onAim(true)}
          onPointerLeave={() => onAim(false)}
          onFocus={(e) => on && e.currentTarget.matches(':focus-visible') && onAim(true)}
          onBlur={() => onAim(false)}
          className={button}
        >
          {on ? 'Turn off' : 'Turn on'}
        </button>
      )}
    </div>
  );
};

/** What is good about a choice on this PC and what is not, beside the picture. */
const Advice: React.FC<{ where: Where; pick: Pick; tones?: Tones }> = ({ where, pick, tones: wish }) => {
  const { ram, vram, recommended, canRewrite, tonesGb } = where;
  const off = wish && !wish.on;
  const [leaving, setLeaving] = useState(false);
  const [words, tones] = where[pick];
  const best = pick === recommended;
  const B: React.FC<{ children: string }> = ({ children }) => <b className="font-semibold text-white">{children}</b>;
  const ramRate = upTo((ram.others + ram[pick]) / ram.all, 0.85, 0.95);
  const always = words.on === 'card';
  // Grammar and Formal use the card's memory where they run on it, if it has its own.
  const onCard = !!vram && tones.on === 'card';
  // On a small card the two take turns, so nothing more is used.
  const shared = onCard && always && vram[pick] < tonesGb[1] + 3;
  const all = always && canRewrite && !shared;
  // From where on Ivy leaves the card to other programs: with all of it there, with speech alone (rewrite.rs, `BOTH_FULL`, and
  // gpu_monitor.rs, `FULL`). Grammar and Formal alone only come while a quarter of the card stays free (`ALONE_FULL`).
  const full = vram ? (vram.others + vram[pick]) / vram.all : 0;
  const cardRate: Rate = !vram?.[pick] ? 'good' : full > (all ? 0.97 : always ? 0.94 : 0.75) ? 'bad' : vram[pick] / vram.all > 0.6 ? 'okay' : 'good';
  const part = (card: boolean) => (canRewrite && card === onCard && !shared ? tonesGb[+card] : 0);
  const colour = RATES[onCard ? cardRate : ramRate].bar;
  const note = (rate: Rate) => wish && <TonesNote rate={rate} gb={gb(tonesGb[+onCard])} shared={canRewrite && shared} tones={wish} onAim={setLeaving} />;
  return (
    <>
      <div className={`flex items-center gap-1.5 text-[14px] font-medium ${best ? RATES.good.ink : 'text-white/65'}`}>
        {best && <Check aria-hidden="true" className="w-4 h-4" strokeWidth={3} />}
        {suits(where, pick)}
      </div>
      <h3 className="mt-1 wide text-[21px] leading-tight font-semibold text-white">{NAME[pick]}</h3>
      {/* Always two lines high, so the lines below stay in place from choice to choice. */}
      <p className="mt-1.5 w-[312px] min-h-[36px] text-[13px] leading-[18px] text-white/65 text-pretty">{why(where, pick)}</p>
      <ul className="mt-3.5 flex flex-col gap-2.5 text-[15px] leading-5 text-white/80 tabular-nums whitespace-nowrap">
        <Fact rate={words.ms && upTo(words.ms[0], 5000, 9000)}>{words.ms ? <>Speech in <B>{`${short(words.ms[0])} s`}</B></> : 'Speech: not tested'}</Fact>
        <Fact rate={tones.ms && canRewrite ? upTo(tones.ms[0], 3000, 9000) : null}>{tones.ms && canRewrite ? <>Grammar and Formal in <B>{`${short(tones.ms[0])} s`}</B></> : off ? 'Grammar and Formal: off' : 'Grammar and Formal: not tested'}</Fact>
        <Fact
          rate={ramRate}
          more={ramRate === 'bad' && !(canRewrite && !onCard) ? 'Close other programs for the best speed' : ''}
          meter={<Meter need={ram[pick]} tones={part(false)} of={ram} rate={ramRate} leaving={leaving} />}
          aside={!onCard && note(ramRate)}
        >
          Uses up to <B>{`${gb(ram[pick])} GB`}</B> of {Math.round(ram.all)} GB RAM
        </Fact>
        {vram && (
          <Fact
            rate={cardRate}
            more={
              !vram[pick] ? ''
              : cardRate === 'bad' ? (all && !where.cardOff ? 'Little is free now, so Grammar and Formal take longer' : 'Too little is free now, so the processor helps out')
              : !always ? 'Only while you use Grammar or Formal'
              : cardRate === 'okay' ? 'Leaves little for games and video editing' : ''
            }
            meter={<Meter need={vram[pick]} tones={part(true)} of={vram} rate={cardRate} leaving={leaving} />}
            aside={onCard && note(cardRate)}
          >
            {vram[pick] ? <>Uses up to <B>{`${gb(vram[pick])} GB`}</B> of {Math.round(vram.all)} GB graphics memory</> : 'Graphics card stays free'}
          </Fact>
        )}
      </ul>
      <div aria-hidden="true" className="mt-3 pl-7 flex gap-4 text-[12px] text-white/60">
        {(canRewrite && !shared
          ? [[`${colour} opacity-50`, 'Speech'], [colour, 'Grammar and Formal'], ['bg-white/30', 'Other programs']]
          : [[colour, 'Ivy'], ['bg-white/30', 'Other programs']]
        ).map(([color, name]) => (
          <span key={name} className="flex items-center gap-1.5"><span className={`w-2.5 h-[7px] rounded-full ${color}`} />{name}</span>
        ))}
      </div>
    </>
  );
};

const STEPS = {
  'chip words': 'Speech on the processor',
  'card words': 'Speech on the graphics card',
  'card tones': 'Grammar and Formal on the graphics card',
  'chip tones': 'Grammar and Formal on the processor',
};
type Step = keyof typeof STEPS;
interface Test {
  steps: Step[];
  step: number;
  /** How far all of it is, 0 to 1. */
  share: number;
}
/** The speed test in Settings, whenever the user wants it (Yash, 2026-12-27). Null: none runs. */
const useSpeedTest = (where: Where | null): [test: Test | null, start: () => void] => {
  // Ivy says within a second that it has begun. Until then a click on the button must not look lost.
  const [asked, setAsked] = useState(false);
  const [part, setPart] = useState(0);
  const most = useRef(0);
  const last = useRef(0);
  const runs = !!where?.testing;
  useEffect(() => {
    if (!asked) return;
    const enough = setTimeout(() => setAsked(false), 2500);
    return () => clearTimeout(enough);
  }, [asked]);
  useEffect(() => {
    if (!runs) return;
    const ask = () =>
      void invoke<{ job: string; round: number; heard: number } | null>('speed_test')
        .then((t) => setPart(t?.job === 'words' ? Math.min(0.95, (Math.max(0, t.round - 1) + t.heard * 0.85) / 2.5) : t ? 0.5 : 0))
        .catch(() => undefined);
    const every = setInterval(ask, 300);
    return () => clearInterval(every);
  }, [runs]);
  const start = () => {
    setAsked(true);
    void invoke('test_this_pc').catch(() => undefined);
  };
  if (!where || !(runs || asked)) {
    most.current = last.current = 0;
    return [null, start];
  }
  // In the order of pc_test.rs, without what this PC can't do now.
  const steps = (Object.keys(STEPS) as Step[]).filter(
    (s) => (s.startsWith('chip') || (!where.cardOff && (s === 'card words' || where.both[1].on === 'card' || where.card[1].on === 'card'))) && (s.endsWith('words') || where.canRewrite),
  );
  // A dictation goes first, and nothing is tested in that moment.
  const at = steps.findIndex((s) => s === where.doing?.join(' '));
  const step = at < 0 ? Math.min(last.current, steps.length - 1) : (last.current = at);
  most.current = Math.max(most.current, runs ? (step + part) / steps.length : 0); // a dictation in between begins a step again
  return [{ steps, step, share: most.current }, start];
};

/** What the test has done and what it is doing. */
const Steps: React.FC<{ where: Where; test: Test }> = ({ where, test: { steps, step } }) => (
  <>
    <h3 className="wide text-[21px] leading-tight font-semibold text-white">Testing this PC</h3>
    <ul className="mt-4 flex flex-col gap-3 text-[15px] leading-5 tabular-nums whitespace-nowrap">
      {steps.map((s, i) => {
        const [at, job] = s.split(' ');
        const { ms } = (at === 'chip' ? where.cpu : job === 'words' || where.both[1].on !== 'card' ? where.card : where.both)[job === 'words' ? 0 : 1];
        const { Icon, ink } = RATES.good;
        return (
          <li key={s} aria-current={i === step ? 'step' : undefined} className={`flex items-center gap-2.5 transition-colors duration-300 ${i === step ? 'text-white' : i < step ? 'text-white/80' : 'text-white/55'}`}>
            {i < step ? <Icon role="img" aria-label="Done" strokeWidth={2.4} className={`w-[18px] h-[18px] ${ink}`} /> : <span className={`w-[18px] h-[18px] rounded-full border-2 ${i === step ? 'border-[#ff9220] animate-pulse' : 'border-white/25'}`} />}
            {STEPS[s]}
            {i < step && ms && <b className="ml-auto pl-4 font-semibold text-white">{short(ms[0])} s</b>}
          </li>
        );
      })}
    </ul>
    <p className="mt-4 text-[13px] text-white/60">Takes 2 to 3 minutes. Ivy can be used meanwhile.</p>
  </>
);

/** The setup's ring, where the machines are, for as long as the test runs: the same test looks the same everywhere (Yash,
 *  2026-12-27). At 100% it turns to gold, and the machines come back. `share`: null once it is over. */
const Ring: React.FC<{ share: number | null; onGone: () => void }> = ({ share, onGone }) => {
  const [leaves, setLeaves] = useState(false);
  return (
    <div className={`absolute inset-0 grid place-items-center transition-opacity duration-500 ${leaves ? 'opacity-0' : ''}`}>
      <MagnetLoader share={share ?? 1} flows={share !== null} onGold={() => (setLeaves(true), setTimeout(onGone, 500))} className="w-[224px]" label="absolute inset-0 grid place-items-center text-[22px]" />
    </div>
  );
};

/** `low`: a flatter picture, for the setup. `open`: nothing is chosen yet, the picture shows what is recommended. `tones`: the
 *  user's wish for Grammar and Formal, in Settings. */
export const WhereIvyRuns: React.FC<{
  mode: HardwareMode;
  onPick: (mode: HardwareMode) => void;
  low?: boolean;
  open?: boolean;
  known?: Where;
  tones?: Tones;
  title: (line: string, test?: React.ReactNode) => React.ReactNode;
}> = ({ mode, onPick, low, open, known, tones, title }) => {
  const where = useWhere(known);
  const [test, start] = useSpeedTest(low ? null : where);
  // The ring stays until it has closed, after the test's last second.
  const [ring, setRing] = useState(false);
  const ran = !!test && !!where?.testing;
  useEffect(() => {
    if (ran) setRing(true);
  }, [ran]);
  // In the setup the offer to download Grammar and Formal stands below, and all of it has to fit the window.
  const height = low ? (where?.canRewrite ? 'h-[250px]' : 'h-[206px]') : 'min-h-[380px] flex items-start';
  // Nothing is shown by guess before the backend has answered.
  if (!where) return <>{title(NUMBERS)}<div className={`w-full ${height}`} /></>;
  const none = where.cardOff === 'none';
  const chosen = choice(where, mode);
  const now: Pick = where.cardOff ? 'cpu' : chosen;
  const { doing, ram, vram } = where;
  // Grammar and Formal are measured last. Speech has its numbers by then, and the recommendation stands.
  const measuring = where.testing && !(where[now][0].ms && doing?.[1] === 'tones');
  const pick = (to: HardwareMode) => {
    if (!low) turnFans(TURNS);
    // The recommended one stays the recommended one when this PC changes, or how it is used.
    onPick(to === where.recommended ? 'auto' : to);
  };
  const machines = (size: number) => (
    <Machines on={honeyOn(where, mode)} size={size} turning={low} onPick={none || ring ? undefined : (at) => pick(at === 'chip' ? 'cpu' : 'card')} />
  );
  return (
    <>
      {title(
        NUMBERS,
        <HoneyButton onClick={start} disabled={!!test} className="min-w-[152px] disabled:!text-white/80">
          {test ? <span role="status" className="tabular-nums">{`Testing ${test.step + 1} of ${test.steps.length}`}</span> : <><Gauge className="w-4 h-4" />Run speed test</>}
        </HoneyButton>,
      )}
      {/* Also a click on what is chosen already turns the fans. */}
      <div className="w-full" onClick={(e) => !low && (e.target as Element).closest('[role="radio"], [data-machines] button') && turnFans(TURNS)}>
        <div data-stage className={`@container relative w-full ${height} rounded-[22px] overflow-hidden`} style={{ backgroundColor: `rgb(${FLOOR})` }}>
          {low ? (
            <>
              {machines(where.canRewrite ? 57 : 47)}
              <Numbers where={where} now={now} measuring={measuring} />
            </>
          ) : (
            <>
              {/* As large as the words leave room for: 330 px are theirs. */}
              <div className={`absolute right-3 w-[435px] origin-right ${ring ? 'inset-y-0' : 'top-0 h-[256px]'}`} style={{ scale: 'min(1, tan(atan2(100cqw - 342px, 435px)))' }}>
                <div className={`absolute inset-0 transition-opacity duration-500 ${ring ? 'opacity-0 pointer-events-none' : ''}`}>{machines(46)}</div>
                {ring && <Ring share={test ? test.share : null} onGone={() => (setRing(false), turnFans(TURNS))} />}
              </div>
              {/* Its lines are as wide as the panel and lie over the picture, which can be clicked. */}
              <div className={`relative flex-1 py-7 pl-7 pr-6 pointer-events-none ${test ? 'self-center' : ''}`}>{test ? <Steps where={where} test={test} /> : <Advice where={where} pick={chosen} tones={tones} />}</div>
            </>
          )}
        </div>
        <HoneyTabs
          label="Performance"
          value={open ? null : chosen}
          onPick={pick}
          className="mt-3 w-full rounded-full bg-white/[0.06] p-1.5"
          itemClass="flex-1 h-12 rounded-full text-[16px] font-semibold"
          items={PICKS.filter((id) => id !== 'both' || hasBoth(where)).map((id) => ({
            id,
            disabled: none && id !== 'cpu',
            label: (
              <>
                {NAME[id]}
                {id === where.recommended && !none && !measuring && <span className="ml-2 text-[13px] font-medium">Recommended</span>}
              </>
            ),
          }))}
        />
        <p aria-live="polite" className={`text-[14px] leading-relaxed text-white/65 empty:hidden ${low ? 'mt-3 text-center' : 'mt-4'}`}>
          {FOR_NOW[where.cardOff ?? ''] ??
            (low && (measuring ? 'Testing this PC. Ivy can be used meanwhile.' : (
              <>
                <span className="text-white/90">{suits(where, chosen)}.</span> Uses up to {gb(ram[chosen])} of {Math.round(ram.all)} GB RAM{vram ? (vram[chosen] ? ` and ${gb(vram[chosen])} of ${Math.round(vram.all)} GB graphics memory.` : ', and the graphics card stays free.') : '.'}
              </>
            )))}
        </p>
      </div>
    </>
  );
};
