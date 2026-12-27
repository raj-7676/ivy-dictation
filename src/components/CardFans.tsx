import React, { useEffect, useRef } from 'react';
import pictures from '../assets/machines/fans.webp';

// The fans of the graphics card: they turn while the gold has the card, and run out slowly when it leaves (Yash, 2026-12-26).
// All in the setup; in Settings for some seconds after a click, counted on while another page is open.
// Not 3D: scripts/machines rendered 32 pictures of the way from one blade to the next, after which a fan looks the same again.
// They are laid over the picture or the film of the machines, with the blur that anything fast has.

const STEPS = 32;
const BLADE = (2 * Math.PI) / 11;
/** Radians a second in full motion, and the film second at which the end's last picture stands: SPEED and END in magnet.py. */
const FULL = (7 - BLADE) / 0.8;
export const STANDS = 3.5;
/** So long after a click the gold has the card, and no more of it lies over the fans. */
const REACH = 1400;
const CALM = window.matchMedia('(prefers-reduced-motion: reduce)');

/** One pair of fans for the whole app. Times are those of performance.now(). */
const fans = { angle: 0, speed: 0, at: 0, held: false, from: 0, until: 0 };
/** Where the machines are shown, the newest last, and the film that may play there. */
const places: { el: HTMLElement; film: React.RefObject<HTMLVideoElement | null> }[] = [];
const wanted = (t: number) => fans.held && t >= fans.from && t < fans.until;

/** Everything that happened since the last look, also while no page showed them. */
const move = (to: number) => {
  fans.at = Math.max(fans.at, to - 30_000);
  while (fans.at < to) {
    const dt = Math.min(20, to - fans.at) / 1000;
    if (wanted(fans.at)) fans.speed += (FULL - fans.speed) * (1 - Math.exp(-dt / 0.5));
    else fans.speed = Math.max(0, fans.speed - (0.75 * fans.speed + 0.5) * dt);
    fans.angle = (fans.angle + fans.speed * dt) % BLADE;
    fans.at = Math.min(to, fans.at + 20);
  }
};

/** After a click in Settings they turn for so long, if the gold has the card. */
export const turnFans = (ms: number) => {
  fans.until = Math.max(fans.until, performance.now() + ms);
  wakeFans();
};

/** The film of the setup's end gives way, at this second of it: they turn on from where they are in there. */
export const fansFromFilm = (second: number) => {
  if (!fans.held) return;
  Object.assign(fans, { angle: (((second - STANDS) * FULL) % BLADE + BLADE) % BLADE, speed: FULL, at: performance.now(), from: 0 });
};

const SHAPE = 'attribute vec2 p; varying vec2 at; void main() { at = vec2(p.x, -p.y) * .5 + .5; gl_Position = vec4(p, 0., 1.); }';
const PAINT = `precision highp float;
varying vec2 at;
uniform sampler2D film, fans;
uniform vec2 turn;
uniform float gold, playing;
// The fans' part of the picture, 1440 x 640. The film, 1080 x 480, has a strip below its picture that says where arms lie over
// the fans: what belongs to the 336 x 144 at 648, 136.
const vec4 PART = vec4(864., 184., 448., 184.) / vec4(1440., 640., 1440., 640.);
const float HIGH = 480. / 624.;
vec4 picture(float i, vec2 q) {
  i = mod(i, ${STEPS}.);
  vec2 cell = vec2(mod(i, 4.), floor(i / 4.));
  vec4 bare = texture2D(fans, (cell + vec2(0., 8.) + q) / vec2(4., 16.)), over = texture2D(fans, (cell + q) / vec2(4., 16.));
  return mix(bare, over, gold);
}
void main() {
  float side = clamp(min(at.x, 1. - at.x) / .03, 0., 1.) * playing;
  vec4 color = vec4(texture2D(film, vec2(at.x, min(at.y * HIGH, 479.5 / 624.))).rgb * side, side);
  vec2 q = (at - PART.xy) / PART.zw;
  if (q == clamp(q, .005, .995)) {
    vec3 sum = vec3(0.);
    float solid = 0.;
    for (float k = .5; k < 6.; k++) {
      float i = mix(turn.x, turn.y, k / 6.);
      vec4 c = mix(picture(floor(i), q), picture(floor(i) + 1., q), fract(i));
      sum += pow(c.rgb, vec3(2.2));
      solid = c.a;
    }
    float arms = smoothstep(.03, .97, texture2D(film, vec2(at.x * 1080. - 648., 480. + at.y * 480. - 136.) / vec2(1080., 624.)).g) * playing;
    color = mix(color, vec4(pow(sum / 6., vec3(1. / 2.2)), 1.), solid * (1. - arms));
  }
  gl_FragColor = color;
}`;

