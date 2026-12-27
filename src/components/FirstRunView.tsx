import React, { useEffect, useRef, useState } from 'react';
import { motion, AnimatePresence } from 'motion/react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Check } from 'lucide-react';
import { SettingsConfig, HardwareMode, TextTone } from '../types';
import { StageIndicator, OnboardingStage } from './StageIndicator';
import { HoneyButton, HoneyPad, HoneyTabs, HoneyVoice, Keys } from './HoneyControls';
import { MagnetFinale } from './MagnetFinale';
import { FLOOR, holdStill, honeyOn, WhereIvyRuns } from './WhereIvyRuns';
import { playKey, prepareKeySounds } from '../services/keySound';
import { audioFeedback } from '../services/audioFeedback';
import { Progress, SetupProgress, SetupWait, useSetupProgress } from './SetupProgress';
import { needsDownload, percent, RewriteModel, useModelStatus } from './ModelDownload';
import { IvyWordmark } from './IvyWordmark';
import { INITIAL_SETTINGS } from '../defaults';

// Setup wizard, rebuilt 2026-10-06. Seven steps: shortcut, held-back text, tone, privacy, voice test, self-correction,
// performance. It opens at once: the speech model downloads and the PC is measured beside the steps (SetupProgress.tsx),
// and the last step waits for both. Both voice steps share one engine (`useWizardDictation`) that follows the backend's own events, so the hotkey, a
// quick tap, a double-press and the on-screen button all behave the same. Practice dictations made with this
// window in front are never pasted or saved (lib.rs `for_wizard`).

interface FirstRunViewProps {
  /** Only for a setup that is opened again: the first one has to be finished. */
  onDismiss?: () => void;
  onComplete: () => void;
  hotkey?: string;
  manualPasteHotkey?: string;
  hardwareMode?: HardwareMode;
  onUpdateSettings?: (newSettings: Partial<SettingsConfig>) => void;
}

type DictationVisualState = 'waiting' | 'listening' | 'transcribing' | 'success' | 'failed';

const TEST_PHRASE = 'Hi, my name is James.';
const CORRECTION_PHRASE = 'Hi, I am James. I want to order French fries. No, no, I want a burger.';
// Onboarding demo (Yash, 2026-10-18): when the user clearly said the practice line (James ... ending in burger),
// show this clean sentence so the step always lands; anything else shows Ivy's real output.
const CORRECTION_RESULT = 'Hi, I am James. I want to order a burger.';
const saidPracticeLine = (t: string) => /james/i.test(t) && /burger\W*$/i.test(t.trim());
const LAST_STAGE: OnboardingStage = 7;
// A minute of speech takes ~20 s on CPU; anything far past that means the backend never answered.
const NO_ANSWER_MS = 90_000;

const HOTKEY_CHOICES = [
  { key: 'Alt + Space', desc: 'Easy thumb and finger' },
  { key: 'Ctrl + Shift', desc: 'Hold both keys' },
];

// ---------------------------------------------------------------------------------------------------------
// Shared engine for the two voice steps
// ---------------------------------------------------------------------------------------------------------

interface DictationComplete {
  success: boolean;
  reason?: string;
  text?: string;
}

/** A press of the real shortcut made with this window in front. */
const pressedHere = () => document.hasFocus();

/** One practice dictation at a time, driven only by backend events:
 *  hotkey-down -> listening, hotkey-up -> transcribing, dictation-complete -> success/failed,
 *  dictation-cancelled (a quick tap) -> back to waiting. Only reacts while `active` (its step is on screen);
 *  presses made while another app is in front are real dictations for that app and are ignored here. */
