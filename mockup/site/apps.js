// PROTOTYPE — the Apps view: Phone island, measure switch, one island per
// section (Open apps, Android, Background, System), rows that re-sort every
// few seconds with a 300 ms move, never under a finger.
import { S } from './state.js?v=r6a';
import { SECTIONS, BY_ID } from './data.js?v=r6a';
import { visibleGroups } from './actions.js?v=r6a';
import { M, animate, EASE } from './motion.js?v=r6a';
import { MEASURES, MEASURE_LABEL, createRow, updateGroupRow, sectionTotal, sectionSum, valueOf, colLabel, share } from './rows.js?v=r6a';
import { segments, reconcile, html, setText, setHtml, meter, avatar } from './ui.js?v=r6a';
import { icon } from './icons.js?v=r6a';
import { pct, thousands, batt, gb, num, DASH } from './format.js?v=r6a';
import { COL_W } from './plan.js?v=r6a';

const order = new Map(); // section → ids in their shown order

// Sort key for a group under the current measure or table column.
function sortValue(g, ctx) {
  const col = ctx.P.table ? S.sortCol : S.measure;
  const sg = ctx.sample.groups.get(g.id);
  if (col === 'name') return g.name.toLowerCase();
  if (col === 'user') return g.owner ?? 'simon';
  if (col === 'state') return g.facts?.[0] ?? '~';
  return valueOf(g, sg, col, false) ?? -1;
}
function compare(a, b, ctx) {
  const va = sortValue(a, ctx), vb = sortValue(b, ctx);
  const dir = ctx.P.table ? S.sortDir : -1;
  if (typeof va === 'string') return dir === -1 ? va.localeCompare(vb) : vb.localeCompare(va);
  return dir * (va - vb) || a.name.localeCompare(b.name);
}

// Order with stability: re-sort only when ctx.resort says so; keep the
// focused row in its slot.
export function stableOrder(key, groups, ctx) {
  const prev = order.get(key);
  const ids = groups.map((g) => g.id);
  let next;
  if (!prev || ctx.resort) {
    next = [...groups].sort((a, b) => compare(a, b, ctx)).map((g) => g.id);
    const f = S.focus?.type === 'group' ? S.focus.id : null;
    if (prev && f && prev.includes(f) && next.includes(f)) {
      next = next.filter((x) => x !== f);
      next.splice(Math.min(prev.indexOf(f), next.length), 0, f);
    }
  } else {
    next = prev.filter((id) => ids.includes(id)).concat(ids.filter((id) => !prev.includes(id)));
  }
  order.set(key, next);
  return next.map((id) => BY_ID.get(id));
}
export const forgetOrder = () => order.clear();

// Rows that moved slide from their old slot: 300 ms, decelerate.
export function flip(container, fn) {
  const before = new Map([...container.querySelectorAll(':scope > .row')].map((el) => [el, el.offsetTop]));
  fn();
  for (const [el, y] of before) {
    if (!el.isConnected) continue;
    const dy = y - el.offsetTop;
    if (Math.abs(dy) > 1) animate({ key: 'flip-' + el.dataset.key, from: dy, to: 0, dur: M.SLIDE, ease: EASE.decelerate, apply: (v) => { el.style.translate = v ? `0 ${v}px` : ''; } });
  }
}

// The Phone island holds the meters and, under them, the measure the list
// is ranked by (a control lives in an island). Each section is one island:
// its name inside it (Packages `group_label`), then its rows.
function skeleton(ctx) {
  const { P } = ctx;
  const parts = [];
  if (P.metersCard) parts.push('<div class="island phone-island"><div class="meters" data-b="phone"></div><div class="sharebar" data-b="sharebar"></div><div class="measure" data-b="measure"></div></div>');
  if (P.table) parts.push('<div class="thead" data-b="thead"></div>');
  for (const s of SECTIONS) parts.push(`<div class="section" data-sec="${s.id}"><div class="island clip"><div class="sec-label"></div><div class="rows"></div></div></div>`);
  if (P.table) parts.push('<div class="footer" data-b="footer"></div>');
  return `<div class="pane-in">${parts.join('')}</div>`;
}

// The tile a row gets: Packages' ROW_TILE 40 in a list row; in a table row the tile that fits with
// its margin: 32 in a 48 touch row, 22 in a 30 desk row.
export const tileFor = (P, touch) => (P.table ? (touch ? 32 : 22) : 40);

function measureControl(P) {
  if (P.measure === 'segments') return segments('measure', MEASURES, S.measure, { cls: 'full' });
  if (P.measure === 'chip') return `<button class="menu-btn" data-act="sort-menu"><span class="k">Sort by</span><span class="v">${MEASURE_LABEL[S.measure]}</span>${icon('down', 16)}</button>`;
  return '';
}

