// PROTOTYPE — one app row: tile, name, second line, value or columns, and
// the fill from the leading edge (its share of the whole phone).
import { S } from './state.js?v=r6a';
import { MEM_TOTAL, FACT_ORDER } from './data.js?v=r6a';
import { closingState, closeVerb, groupOwner, isAndroidUid } from './actions.js?v=r6a';
import { measureText, pct, gb, about, batt, DASH, num } from './format.js?v=r6a';
import { COL_W } from './plan.js?v=r6a';
import { animate, SPRINGS, LIQUID, pulse } from './motion.js?v=r6a';
import { icon } from './icons.js?v=r6a';
import { tile, html, setText, setHtml } from './ui.js?v=r6a';

export const MEASURES = [['cpu', 'CPU'], ['mem', 'Memory'], ['gpu', 'GPU'], ['bat', 'Battery']];
export const MEASURE_LABEL = Object.fromEntries(MEASURES);
const COL_LABEL = { name: 'Name', cpu: 'CPU', mem: 'Memory', gpu: 'GPU', bat: 'Battery', state: 'State', user: 'User', threads: 'Threads', pid: 'PID' };
export const colLabel = (c) => COL_LABEL[c] ?? c;

export const share = (m, v) => (v == null ? 0 : m === 'mem' ? v / MEM_TOTAL : v / 100);

// Values are hidden while loading, and for other users' rows in the
// "no access" stress case.
export function hiddenBySystem(g) {
  const o = groupOwner(g);
  return S.stress === 'noaccess' && o !== 'simon' && !isAndroidUid(o);
}
export function valueOf(g, sg, m, loading) {
  if (loading || !sg || hiddenBySystem(g)) return null;
  return sg[m];
}

// The one Denial fact (or state) the second line shows. `m` is the measure
// at the row's end: the line never repeats that number. A row without a fact
// says what its island's label does not: an app's kind, a service's unit.
export function secondLine(g, sg, t, m) {
  const c = closingState(g.id, t);
  if (c) return { text: c.text, icon: c.wait ? 'alert' : null, pulse: c.pulse, force: c.force, err: !!c.wait };
  if (!sg && S.goneAt.has(g.id)) return { text: 'Closed' };
  if (hiddenBySystem(g)) return { text: 'Hidden by the system', icon: 'lock' };
  for (const f of FACT_ORDER) {
    if (!(g.facts ?? []).includes(f)) continue;
    if (f === 'screenOn') return { text: 'Keeps the screen on', icon: 'display', state: 'Screen on' };
    if (f === 'cpuFloor') return { text: 'Game, Denial keeps its CPU up', icon: 'gamepad', state: 'CPU floor' };
    if (f === 'paused') {
      const busy = sg && sg.cpu >= 1;
      const text = !busy ? 'Paused in background' : m === 'cpu' ? 'Paused, still using CPU' : `Paused, still using ${pct(sg.cpu)} CPU`;
      return { text, icon: 'hold', state: 'Paused' };
    }
  }
  const n = sg?.procs ?? g.pids.length;
  const what = g.section === 'open' ? (g.note ?? (g.kind.startsWith('Android') ? 'Android' : g.kind)) : g.section === 'android' ? '' : (g.unit ?? '');
  return { text: [what, n > 1 ? `${n} processes` : ''].filter(Boolean).join(', ') };
}

export function stateWord(g, sg, t) {
  const s = secondLine(g, sg, t);
  if (s.pulse) return 'Closing…';
  if (s.force) return 'Not closing';
  if (s.err) return 'Stopping';
  return s.state ?? '';
}

// A row: the share mark's two forms sit in the row and CSS shows the one
// Tune picks (`.app[data-mark]`): `.share` is the content box (tile to value)
// filled from the tile; `.track` is a fixed 48 track before the value.
export function createRow() {
  return html(`<div class="row"><div class="under"><button class="swipe-close" tabindex="-1">Close</button></div>
    <div class="fg"><div class="share"><div class="fill"></div></div><span class="tl"></span><div class="text"><div class="name"></div><div class="second"></div></div><span class="cols"></span><div class="vcol"><span class="track"><i class="fill"></i></span><div class="value"></div></div></div></div>`);
}

// The share follows its value. On the phone with Liquid animations on, it
// pours on LIQUID_MOTION.md's level spring (300, 0.8); with them off the
// value settles at once, as a liquid control does. On a desk: the SETTLE
// spring (critically damped). The surface's slosh is held back: twenty
// edges ringing every second is noise. Both forms (content-box fill and
// meter) read the same --w; each draws it in its own box.
export function setFill(el, frac, key) {
  const fills = el.querySelectorAll(':scope > .fg .fill');
  const f = fills[0] ?? el.querySelector('.fill');
  if (!f) return;
  let to = Math.max(0, Math.min(1, frac));
  // Content-box fill: it starts under the tile, so the part a share adds is
  // the box past the tile. Less than ROW_GAP (12) of it would read as an edge
  // on the tile, not as a level: the number carries it.
  if (S.T.shareMark === 'fill') {
    const box = el.querySelector(':scope > .fg > .share');
    const tileW = el.querySelector('.tile')?.offsetWidth ?? 46;
    if (box && to * (box.offsetWidth - tileW) < 12) to = 0;
  }
  const from = f._v ?? 0;
  if (Math.abs(to - from) < 0.0005) return;
  const put = (v) => { f._v = v; for (const x of fills) x.style.setProperty('--w', String(Math.max(0, v))); };
  const atOnce = S.shell === 'phone' && !S.T.liquid;
  if (f._v == null || atOnce) { put(to); return; }
  f._to = to;
  animate({ key: 'fill-' + key, from, to, spring: S.shell === 'phone' ? LIQUID.LEVEL : SPRINGS.SETTLE, apply: put });
}

