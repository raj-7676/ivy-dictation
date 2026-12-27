import React, { useEffect, useRef } from 'react';
import film from '../assets/magnet/loop.mp4';
import still from '../assets/magnet/loop.webp';
import heights from '../assets/magnet/heights.png';
import ready from '../assets/magnet/done.webp';

// The setup's progress: black magnetic liquid creeps round a steel ring, exactly as far as Ivy is, while its spikes follow a
// magnet that keeps circling (Yash, 2026-12-26: it has to look like loading, not like something that stands on a plate).
// Rendered once with Blender (scripts/machines/magnet.py) and laid together here: a film without a beginning or an end that
// shows the ring with all of the liquid and without any, and a map that says at which progress each pixel is reached.
// Everything round it is see-through, so it stands in the window itself.

/** One turn of the film in seconds. The file goes on a little longer, so that the next turn can take over in full motion. */
const TURN = 2.4;
/** The way to 100% takes at least this long, in seconds of the film, and up to twice as long from the very beginning. */
const CLOSE = 0.9;

export const MAGNET = { film, still, heights, ready, aspect: 1 };

const SHAPE = 'attribute vec2 p; varying vec2 at; void main() { at = vec2(p.x, -p.y) * .5 + .5; gl_Position = vec4(p, 0., 1.); }';
const PAINT = `precision highp float;
varying vec2 at;
uniform sampler2D film, heights, ready;
uniform float high, gold;
// The film's quarters: left with the liquid, right without; above the picture, below how solid it is.
vec4 part(float x) {
  vec2 p = vec2((x + at.x) * .5, at.y * .5);
  float solid = smoothstep(.02, .96, texture2D(film, p + vec2(0., .5)).r);
  return vec4(min(texture2D(film, p).rgb, vec3(solid)), solid);
}
void main() {
  vec4 now = mix(part(1.), part(0.), clamp((high + .01 - texture2D(heights, at).r) / .01, 0., 1.));
  gl_FragColor = mix(now, texture2D(ready, at), gold);
}`;

/** `share`: how far it is, 0 to 1. `flows`: something is going on; without it everything slows down. `onFull`: it is about to
 *  be full. `onTurn`: it is full, and the film is at its first picture, where the film of the end takes over at once. Without
 *  it the ring turns to gold and rests: nothing circles any more once there is nothing to wait for. `onGold`: it has, for a moment.
 *  `label`: classes of the percentage, which always says what the picture shows. */