function useWizardDictation(hotkey: string, active: boolean) {
  const [state, setState] = useState<DictationVisualState>('waiting');
  const [text, setText] = useState('');
  const [message, setMessage] = useState<string | null>(null);
  const [seconds, setSeconds] = useState(0);
  const stateRef = useRef<DictationVisualState>('waiting');
  const mine = useRef(false); // the dictation in flight was started from this window
  const holding = useRef(false); // the on-screen button is held down
  const tick = useRef<number | undefined>(undefined);
  const noAnswer = useRef<number | undefined>(undefined);
  const hotkeyRef = useRef(hotkey);
  hotkeyRef.current = hotkey;
  const activeRef = useRef(active);
  activeRef.current = active;

  const go = (next: DictationVisualState) => {
    stateRef.current = next;
    setState(next);
    if (next !== 'listening') {
      clearInterval(tick.current);
      tick.current = undefined;
    }
    if (next !== 'transcribing') {
      clearTimeout(noAnswer.current);
      noAnswer.current = undefined;
    }
  };

  useEffect(() => {
    const subs = [
      listen('ivy://hotkey-down', () => {
        if (!activeRef.current || !pressedHere() || stateRef.current === 'transcribing') return;
        mine.current = true;
        setMessage(null);
        setSeconds(0);
        go('listening');
        const started = Date.now();
        tick.current = window.setInterval(() => setSeconds(Math.floor((Date.now() - started) / 1000)), 250);
      }),
      listen('ivy://hotkey-up', () => {
        if (!mine.current || stateRef.current !== 'listening') return;
        go('transcribing');
        noAnswer.current = window.setTimeout(() => {
          mine.current = false;
          setMessage("Ivy didn't answer. Please try again.");
          go('failed');
        }, NO_ANSWER_MS);
      }),
      listen('ivy://dictation-cancelled', () => {
        if (!mine.current || stateRef.current !== 'listening') return;
        mine.current = false;
        setMessage(`Keep holding ${hotkeyRef.current} while you speak, then let go.`);
        go('waiting');
      }),
      listen<DictationComplete>('ivy://dictation-complete', (e) => {
        const p = e.payload;
        // A mic that won't open fails before any hotkey-down, so it can't be "mine" yet.
        const micFailed = p.reason === 'mic_error' || p.reason === 'mic_blocked';
        const micFailedHere = micFailed && activeRef.current && document.hasFocus();
        if (!mine.current && !micFailedHere) return;
        mine.current = false;
        const heard = (p.text ?? '').trim();
        if (p.success && heard) {
          setText(heard);
          setMessage(null);
          go('success');
        } else {
          setMessage(
            p.reason === 'mic_blocked'
              ? 'Windows is blocking the microphone. Turn Ivy on in the Windows page that just opened, then try again.'
              : p.reason === 'mic_error'
              ? "Couldn't open your microphone. Check that one is plugged in and picked in Settings."
              : `Didn't catch any speech. Hold ${hotkeyRef.current}, speak, then let go.`,
          );
          go('failed');
        }
      }),
    ];
    return () => {
      subs.forEach((s) => s.then((off) => off()).catch(() => undefined));
      clearInterval(tick.current);
      clearTimeout(noAnswer.current);
      // Leaving the wizard mid-recording: same.
      if (mine.current && stateRef.current === 'listening') invoke('cancel_dictation').catch(() => undefined);
    };
  }, []);

  // Leaving the step mid-recording (Back, Next, the step pills): drop it, or the mic would stay open.
  useEffect(() => {
    if (active || !mine.current || stateRef.current !== 'listening') return;
    mine.current = false;
    holding.current = false;
    invoke('cancel_dictation').catch(() => undefined);
    go('waiting');
  }, [active]);

  // On-screen hold-to-talk button: the same backend path as the hotkey (its events drive the state).
  const holdStart = (e: React.PointerEvent<HTMLButtonElement>) => {
    if (holding.current || stateRef.current === 'listening' || stateRef.current === 'transcribing') return;
    e.currentTarget.setPointerCapture(e.pointerId);
    holding.current = true;
    invoke('start_manual_dictation').catch(() => undefined);
  };
  const holdEnd = () => {
    if (!holding.current) return;
    holding.current = false;
    invoke('stop_manual_dictation').catch(() => undefined);
  };
  useEffect(() => {
    window.addEventListener('blur', holdEnd); // Alt-Tab away while holding the button
    return () => window.removeEventListener('blur', holdEnd);
  }, []);

  return { state, text, setText, message, seconds, holdStart, holdEnd };
}

