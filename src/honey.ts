// The one drop of honey that every state of Ivy's overlay is made of. It swells with the real voice, rolls while Ivy
// works, gathers into a badge, and slides between Original, Grammar and Formal (picked by Yash, 2026-12-24).
//
// Drawn in WebGL at the screen's own pixels. Kept cheap on purpose: one small canvas, 60 to 110 frames a second,
// and no frames at all once everything has come to rest or the overlay is hidden. Never fewer to save work: 30 looked
// "very very laggy", and every PC is to get 60, 45 at the very least (Yash, 2026-12-25). Four slow cores kept busy by
// the model hold the full rate.

export interface HoneyScene {
  /** Width and height of the black pill. Without `y` the honey keeps to its top 58 px, a line of text below it. */
  pill: [number, number];
  /** voice: a ribbon as thick as the microphone is loud. work: a drop rolling end to end. drop: one resting drop. */
  kind: 'voice' | 'work' | 'drop';
  /** Centre of the honey, in canvas pixels. */
  x: number;
  /** Half its length (voice, work) or half its width (drop). */
  half: number;
  /** Half the height of a drop. */
  high?: number;
  /** The drop simmers while the text is being rewritten. */
  busy?: boolean;
  /** Words printed on the pill: pale on the black, dark where the honey lies over them. */
  words?: { text: string; x: number }[];
  /** Largest corner radius of a drop. Left out: as round as it can be. */
  round?: number;
  /** The drop's near end stays put and only the far end moves, this briskly (spring stiffness): a bar, a slider. */
  rooted?: number;
  /** Centre height of the honey. Left out: the pill's top row. */
  y?: number;
  /** A small second drop: the tick that stays behind when the honey falls down to the slider. */
  tick?: { x: number; y: number; r: number };
  /** Radius of a bead at the far end of a rooted drop: a slider's handle. */
  bead?: number;
}

export interface HoneyOptions {
  /** Only honey, no black pill: for the controls in the main window. They all share one graphics context. */
  bare?: boolean;
  /** The drop moves up and down (the sidebar, a bar): x and half then count from the top. */
  down?: boolean;
  /** Everything this many times as large. */
  zoom?: number;
  /** After every picture: where the drop now begins and ends. `moved`: what lies on it may have another place or size. */
  onDraw?: (from: number, to: number, moved: boolean) => void;
}

const BUMPS = 18; // places along the voice ribbon
const TAIL = 5; // blobs that trail behind a moving drop
const BLOBS = 10; // the tail, then the droplets that splash off
const FONT = "600 14px Gabarito, 'Segoe UI', sans-serif";

const clamp = (x: number, a = 0, b = 1) => Math.min(b, Math.max(a, x));
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

class Spring {
  x: number;
  t: number;
  v = 0;
  constructor(x: number, public k: number, public c: number) {
    this.x = this.t = x;
  }
  step(dt: number) {
    const n = Math.ceil(dt / 0.006);
    const h = dt / n;
    for (let i = 0; i < n; i++) {
      this.v += (this.k * (this.t - this.x) - this.c * this.v) * h;
      this.x += this.v * h;
    }
    return this.x;
  }
  snap(x: number) {
    this.x = this.t = x;
    this.v = 0;
  }
  get still() {
    return Math.abs(this.v) < 0.4 && Math.abs(this.t - this.x) < 0.02;
  }
}

