import keyDown from '../assets/sounds/key-down.mp3?inline';
import keyUp from '../assets/sounds/key-up.mp3?inline';
import spaceDown from '../assets/sounds/space-down.mp3?inline';
import spaceUp from '../assets/sounds/space-up.mp3?inline';

// The sound of a real key, for the setup's drawn ones (Yash, 2026-12-26: "there is no sound effect when I click the keys").
// Recordings from github.com/tplai/kbsim (MIT), quiet ones, and the space bar louder than the other keys: made about as loud
// as the overlay's pop, letting go a little softer.
const SOUNDS = { keyDown: [keyDown, 2.6], keyUp: [keyUp, 2], spaceDown: [spaceDown, 0.95], spaceUp: [spaceUp, 1.2] } as const;
let ready: Promise<{ audio: AudioContext; clips: Record<keyof typeof SOUNDS, AudioBuffer> }> | null = null;

const load = async () => {
  const audio = new AudioContext({ latencyHint: 'interactive' });
  const clips = await Promise.all(
    Object.entries(SOUNDS).map(async ([name, [url]]) => {
      const text = atob(url.slice(url.indexOf(',') + 1)); // not fetched: the app may only load from itself
      return [name, await audio.decodeAudioData(Uint8Array.from(text, (c) => c.charCodeAt(0)).buffer)] as const;
    }),
  );
  return { audio, clips: Object.fromEntries(clips) as Record<keyof typeof SOUNDS, AudioBuffer> };
};
/** Ahead of the first key, or that one would sound too late. */
export const prepareKeySounds = () => void (ready ??= load()).catch(() => undefined);

/** `after`: seconds from now, so that two keys at once sound like two. */
export const playKey = (key: string, down: boolean, after = 0) => {
  prepareKeySounds();
  void ready!
    .then(({ audio, clips }) => {
      if (audio.state === 'suspended') void audio.resume();
      const name = `${key === 'Space' ? 'space' : 'key'}${down ? 'Down' : 'Up'}` as keyof typeof SOUNDS;
      const source = new AudioBufferSourceNode(audio, { buffer: clips[name] });
      source.connect(new GainNode(audio, { gain: SOUNDS[name][1] })).connect(audio.destination);
      source.start(audio.currentTime + after);
    })
    .catch(() => undefined);
};