// ---------------------------------------------------------------------------------------------------------
// Building blocks
// ---------------------------------------------------------------------------------------------------------

const Card: React.FC<{ children: React.ReactNode; className?: string }> = ({ children, className = '' }) => (
  <div className={`w-full rounded-2xl p-7 bg-white/[0.045] ${className}`}>{children}</div>
);

const Heading: React.FC<{ title: string; subtitle: React.ReactNode }> = ({ title, subtitle }) => (
  <div className="mb-5 text-center text-balance">
    <h1 className="text-[28px] leading-tight font-semibold tracking-tight text-white">{title}</h1>
    <p className="text-white/80 text-[16px] leading-normal mt-2 max-w-xl mx-auto">{subtitle}</p>
  </div>
);

/** `instead`: what stands there in place of the button, as long as there is nothing to go on to. */
const Footer: React.FC<{ onBack?: () => void; onNext: () => void; nextLabel: string; quietNext?: boolean; instead?: string }> = ({ onBack, onNext, nextLabel, quietNext, instead }) => {
  const quiet = 'h-12 px-5 rounded-full text-[15px] font-medium text-white/70 hover:text-white hover:bg-white/[0.06] transition-colors duration-150';
  return (
    <div className="w-full flex items-center justify-between min-h-[60px] max-w-[1036px] pt-3 shrink-0">
      {onBack ? (
        <button onClick={onBack} type="button" className={quiet}>
          Back
        </button>
      ) : (
        <span />
      )}
      {instead !== undefined ? (
        <p role="status" className="px-5 text-[15px] text-white/75">{instead}</p>
      ) : quietNext ? (
        <button onClick={onNext} type="button" className={quiet}>
          {nextLabel}
        </button>
      ) : (
        <HoneyButton large onClick={onNext}>
          {nextLabel}
        </HoneyButton>
      )}
    </div>
  );
};

/** The live part of both voice steps: the line to say, the honey, what is going on, and a button to hold. */
const VoicePanel: React.FC<{
  hotkey: string;
  phrase: string;
  workingText: string;
  dictation: ReturnType<typeof useWizardDictation>;
  result: React.ReactNode;
}> = ({ hotkey, phrase, workingText, dictation, result }) => {
  const { state, message, seconds, holdStart, holdEnd } = dictation;
  const listening = state === 'listening';
  const model = useModelStatus();
  const loading = needsDownload(model);
  return (
    <Card className="flex flex-col items-center text-center !p-6">
      <p className="text-[21px] leading-snug font-medium text-white select-text max-w-xl text-balance">“{phrase}”</p>
      <div className="w-full">
        <HoneyVoice state={state} />
      </div>
      <p className={`text-[14px] ${state === 'success' ? 'hidden' : 'min-h-6'} ${message && state !== 'listening' && state !== 'transcribing' ? 'text-amber-200' : 'text-white/75'}`}>
        {loading ? (
          model.state === 'failed' ? 'The speech model is not downloaded yet.' : `Available when the speech model is downloaded. ${percent(model)}%`
        ) : listening ? (
          <>
            Listening <span className="tabular-nums">{seconds} s</span>
          </>
        ) : state === 'transcribing' ? (
          workingText
        ) : (
          message ?? (state === 'success' ? '' : <>Hold <Keys combo={hotkey} />, say the line, then let go.</>)
        )}
      </p>
      {result}
      <button
        type="button"
        onPointerDown={holdStart}
        onPointerUp={holdEnd}
        onPointerCancel={holdEnd}
        onLostPointerCapture={holdEnd}
        disabled={loading || state === 'transcribing'}
        className={`relative mt-4 h-11 px-6 rounded-full text-[14px] font-medium select-none touch-none transition-colors duration-150 bg-white/[0.08] ${
          listening ? 'text-[#1f0b00]' : loading || state === 'transcribing' ? 'text-white/45' : 'text-white/90 hover:bg-white/[0.13]'
        }`}
      >
        <HoneyPad on={listening} />
        <span className="relative">{listening ? 'Let go to finish' : state === 'transcribing' ? 'Working…' : 'Or hold this button and talk'}</span>
      </button>
    </Card>
  );
};

