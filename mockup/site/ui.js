// PROTOTYPE — small shared pieces: tiles, meters, sparklines, segments,
// and a keyed list update that keeps DOM nodes (and gestures) alive.
import { icon } from './icons.js?v=r6a';
import { esc } from './format.js?v=r6a';
import { animate, SPRINGS } from './motion.js?v=r6a';

// Packages' avatar fills (denial-look palette::AVATARS) and its hash of the key.
const AVATARS = ['#6e5a8a', '#4f7a8c', '#7c6a4e', '#5b7f62', '#8a5560', '#4e6585', '#6a7b4f', '#7a5e78'];
export function avatar(key) {
  let h = 0;
  for (const b of new TextEncoder().encode(key)) h = (Math.imul(h, 31) + b) >>> 0;
  return AVATARS[h % AVATARS.length];
}
const isApp = (g) => /app|game/i.test(g.kind);

// What stands for a row. An app: its initial on its own colour, as Packages
// draws an app that has no icon (the real app shows the icon in this tile).
// Anything else: a glyph on the control fill, as Settings' tile. The corner
// badge (Android, Korri) shows from 32 up; under that the User column says it.
export function tile(g, size = 40) {
  const badge = g.badge && size >= 32 ? `<span class="badge">${icon(g.badge, 11)}</span>` : '';
  if (isApp(g)) return `<span class="tile of-app" style="--t:${size}px;background:${avatar(g.pkg ?? g.id)}"><b>${g.tile}</b>${badge}</span>`;
  return `<span class="tile" style="--t:${size}px">${icon(g.icon, Math.round(size * 0.58))}${badge}</span>`;
}

// A sparkline. `max` is the value at the top edge; the newest sample is at
// the right. Two baseline drawings: 'meter' is the top bar's (1.5 line, accent
// 0.35 → 0 under it); 'graph' is Sensors' light graph (2 line, 0.32 → 0).
export function sparkPath(hist, w, h, max = 100) {
  if (!hist || hist.length < 2) return { line: '', area: '' };
  const n = hist.length, pad = 1;
  const pts = hist.map((v, i) => [(i / (n - 1)) * w, pad + (h - 2 * pad) * (1 - Math.min(1, Math.max(0, v / max)))]);
  const line = 'M' + pts.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join('L');
  const area = `${line}L${w} ${h}L0 ${h}Z`;
  return { line, area };
}

// The fills under the lines, one per drawing and height, kept in one svg
// that is always in the page (a gradient inside a hidden pane paints nothing).
const grads = new Set();
function gradient(kind, h) {
  const id = `sg-${kind}-${h}`;
  if (grads.has(id)) return id;
  grads.add(id);
  let defs = document.getElementById('spark-defs');
  if (!defs) {
    document.body.insertAdjacentHTML('beforeend', '<svg width="0" height="0" style="position:absolute" aria-hidden="true"><defs id="spark-defs"></defs></svg>');
    defs = document.getElementById('spark-defs');
  }
  defs.insertAdjacentHTML('beforeend', `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="${h}"><stop offset="0" style="stop-color:var(--accent)" stop-opacity="${kind === 'graph' ? '.32' : '.35'}"/><stop offset="1" style="stop-color:var(--accent)" stop-opacity="0"/></linearGradient>`);
  return id;
}

export function sparkSvg(hist, w, h, max = 100, kind = 'meter') {
  const { line, area } = sparkPath(hist, w, h, max);
  return `<svg class="spark sk-${kind}" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" preserveAspectRatio="none" aria-hidden="true"><path d="${area}" fill="url(#${gradient(kind, h)})"/><path d="${line}" class="ln"/></svg>`;
}

// A meter: caption, sparkline, value. `value` is a string ('–' before a
// sample). The percent sign is part of the number: same size and colour.
// Without room for a line (`spark: false`) the readout stays: caption and value.
export function meter({ caption, hist, value, w = 64, h = 22, max = 100, spark = true }) {
  return `<span class="meter"><span class="cap">${esc(caption)}</span>${spark ? sparkSvg(hist, w, h, max) : '<span class="spark"></span>'}<span class="val">${value}${value === '–' ? '' : '%'}</span></span>`;
}

// A segmented choice slides its marker to the picked option on a spring,
// never on a duration (Settings' `segmented`; LIQUID_MOTION.md, principle 1).
const segAt = new Map();
let segFrame = () => {};
export const onSegmentMove = (fn) => { segFrame = fn; };
function markerAt(name, i) {
  const s = segAt.get(name);
  if (!s) { segAt.set(name, { to: i, v: i }); return i; }
  if (s.to !== i) {
    const from = s.v;
    s.to = i;
    animate({ key: 'seg-' + name, from, to: i, spring: SPRINGS.SNAPPY, apply: (v) => { s.v = v; segFrame(); } });
  }
  return s.v;
}

export function segments(name, options, picked, { cls = '' } = {}) {
  const i = Math.max(0, options.findIndex(([v]) => v === picked));
  return `<div class="segs ${cls}" role="tablist" data-seg="${name}" style="--n:${options.length};--i:${markerAt(name, i).toFixed(3)}">
    <span class="marker"></span>${options.map(([v, label]) => `<button role="tab" aria-selected="${v === picked}" class="seg${v === picked ? ' on' : ''}" data-v="${v}">${esc(label)}</button>`).join('')}</div>`;
}

export const iconButton = (name, label, attrs = '') =>
  `<button class="ibtn" aria-label="${esc(label)}" title="${esc(label)}" ${attrs}>${icon(name, 22)}</button>`;

// Keyed update: children of `parent` follow `items` in order. create(item)
// returns a new node; update(node, item) refreshes it. Nodes keep their
// identity, so a finger on a row survives a tick.
export function reconcile(parent, items, key, create, update) {
  const old = new Map();
  for (const el of [...parent.children]) if (el.dataset.key) old.set(el.dataset.key, el);
  let prev = null;
  for (const item of items) {
    const k = String(key(item));
    let el = old.get(k);
    if (el) old.delete(k);
    else { el = create(item); el.dataset.key = k; }
    update(el, item);
    const want = prev ? prev.nextSibling : parent.firstChild;
    if (want !== el) parent.insertBefore(el, want);
    prev = el;
  }
  for (const el of old.values()) el.remove();
}

export function html(s) {
  const t = document.createElement('template');
  t.innerHTML = s.trim();
  return t.content.firstElementChild;
}

// Sets text only when it changed (cheap on every tick).
export function setText(el, s) {
  if (el && el.textContent !== s) el.textContent = s;
}
export function setHtml(el, s) {
  if (el && el._h !== s) { el.innerHTML = s; el._h = s; }
}