const VERTEX = 'attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}';
const FRAGMENT = `precision highp float;
uniform vec2 size;uniform float Z,T,boil,neck,fade,down,bare,R,ink;
uniform vec4 P,K,N,V,D,B[${BLOBS}];uniform float A[${BUMPS}];uniform vec2 L;uniform sampler2D words;
float smin(float a,float b,float k){float h=max(k-abs(a-b),0.)/k;return min(a,b)-h*h*k*.25;} // Inigo Quilez, MIT
float rbox(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
float ribbon(vec2 p){
  float x=p.x-V.x,w=V.w,s=V.z/${((BUMPS - 1) / 2).toFixed(1)};
  for(int i=0;i<${BUMPS};i++){float g=(x-(float(i)-${((BUMPS - 1) / 2).toFixed(1)})*s)/s;w+=A[i]*exp(-g*g);}
  float e=abs(x)/(V.z+7.);w*=sqrt(clamp(1.-e*e*e*e*e*e,0.,1.));
  float y=abs(p.y-V.y-A[8]*.12*sin(x*.06+T*5.));
  if(e>1.)return length(vec2(abs(x)-V.z-7.,y));
  if(y>w)return y-w;
  return -20.*(1.-sqrt(max(0.,1.-(w*w-y*y)/400.)));}
float map(vec2 p){if(down>.5)p=p.yx;
  float d=K.w>.5?rbox(p-K.xy,K.zw,min(R,min(K.z,K.w))):1e3;
  if(V.w>.3)d=smin(d,ribbon(p),14.);
  for(int i=0;i<${BLOBS};i++)if(B[i].z>.3)d=smin(d,length(p-B[i].xy)-B[i].z,12.);
  if(D.z>.3)d=smin(d,length(p-D.xy)-D.z,9.);
  if(neck>.35){vec2 a=p-N.xy,b=N.zw-N.xy;float h=clamp(dot(a,b)/max(dot(b,b),1e-3),0.,1.);d=smin(d,length(a-b*h)-neck*mix(1.,.45,sin(h*3.1416)),9.);}
  return d+boil*(1.5*sin(p.x*.105+T*9.)*cos(p.y*.12-T*7.)+1.1*sin(p.x*.17-T*13.+p.y*.16));}
float dome(float d){float t=clamp(-d/20.,0.,1.);return 20.*sqrt(t*(2.-t));}
float box(vec2 q,vec2 s,vec2 f){q=abs(q)-s;return smoothstep(f.x,-f.x,q.x)*smoothstep(f.y,-f.y,q.y);}
void main(){
  vec2 p=vec2(gl_FragCoord.x,size.y*Z-gl_FragCoord.y)/Z;
  vec2 k=down>.5?K.yx:K.xy;if(D.z>.3)k=mix(k,D.xy,smoothstep(-6.,6.,rbox(p-K.xy,K.zw,min(K.z,K.w))-length(p-D.xy)+D.z));
  float dp=bare>.5?1e3:rbox(p-P.xy,P.zw,min(P.w,39.)),ap=clamp(.5-dp*Z,0.,1.),d=map(p);
  if(ap<=0.&&d>2.){gl_FragColor=vec4(0.);return;}
  vec3 col=vec3(1.,.5,.1)*exp(-max(d-(p.y-P.y)*.07,0.)*.17)*.26;                     // light that falls through onto the black
  float word=texture2D(words,p/size).r*ink;col=mix(col,vec3(.70,.67,.64),word);
  col=mix(col,vec3(.40,.26,.085),clamp(.5+(dp+1.)*Z,0.,1.)*.85);                     // hairline round the pill
  col+=(fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.5453)-.5)/190.;   // grain finer than a colour step: no bands
  col=max(col,0.)*ap;float a=ap;
  if(d<2.){
    float e=.5;vec2 g=vec2(map(p+vec2(e,0.)),map(p+vec2(0.,e)))-d;float len=length(g)/e;
    float ah=clamp(.5-d/clamp(len,.7,2.5)*Z,0.,1.);
    if(ah>0.){
      float h=dome(d);vec2 gr=(vec2(dome(d+g.x),dome(d+g.y))-h)/e;
      vec3 n=normalize(vec3(-gr,1.));float th=h/20.,rim=1.-n.z,lx=(p.x-k.x)/max(60.,(down>.5?K.w:K.z)*.9);vec2 ld=normalize(L);
      vec3 c=mix(vec3(1.,.72,.26),vec3(.97,.54,.10),smoothstep(.1,1.,th));c*=mix(.84,1.10,smoothstep(-1.,1.,(p.y-k.y)/max(16.,.8*(down>.5?K.z:K.w))));
      c=mix(c,vec3(.42,.15,.0),pow(rim,2.4)*.9);
      c+=vec3(1.,.62,.16)*pow(max(dot(normalize(gr*-1.+1e-4),-ld),0.),2.)*smoothstep(.12,.6,rim)*.75; // light gathers on the far side
      c+=vec3(.05,.03,.0)*sin(p.x*.07+sin(p.y*.11+T*.5)*1.6+T*.4)*th*(1.-.75*smoothstep(24.,40.,min(K.z,K.w)));
      vec2 r=n.xy+vec2(lx*.42,0.),q=r-ld*vec2(.45,.66);
      c+=vec3(1.,.97,.90)*box(q-vec2(-.06,0.),vec2(.20,.07),vec2(.17,.05))*.95;      // a window reflected in it
      c+=vec3(1.,.95,.85)*box(q-vec2(.36,0.),vec2(.03,.06),vec2(.05,.05))*.75;
      c+=vec3(1.,.80,.48)*box(q-vec2(0.,.10),vec2(.5,.28),vec2(.4,.3))*.12;
      c+=vec3(.9,.9,1.)*pow(rim,5.)*.25;
      // The same letters as on the black, pixel for pixel: seen through a lens, the picked word looked like another size
      // (Yash, 2026-12-24).
      c=mix(c,vec3(.12,.045,.0),pow(word,.8)*.96);
      col=mix(col,c,ah);a=mix(a,1.,ah);
    }
  }
  gl_FragColor=vec4(col,a)*fade;}`;