// In a table the meter ends the name cell, so it lives in .text: the cell is a
// size container and the meter yields when the cell is narrower than the
// name's minimum (200) plus the meter (56). In a list it is the value column.
export function placeVcol(el, inTable) {
  const v = el.querySelector('.vcol');
  const text = el.querySelector('.text');
  if (inTable && v.parentElement !== text) text.append(v);
  else if (!inTable && v.parentElement === text) el.querySelector('.fg').append(v);
}

// ctx: { m, sample, loading, t, cols (null in list mode), max (fill scale), touch }
export function updateGroupRow(el, g, ctx) {
  const sg = ctx.sample.groups.get(g.id);
  el.dataset.gid = g.id;
  delete el.dataset.pid;
  const tk = `${g.id}|${ctx.tileSize ?? 46}`;
  if (el._tile !== tk) { el.querySelector('.tl').innerHTML = tile(g, ctx.tileSize ?? 46); el._tile = tk; }
  setText(el.querySelector('.name'), g.name);
  const sl = secondLine(g, sg, ctx.t, ctx.m);
  const twoLines = !ctx.cols || ctx.twoLines;
  const second = el.querySelector('.second');
  second.style.display = twoLines ? '' : 'none';
  el.querySelector('.text').classList.toggle('two', !!ctx.twoLines);
  // One line or two decides where the value and the cells sit: on the name's line either way.
  el.classList.toggle('one', !twoLines || !sl.text);
  const dot = sl.pulse ? `<i class="dot" style="scale:${pulse(ctx.t).toFixed(3)}"></i>` : '';
  setHtml(second, sl.text ? `${dot}${sl.icon ? `<span class="ib">${icon(sl.icon, 14)}</span>` : ''}<span class="${sl.err ? 'err' : ''}">${sl.text}</span>` : '');
  // The inline Force close after the grace time.
  let fb = el.querySelector('.inline-force');
  if (sl.force && !fb) {
    fb = html('<button class="inline-force">Force close</button>');
    el.querySelector('.fg').insertBefore(fb, el.querySelector('.cols'));
  } else if (!sl.force && fb) fb.remove();
  el.classList.toggle('dimmed', !!(sl.pulse || sl.force || sl.err));
  const v = valueOf(g, sg, ctx.m, ctx.loading);
  const value = el.querySelector('.value');
  if (ctx.cols) {
    value.style.display = 'none';
    el.querySelector('.vcol').classList.toggle('bare', true);
    placeVcol(el, true);
    drawCols(el, g, sg, ctx);
  } else {
    value.style.display = '';
    el.querySelector('.vcol').classList.toggle('bare', false);
    placeVcol(el, false);
    el.querySelector('.cols').innerHTML = '';
    el._cols = null;
    setText(value, measureText(ctx.m, v));
    value.classList.toggle('zero', v === 0 || v == null);
  }
  const frac = v == null ? 0 : ctx.max ? v / ctx.max : share(ctx.m, v);
  setFill(el, frac, (ctx.keyPrefix ?? '') + g.id);
  setText(el.querySelector('.swipe-close'), closeVerb(g) ? 'Close' : 'Details');
}

function drawCols(el, g, sg, ctx) {
  const box = el.querySelector('.cols');
  const sig = ctx.cols.join(',');
  if (el._cols !== sig) {
    box.innerHTML = ctx.cols.map((c) => `<span class="col ${c}" style="width:${COL_W[c]}px"></span>`).join('');
    box.style.display = 'contents';
    el._cols = sig;
  }
  for (const c of ctx.cols) {
    const cell = box.querySelector(`.col.${c}`);
    let txt, zero = false;
    if (c === 'state') txt = stateWord(g, sg, ctx.t);
    else if (c === 'user') txt = groupOwner(g);
    else {
      const v = valueOf(g, sg, c, ctx.loading);
      txt = c === 'mem' ? gb(v) : c === 'bat' ? batt(v) : pct(v);
      zero = v === 0 || v == null;
    }
    setText(cell, txt);
    cell.classList.toggle('zero', zero);
  }
}

// The sum of a section for one measure.
export function sectionSum(groups, sample, m) {
  let s = 0;
  for (const g of groups) { const v = valueOf(g, sample.groups.get(g.id), m, false); if (v != null) s += v; }
  return s;
}
// The same as words, for the island's label row: `2.9 GB`, `about 35%`.
export function sectionTotal(groups, sample, m, loading) {
  if (loading) return DASH;
  const s = sectionSum(groups, sample, m);
  if (m === 'mem') return gb(s);
  if (m === 'bat') return about(s);
  return `${num(s)}%`;
}
