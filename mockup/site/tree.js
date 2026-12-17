// PROTOTYPE — the Processes view: the full tree (or a flat sorted list),
// virtual like island_list, with 12 lp guides per level up to 5 and a +N
// mark past that. 555 processes on asama.
import { S } from './state.js?v=r6a';
import { PROCS, BY_PID, BY_ID } from './data.js?v=r6a';
import { M, animate, EASE } from './motion.js?v=r6a';
import { pct, gb, thousands, DASH } from './format.js?v=r6a';
import { COL_W } from './plan.js?v=r6a';
import { createRow, setFill, colLabel, placeVcol } from './rows.js?v=r6a';
import { reconcile, setText, setHtml, html } from './ui.js?v=r6a';
import { icon } from './icons.js?v=r6a';

const OVERDRAW = 400;
let lastOrder = null; // [{pid, depth, guides}]

export const procState = (p) => {
  const g = BY_ID.get(p.group);
  if (p.stat.startsWith('Z')) return 'Ended';
  if (S.closing.get(g.id)?.outcome === 'stuck') return 'Waiting on the kernel';
  if (p.stat.startsWith('R')) return 'Running';
  if (p.stat.startsWith('I')) return 'Idle';
  if ((g.facts ?? []).includes('paused')) return 'Paused';
  return 'Sleeping';
};

function visible() {
  return PROCS.filter((p) => !S.gone.has(p.pid) && (S.showIdle || !(p.kernel || p.stat.startsWith('I'))));
}
function key(p, sample) {
  const c = S.procSort;
  if (c === 'name') return p.name.toLowerCase();
  if (c === 'user') return p.user;
  if (c === 'pid') return -p.pid;
  if (c === 'threads') return p.threads;
  if (c === 'state') return procState(p);
  const s = sample.procs.get(p.pid);
  return c === 'mem' ? (s?.mem ?? 0) : (s?.cpu ?? 0);
}
const cmp = (sample) => (a, b) => {
  const va = key(a, sample), vb = key(b, sample);
  if (typeof va === 'string') return va.localeCompare(vb);
  return vb - va || a.pid - b.pid;
};

function flatten(sample) {
  const vis = visible();
  if (!S.tree) return vis.sort(cmp(sample)).map((p) => ({ pid: p.pid, depth: 0, guides: [] }));
  const kids = new Map();
  const set = new Set(vis.map((p) => p.pid));
  const roots = [];
  for (const p of vis) {
    if (set.has(p.ppid) && p.ppid !== p.pid) { if (!kids.has(p.ppid)) kids.set(p.ppid, []); kids.get(p.ppid).push(p); }
    else roots.push(p);
  }
  // Numeric sorts rank siblings by their whole subtree, so the hot path
  // (systemd → … → Hades.exe) comes first.
  const total = new Map();
  const sum = (p) => {
    if (total.has(p.pid)) return total.get(p.pid);
    const own = key(p, sample);
    const v = typeof own === 'number' && ['cpu', 'mem'].includes(S.procSort) ? own + (kids.get(p.pid) ?? []).reduce((s, c) => s + sum(c), 0) : own;
    total.set(p.pid, v);
    return v;
  };
  const byTotal = (a, b) => { const va = sum(a), vb = sum(b); return typeof va === 'string' ? va.localeCompare(vb) : vb - va || a.pid - b.pid; };
  const out = [];
  const walk = (p, depth, guides) => {
    out.push({ pid: p.pid, depth, guides });
    const ch = (kids.get(p.pid) ?? []).sort(byTotal);
    ch.forEach((c, i) => walk(c, depth + 1, [...guides, i === ch.length - 1]));
  };
  roots.sort(byTotal).forEach((r) => walk(r, 0, []));
  return out;
}