type Uniform = 'bare' | 'R' | 'down' | 'size' | 'Z' | 'T' | 'boil' | 'neck' | 'fade' | 'ink' | 'P' | 'K' | 'N' | 'V' | 'D' | 'B' | 'A' | 'L' | 'words';

/** A graphics context that can draw honey. The overlay has its own. All the small honey in the main window shares one
 *  and copies its picture out: a page may hold only 16 of them, and each has to prepare the shader again. */
class Pot {
  gl: WebGLRenderingContext | null = null;
  at = {} as Record<Uniform, WebGLUniformLocation | null>;
  inkKey = '';
  users = new Set<Honey>();

  constructor(readonly canvas: HTMLCanvasElement) {
    canvas.addEventListener('webglcontextlost', (e) => {
      e.preventDefault(); // asks for it back: a graphics driver update takes every program's context away
      this.gl = null;
      this.users.forEach((u) => u.ready());
    });
    canvas.addEventListener('webglcontextrestored', () => {
      this.start();
      this.users.forEach((u) => u.ready());
    });
    // Moved to a screen with another scale: the resting pictures are drawn again, sharp.
    window.addEventListener('resize', () => this.users.forEach((u) => (u.measure(), u.wake())));
    document.fonts.addEventListener('loadingdone', () => this.users.forEach((u) => (u.measure(), u.wake())));
    this.start();
  }

  private start() {
    const gl = this.canvas.getContext('webgl', {
      alpha: true,
      premultipliedAlpha: true,
      antialias: false,
      depth: false,
      powerPreference: 'low-power',
      failIfMajorPerformanceCaveat: true, // drawn by the processor it would cost far more than it's worth
    });
    if (!gl) return;
    const compile = (type: number, source: string) => {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, source);
      gl.compileShader(s);
      return s;
    };
    const program = gl.createProgram()!;
    gl.attachShader(program, compile(gl.VERTEX_SHADER, VERTEX));
    gl.attachShader(program, compile(gl.FRAGMENT_SHADER, FRAGMENT));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      console.error('Honey:', gl.getProgramInfoLog(program));
      return;
    }
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const a = gl.getAttribLocation(program, 'a');
    gl.enableVertexAttribArray(a);
    gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const [k, v] of [
      [gl.TEXTURE_MIN_FILTER, gl.LINEAR],
      [gl.TEXTURE_MAG_FILTER, gl.LINEAR],
      [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
      [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
    ])
      gl.texParameteri(gl.TEXTURE_2D, k, v);
    for (const n of ['down', 'bare', 'R', 'size', 'Z', 'T', 'boil', 'neck', 'fade', 'ink', 'P', 'K', 'N', 'V', 'D', 'L', 'words'] as Uniform[]) this.at[n] = gl.getUniformLocation(program, n);
    this.at.B = gl.getUniformLocation(program, 'B[0]');
    this.at.A = gl.getUniformLocation(program, 'A[0]');
    this.gl = gl;
    this.inkKey = '';
  }
}

let small: Pot | null = null;

export class Honey {
  private ink = document.createElement('canvas');
  private s: HoneyScene | null = null;
  private frame = 0;
  private last = 0;
  private T = 0;
  private skip = 0;
  private pace: number[] = [];
  private every = 1;
  private readonly calm = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  private pw = new Spring(120, 210, 24);
  private ph = new Spring(54, 210, 24);
  private kx = new Spring(0, 150, 15.5);
  private kw = new Spring(0, 220, 20);
  private kh = new Spring(0, 220, 20);
  private ky = new Spring(43, 230, 21);
  private tx = new Spring(0, 260, 26);
  private ty = new Spring(0, 260, 26);
  private tr = new Spring(0, 260, 22);
  private strand = 0; // between the tick and the falling drop
  private moving = 0; // seconds: the honey goes from one row to the other, and everything that trails keeps up
  private vx = new Spring(0, 150, 20);
  private vl = new Spring(4, 150, 20);
  private vw = new Spring(-1, 170, 22);
  private show = new Spring(0, 1600, 80);
  private word = new Spring(0, 900, 60); // how much of the printed words shows
  private lx = new Spring(-0.35, 60, 14);
  private bumps = Array.from({ length: BUMPS }, () => new Spring(0, 420, 21));
  private blobs = Array.from({ length: BLOBS }, () => ({ x: new Spring(0, 120, 14), y: new Spring(0, 120, 14), r: new Spring(0, 200, 24) }));
  private boil = 0;
  private neck = 1;
  private held: number | null = null;
  private pointer: [number, number] | null = null;