/** One canvas too, which goes to the newest place. Making it stops the window for 10 ms, and it is kept, so the setup has that
 *  behind it (Rehearsal in FirstRunView.tsx) when its film hands over to the choices. */
const canvas = Object.assign(document.createElement('canvas'), { className: 'block w-full h-full' });
let gl: WebGL2RenderingContext | null = null;
let set: Record<'turn' | 'gold' | 'playing', WebGLUniformLocation | null> | null = null;
let next = 0;
let gold = 0;
let last = 0;

const prepare = async () => {
  // Unpacked beside the window's own work. From an <img> it is unpacked in the window's: 95 ms of standstill.
  const sheet = await createImageBitmap(await (await fetch(pictures)).blob(), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
  if (!gl || gl.isContextLost()) return;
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
  for (const [i, name] of ['fans', 'film'].entries()) {
    gl.activeTexture(gl.TEXTURE0 + i);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.uniform1i(gl.getUniformLocation(program, name), i);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, i ? new ImageData(1, 1) : sheet);
  }
  sheet.close();
  const at = (name: string) => gl!.getUniformLocation(program, name);
  set = { turn: at('turn'), gold: at('gold'), playing: at('playing') };
  wakeFans();
};

const paint = (t: number) => {
  next = 0;
  const place = places.at(-1);
  if (!place || !gl || !set) return;
  const v = place.film.current;
  const plays = !!v && !v.paused && !v.ended && v.readyState > 1;
  if (!CALM.matches) move(t);
  const dt = Math.min(40, t - last);
  last = t;
  // The light that the gold throws into the fans comes and goes with it.
  const lit = fans.held && t >= fans.from - REACH / 2 ? 1 : 0;
  gold += Math.sign(lit - gold) * Math.min(Math.abs(lit - gold), dt / 700);
  if (plays) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, v);
  const [w, h] = [canvas.clientWidth, canvas.clientHeight].map((x) => Math.round(x * devicePixelRatio));
  if (w && (canvas.width !== w || canvas.height !== h)) Object.assign(canvas, { width: w, height: h });
  gl.viewport(0, 0, canvas.width, canvas.height);
  const to = (fans.angle / BLADE) * STEPS + STEPS;
  gl.uniform2f(set.turn, to - ((fans.speed * dt * 0.6) / 1000 / BLADE) * STEPS, to);
  gl.uniform1f(set.gold, gold);
  gl.uniform1f(set.playing, plays ? 1 : 0);
  gl.drawArrays(gl.TRIANGLES, 0, 3);
  const rests = !plays && gold === lit && !fans.speed && !(fans.held && t < fans.until);
  if (!rests && !(CALM.matches && !plays && gold === lit)) wakeFans();
};
/** Something changed: a click, a film that begins, the size. They rest by themselves when nothing moves any more. */
export const wakeFans = () => void (next ||= requestAnimationFrame(paint));

/** Lies over the machines. `held`: the gold is on the card, or on its way. `always`: they turn as long as it is there.
 *  `film`: the film that shows the gold jump, if one plays. It is painted here too: only then do arms and fans fit together. */
export const CardFans: React.FC<{ held: boolean; always?: boolean; film: React.RefObject<HTMLVideoElement | null>; className?: string }> = ({ held, always, film, className }) => {
  const here = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const now = performance.now();
    move(now);
    if (held && !fans.held) fans.from = places.length ? now + REACH : now; // it jumps over, or it is there already
    fans.held = held;
    if (!places.length) gold = held ? 1 : 0;
    wakeFans();
  }, [held]);
  useEffect(() => {
    if (!always) return;
    fans.until = Infinity;
    wakeFans();
    return () => void (fans.until = performance.now());
  }, [always]);

  useEffect(() => {
    if (!gl) {
      gl = canvas.getContext('webgl2', { antialias: false });
      const begin = () => void prepare().catch(() => undefined); // without it the pictures and films show the fans at rest
      canvas.addEventListener('webglcontextlost', (e) => (e.preventDefault(), (set = null)));
      canvas.addEventListener('webglcontextrestored', begin);
      new ResizeObserver(wakeFans).observe(canvas);
      begin();
    }
    const place = { el: here.current!, film };
    places.push(place);
    place.el.append(canvas);
    wakeFans();
    return () => {
      places.splice(places.indexOf(place), 1);
      canvas.remove();
      places.at(-1)?.el.append(canvas);
    };
  }, []);

  return <div ref={here} aria-hidden="true" className={`${className} pointer-events-none`} />;
};