export function procOrder(ctx) {
  if (!lastOrder || ctx.resort || lastOrder._tree !== S.tree || lastOrder._sort !== S.procSort || lastOrder._idle !== S.showIdle) {
    lastOrder = flatten(ctx.sample);
  } else {
    lastOrder = Object.assign(lastOrder.filter((r) => !S.gone.has(r.pid)), {});
  }
  Object.assign(lastOrder, { _tree: S.tree, _sort: S.procSort, _idle: S.showIdle });
  return lastOrder;
}
export const forgetProcOrder = () => { lastOrder = null; };

function guidesHtml(r) {
  const d = Math.min(r.depth, 5);
  if (!d) return '';
  let s = `<span class="guides" style="width:${d * 12}px">`;
  for (let i = 0; i < d; i++) {
    const last = i === d - 1;
    s += `<i class="${last ? (r.guides[r.guides.length - 1] ? 'elbow' : '') : ''}" style="left:${i * 12 + 5}px"></i>`;
  }
  return s + '</span>' + (r.depth > 5 ? `<span class="deep">+${r.depth - 5}</span>` : '');
}

export function updateProcRow(el, p, r, ctx) {
  el.dataset.pid = p.pid;
  delete el.dataset.gid;
  const s = ctx.sample.procs.get(p.pid);
  const hidden = S.stress === 'noaccess' && p.user !== 'simon' && !/^\d+$/.test(p.user);
  const cpu = ctx.loading || hidden ? null : s?.cpu ?? 0;
  const tl = el.querySelector('.tl');
  setHtml(tl, guidesHtml(r));
  // The hairline over a row starts where its name starts, clear of the guides.
  const d = Math.min(r.depth, 5);
  el.style.setProperty('--sep-x', `calc(var(--row-pad) + ${(d ? d * 12 + 12 : 0) + (r.depth > 5 ? 22 : 0)}px)`);
  setText(el.querySelector('.name'), p.name);
  const z = p.stat.startsWith('Z');
  const second = hidden ? 'Hidden by the system' : z ? `Ended. ${BY_PID.get(p.ppid)?.name ?? 'Its parent'} has not collected it yet.` : `pid ${p.pid}, ${p.user}, ${p.threads} ${p.threads === 1 ? 'thread' : 'threads'}`;
  setHtml(el.querySelector('.second'), `<span>${second}</span>`);
  el.querySelector('.second').style.display = ctx.cols ? 'none' : '';
  el.classList.toggle('one', !!ctx.cols);
  el.querySelector('.vcol').classList.toggle('bare', !!ctx.cols);
  placeVcol(el, !!ctx.cols);
  const value = el.querySelector('.value');
  if (ctx.cols) {
    value.style.display = 'none';
    const box = el.querySelector('.cols');
    const sig = ctx.cols.join();
    if (el._cols !== sig) { box.innerHTML = ctx.cols.map((c) => `<span class="col ${c}" style="width:${COL_W[c]}px"></span>`).join(''); box.style.display = 'contents'; el._cols = sig; }
    for (const c of ctx.cols) {
      const cell = box.querySelector(`.col.${c}`);
      const t = c === 'cpu' ? pct(cpu) : c === 'mem' ? gb(ctx.loading || hidden ? null : s?.mem) : c === 'threads' ? String(p.threads) : c === 'pid' ? String(p.pid) : c === 'user' ? p.user : procState(p);
      setText(cell, t);
      cell.classList.toggle('zero', (c === 'cpu' && !cpu));
      // The resting state is quiet, as 0% is; Running, Ended and Paused stand out.
      cell.classList.toggle('rest', c === 'state' && (t === 'Sleeping' || t === 'Idle'));
    }
  } else {
    // Beside app rows (filter results) the value follows their measure: memory
    // when that ranks them; GPU and battery are not known per process.
    const m = ctx.m ?? 'cpu';
    const mem = ctx.loading || hidden ? null : s?.mem;
    value.style.display = '';
    setText(value, m === 'cpu' ? pct(cpu) : m === 'mem' ? gb(mem) : DASH);
    value.classList.toggle('zero', m === 'cpu' ? !cpu : true);
  }
  setFill(el, cpu ? cpu / 100 : 0, 'p' + p.pid);
}