  // The last second of the microphone, newest first, one level every 50 ms (lib.rs, ivy://mic-level).
  private heard: number[] = new Array(20).fill(0);
  private heardAt = 0;
  private loudest = 0.08;
  private lastPop = 0;

  // Asked for once per change, not per picture: every question makes the browser lay out the whole page.
  private W = 440;
  private H = 100;
  private moved = true;

  private pot: Pot;
  private out: CanvasRenderingContext2D | null = null;

  /** `onLook(false)`: no graphics card to draw with (or its driver just restarted); a plain shape is shown instead. */
  constructor(private canvas: HTMLCanvasElement, private onLook: (works: boolean) => void, private opt: HoneyOptions = {}) {
    if (opt.bare) {
      this.pot = small ??= new Pot(document.createElement('canvas'));
      this.out = canvas.getContext('2d');
    } else {
      this.pot = new Pot(canvas);
      // The words are printed once: again when their font has arrived.
      void document.fonts.load(FONT).then(() => {
        this.pot.inkKey = '';
        this.wake();
      });
    }
    this.pot.users.add(this);
    this.measure();
    this.ready();
  }

  /** The canvas may have another size now. */
  measure() {
    this.moved = true;
    this.W = (this.canvas.clientWidth || 440) / (this.opt.zoom ?? 1);
    this.H = (this.canvas.clientHeight || 100) / (this.opt.zoom ?? 1);
  }

  /** The graphics context is here, went away or came back. */
  ready() {
    this.draw(); // once now, unseen, so the first dictation doesn't wait for the graphics card to prepare it
    this.onLook(!!this.gl);
    this.wake();
  }

  private get gl() {
    return this.pot.gl;
  }

  /** What to show from now on; null lets the pill go. */
  scene(next: HoneyScene | null, still = false) {
    const now = this.s;
    this.s = next;
    if (!next) {
      this.show.t = 0;
      return this.wake();
    }
    this.measure();
    this.ky.t = next.y ?? 14 + Math.min(58, next.pill[1]) / 2;
    if (!now && this.show.x < 0.05) this.ky.snap(this.ky.t);
    const cy = this.cy();
    if (next.tick) {
      if (!now?.tick) {
        // The rolling drop leaves its tick behind and falls.
        this.tx.snap(now ? this.kx.x : next.tick.x);
        this.ty.snap(cy);
        this.tr.snap(now ? 7 : 0);
        this.strand = 1;
      }
      [this.tx.t, this.ty.t, this.tr.t] = [next.tick.x, next.tick.y, next.tick.r];
    } else {
      this.tr.snap(0);
    }
    if (!!next.tick !== !!now?.tick) this.moving = 0.4;
    // Falls like a drop, but is back up before the smaller pill closes above it.
    [this.ky.k, this.ky.c] = next.tick ? [230, 21] : [480, 42];
    if (this.calm) for (const o of [this.ky, this.tx, this.ty, this.tr]) o.snap(o.t);
    if (!now && !this.opt.bare && this.show.x < 0.05) {
      // Out of nothing: a short pill with a thread of honey that opens up.
      this.pw.snap(next.pill[0] * 0.6);
      this.ph.snap(next.pill[1]);
      this.kx.snap(this.W / 2);
      this.kw.snap(0);
      this.kh.snap(0);
      this.vx.snap(next.x);
      this.vl.snap(6);
      this.vw.snap(-1);
      this.word.snap(0);
      this.bumps.forEach((b) => b.snap(0));
      this.blobs.forEach((b) => (b.x.snap(this.kx.x), b.y.snap(cy), b.r.snap(0)));
      this.boil = 0;
      this.neck = 0;
    }
    this.show.t = 1;
    [this.pw.t, this.ph.t] = next.pill;
    if (next.kind === 'voice') {
      if (now?.kind !== 'voice') {
        this.heard.fill(0);
        this.vx.snap(next.x);
      }
      this.vx.t = next.x;
      this.vl.t = next.half;
      this.vw.t = 3.2;
      this.kw.t = this.kh.t = 0;
    } else {
      // The ribbon runs together into the drop.
      this.vl.t = 2;
      this.vw.t = -1;
      if (now?.kind === 'voice') {
        this.kx.snap(this.vx.x);
        this.blobs.slice(0, TAIL).forEach((b) => b.x.snap(this.vx.x));
      }
      this.vx.t = next.kind === 'work' ? this.vx.x : next.x;
      this.kw.t = next.kind === 'work' ? 10 : next.half;
      this.kh.t = next.kind === 'work' ? 10 : next.high ?? next.half;
    }
    if (!next.words) this.word.snap(0); // gone at once: fading, they would lie under what comes next
    // A control is simply there the first time; only what happens to it afterwards moves.
    if (this.opt.bare && (!now || still)) {
      this.kx.snap(next.x);
      for (const o of [this.show, this.kw, this.kh, this.vx, this.vl, this.vw]) o.snap(o.t);
      this.blobs.forEach((b) => (b.x.snap(next.x), b.y.snap(this.cy())));
      this.neck = 1;
      for (let i = 0; i < 90 && !this.resting(); i++) this.step(0.02, 0);
      this.draw();
    }
    this.wake();
  }