// ---------------------------------------------------------------------------------------------------------
// The seven steps
// ---------------------------------------------------------------------------------------------------------

const StepShortcut: React.FC<{ hotkey: string; onPick: (key: string) => void }> = ({ hotkey, onPick }) => {
  // Each key lights as it goes down, and all of them for the whole shortcut (the backend owns that one: Windows never
  // shows it to the page) or a click on them.
  const [down, setDown] = useState(false);
  const [keys, setKeys] = useState<string[]>([]);
  const [heard, setHeard] = useState(false);
  useEffect(() => {
    const up = () => {
      setDown(false);
      setKeys([]);
    };
    const names: Record<string, string> = { Alt: 'Alt', ' ': 'Space', Control: 'Ctrl', Shift: 'Shift' };
    const key = (e: KeyboardEvent) => {
      const name = names[e.key];
      if (!name) return;
      if (name === 'Alt' || e.altKey) e.preventDefault(); // no window menu
      setKeys((k) => [...k.filter((x) => x !== name), ...(e.type === 'keydown' ? [name] : [])]);
    };
    window.addEventListener('keydown', key);
    window.addEventListener('keyup', key);
    window.addEventListener('blur', up);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', up);
    const subs = [
      listen('ivy://hotkey-down', () => {
        if (!pressedHere()) return;
        setDown(true);
        setHeard(true);
      }),
      // The speech model is still downloading: nothing is recorded, but the shortcut works.
      listen('ivy://shortcut-pressed', () => {
        if (!pressedHere()) return;
        setDown(true);
        setHeard(true);
        audioFeedback.playStartBeep(); // what the overlay plays once there is a model
        setTimeout(up, 500);
      }),
      listen('ivy://hotkey-up', up),
      listen('ivy://dictation-cancelled', up),
      listen('ivy://dictation-complete', up),
    ];
    return () => {
      window.removeEventListener('keydown', key);
      window.removeEventListener('keyup', key);
      window.removeEventListener('blur', up);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', up);
      subs.forEach((s) => s.then((off) => off()).catch(() => undefined));
    };
  }, []);
  useEffect(() => setHeard(false), [hotkey]);
  // Every key sounds as it goes down and comes up again.
  const names = hotkey.split('+').map((k) => k.trim());
  const lit = names.filter((k) => down || keys.includes(k)).join();
  const before = useRef('');
  useEffect(prepareKeySounds, []);
  useEffect(() => {
    const [was, is] = [before.current, lit].map((s) => s.split(',').filter(Boolean));
    before.current = lit;
    is.filter((k) => !was.includes(k)).forEach((k, i) => playKey(k, true, i * 0.045));
    was.filter((k) => !is.includes(k)).forEach((k, i) => playKey(k, false, i * 0.03));
  }, [lit]);

  return (
    <>
      <Heading title="Your push-to-talk key" subtitle="Hold it anywhere, talk, let go, and Ivy types what you said." />
      <Card className="flex flex-col items-center !p-6">
        <div className="cursor-pointer select-none touch-none" onPointerDown={() => setDown(true)}>
          <Keys combo={hotkey} large pressed={down || keys} />
        </div>
        <p className="flex items-center gap-2 mt-5 text-[14px] text-white/75">
          {heard && <Check className="w-4 h-4" />}
          {heard ? 'Ivy heard your shortcut.' : 'Press it now to try it.'}
        </p>
        <HoneyTabs
          label="Dictation shortcut"
          value={hotkey}
          onPick={onPick}
          round={16}
          className="w-full gap-2 mt-6"
          itemClass="flex-1 px-5 py-3 rounded-2xl text-left bg-white/[0.05]"
          items={HOTKEY_CHOICES.map((c) => ({
            id: c.key,
            label: (
              <>
                <span className="block text-[16px] font-semibold">{c.key}</span>
                <span className="block text-[13px] mt-0.5">{c.desc}</span>
              </>
            ),
          }))}
        />
      </Card>
      <p className="text-[14px] leading-relaxed text-white/65 text-center text-balance mt-4 max-w-lg">
        To talk without holding, press it twice quickly, and once more to finish. You can change the key later in Settings.
      </p>
    </>
  );
};