export function renderTree(pane, ctx) {
  const { P } = ctx;
  const sig = [P.table, P.pointer, P.shell].join('|');
  if (pane._sig !== sig) {
    pane.innerHTML = `<div class="pane-in${P.table ? ' tbl' : ''}"><div class="chip-row"></div>${P.table ? '<div class="thead procs"></div>' : ''}<div class="island clip vlist"></div><div class="footer"></div></div>`;
    pane._sig = sig;
    pane.addEventListener('scroll', () => ctx.invalidate(), { passive: true });
  }
  const rows = procOrder(ctx);
  const ph = ctx.sample.phone;
  setHtml(pane.querySelector('.chip-row'), `<span class="chip">${thousands(rows.length)} processes</span><span class="sp"></span>
    <button class="chip tap" data-act="tree">${icon('tree', 14)} ${S.tree ? 'Tree' : 'Sorted list'}</button>
    ${P.table ? '' : `<button class="chip tap" data-act="proc-sort-menu">Sort by ${colLabel(S.procSort)} ${icon('down', 14)}</button>`}`);
  const cols = P.table ? P.cols.procs.shown : null;
  const th = pane.querySelector('.thead');
  if (th) {
    setHtml(th, [`<button class="name${S.procSort === 'name' ? ' on' : ''}" data-psort="name">Name</button>`,
      ...cols.map((c) => `<button class="${c}${S.procSort === c ? ' on' : ''}" data-psort="${c}" style="width:${COL_W[c]}px">${colLabel(c)}${S.procSort === c ? icon('down', 12) : ''}</button>`)].join(''));
  }
  const H = P.procRowH;
  // The rows are placed by hand (virtual list); the island has no padding of its own (island_list).
  const pad = 0;
  const list = pane.querySelector('.vlist');
  list.style.height = `${rows.length * H + 2 * pad}px`;
  list.style.setProperty('--row-h', `${H}px`);
  const top = list.offsetTop;
  const from = Math.max(0, Math.floor((pane.scrollTop - top - OVERDRAW) / H));
  const to = Math.min(rows.length, Math.ceil((pane.scrollTop - top + pane.clientHeight + OVERDRAW) / H));
  const slice = rows.slice(from, to).map((r, i) => ({ r, i: from + i }));
  const rowCtx = { ...ctx, cols };
  reconcile(list, slice, (x) => x.r.pid, () => createRow(), (el, { r, i }) => {
    const y = pad + i * H;
    if (el._y != null && el._y !== y && Math.abs(el._y - y) < 2000) {
      const dy = el._y - y;
      animate({ key: 'pflip-' + r.pid, from: dy, to: 0, dur: M.SLIDE, ease: EASE.decelerate, apply: (v) => { el.style.translate = v ? `0 ${v}px` : ''; } });
    }
    el._y = y;
    el.style.top = `${y}px`;
    updateProcRow(el, BY_PID.get(r.pid), r, rowCtx);
    el.classList.toggle('focus', S.focusVisible && S.focus?.type === 'proc' && S.focus.id === r.pid);
    el.classList.toggle('marked', S.marked.has(r.pid));
  });
  const summary = `${ph.count} processes, ${thousands(ph.threads)} threads, load ${ph.load.map((l) => l.toFixed(2)).join(' ')}`;
  setText(pane.querySelector('.footer'), P.table ? summary : '');
}

export function scrollProcIntoView(pane, pid, H) {
  const i = (lastOrder ?? []).findIndex((r) => r.pid === pid);
  if (i < 0) return;
  const list = pane.querySelector('.vlist');
  const y = list.offsetTop + i * H;
  if (y < pane.scrollTop + 80) pane.scrollTop = y - 80;
  else if (y + H > pane.scrollTop + pane.clientHeight - 20) pane.scrollTop = y + H - pane.clientHeight + 20;
}

export { html };