  /** Microphone peak, 0 to 1, every 50 ms. */
  level(peak: number) {
    if (this.s?.kind !== 'voice') return;
    // Measured against this microphone's own loudest, so a quiet one moves the honey as much. Room noise doesn't.
    this.loudest = Math.max(0.06, peak, this.loudest * 0.996);
    const v = peak < 0.012 ? 0 : clamp(peak / this.loudest) ** 0.7;
    const jump = v - this.heard[0];
    this.heard.unshift(v);
    this.heard.length = 20;
    this.heardAt = performance.now();
    // A loud syllable throws a droplet off the ribbon.
    if (!this.calm && jump > 0.3 && this.heardAt - this.lastPop > 220) {
      this.lastPop = this.heardAt;
      const b = this.blobs.slice(TAIL).find((o) => o.r.t === 0);
      if (b) {
        b.x.snap(this.vx.x + this.vl.x * (0.75 - Math.random() * 1.1));
        b.y.snap(this.cy());
        b.y.v = (Math.random() < 0.5 ? -1 : 1) * (230 + Math.random() * 60);
        b.r.snap(2);
        b.r.t = 3.4;
      }
    }
    this.wake();
  }

  /** The text is ready: droplets jump off the drop and fall back. */
  splash() {
    if (this.calm) return;
    const small = Math.min(this.kw.t, this.kh.t) / 20;
    this.blobs.slice(TAIL).forEach((b, i) => {
      b.x.v = (Math.random() - 0.5) * 900 * small;
      b.y.v = (i % 2 ? 1 : -1) * (470 + Math.random() * 230) * small;
    });
    this.wake();
  }

  /** The drop follows the pointer while held; null lets it go. */
  drag(x: number | null) {
    this.held = x;
    this.wake();
  }

  /** Where the honey begins and ends, everything that trails behind the drop included. */
  span(): [number, number] {
    const parts = [[this.kx.x, this.kw.x], ...this.blobs.map((b) => [b.x.x, b.r.x]), ...(this.vw.x > 0.3 ? [[this.vx.x, this.vl.x]] : [])].filter((p) => p[1] > 0.3);
    return [Math.min(...parts.map(([x, r]) => x - r)), Math.max(...parts.map(([x, r]) => x + r))];
  }

  /** How far right honey still covers the line with the tick. */
  cover() {
    return Math.max(this.tx.x + this.tr.x, Math.abs(this.ky.x - this.ty.x) < 24 ? this.kx.x + this.kw.x : 0);
  }

  /** A single drop next to a message (not the slider, not a control). */
  private get badge() {
    return this.s?.kind === 'drop' && !this.s.words && !this.opt.bare;
  }

  /** The reflection leans towards the pointer. */
  look(x: number, y: number) {
    this.pointer = [x, y];
    this.wake();
  }