const StepClipboard: React.FC<{ manualPasteHotkey: string }> = ({ manualPasteHotkey }) => (
  <>
    <Heading title="No text box? No problem." subtitle="Ivy types where your cursor is, and never loses what you said." />
    <div className="w-full grid grid-cols-2 gap-3">
      <Card className="flex flex-col">
        <h2 className="tracking-tight text-[15px] font-semibold text-white">Cursor in a text box</h2>
        <p className="text-[14px] text-white/70 leading-relaxed mt-1.5 mb-6">Word, WhatsApp, a browser, anywhere you can type: your words appear at the cursor.</p>
        <div className="mt-auto rounded-lg bg-[#f4f1ec] px-4 py-3.5 text-[14px] text-[#1d1916]">
          {TEST_PHRASE}
          <span className="inline-block w-px h-4 bg-[#1d1916] align-[-3px] ml-0.5 animate-pulse" />
        </div>
      </Card>
      <Card className="flex flex-col">
        <h2 className="tracking-tight text-[15px] font-semibold text-white">No text box</h2>
        <p className="text-[14px] text-white/70 leading-relaxed mt-1.5 mb-6">Ivy keeps the text and leaves your clipboard alone. Click where you want it and press these keys.</p>
        <div className="mt-auto rounded-lg bg-black px-4 h-[49px] flex items-center justify-between gap-3 text-[14px] text-white/85">
          <span className="truncate">{TEST_PHRASE}</span>
          <Keys combo={manualPasteHotkey} />
        </div>
      </Card>
    </div>
  </>
);

/** `seen`: the end of the loader was shown. It comes every time this step is opened, also when there was nothing to wait for. */
const StepPerformance: React.FC<{ mode: HardwareMode; onPick: (m: HardwareMode) => void; onTones: () => void; progress: Progress | null; open: boolean; seen: boolean; onSeen: () => void }> = ({ mode, onPick, onTones, progress, open, seen, onSeen }) => {
  const [full, setFull] = useState(false);
  const [go, setGo] = useState(false);
  const [arrived, setArrived] = useState(false);
  if (!progress) return null;
  const ends = !seen;
  const waits = progress.busy || (ends && !arrived);
  return (
    <div className="relative w-full flex flex-col items-center">
      {waits ? (
        <>
          <Heading
            title="Optimizing Ivy for your PC"
            subtitle={
              !progress.busy
                ? 'Everything is downloaded and tested.'
                : progress.loading
                ? 'Ivy downloads its models once. You can minimize this window.'
                : 'Ivy tests this PC to recommend the best setting. This takes 2 to 3 minutes.'
            }
          />
          <SetupWait
            p={progress}
            onFull={() => {
              setFull(true);
              holdStill(9000);
            }}
            onTurn={() => setGo(true)}
          />
        </>
      ) : (
        <motion.div className="w-full flex flex-col items-center" initial={{ opacity: ends ? 0 : 1 }} animate={{ opacity: 1 }} transition={{ duration: 0.4, ease: [0.23, 1, 0.32, 1] }}>
          <WhereIvyRuns
            low
            known={progress.where}
            open={open}
            mode={mode}
            onPick={(m) => {
              onSeen();
              onPick(m);
            }}
            title={(line) => <Heading title="Choose your hardware" subtitle={line} />}
          />
          <div className="flex items-center gap-3 mt-2 min-h-10 empty:hidden">
            <RewriteModel offer="Grammar and Formal are not downloaded." onAsk={onTones} />
          </div>
        </motion.div>
      )}
      {full && ends && !progress.busy && <MagnetFinale on={honeyOn(progress.where, mode)} go={go} arrived={arrived} onArrive={() => setArrived(true)} onEnd={onSeen} />}
    </div>
  );
};

