// Web Audio synthesizer for tactile acoustic feedback in Ivy
class AudioFeedbackService {
  private audioCtx: AudioContext | null = null;

  private initCtx() {
    if (!this.audioCtx && typeof window !== 'undefined') {
      const AudioContextClass = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      if (AudioContextClass) {
        this.audioCtx = new AudioContextClass();
      }
    }
    if (this.audioCtx && this.audioCtx.state === 'suspended') {
      this.audioCtx.resume();
    }
  }

  // Picked by Yash from 15 auditioned candidates ("01-soft-pop") — capsule
  // overlay open / Alt+Space hotkey-down cue.
  playStartBeep() {
    try {
      this.initCtx();
      if (!this.audioCtx) return;
      const now = this.audioCtx.currentTime;
      const osc = this.audioCtx.createOscillator();
      const gain = this.audioCtx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(460, now);
      osc.frequency.exponentialRampToValueAtTime(5660, now + 0.09);

      gain.gain.setValueAtTime(0.0001, now);
      gain.gain.linearRampToValueAtTime(0.22, now + 0.004);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.13);

      osc.connect(gain);
      gain.connect(this.audioCtx.destination);
      osc.start(now);
      osc.stop(now + 0.14);
    } catch (_) {}
  }

  // Picked by Yash from 15 auditioned candidates ("04-marimba-pluck") —
  // fires once a dictation actually pastes or copies (never on failure).
  playSuccessChime() {
    try {
      this.initCtx();
      if (!this.audioCtx) return;
      const now = this.audioCtx.currentTime;

      const body = this.audioCtx.createOscillator();
      const bodyGain = this.audioCtx.createGain();
      body.type = 'sine';
      body.frequency.setValueAtTime(660, now);
      bodyGain.gain.setValueAtTime(0.0001, now);
      bodyGain.gain.linearRampToValueAtTime(0.24, now + 0.002);
      bodyGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.24);
      body.connect(bodyGain);
      bodyGain.connect(this.audioCtx.destination);
      body.start(now);
      body.stop(now + 0.28);

      const shimmer = this.audioCtx.createOscillator();
      const shimmerGain = this.audioCtx.createGain();
      shimmer.type = 'sine';
      shimmer.frequency.setValueAtTime(1320, now);
      shimmerGain.gain.setValueAtTime(0.0001, now);
      shimmerGain.gain.linearRampToValueAtTime(0.08, now + 0.002);
      shimmerGain.gain.exponentialRampToValueAtTime(0.0001, now + 0.1);
      shimmer.connect(shimmerGain);
      shimmerGain.connect(this.audioCtx.destination);
      shimmer.start(now);
      shimmer.stop(now + 0.12);
    } catch (_) {}
  }
}

export const audioFeedback = new AudioFeedbackService();