export function renderApps(pane, ctx) {
  const { P } = ctx;
  const sig = [P.table, P.measure, P.graphs, P.pointer, P.metersCard, P.shell].join('|');
  if (pane._sig !== sig) { pane.innerHTML = skeleton(ctx); pane._sig = sig; }
  const inner = pane.querySelector('.pane-in');
  inner.classList.toggle('tbl', !!P.table);
  inner.style.setProperty('--tile', `${tileFor(P, ctx.touch)}px`);
  // The value column holds the widest value of the measure (SPACING.md): `<0.1%` or `12.4 GB`.
  inner.style.setProperty('--vw', `${S.measure === 'mem' && !P.table ? 72 : 60}px`);
  const phone = pane.querySelector('[data-b="phone"]');
  if (phone) drawPhoneIsland(phone, ctx);
  const bar = pane.querySelector('[data-b="sharebar"]');
  if (bar) drawShareBar(bar, ctx);
  const ms = pane.querySelector('[data-b="measure"]');
  if (ms) setHtml(ms, measureControl(P));
  const th = pane.querySelector('[data-b="thead"]');
  if (th) drawHead(th, P.cols.apps.shown);
  const shown = visibleGroups(ctx.t);
  for (const s of SECTIONS) {
    const el = pane.querySelector(`[data-sec="${s.id}"]`);
    let groups = shown.filter((g) => g.section === s.id);
    if (S.stress === 'noapps' && s.id === 'open') groups = [];
    if (S.stress === 'oneapp' && s.id === 'open') groups = groups.filter((g) => g.id === 'hades');
    drawSection(el, s, groups, ctx);
  }
  const ph = ctx.sample.phone;
  const summary = `${ph.count} processes, ${thousands(ph.threads)} threads, load ${ph.load.map((l) => l.toFixed(2)).join(' ')}`;
  const foot = pane.querySelector('[data-b="footer"]');
  if (foot) setText(foot, summary);
}

// The label row: the island's name and, in the value column, its total for
// the measure; on the table a subtotal under every numeric column.
function labelHtml(s, groups, ctx, m) {
  const { P } = ctx;
  if (!P.table) return `<span class="sl-name">${s.name}</span><span class="sl-total">${sectionTotal(groups, ctx.sample, m, ctx.loading)}</span>`;
  const cell = (c) => {
    if (!['cpu', 'mem', 'gpu', 'bat'].includes(c)) return '';
    if (ctx.loading) return DASH;
    const v = sectionSum(groups, ctx.sample, c);
    return c === 'mem' ? gb(v) : c === 'bat' ? batt(v) : `${num(v)}%`;
  };
  return `<span class="sl-name">${s.name}</span>${P.cols.apps.shown.map((c) => `<span class="col ${c}" style="width:${COL_W[c]}px">${cell(c)}</span>`).join('')}`;
}

const NO_APPS = `<div class="empty"><span class="tile" style="--t:46px">${icon('apps', 22)}</span><div class="t1">No apps are open</div><div class="t2">Background services still run. They are below.</div></div>`;

function drawSection(el, s, groups, ctx) {
  const { P } = ctx;
  const m = P.table ? (['cpu', 'mem', 'gpu', 'bat'].includes(S.sortCol) ? S.sortCol : 'cpu') : S.measure;
  const label = el.querySelector('.sec-label');
  const island = el.querySelector('.rows');
  if (!groups.length && s.id === 'open') {
    label.hidden = true;
    setHtml(island, NO_APPS);
    island._empty = true;
    return;
  }
  label.hidden = false;
  setHtml(label, labelHtml(s, groups, ctx, m));
  if (island._empty) { island.innerHTML = ''; island._h = null; island._empty = false; }
  el.style.display = groups.length ? '' : 'none';
  let list = stableOrder(s.id, groups, ctx);
  const collapsible = s.id === 'background' || s.id === 'system';
  const open = !collapsible || S.expanded[s.id] || list.length <= 4;
  const extra = list.length - 3;
  if (!open) list = list.slice(0, 3);
  const items = list.map((g) => ({ g }));
  if (collapsible && list.length !== 0 && (extra > 1)) items.push({ more: s.id, open });
  const max = S.T.fillScale === 'top' ? Math.max(1e-6, ...visibleGroups(ctx.t).map((g) => valueOf(g, ctx.sample.groups.get(g.id), m, ctx.loading) ?? 0)) : 0;
  const rowCtx = { ...ctx, m, max, cols: P.table ? P.cols.apps.shown : null, twoLines: P.table && ctx.touch && !P.cols.apps.shown.includes('state'), tileSize: tileFor(P, ctx.touch), section: s.id };
  const H = P.table ? P.rowH : P.listRowH;
  island.style.setProperty('--row-h', `${H}px`);
  flip(island, () => reconcile(island, items, (it) => it.g ? it.g.id : 'more-' + it.more, (it) => (it.g ? createRow() : html('<div class="row more-row"><button class="fg" data-act="expand"></button></div>')), (row, it) => {
    if (it.more) {
      row.querySelector('.fg').dataset.sec = it.more;
      setText(row.querySelector('.fg'), it.open ? 'Show fewer' : `Show ${extra} more`);
      return;
    }
    updateGroupRow(row, it.g, rowCtx);
    vanish(row, it.g, ctx, H);
    row.classList.toggle('focus', S.focusVisible && S.focus?.type === 'group' && S.focus.id === it.g.id);
    row.classList.toggle('marked', S.marked.has(it.g.id));
  }));
}