let rehearsed = false;
/** The card that draws the window builds a small program for every new way of drawing, the first time it is used on a PC. Five of
 *  them came in the very moment in which the film hands over to the choices: the picture stood still for 150 ms on an RTX 4060
 *  (Yash, 2026-12-26: "a very big lag"). So all of it runs once ahead, too faint to be seen, while nothing else moves. */
const Rehearsal: React.FC<{ where: Progress['where'] }> = ({ where }) => {
  const [act, setAct] = useState(0);
  useEffect(() => {
    if (rehearsed || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    rehearsed = true;
    // The film, the choices under it, a jump of the gold.
    const cues = [500, 1100, 2000, 2700].map((ms, i) => setTimeout(() => setAct((i + 1) % 4), ms));
    return () => cues.forEach(clearTimeout);
  }, []);
  if (!act) return null;
  return (
    <div aria-hidden="true" inert className="absolute inset-0 z-50 flex flex-col items-center justify-center pointer-events-none overflow-hidden opacity-[0.008]">
      <div className="relative w-full max-w-[720px]">
        {act === 1 ? (
          <div data-stage className="relative w-full h-[388px] rounded-[22px] overflow-hidden" style={{ backgroundColor: `rgb(${FLOOR})` }}>
            <div className="w-[276px] h-[276px] mx-auto" />
          </div>
        ) : (
          <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.4 }}>
            <WhereIvyRuns low known={where} open={act === 2} mode={act === 2 ? 'both' : 'card'} onPick={() => undefined} title={(line) => <Heading title="Choose your hardware" subtitle={line} />} />
          </motion.div>
        )}
        <MagnetFinale on="both" go arrived={act > 1} onArrive={() => undefined} onEnd={() => undefined} rehearsal />
      </div>
    </div>
  );
};

const TONES: { id: TextTone; label: string; text: string }[] = [
  { id: 'original', label: 'Original', text: 'hey can you send me the report when you’re free i need it for tomorrow' },
  { id: 'grammar', label: 'Grammar', text: 'Hey, can you send me the report when you’re free? I need it for tomorrow.' },
  { id: 'formal', label: 'Formal', text: 'Could you please send me the report when you are available? I need it for tomorrow.' },
];

const StepTone: React.FC<{ onTones: () => void }> = ({ onTones }) => {
  const [tone, setTone] = useState<TextTone>('original');
  return (
    <>
      <Heading title="Say it once, pick how it reads" subtitle="Right after Ivy types, this slider shows for a few seconds. Slide it and the text changes in place. Try it here." />
      <Card className="flex flex-col items-center">
        <HoneyTabs
          label="Tone"
          value={tone}
          onPick={setTone}
          className="rounded-full bg-black p-1.5"
          itemClass="w-[118px] h-10 rounded-full text-[14px] font-semibold"
          items={TONES.map(({ id, label }) => ({ id, label }))}
        />
        <p className="text-[20px] leading-relaxed text-white text-center mt-5 min-h-16 max-w-lg">{TONES.find((t) => t.id === tone)!.text}</p>
      </Card>
      <p className="text-[14px] leading-relaxed text-white/65 text-center text-balance mt-4 max-w-lg">
        Leave it alone and nothing changes. Original always brings back exactly what you said.
      </p>
      <div className="flex items-center gap-3 mt-3">
        <RewriteModel offer="Grammar and Formal need one more download. You can also get it later in Settings." onAsk={onTones} />
      </div>
    </>
  );
};