  destroy() {
    cancelAnimationFrame(this.frame);
    this.s = null;
    this.pot.users.delete(this);
    if (this.opt.bare) return;
    this.gl?.getExtension('WEBGL_lose_context')?.loseContext();
    this.pot.gl = null;
  }

  private cy() {
    if (!this.opt.bare) return this.ky.x;
    return (this.opt.down ? this.W : this.H) / 2;
  }

  wake() {
    if (this.frame || !this.gl) return;
    this.last = 0;
    this.skip = 0;
    this.frame = requestAnimationFrame(this.tick);
  }

  private tick = (now: number) => {
    this.frame = 0;
    if (!this.gl) return;
    const gap = this.last ? now - this.last : 1000 / 60;
    // A fast screen (120, 144, 240 Hz) gets every 2nd or 4th frame: just as smooth to look at, half the work.
    if (this.last && ++this.skip < this.every) {
      this.frame = requestAnimationFrame(this.tick);
      return;
    }
    this.skip = 0;
    if (this.last) {
      this.pace.push(gap / this.every);
      if (this.pace.length >= 24) {
        const ms = this.pace.sort((a, b) => a - b)[12];
        this.every = Math.max(1, Math.floor(1000 / 60 / ms + 0.1)); // rounded down: 90 Hz stays 90, not 45
        this.pace = [];
      }
    }
    this.last = now;
    this.step(Math.min(0.05, gap / 1000), now);
    this.draw();
    if (!this.resting()) this.frame = requestAnimationFrame(this.tick);
  };

  private resting() {
    if (this.show.t === 0) return this.show.x === 0;
    if (!this.s || this.s.kind !== 'drop' || this.s.busy || this.held !== null) return false;
    const springs = [this.pw, this.ph, this.ky, this.tx, this.ty, this.tr, this.kx, this.kw, this.kh, this.lx, this.word, this.vw, ...this.blobs.flatMap((b) => [b.x, b.y, b.r])];
    return this.boil < 0.01 && springs.every((s) => s.still);
  }

