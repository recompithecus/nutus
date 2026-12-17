// PROTOTYPE — one clock for the page, tweens and springs as functions of it.
// window.seek(ms) holds the clock at ms and draws that frame; window.play()
// lets it run again. Data ticks read the same clock, so a held frame is the
// same every run.

// denial-look motion::* and springs::* (lib.rs, spring.rs), durationScale 1.0.
export const M = {
  LAUNCH_DELAY: 120, LAUNCH_STEP: 45, LAUNCH: 380, LAUNCH_RISE: 18,
  OUT: 160, IN: 240, IN_STEP: 18, IN_RISE: 17, SLIDE: 300,
  GROUP_OUT: 100, GROUP_IN_DELAY: 140, GROUP_IN: 140,
  LIFT: 120, DIM: 160, DIM_ALPHA: 0.28, CHIP_FADE: 160, NOTICE: 1800,
  APPEAR: 240, VANISH: 150, VANISH_STEP: 14, SHAKE: 480, SHAKE_BY: 10,
  PULSE_FLOOR: 0.62, PULSE_RATE: 1.7, TRAVEL: 32,
};
export const SPRINGS = {
  GENTLE: [360, 36], SNAPPY: [520, 44], SETTLE: [380, 39], BOUNCY: [460, 34],
};

// docs/LIQUID_MOTION.md, Tuning: stiffness k and damping ratio ζ, as [k, c].
const ratio = (k, z) => [k, 2 * z * Math.sqrt(k)];
export const LIQUID = {
  LEVEL: ratio(300, 0.8), // the pour: a fill goes from the old value to the new one
  RUBBER_REACH: 28, RUBBER_GIVE: 60, // past an end: 28 × (1 − 1 / (1 + |p| / 60))
};
export const rubber = (p) => LIQUID.RUBBER_REACH * (1 - 1 / (1 + Math.abs(p) / LIQUID.RUBBER_GIVE));

const bez = (x1, y1, x2, y2) => (x) => {
  if (x <= 0) return 0;
  if (x >= 1) return 1;
  let t = x;
  for (let i = 0; i < 8; i++) {
    const cx = 3 * x1 * t * (1 - t) ** 2 + 3 * x2 * t * t * (1 - t) + t ** 3 - x;
    const d = 3 * x1 * (1 - t) ** 2 + 6 * (x2 - x1) * t * (1 - t) + 3 * (1 - x2) * t * t;
    if (Math.abs(cx) < 1e-5 || d === 0) break;
    t -= cx / d;
  }
  t = Math.min(1, Math.max(0, t));
  return 3 * y1 * t * (1 - t) ** 2 + 3 * y2 * t * t * (1 - t) + t ** 3;
};
export const EASE = {
  decelerate: bez(0.2, 0.8, 0.2, 1),
  easeIn: bez(0.42, 0, 1, 1),
  outCubic: (x) => 1 - (1 - Math.min(1, Math.max(0, x))) ** 3,
  outBack: (x) => { const c = 1.70158, p = Math.min(1, Math.max(0, x)) - 1; return 1 + (c + 1) * p ** 3 + c * p * p; },
  linear: (x) => Math.min(1, Math.max(0, x)),
};

// A damped spring from `from` to `to`, mass 1, started with velocity v0
// (units per second). Returns [value, done] at elapsed seconds s.
export function springAt([k, c], from, to, v0, s) {
  const w = Math.sqrt(k), z = c / (2 * w), x0 = from - to;
  let x;
  if (z >= 1 - 1e-3) {
    x = (x0 + (v0 + w * x0) * s) * Math.exp(-w * s);
  } else {
    const wd = w * Math.sqrt(1 - z * z);
    x = Math.exp(-z * w * s) * (x0 * Math.cos(wd * s) + ((v0 + z * w * x0) / wd) * Math.sin(wd * s));
  }
  const done = s > 0.05 && Math.abs(x) < Math.max(0.002 * Math.abs(x0), 0.05) && Math.exp(-z * w * s) < 0.02;
  return [to + x, done];
}

const params = new URLSearchParams(location.search);
const reducedQ = matchMedia('(prefers-reduced-motion: reduce)');
export const reduced = () => params.get('motion') === '0' || reducedQ.matches;

let t0 = performance.now();
let held = params.has('seek') ? +params.get('seek') : null;
export const now = () => (held ?? performance.now() - t0);
export const isHeld = () => held !== null;

const live = new Set();
const frameHooks = new Set();
export const onFrame = (fn) => { frameHooks.add(fn); return () => frameHooks.delete(fn); };

// A tween or a spring. `apply(v)` draws value v; `done()` runs once at the end.
// Reduced motion: it ends on its first frame.
export function animate(o) {
  const a = { delay: 0, ease: EASE.outCubic, v0: 0, ...o, start: (o.at ?? now()) + (o.delay ?? 0) };
  if (o.key) for (const b of live) if (b.key === o.key) live.delete(b);
  live.add(a);
  step(a, now());
  return a;
}
export const cancel = (key) => { for (const b of live) if (b.key === key) live.delete(b); };
export const running = (key) => [...live].some((b) => b.key === key);

function step(a, t) {
  const s = t - a.start;
  if (reduced() || (s >= 0 && !a.spring && s >= a.dur)) {
    a.apply(a.to);
    finish(a);
    return;
  }
  if (s < 0) { a.apply(a.from); return; }
  if (a.spring) {
    const [v, done] = springAt(a.spring, a.from, a.to, a.v0, s / 1000);
    a.apply(done ? a.to : v);
    if (done) finish(a);
  } else {
    a.apply(a.from + (a.to - a.from) * a.ease(s / a.dur));
  }
}
function finish(a) {
  live.delete(a);
  a.done?.();
}

function frame() {
  const t = now();
  for (const a of [...live]) step(a, t);
  for (const fn of frameHooks) fn(t);
}
// A page loaded held (`?seek=`) still draws that one frame.
let drawn = false;
function loop() {
  if (held === null || !drawn) frame();
  drawn = true;
  requestAnimationFrame(loop);
}
requestAnimationFrame(loop);

window.seek = (ms) => { held = ms; frame(); };
window.play = () => { t0 = performance.now() - (held ?? 0); held = null; };

// The Closing… dot: motion::pulse, a loop of 1/1.7 s per half-turn.
export function pulse(t) {
  if (reduced()) return 1;
  const ph = (t / 1000) * M.PULSE_RATE * Math.PI;
  return M.PULSE_FLOOR + (1 - M.PULSE_FLOOR) * (0.5 + 0.5 * Math.cos(ph));
}
// motion::shake: ±10, three swings over 480 ms, dying out.
export function shake(el, key = 'shake') {
  animate({ key: 'shake-' + key, from: 0, to: 1, dur: M.SHAKE, ease: EASE.linear,
    apply: (p) => { el.style.translate = p >= 1 ? '' : `${Math.sin(p * Math.PI * 6) * M.SHAKE_BY * (1 - p)}px 0`; } });
}