const StepVoiceTest: React.FC<{ hotkey: string; dictation: ReturnType<typeof useWizardDictation> }> = ({ hotkey, dictation }) => (
  <>
    <Heading title="Let’s test your voice" subtitle="Say the line below. Keep this window in front while you test." />
    <VoicePanel
      hotkey={hotkey}
      phrase={TEST_PHRASE}
      workingText="Writing it down…"
      dictation={dictation}
      result={
        dictation.state === 'success' && (
          <div className="w-full">
            <p className="text-[14px] text-white/75">Your mic and Ivy work. Ivy heard:</p>
            <input
              type="text"
              aria-label="What Ivy heard"
              value={dictation.text}
              onChange={(e) => dictation.setText(e.target.value)}
              className="w-full mt-2 bg-transparent text-white text-[19px] text-center outline-none"
            />
          </div>
        )
      }
    />
  </>
);

const StepCorrection: React.FC<{ hotkey: string; dictation: ReturnType<typeof useWizardDictation> }> = ({ hotkey, dictation }) => {
  const practice = saidPracticeLine(dictation.text);
  const caught = practice || !dictation.text.toLowerCase().includes('french fries');
  const shown = practice ? CORRECTION_RESULT : dictation.text;
  return (
    <>
      <Heading title="Change your mind mid-sentence" subtitle="Say the whole line, correction and all. Ivy keeps what you meant." />
      <VoicePanel
        hotkey={hotkey}
        phrase={CORRECTION_PHRASE}
        workingText="Working out what you meant…"
        dictation={dictation}
        result={
          dictation.state === 'success' && (
            <div>
              <p className="text-[14px] text-white/75">
                {caught ? 'Ivy dropped what you took back:' : 'Ivy didn’t catch it that time. It’s AI, so it can miss. Try saying it again.'}
              </p>
              <p className="text-[19px] text-white mt-2 max-w-lg select-text">{shown}</p>
            </div>
          )
        }
      />
    </>
  );
};

const PRIVACY: [string, string][] = [
  ['100% offline', 'Your voice never goes to a server. Ivy goes online only when you check for updates or download Grammar and Formal.'],
  ['Deleted after 24 hours', 'Recordings and text are removed by themselves. You can keep them up to 7 days in History.'],
  ['Clear it anytime', 'One button in History deletes everything. Your streak and word count stay.'],
  ['No account', 'Nothing to sign up for, and nothing is collected about you. The code is public.'],
];

const StepPrivacy: React.FC = () => (
  <>
    <Heading title="Your voice stays on your PC." subtitle="Ivy is not a service. It runs entirely on your own machine." />
    <Card className="grid grid-cols-2 gap-x-10 gap-y-7">
      {PRIVACY.map(([title, body]) => (
        <div key={title}>
          <h2 className="tracking-tight text-[15px] font-semibold text-white">{title}</h2>
          <p className="text-[14px] text-white/70 leading-relaxed mt-1">{body}</p>
        </div>
      ))}
    </Card>
  </>
);

// ---------------------------------------------------------------------------------------------------------
// The wizard
// ---------------------------------------------------------------------------------------------------------

const NEXT_LABEL: Record<OnboardingStage, string> = {
  1: 'Next',
  2: 'Next',
  3: 'Next',
  4: 'Next',
  5: 'Next',
  6: 'Next',
  7: 'Start using Ivy',
};

