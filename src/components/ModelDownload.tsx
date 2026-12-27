import React, { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { AlertTriangle, CheckCircle2, Download, RefreshCw, ShieldCheck } from 'lucide-react';
import { HoneyButton, HoneyFill } from './HoneyControls';
import { INITIAL_SETTINGS } from '../defaults';

// Ivy downloads its speech model itself on first start (src-tauri/src/model.rs); setup only copies it in for
// an offline install. First start: beside the setup's steps (SetupProgress.tsx). A model missing after setup was done
// shows as a banner at the top instead. Both show ONLY when the backend says the model is missing or downloading: it
// checks the files before the window loads, and until it answers ("checking") nothing shows (Yash: one time only, never a
// flash).

export interface ModelStatus {
  /** `queued`: it waits for the speech model's download. */
  state: 'checking' | 'missing' | 'queued' | 'downloading' | 'retrying' | 'verifying' | 'ready' | 'failed';
  done: number;
  total: number;
  /** Bytes per second. */
  speed: number;
  message: string;
}

const CHECKING: ModelStatus = { state: 'checking', done: 0, total: 0, speed: 0, message: '' };

/** The backend's download status, live. Outside Tauri (a plain browser tab) it reports ready. */
export function useModelStatus(command = 'model_status', event = 'ivy://model-download'): ModelStatus {
  const [status, setStatus] = useState<ModelStatus>(CHECKING);
  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    // Asked again whenever the window comes back, in case an event was missed while it was hidden.
    const ask = () =>
      invoke<ModelStatus>(command)
        .then(setStatus)
        .catch(() => setStatus({ ...CHECKING, state: 'ready' }));
    try {
      listen<ModelStatus>(event, (e) => setStatus(e.payload))
        .then((f) => (gone ? f() : (off = f)))
        .catch(() => {});
      ask();
      window.addEventListener('focus', ask);
    } catch {
      setStatus({ ...CHECKING, state: 'ready' });
    }
    return () => {
      gone = true;
      off?.();
      window.removeEventListener('focus', ask);
    };
  }, []);
  return status;
}

export const percent = (s: ModelStatus) => (s.total > 0 ? Math.floor((s.done * 100) / s.total) : 0);

/** The model really isn't usable yet: the only states that show a download. */
export const needsDownload = (s: ModelStatus) =>
  s.state === 'missing' || s.state === 'downloading' || s.state === 'retrying' || s.state === 'verifying' || s.state === 'failed';

/** The Grammar and Formal model (rewrite.rs): downloads only when asked. `onAsk`: whoever turned them off wants them again. */
export const RewriteModel: React.FC<{ offer: string; onAsk: () => void }> = ({ offer, onAsk }) => {
  const s = useModelStatus('rewrite_model_status', 'ivy://rewrite-download');
  if (s.state === 'checking' || s.state === 'ready') return null;
  if (s.state === 'missing' || s.state === 'failed')
    return (
      <>
        {s.state === 'failed' ? <span className="text-[12px] text-amber-300 max-w-[240px]">{s.message}</span> : <span className="text-[14px] text-white/75">{offer}</span>}
        <HoneyButton onClick={() => (onAsk(), void invoke('download_rewrite_model'))}>{s.state === 'failed' ? 'Try again' : 'Download 2.7 GB'}</HoneyButton>
      </>
    );
  return (
    <span className="text-[14px] tabular-nums text-white/75">
      Grammar and Formal:{' '}
      {s.state === 'queued' ? 'Download starts after the speech model' : s.state === 'verifying' ? 'Checking' : s.state === 'retrying' ? 'Reconnecting' : 'Downloading'}
      {s.state !== 'queued' && ` ${percent(s)}%`}
    </span>
  );
};

const mb = (bytes: number) => Math.round(bytes / 1048576).toLocaleString();

export function timeLeft(s: ModelStatus): string {
  // The first seconds tell nothing yet.
  if (s.speed < 100_000) return '';
  const secs = (s.total - s.done) / s.speed;
  if (secs < 60) return 'under a minute left';
  if (secs < 3600) return `about ${Math.round(secs / 60)} min left`;
  return `about ${(secs / 3600).toFixed(1)} h left`;
}

