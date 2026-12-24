import { Component, ErrorInfo, ReactNode, StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import App from './App.tsx';
import '@fontsource/gabarito/latin-400.css';
import '@fontsource/gabarito/latin-500.css';
import '@fontsource/gabarito/latin-600.css';
import '@fontsource/unbounded/latin-600.css';
import './index.css';
import { soundEngine } from './utils/audio';


interface Props {
  children: ReactNode;
}

interface State {
  hasError: boolean;
  error: Error | null;
}

class RootErrorBoundary extends Component<Props, State> {
  public state: State = {
    hasError: false,
    error: null,
  };

  public static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error };
  }

  public componentDidCatch(error: Error, errorInfo: ErrorInfo) {
    console.error('Uncaught React Error:', error, errorInfo);
  }

  public render() {
    if (this.state.hasError) {
      return (
        <div className="flex flex-col items-center justify-center h-screen w-screen bg-[#110f0d] text-white p-6 select-none font-sans">
          <div className="max-w-md w-full bg-white/[0.05] border border-white/10 rounded-2xl p-6 text-center space-y-4 shadow-2xl">
            <h2 className="text-base font-semibold text-amber-400">Something went wrong</h2>
            <p className="text-xs text-white/60 break-words bg-black/40 p-3 rounded-lg border border-white/5">
              {this.state.error?.message || 'An unexpected error occurred.'}
            </p>
            <button
              onClick={() => {
                sessionStorage.clear();
                window.location.reload();
              }}
              className="px-5 h-10 text-[13px] font-semibold rounded-full bg-[#ff9220] text-[#1f0b00] transition-colors"
            >
              Restart Ivy
            </button>
          </div>
        </div>
      );
    }

    return this.props.children;
  }
}

// Right-click would show WebView2's browser menu (Back, Refresh, Print, More tools), and Refresh reloads Ivy
// mid-use. Only text fields keep their menu (Cut, Copy, Paste). Found in the Store test, 2026-10-18.
document.addEventListener('contextmenu', (e) => {
  if (!(e.target as HTMLElement | null)?.closest('input, textarea, [contenteditable="true"]')) e.preventDefault();
});

// Absorb the AudioContext's cold-start cost (audio device init) now,
// before the launch intro's impact sound needs to fire on time.
soundEngine.warmUp();

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <RootErrorBoundary>
      <App />
    </RootErrorBoundary>
  </StrictMode>,
);