export const FirstRunView: React.FC<FirstRunViewProps> = ({
  onDismiss,
  onComplete,
  hotkey = INITIAL_SETTINGS.hotkey,
  manualPasteHotkey = 'Alt + V',
  hardwareMode = 'auto',
  onUpdateSettings,
}) => {
  const [stage, setStage] = useState<OnboardingStage>(1);
  const progress = useSetupProgress();
  const [seen, setSeen] = useState(false);
  const [picked, setPicked] = useState(!!onDismiss);
  const voiceTest = useWizardDictation(hotkey, stage === 5);
  const correction = useWizardDictation(hotkey, stage === 6);

  // The capsule overlay stays hidden while this window is in front (lib.rs `bridge_capsule_show`).
  useEffect(() => {
    invoke('set_wizard_active', { active: true }).catch(() => undefined);
    return () => {
      invoke('set_wizard_active', { active: false }).catch(() => undefined);
    };
  }, []);

  const goTo = (next: OnboardingStage) => {
    if (next === stage) return;
    if (next === LAST_STAGE) setSeen(false); // the ring and its end come every time (Yash, 2026-12-26)
    setStage(next);
  };
  const back = stage > 1 ? () => goTo((stage - 1) as OnboardingStage) : undefined;
  const next = () => (stage === LAST_STAGE ? onComplete() : goTo((stage + 1) as OnboardingStage));

  // "Start using Ivy" comes only after a choice (Yash, 2026-12-26: whoever sees it earlier clicks it, and misses the rest).
  // In a setup that is opened again later the choice was made, and without a graphics card there is nothing to choose.
  const open = !picked && progress?.where.cardOff !== 'none';
  const instead = stage !== LAST_STAGE ? undefined : !progress || progress.busy || !seen ? '' : open ? 'Select an option to continue' : undefined;

  const onTones = () => onUpdateSettings?.({ grammarAndFormal: true });

  const activeDictation = stage === 5 ? voiceTest : stage === 6 ? correction : null;
  const voiceDone = activeDictation ? activeDictation.state === 'success' : true;

  return (
    <div id="screen-first-run" className="relative flex-1 flex flex-col items-center h-full px-8 pt-1 pb-4 select-none overflow-hidden">
      <div className="w-full max-w-[900px] flex flex-col items-center gap-3 shrink-0">
        <div className="w-full grid grid-cols-3 items-center">
          {onDismiss ? (
            <button
              onClick={onDismiss}
              type="button"
              className="justify-self-start h-9 px-4 rounded-full text-[13px] font-medium text-white/70 hover:text-white hover:bg-white/[0.06] transition-colors duration-150"
            >
              Close
            </button>
          ) : (
            <span />
          )}
          {/* A low window, or very large text, needs the room for the step itself. */}
          <div className="flex justify-center [@media(max-height:500px)]:hidden">
            <IvyWordmark height={30} glow={false} />
          </div>
        </div>
        <StageIndicator currentStage={stage} onSelectStage={goTo} />
      </div>

      <div className="w-full max-w-[1036px] flex-1 min-h-0 flex max-[1059px]:flex-col-reverse items-stretch justify-center">
        <main className="relative w-full flex-1 min-h-0 overflow-y-auto overflow-x-hidden flex flex-col items-center pt-4">
          <AnimatePresence mode="wait">
            <motion.div
              key={stage}
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.18, ease: [0.23, 1, 0.32, 1] }}
              className="w-full max-w-[720px] my-auto px-4 -mx-4 box-content flex flex-col items-center"
            >
              {stage === 1 && <StepShortcut hotkey={hotkey} onPick={(key) => onUpdateSettings?.({ hotkey: key })} />}
              {stage === 2 && <StepClipboard manualPasteHotkey={manualPasteHotkey} />}
              {stage === 3 && <StepTone onTones={onTones} />}
              {stage === 4 && <StepPrivacy />}
              {stage === 5 && <StepVoiceTest hotkey={hotkey} dictation={voiceTest} />}
              {stage === 6 && <StepCorrection hotkey={hotkey} dictation={correction} />}
              {stage === 7 && <StepPerformance mode={hardwareMode} onPick={(m) => (setPicked(true), onUpdateSettings?.({ hardwareMode: m }))} onTones={onTones} progress={progress} open={open} seen={seen} onSeen={() => setSeen(true)} />}
            </motion.div>
          </AnimatePresence>
        </main>
        <AnimatePresence>
          {/* The last step shows it large. A setup that is opened again later has nothing to wait for. */}
          {progress?.begun && stage !== LAST_STAGE && (
            <motion.div className="shrink-0 min-[1060px]:self-center min-[1060px]:ml-6" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.18 }}>
              <SetupProgress p={progress} />
            </motion.div>
          )}
        </AnimatePresence>
      </div>
      {progress && <Rehearsal where={progress.where} />}
      <Footer
        onBack={back}
        onNext={next}
        nextLabel={voiceDone ? NEXT_LABEL[stage] : 'Skip this test'}
        quietNext={!voiceDone}
        instead={instead}
      />
    </div>
  );
};