/** "840 of 2,361 MB · 12.3 MB/s · about 2 min left", or the retry message, or the check's percentage. */
function detail(s: ModelStatus): string {
  if (s.state === 'verifying') return `${percent(s)}%`;
  if (s.state === 'retrying') return s.message;
  if (s.total === 0) return 'starting…';
  return [`${mb(s.done)} of ${mb(s.total)} MB`, s.speed >= 1024 ? `${(s.speed / 1048576).toFixed(1)} MB/s` : '', timeLeft(s)]
    .filter(Boolean)
    .join(' · ');
}

export const retryDownload = () => invoke('retry_model_download').catch(() => undefined);

/** After setup was done, if the model ever has to be downloaded again (deleted, or a download that failed). */
export const ModelDownloadBanner: React.FC<{ hotkey: string }> = ({ hotkey }) => {
  const status = useModelStatus();
  // "Ready" shows for a few seconds, and only right after a download seen in this window; a model that was
  // already here shows nothing at all.
  const [justFinished, setJustFinished] = useState(false);
  const wasBusy = useRef(false);
  useEffect(() => {
    if (needsDownload(status)) {
      wasBusy.current = true;
    } else if (status.state === 'ready' && wasBusy.current) {
      wasBusy.current = false;
      setJustFinished(true);
      const t = window.setTimeout(() => setJustFinished(false), 6000);
      return () => clearTimeout(t);
    }
  }, [status.state]);

  if (!needsDownload(status) && !(status.state === 'ready' && justFinished)) return null;

  if (status.state === 'ready') {
    return (
      <Shell tone="ok">
        <CheckCircle2 className="w-4 h-4 text-white shrink-0" />
        <span className="text-white/90 font-semibold">Speech model ready.</span>
        <span className="text-white/60">Hold {hotkey || INITIAL_SETTINGS.hotkey} anywhere and talk.</span>
      </Shell>
    );
  }

  if (status.state === 'failed') {
    return (
      <Shell tone="warn">
        <AlertTriangle className="w-4 h-4 text-amber-300 shrink-0" />
        <span className="flex-1 min-w-0 text-amber-200">{status.message}</span>
        <HoneyButton onClick={retryDownload}>Try again</HoneyButton>
      </Shell>
    );
  }

  const verifying = status.state === 'verifying';
  const retrying = status.state === 'retrying';
  return (
    <Shell tone={retrying ? 'warn' : 'busy'}>
      <div className="flex-1 min-w-0 flex flex-col gap-1.5">
        <div className="flex items-center gap-2 min-w-0">
          {verifying ? (
            <ShieldCheck className="w-4 h-4 text-white/80 shrink-0" />
          ) : retrying ? (
            <RefreshCw className="w-4 h-4 text-amber-300 shrink-0 animate-spin" />
          ) : (
            <Download className="w-4 h-4 text-white/80 shrink-0" />
          )}
          <span className="text-white/90 font-semibold shrink-0">
            {verifying ? 'Checking the speech model' : 'Downloading Ivy’s speech model'}
          </span>
          <span className={`truncate ${retrying ? 'text-amber-200' : 'text-white/55'}`}>{detail(status)}</span>
        </div>
        <HoneyFill at={percent(status) / 100} />
        {!verifying && (
          <span className="text-[12px] text-white/60">One time only, about 2.5 GB. After this Ivy works fully offline.</span>
        )}
      </div>
    </Shell>
  );
};

const Shell: React.FC<{ tone: 'busy' | 'warn' | 'ok'; children: React.ReactNode }> = ({ tone, children }) => (
  <div
    role="status"
    className={`relative z-10 mx-4 mt-2 shrink-0 flex items-center gap-2.5 px-3.5 py-2.5 rounded-xl text-[13px] border ${
      tone === 'warn'
        ? 'bg-amber-500/10 border-amber-500/25'
        : tone === 'ok'
        ? 'bg-white/[0.045] border-transparent'
        : 'bg-white/[0.045] border-transparent'
    }`}
  >
    {children}
  </div>
);