export const MagnetLoader: React.FC<{ share: number; flows: boolean; onFull?: () => void; onTurn?: () => void; onGold?: () => void; className?: string; label?: string; look?: typeof MAGNET }> = ({ share, flows, onFull, onTurn, onGold, className = '', label = '', look = MAGNET }) => {
  const canvas = useRef<HTMLCanvasElement>(null);
  const percent = useRef<HTMLSpanElement>(null);
  const now = useRef({ share, flows, onFull, onTurn, onGold });
  now.current = { share, flows, onFull, onTurn, onGold };

  useEffect(() => {
    const el = canvas.current!;
    const gl = el.getContext('webgl2', { antialias: false });
    const calm = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    let over = false;
    let parts: WebGLTexture[] = [];
    let high: WebGLUniformLocation | null = null;
    let gold: WebGLUniformLocation | null = null;
    /** Opened again when everything is done: it is at rest already, or goes all the way round before the end. */
    let rest = now.current.share >= 1 && !now.current.onTurn ? 1 : 0;
    let level = rest || (now.current.share >= 1 ? 0 : now.current.share);
    let before = performance.now();
    /** From where, from when and until when it closes, in seconds of the film over all turns. */
    let closing: { from: number; at: number; to: number } | null = null;
    let turns = 0;

    const fill = (i: number, from: TexImageSource) => {
      if (!gl || !parts[i]) return;
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, from);
      gl.generateMipmap(gl.TEXTURE_2D);
    };
    const fit = () => {
      const [w, h] = [el.clientWidth, el.clientHeight].map((v) => Math.round(v * devicePixelRatio));
      if (w && (el.width !== w || el.height !== h)) Object.assign(el, { width: w, height: h });
    };
    const start = async () => {
      if (!gl) return;
      // Before anything is sent to the card: a new size waits until the card has done all of it, and the window stood still for
      // 140 ms in the moment the ring appears (2026-12-27).
      fit();
      // Unpacked beside the window's own thread: an <img> is unpacked once more when it goes to the card.
      const pictures = await Promise.all([look.still, look.heights, look.ready].map(async (src, i) =>
        createImageBitmap(await (await fetch(src)).blob(), { premultiplyAlpha: i === 2 ? 'premultiply' : 'none', colorSpaceConversion: 'none' }),
      ));
      if (over || gl.isContextLost()) return;
      const program = gl.createProgram()!;
      for (const [kind, code] of [[gl.VERTEX_SHADER, SHAPE], [gl.FRAGMENT_SHADER, PAINT]] as const) {
        const shader = gl.createShader(kind)!;
        gl.shaderSource(shader, code);
        gl.compileShader(shader);
        gl.attachShader(program, shader);
      }
      gl.linkProgram(program);
      gl.useProgram(program);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
      const p = gl.getAttribLocation(program, 'p');
      gl.enableVertexAttribArray(p);
      gl.vertexAttribPointer(p, 2, gl.FLOAT, false, 0, 0);
      gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
      high = gl.getUniformLocation(program, 'high');
      gold = gl.getUniformLocation(program, 'gold');
      parts = ['film', 'heights', 'ready'].map((name, i) => {
        const texture = gl.createTexture()!;
        gl.activeTexture(gl.TEXTURE0 + i);
        gl.bindTexture(gl.TEXTURE_2D, texture);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
        gl.uniform1i(gl.getUniformLocation(program, name), i);
        return texture;
      });
      pictures.forEach((picture, i) => {
        fill(i, picture);
        picture.close();
      });
      draw();
    };

    /** Moves on towards `share` and paints everything. `place`: seconds of the film over all turns. */
    const draw = (picture?: HTMLVideoElement, place = 0) => {
      const to = now.current.share;
      const t = performance.now();
      if (ended && !now.current.onTurn) rest = calm ? 1 : Math.min(1, (t - ended) / 600);
      if (to >= 1 && !closing) {
        closing = { from: level, at: place, to: Math.ceil((place + CLOSE * (2 - level)) / TURN) * TURN };
        now.current.onFull?.();
      }
      if (closing && !rest) {
        // Without a film (`stand`) at once. Before its first picture not at all, or the ring is full for a moment and then empty.
        const x = picture ? Math.min(1, (place - closing.at) / (closing.to - closing.at)) : every ? 1 : 0;
        level = closing.from + (1 - closing.from) * x * x * (3 - 2 * x);
      } else if (!rest) level += (Math.min(to, 0.99) - level) * (calm ? 1 : 1 - Math.exp((t - before) / -700));
      before = t;
      const says = `${Math.floor(level * 100 + 1e-6)}%`;
      if (percent.current && percent.current.textContent !== says) percent.current.textContent = says;
      if (!gl || !parts.length) return;
      if (picture) fill(0, picture);
      fit();
      gl.viewport(0, 0, el.width, el.height);
      gl.uniform1f(high, level);
      gl.uniform1f(gold, rest);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };
    let ended = 0;
    const end = () => {
      if (ended) return;
      ended = performance.now();
      if (!now.current.onTurn) return void setTimeout(() => over || now.current.onGold?.(), 1500);
      now.current.onTurn();
      // The film of the end lies over it by now. Painting on below it would only cost.
      setTimeout(() => players.forEach((v) => v.pause()), 600);
    };

    // Two players of the same film. Near the end of a turn the second one starts, and takes over at the same movement.
    const players = [0, 1].map(() => Object.assign(document.createElement('video'), { muted: true, playsInline: true, preload: 'auto', src: look.film }));
    let [on, off] = players;
    let lead = 0.02;
    const at = new Map<HTMLVideoElement, number>();
    const waiting = new Set<HTMLVideoElement>();
    const follow = (v: HTMLVideoElement) => {
      if (waiting.has(v)) return;
      waiting.add(v);
      v.requestVideoFrameCallback((_, { mediaTime }) => {
        waiting.delete(v);
        if (over || v.paused) return;
        at.set(v, mediaTime);
        if (v === on) {
          if (mediaTime >= TURN - lead && off.paused) {
            at.delete(off);
            play(off);
          }
          if (mediaTime >= TURN - 0.004 && at.has(off)) {
            lead = Math.min(0.3, Math.max(0, lead + (mediaTime - TURN - at.get(off)!) / 2));
            on.pause();
            on.currentTime = 0;
            [on, off] = [off, on];
            turns += 1;
            if (closing && turns * TURN >= closing.to - 0.01) end();
          }
          draw(on, turns * TURN + at.get(on)!);
          if (rest >= 1) return players.forEach((p) => p.pause());
        }
        follow(v);
      });
    };
    let every: ReturnType<typeof setInterval> | undefined;
    // This PC cannot play films, or the user wants no motion: the picture stands still, only the progress changes.
    const stand = () => (every ??= setInterval(() => (draw(), closing && end()), 100));
    const pace = () => (closing && !ended ? 1.6 : now.current.flows || closing ? 1 : 0.35);
    const play = (v: HTMLVideoElement) => {
      v.playbackRate = pace();
      v.play().then(() => follow(v), (e: DOMException) => e.name === 'NotSupportedError' && !over && stand());
    };
    const rate = setInterval(() => players.forEach((v) => v.playbackRate !== pace() && (v.playbackRate = pace())), 100);

    void start().catch(() => undefined);
    if (calm) stand();
    else if (!rest) play(on);
    const lost = (e: Event) => (e.preventDefault(), (parts = []));
    const back = () => void start().catch(() => undefined);
    el.addEventListener('webglcontextlost', lost);
    el.addEventListener('webglcontextrestored', back);
    return () => {
      over = true;
      clearInterval(every);
      clearInterval(rate);
      el.removeEventListener('webglcontextlost', lost);
      el.removeEventListener('webglcontextrestored', back);
      gl?.getExtension('WEBGL_lose_context')?.loseContext(); // a window may only have 16 of them
      for (const v of players) {
        v.pause();
        v.removeAttribute('src');
        v.load();
      }
    };
  }, []);

  return (
    <div className={`relative ${className}`} style={{ aspectRatio: look.aspect }}>
      <canvas ref={canvas} aria-hidden="true" className="block w-full h-full" />
      <span ref={percent} className={`wide font-semibold tabular-nums text-white ${label}`} />
    </div>
  );
};