// A row whose processes all exited fades (150, ease_in) and closes up (240, decelerate).
function vanish(row, g, ctx, H) {
  if (!S.goneAt.has(g.id) || row._vanishing) {
    if (!S.goneAt.has(g.id) && row._vanishing) { row._vanishing = false; row.style.height = ''; row.style.opacity = ''; }
    return;
  }
  row._vanishing = true;
  const at = S.goneAt.get(g.id);
  animate({ key: 'vo-' + g.id, at, from: 1, to: 0, dur: M.VANISH, ease: EASE.easeIn, apply: (v) => { row.style.opacity = v; } });
  animate({ key: 'vh-' + g.id, at, from: H, to: 0, dur: M.IN, ease: EASE.decelerate, apply: (v) => { row.style.height = `${v}px`; } });
}

function drawHead(th, cols) {
  const arrow = (c) => (S.sortCol === c ? icon(S.sortDir === -1 ? 'down' : 'up', 12) : '');
  const cells = [`<button class="name${S.sortCol === 'name' ? ' on' : ''}" data-sort="name">Name ${arrow('name')}</button>`,
    ...cols.map((c) => `<button class="${c}${S.sortCol === c ? ' on' : ''}" data-sort="${c}" style="width:${COL_W[c]}px">${c === 'bat' ? 'Battery estimate' : colLabel(c)}${arrow(c)}</button>`)];
  setHtml(th, cells.join(''));
}

export function drawPhoneIsland(el, ctx) {
  const ph = ctx.sample.phone, h = ctx.hist;
  const v = (x) => (ctx.loading ? '–' : String(Math.round(x)));
  // Under 480 of island the three lines would be stubs beside the words:
  // the readouts stay, the lines are one tap away in Graphs.
  const spark = (ctx.P.contentW ?? ctx.P.W) >= 480;
  el.classList.toggle('tight', !spark);
  setHtml(el, [
    meter({ caption: 'CPU', hist: h.cpu, value: v(ph.cpu), w: 60, spark }),
    meter({ caption: 'Memory', hist: h.mem, value: v(ph.memPct), w: 60, spark }),
    meter({ caption: 'GPU', hist: h.gpu, value: v(ph.gpu), w: 60, spark }),
  ].join(''));
}

// Share mark "Value only, one bar": the rows carry no mark; one bar in the
// Phone island is the whole phone for the measure. Each open app is a part in
// its own tile colour, in the list's order; everything else is one part in
// the foreground at 0.35; the empty track is what is free. Parts are 2 apart.
// A part under 4 units joins the rest.
function drawShareBar(el, ctx) {
  const on = S.T.shareMark === 'none' && !ctx.loading;
  el.hidden = !on;
  if (!on) return;
  const m = S.measure;
  let rest = 0;
  const parts = [];
  for (const g of visibleGroups(ctx.t)) {
    const f = share(m, valueOf(g, ctx.sample.groups.get(g.id), m, false) ?? 0);
    if (g.section === 'open' && /app|game/i.test(g.kind) && f * 400 >= 4) parts.push({ g, f });
    else rest += f;
  }
  parts.sort((a, b) => b.f - a.f);
  let x = 0;
  const seg = (f, bg, name) => { const out = `<i style="left:calc(${(x * 100).toFixed(2)}% + 1px);width:calc(${(f * 100).toFixed(2)}% - 2px);background:${bg}" title="${name}"></i>`; x += f; return out; };
  const html = parts.map(({ g, f }) => seg(f, avatar(g.pkg ?? g.id), g.name)).join('') + (rest * 400 >= 4 ? seg(rest, 'rgba(242, 241, 239, .35)', 'Everything else') : '');
  setHtml(el, `<span class="sbar" role="img" aria-label="Share of the phone">${html}</span>`);
}

export const topMeters = (ctx) => {
  const ph = ctx.sample.phone, h = ctx.hist;
  const v = (x) => (ctx.loading ? '–' : String(Math.round(x)));
  return `<span class="top-meters">${meter({ caption: 'CPU', hist: h.cpu, value: v(ph.cpu), w: 56 })}${meter({ caption: 'Memory', hist: h.mem, value: v(ph.memPct), w: 40 })}</span>`;
};

export { pct };