  private step(dt: number, now: number) {
    this.T += dt;
    this.moving = Math.max(0, this.moving - dt);
    const s = this.s;
    const T = this.T;
    this.word.t = s?.words && Math.abs(this.pw.t - this.pw.x) < 20 && Math.abs(this.ky.t - this.ky.x) < 9 ? 1 : 0; // once the pill is wide enough for them and the honey is there
    if (s?.tick) {
      // It falls as a drop and spreads where it lands.
      const falling = Math.abs(this.ky.t - this.ky.x) > 13;
      this.kw.t = falling ? 15 : s.half;
      this.kh.t = falling ? 15 : s.high ?? s.half;
    }
    for (const o of [this.pw, this.ph, this.ky, this.tx, this.ty, this.tr, this.show, this.word]) o.step(dt);
    if (this.show.t === 0 && this.show.x < 0.02) this.show.snap(0); // the last picture is empty: a hidden window keeps it until it's shown again
    if (!s) return;
    const { kx, kw, kh } = this;
    const cy = this.cy();
    if (s.kind === 'work') {
      kx.k = 90;
      kx.c = 11;
      kx.t = s.x + s.half * (Math.sin(T * (this.calm ? 1.6 : 4.4)) > 0 ? 1 : -1);
    } else if (this.held !== null) {
      kx.k = 520;
      kx.c = 38;
      kx.t = this.held;
    } else {
      kx.k = this.calm ? 900 : this.badge ? 300 : 150;
      kx.c = this.calm ? 60 : s.words ? 15.5 : this.opt.bare ? 18 : 32; // the slider may overshoot, a badge would leave the pill
      if (s.rooted) {
        // Middle and length move as one, so the near end stands still.
        kx.k = kw.k = this.calm ? 900 : s.rooted;
        kx.c = kw.c = 1.5 * Math.sqrt(kx.k);
      }
      kx.t = s.x;
    }
    for (const o of [kx, kw, kh, this.vx, this.vl, this.vw]) o.step(dt);

    const voice = s.kind === 'voice';
    const late = (now - this.heardAt) / 50; // 0 to 1 between two levels
    this.bumps.forEach((b, i) => {
      // The newest sound enters on the right and flows left.
      const age = (BUMPS - 1 - i) * 0.9 + 1 - Math.min(1, late);
      const j = Math.floor(age);
      const v = voice ? mix(this.heard[j] ?? 0, this.heard[j + 1] ?? 0, age - j) : 0;
      const idle = voice ? 0.05 + 0.05 * Math.sin(T * 3 + i * 0.8) : 0;
      // Loudness comes from the microphone; the lumps in it are the honey's own, so it's never one smooth swell.
      const lump = this.calm ? 1 : 0.22 + 0.95 * clamp(Math.sin(T * 8.1 + i * 0.63) * 0.55 + Math.sin(T * 5.3 + 1 + i * 1.03) * 0.4 + Math.sin(T * 13.7 + i * 1.95) * 0.25 + 0.38);
      b.t = (idle + v * lump) * 9.5 * Math.sin((Math.PI * (i + 0.9)) / (BUMPS + 0.8)) ** 0.7;
      b.step(dt);
    });

    const size = s.rooted ? 0 : Math.min(1.4, kw.t / 20, kh.t / 20);
    this.blobs.forEach((b, i) => {
      if (i < TAIL) {
        b.y.k = this.moving ? 420 - i * 30 : 120;
        b.y.c = this.moving ? 38 : 14;
        b.x.k = this.held !== null ? 200 - i * 20 : this.moving ? 330 - i * 25 : this.badge ? 240 - i * 25 : 118 - i * 16;
        b.x.c = this.badge || this.moving ? 33 - i * 1.5 : 14.5 - i; // next to a message nothing swings past the drop, over the first letter
        b.x.t = kx.x;
        b.y.t = cy + Math.sin(i * 2.4) * 1.5 * size;
        b.r.t = voice ? 0 : (s.kind === 'work' ? 8.5 - i * 0.9 : (12.5 - i * 1.5) * size);
      } else {
        b.x.k = b.y.k = this.moving ? 330 : this.badge ? 240 : 95;
        b.x.c = b.y.c = this.badge || this.moving ? 32 : 9;
        b.y.t = cy;
        if (voice) {
          b.x.t = b.x.x;
          if (b.r.t > 0 && Math.abs(b.y.x - cy) < 2 && b.y.v * (b.y.x - cy) <= 0 && Math.abs(b.y.v) < 190) b.r.t = 0;
        } else {
          b.x.t = kx.x + (i - (TAIL + BLOBS - 1) / 2) * 7 * size;
          b.r.t = s.kind === 'work' ? 0 : 4.6 * size;
        }
      }
      b.x.step(dt);
      b.y.step(dt);
      b.r.step(dt);
    });
    this.boil += ((s.busy && !this.calm ? 1 : 0) - this.boil) * Math.min(1, dt * (s.busy ? 7 : 9));
    if (this.pointer) {
      const dx = this.pointer[0] - kx.x;
      const dy = Math.min(-20, this.pointer[1] - cy - 60);
      this.lx.t = clamp(dx / Math.hypot(dx, dy), -0.7, 0.7);
    }
    this.lx.step(dt);
  }

