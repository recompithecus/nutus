// PROTOTYPE — app rows, Denial facts, and seeded live samples.
// sample(n) is a pure function of the tick number n (and of what the user
// closed), so window.seek(ms) shows the same numbers every run.
import { buildProcesses } from './procs.js?v=r6a';

export const CORES = 8;
export const MEM_TOTAL = 23.76; // GB, decimal: 23,201,964 kB
export const SWAP_TOTAL = 11.88;
export const PROCS = buildProcesses();
export const BY_PID = new Map(PROCS.map((p) => [p.pid, p]));

// One row per app (brief §2). close: how Close works for it.
//   app: polite then force · session: Korri ends the game session · service: Stop service
//   none: Denial, not offered · kernel: nothing
// polite/force: what the mock makes the processes do.
export const GROUPS = [
  { id: 'hades', name: 'Hades', kind: 'Korri game', section: 'open', icon: null, tile: 'H', badge: 'gamepad', facts: ['cpuFloor'], gpu: 61, close: 'session', reveal: true, owner: 'korri', unit: 'korri-game-5631ec71191428399abcf4f75e27ae80.service' },
  { id: 'forgerie', name: 'Forgerie', kind: 'Chromium web app', section: 'open', icon: 'globe', tile: 'F', gpu: 4, close: 'app', owner: 'simon', note: 'Chromium' },
  { id: 'teams', name: 'Teams', kind: 'Android app', section: 'open', icon: 'message', tile: 'T', badge: 'android', facts: ['screenOn'], gpu: 0.6, close: 'app', owner: '10119' },
  { id: 'telegram', name: 'Telegram', kind: 'Android app', section: 'open', icon: 'send', tile: 'T', badge: 'android', facts: ['paused'], pausedMin: 41, close: 'app', polite: 'ignore', owner: '10117' },
  { id: 'signal', name: 'Signal', kind: 'Android app', section: 'open', icon: 'message', tile: 'S', badge: 'android', facts: ['paused'], pausedMin: 12, close: 'app', owner: '10110' },
  { id: 'maps', name: 'Maps', kind: 'Android app', section: 'open', icon: 'location', tile: 'M', badge: 'android', facts: ['paused'], pausedMin: 64, close: 'app', owner: '10108' },
  { id: 'ballxpit', name: 'Ball x Pit', kind: 'Android game', section: 'open', icon: null, tile: 'B', badge: 'android', facts: ['paused'], pausedMin: 3, close: 'app', polite: 'ignore', force: 'stuck', owner: '10111' },
  { id: 'androidsys', name: 'Android system', kind: 'Android', section: 'android', icon: 'android', tile: 'A', gpu: 1.2, close: 'service', reveal: true, owner: 'root', unit: 'droidloom.service' },
  { id: 'outlook', name: 'Outlook', kind: 'Android app', section: 'android', icon: 'mail', tile: 'O', badge: 'android', close: 'app', owner: '10118' },
  { id: 'play', name: 'Play Store', kind: 'Android app', section: 'android', icon: 'store', tile: 'P', badge: 'android', close: 'app', owner: '10057' },
  { id: 'settings', name: 'Settings', kind: 'Android app', section: 'android', icon: 'settings', tile: 'S', badge: 'android', close: 'app', owner: 'simon' },
  { id: 'droidhome', name: 'Droidloom home', kind: 'Android app', section: 'android', icon: 'apps', tile: 'D', badge: 'android', close: 'app', owner: '10106' },
  { id: 'droidime', name: 'Droidloom keyboard', kind: 'Android app', section: 'android', icon: 'keyboard', tile: 'D', badge: 'android', close: 'app', owner: '10105' },
  { id: 'korri', name: 'Korri', kind: 'Korri services', section: 'background', icon: 'gamepad', tile: 'K', close: 'service', reveal: true, owner: 'korrid', unit: 'korrid.service' },
  { id: 'syncthing', name: 'Syncthing', kind: 'Your service', section: 'background', icon: 'sync', tile: 'S', close: 'service', owner: 'simon', unit: 'syncthing.service' },
  { id: 'forgeriesvc', name: 'Forgerie service', kind: 'Your service', section: 'background', icon: 'code', tile: 'F', close: 'service', owner: 'simon', unit: 'forgerie.service' },
  { id: 'audio', name: 'Sound (PipeWire)', kind: 'Your service', section: 'background', icon: 'speaker', tile: 'P', gpu: 0, close: 'service', owner: 'simon', unit: 'pipewire.service' },
  { id: 'droidloomdisplay', name: 'Droidloom display', kind: 'Your service', section: 'background', icon: 'layout', tile: 'D', close: 'service', owner: 'simon', unit: 'droidloom-wayland.service' },
  { id: 'portals', name: 'Desktop portals', kind: 'Your service', section: 'background', icon: 'layout', tile: 'X', close: 'service', owner: 'simon', unit: 'xdg-desktop-portal.service' },
  { id: 'session', name: 'Your session', kind: 'Your services', section: 'background', icon: 'person', tile: 'S', close: 'service', reveal: true, owner: 'simon', unit: 'user@1000.service' },
  { id: 'denial', name: 'Denial', kind: 'Your desktop', section: 'system', icon: 'device', tile: 'D', gpu: 9, close: 'none', reveal: true, facts: ['delaysSleepDenial'], owner: 'simon', unit: 'deniald.service' },
  { id: 'tailscale', name: 'Tailscale', kind: 'System service', section: 'system', icon: 'network', tile: 'T', close: 'service', restarts: true, reveal: true, owner: 'root', unit: 'tailscaled.service' },
  { id: 'nm', name: 'NetworkManager', kind: 'System service', section: 'system', icon: 'network', tile: 'N', facts: ['delaysSleep'], close: 'service', reveal: true, owner: 'root', unit: 'NetworkManager.service' },
  { id: 'sensors', name: 'Sensors (steinerd)', kind: 'System service', section: 'system', icon: 'graph', tile: 'S', close: 'service', reveal: true, owner: 'root', unit: 'steinerd.service' },
  { id: 'nx809j', name: 'Phone hardware (nx809j)', kind: 'System services', section: 'system', icon: 'device', tile: 'N', close: 'service', reveal: true, owner: 'root', unit: 'nx809j-*.service' },
  { id: 'journal', name: 'Journal', kind: 'System service', section: 'system', icon: 'storage', tile: 'J', close: 'service', reveal: true, owner: 'root', unit: 'systemd-journald.service' },
  { id: 'nix', name: 'Nix daemon', kind: 'System service', section: 'system', icon: 'storage', tile: 'N', close: 'service', reveal: true, owner: 'root', unit: 'nix-daemon.service' },
  { id: 'inputplumber', name: 'InputPlumber', kind: 'System service', section: 'system', icon: 'gamepad', tile: 'I', close: 'service', reveal: true, owner: 'root', unit: 'inputplumber.service' },
  { id: 'modem', name: 'ModemManager', kind: 'System service', section: 'system', icon: 'phone', tile: 'M', facts: ['delaysSleep'], close: 'service', reveal: true, owner: 'root', unit: 'ModemManager.service' },
  { id: 'geoclue', name: 'Location (geoclue)', kind: 'System service', section: 'system', icon: 'location', tile: 'G', close: 'service', reveal: true, owner: 'geoclue', unit: 'geoclue.service' },
  { id: 'beszel', name: 'Beszel agent', kind: 'System service', section: 'system', icon: 'graph', tile: 'B', close: 'service', reveal: true, owner: 'beszel', unit: 'beszel-agent.service' },
  { id: 'timezone', name: 'Automatic time zone', kind: 'System service', section: 'system', icon: 'recent', tile: 'T', close: 'service', reveal: true, owner: 'automatic-timezoned', unit: 'automatic-timezoned.service' },
  { id: 'system', name: 'systemd and system daemons', kind: 'System services', section: 'system', icon: 'settings', tile: 'S', close: 'none', reveal: true, owner: 'root' },
  { id: 'kernel', name: 'Kernel threads', kind: 'Kernel', section: 'system', icon: 'computer', tile: 'K', close: 'kernel', reveal: true, owner: 'root' },
];
export const BY_ID = new Map(GROUPS.map((g) => [g.id, g]));
for (const g of GROUPS) g.pids = PROCS.filter((p) => p.group === g.id).map((p) => p.pid);
// An Android app's package: the key its tile colour comes from, as Packages keys it.
for (const g of GROUPS) if (g.kind.startsWith('Android ')) g.pkg = BY_PID.get(g.pids[0])?.pkg;
for (const p of PROCS) if (!BY_ID.has(p.group)) { p.group = 'system'; BY_ID.get('system').pids.push(p.pid); }

export const SECTIONS = [
  { id: 'open', name: 'Open apps' }, { id: 'android', name: 'Android' },
  { id: 'background', name: 'Background' }, { id: 'system', name: 'System' },
];

// Denial facts (brief §2), in row order: screen on, CPU floor, paused.
export const FACT_ORDER = ['screenOn', 'cpuFloor', 'paused'];
export const FACT_TEXT = {
  screenOn: 'Keeps the screen on while a call is open.',
  cpuFloor: 'Denial keeps its frame threads at least 75% of a big core while it has focus.',
  delaysSleep: 'Delays sleep: turns off networks first.',
  delaysSleepDenial: 'Delays sleep: secures the session first. Handles the power key.',
};

// ---- seeded noise ----------------------------------------------------
export function hash(a, b) {
  let x = (Math.imul(a | 0, 374761393) + Math.imul(b | 0, 668265263)) | 0;
  x = Math.imul(x ^ (x >>> 13), 1274126177);
  return ((x ^ (x >>> 16)) >>> 0) / 4294967296;
}
function smooth(seed, t, period) {
  const i = Math.floor(t / period), f = t / period - i, s = f * f * (3 - 2 * f);
  const a = hash(seed, i), b = hash(seed, i + 1);
  return a + (b - a) * s;
}