  /** The words, once per screen scale: white glyphs the shader colours itself. */
  private print(gl: WebGLRenderingContext, z: number, cy: number) {
    const words = this.s?.words;
    const { pot } = this;
    const key = `${this.canvas.width}x${this.canvas.height}@${z}|${words?.map((w) => w.text + w.x).join()}|${Math.round(cy * z)}`;
    if (key === pot.inkKey || (pot.inkKey && !words)) return;
    pot.inkKey = key;
    this.ink.width = this.canvas.width;
    this.ink.height = this.canvas.height;
    const g = this.ink.getContext('2d')!;
    g.fillStyle = '#000';
    g.fillRect(0, 0, this.ink.width, this.ink.height);
    g.setTransform(z, 0, 0, z, 0, 0);
    g.font = FONT;
    g.textAlign = 'left';
    g.textBaseline = 'alphabetic';
    g.fillStyle = '#fff';
    // Whole pixels, so stems stay sharp.
    for (const w of words ?? []) g.fillText(w.text, Math.round((w.x - g.measureText(w.text).width / 2) * z) / z, Math.round((cy + 5) * z) / z);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.LUMINANCE, gl.LUMINANCE, gl.UNSIGNED_BYTE, this.ink);
  }

  private draw() {
    const gl = this.gl;
    if (!gl) return;
    const { canvas, kx, kw, kh, opt, s, W, H } = this;
    const { at } = this.pot;
    const z = (window.devicePixelRatio || 1) * (opt.zoom ?? 1);
    if (canvas.width !== Math.round(W * z) || canvas.height !== Math.round(H * z)) {
      canvas.width = Math.round(W * z);
      canvas.height = Math.round(H * z);
    }
    const cy = this.cy();
    this.print(gl, z, this.ky.t);
    const speed = clamp(Math.abs(kx.v) / 1300);
    // The pill closes behind the honey, never over it.
    const [left, right] = this.badge ? this.span() : [W / 2, W / 2];
    const pill = Math.max(this.pw.x / 2, W / 2 - left + 9, right - W / 2 + 9);
    const flow = s?.rooted ? 0 : speed;
    const w = Math.max(0, kw.x + Math.min(kw.x, 60) * flow * 0.34);
    const h = Math.max(0, kh.x - Math.min(kh.x, 24) * flow * 0.26);
    const fall = s?.tick ? clamp(Math.abs(this.ky.v) / 700) : 0; // stretched while it falls
    const voice = s?.kind === 'voice';
    // Inside the drop a blob adds nothing, so the resting shape stays clean.
    const blobs = this.blobs.flatMap((b, i) => {
      const out = voice
        ? 1
        : i < TAIL
        ? clamp((Math.abs(b.x.x - kx.x) - w * 0.3) / 34)
        : clamp(Math.max(Math.abs(b.x.x - kx.x) - w + 4, Math.abs(b.y.x - cy) - h * 0.3) / 12);
      return [b.x.x, b.y.x, Math.max(0, b.r.x) * out, 0];
    });
    if (s?.bead) blobs.splice(-4, 4, kx.x + w, cy, s.bead, 0);
    const end = this.blobs[TAIL - 1];
    const side = Math.sign(end.x.x - kx.x) || 1;
    const gap = Math.max(0, Math.abs(end.x.x - kx.x) - w);
    if (gap > 104) this.neck = 0; // the strand snaps, and heals once the drop is whole
    if (gap < 12) this.neck = 1;
    const thick = voice || s?.rooted ? 0 : this.neck * Math.max(0, Math.min(1.4, kw.t / 20, kh.t / 20) * 8.5 * (1 - gap / 108));

    const far = Math.hypot(Math.max(0, Math.abs(kx.x - this.tx.x) - w), cy - this.ty.x);
    if (far > 40) this.strand = 0;

    const from = this.pot.canvas;
    if (this.out) {
      if (from.width < canvas.width) from.width = canvas.width;
      if (from.height < canvas.height) from.height = canvas.height;
    }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.uniform2f(at.size, canvas.width / z, canvas.height / z);
    gl.uniform1f(at.down, opt.down ? 1 : 0);
    gl.uniform1f(at.bare, opt.bare ? 1 : 0);
    gl.uniform1f(at.R, s?.round ?? 1e3);
    gl.uniform1f(at.Z, z);
    gl.uniform1f(at.T, this.T % 1000);
    gl.uniform1f(at.boil, this.boil);
    gl.uniform1f(at.neck, s?.tick ? this.strand * Math.max(0, 7.5 * (1 - far / 46)) : thick);
    gl.uniform1f(at.fade, clamp(this.show.x));
    gl.uniform1f(at.ink, clamp(this.word.x));
    gl.uniform4f(at.P, W / 2, 14 + this.ph.x / 2, pill, this.ph.x / 2);
    gl.uniform4f(at.K, kx.x, cy, w * (1 - fall * 0.22), h * (1 + fall * 0.4));
    gl.uniform4f(at.D, this.tx.x, this.ty.x, Math.max(0, this.tr.x), 0);
    if (s?.tick) gl.uniform4f(at.N, clamp(this.tx.x, kx.x - w + 6, kx.x + w - 6), cy, this.tx.x, this.ty.x);
    else gl.uniform4f(at.N, kx.x + side * Math.max(0, w - (opt.bare ? 20 : 10)), cy, end.x.x, end.y.x);
    gl.uniform4f(at.V, this.vx.x, cy, Math.max(1, this.vl.x), Math.max(0, this.vw.x));
    gl.uniform2f(at.L, this.lx.x, -Math.sqrt(1 - this.lx.x * this.lx.x));
    gl.uniform4fv(at.B, blobs);
    gl.uniform1fv(at.A, this.bumps.map((b) => Math.max(0, b.x)));
    gl.uniform1i(at.words, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    opt.onDraw?.(kx.x - w, kx.x + w, this.moved);
    this.moved = false;
    if (this.out) {
      this.out.clearRect(0, 0, canvas.width, canvas.height);
      this.out.drawImage(from, 0, from.height - canvas.height, canvas.width, canvas.height, 0, 0, canvas.width, canvas.height);
    }
  }
}