// How much each process wobbles around its base.
const AMP = { 907422: 0.55, 21283: 0.6, 903941: 0.14, 1980: 0.5, 1445: 0.9, 826625: 0.3 };
const BASE_CPU = { 826625: 31, 825937: 0.4, 826472: 3.1, 21299: 0.3, 907379: 3.2 };

export function procCpu(p, n) {
  const base = BASE_CPU[p.pid] ?? p.cpu;
  if (base === 0) return hash(p.pid, n) < 0.01 ? 0.05 : 0; // a rare blip
  const amp = AMP[p.pid] ?? 0.35;
  const v = base * (1 + amp * (2 * smooth(p.pid, n, 5) - 1) + 0.12 * (2 * hash(p.pid, n) - 1));
  return Math.max(0, v);
}
const PSS = (p) => (p.android ? 0.55 : p.comm === 'chromium' ? 0.72 : 0.9);
export const procMem = (p, n) => (p.rss * 1024 / 1e9) * PSS(p) * (1 + 0.01 * (2 * smooth(p.pid + 9, n, 20) - 1));

function groupGpu(g, n) {
  if (!g.gpu) return 0;
  return Math.max(0, g.gpu * (1 + 0.1 * (2 * smooth(hash(g.id.length, 3) * 1e6, n, 4) - 1)));
}

// Battery share since unplugged: an estimate from CPU and GPU time.
// It moves slowly; the shares add up to 45% (screen and radios take the rest).
const batScore = new Map(GROUPS.map((g) => [g.id, g.pids.reduce((s, pid) => s + (BASE_CPU[pid] ?? BY_PID.get(pid).cpu), 0) / CORES + (g.gpu ?? 0) * 0.6]));
const batTotal = [...batScore.values()].reduce((a, b) => a + b, 0);

let APPS_MEM0 = null;
// One sample. `gone` holds pids that have exited (the user closed them).
export function sample(n, gone = new Set()) {
  const procs = new Map();
  let cpuAll = 0, memAll = 0, gpuAll = 0, threads = 0, count = 0;
  for (const p of PROCS) {
    if (gone.has(p.pid)) continue;
    const cpu = procCpu(p, n) / CORES;
    const mem = procMem(p, n);
    procs.set(p.pid, { cpu, mem });
    cpuAll += cpu; memAll += mem; threads += p.threads; count++;
  }
  const groups = new Map();
  for (const g of GROUPS) {
    let cpu = 0, mem = 0, live = 0, th = 0;
    for (const pid of g.pids) {
      const s = procs.get(pid);
      if (!s) continue;
      cpu += s.cpu; mem += s.mem; live++; th += BY_PID.get(pid).threads;
    }
    if (!live) continue;
    const gpu = groupGpu(g, n);
    gpuAll += gpu;
    groups.set(g.id, { cpu, mem, gpu, bat: (batScore.get(g.id) / batTotal) * 45, procs: live, threads: th });
  }
  if (APPS_MEM0 == null && !gone.size) APPS_MEM0 = memAll;
  return { n, procs, groups, phone: phoneAt(n, cpuAll, memAll, gpuAll, threads, count) };
}

function phoneAt(n, cpu, appsMem, gpu, threads, count) {
  const cores = [];
  for (let c = 0; c < CORES; c++) {
    const big = c >= 6;
    const base = big ? 0.55 + cpu / 100 : cpu / 100 * 0.75;
    cores.push(Math.min(1, Math.max(0.02, base + 0.25 * (2 * smooth(c + 101, n, 2) - 1) + 0.06 * (2 * hash(c + 7, n) - 1))));
  }
  // asama's 11.8 GB in use, minus what closed apps gave back.
  const used = Math.min(MEM_TOTAL - 0.5, 11.8 + (appsMem - (APPS_MEM0 ?? appsMem)) + 0.08 * (2 * smooth(32, n, 15) - 1));
  const cache = Math.min(MEM_TOTAL - used, 7.4 + 0.2 * smooth(31, n, 30));
  const load = [2.93, 2.85, 1.86].map((l, i) => Math.max(0.1, l + 0.3 * (2 * smooth(201 + i, n, 6 * (i + 1)) - 1) / (i + 1)));
  return {
    cpu, gpu, cores, mem: used, cache, memPct: (used / MEM_TOTAL) * 100, swap: 0,
    threads, count, load, battery: 64 - Math.floor(n / 600), watts: 3.1 + 0.4 * (2 * smooth(77, n, 3) - 1),
    tempCpu: 58 + 6 * smooth(88, n, 12), tempBattery: 33 + 1.5 * smooth(89, n, 40),
  };
}

// Samples are cached per tick; a close or a reset starts a new cache.
const cache = new Map();
let cacheGone = -1;
export function sampleCached(n, gone = new Set()) {
  if (gone.size !== cacheGone) { cache.clear(); cacheGone = gone.size; }
  let s = cache.get(n);
  if (!s) {
    s = sample(n, gone);
    cache.set(n, s);
    if (cache.size > 700) cache.delete(cache.keys().next().value);
  }
  return s;
}

// Whole-phone history for the meters: the last `len` ticks, oldest first.
export function history(n, len, pick, gone) {
  const out = [];
  for (let i = n - len + 1; i <= n; i++) out.push(pick(sampleCached(i, gone).phone));
  return out;
}

// One group's CPU over the last `len` ticks (detail sparkline).
export function groupHistory(id, n, len, gone = new Set()) {
  const g = BY_ID.get(id);
  const out = [];
  for (let i = n - len + 1; i <= n; i++) {
    let s = 0;
    for (const pid of g.pids) if (!gone.has(pid)) s += procCpu(BY_PID.get(pid), i) / CORES;
    out.push(s);
  }
  return out;
}
