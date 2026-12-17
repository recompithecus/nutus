// PROTOTYPE — Filter apps and processes: best match first, the count of
// matching processes (`12 of 555`), rows over the keys or, when the band
// above the keys is short, results in columns that spend the width.
import { S } from './state.js?v=r6a';
import { PROCS, BY_ID } from './data.js?v=r6a';
import { visibleGroups } from './actions.js?v=r6a';
import { createRow, updateGroupRow } from './rows.js?v=r6a';
import { updateProcRow } from './tree.js?v=r6a';
import { reconcile, setHtml, html } from './ui.js?v=r6a';
import { animate, EASE } from './motion.js?v=r6a';
import { esc } from './format.js?v=r6a';

const score = (text, q) => {
  const t = text.toLowerCase();
  if (t === q) return 4;
  if (t.startsWith(q)) return 3;
  if (t.split(/[\s.\-_/()]+/).some((w) => w.startsWith(q))) return 2;
  return t.includes(q) ? 1 : 0;
};

export function matches(t) {
  const q = S.filter.trim().toLowerCase();
  if (!q) return { groups: [], procs: [], count: 0, total: 0 };
  const live = PROCS.filter((p) => !S.gone.has(p.pid));
  const groups = visibleGroups(t).map((g) => ({ g, s: Math.max(score(g.name, q), score(g.kind, q) * 0.5, g.unit ? score(g.unit, q) : 0) }))
    .filter((x) => x.s > 0).sort((a, b) => b.s - a.s || a.g.name.localeCompare(b.g.name)).map((x) => x.g);
  const procs = live.map((p) => ({ p, s: Math.max(score(p.name, q), score(p.pkg ?? '', q), String(p.pid).startsWith(q) ? 3 : 0, p.user === q ? 2 : 0, score(p.cmd, q) * 0.5) }))
    .filter((x) => x.s > 0).sort((a, b) => b.s - a.s || a.p.name.localeCompare(b.p.name)).map((x) => x.p);
  const inGroups = new Set(groups.flatMap((g) => g.pids));
  const count = new Set([...procs.map((p) => p.pid), ...live.filter((p) => inGroups.has(p.pid)).map((p) => p.pid)]).size;
  return { groups, procs, count, total: live.length };
}

export const countText = (m) => `${m.count} of ${m.total}`;

// The best match for Enter.
export function best(t) {
  const m = matches(t);
  if (m.groups[0]) return { type: 'group', id: m.groups[0].id };
  if (m.procs[0]) return { type: 'proc', id: m.procs[0].pid };
  return null;
}

let lastQ = null;
// Results list under the field, best match first (Calls `find_items`, Settings `found`). In rows:
// the matching apps in an island named "Apps" with their count at its end, then the matching
// processes in one named "Processes" (Packages `group_label`). In the short band over the keys
// they are one run of cells in columns, with no room for labels.
export function renderResults(pane, ctx) {
  const { P } = ctx;
  const m = matches(ctx.t);
  const columns = P.keys?.mode === 'columns';
  const sig = `${columns}|${P.keys?.cols}|${P.keys?.rows}|${P.table}|${P.shell}`;
  if (pane._sig !== sig) {
    pane.innerHTML = columns ? '<div class="results-grid"></div>'
      : `<div class="pane-in cap"><div class="island clip res-groups"><div class="sec-label"></div><div class="rows res" data-k="groups"></div></div><div class="island clip res-procs"><div class="sec-label"></div><div class="rows res" data-k="procs"></div></div><div class="res-empty"></div></div>`;
    pane._sig = sig;
  }
  const fadeBox = pane.firstElementChild;
  if (S.filter !== lastQ) {
    lastQ = S.filter;
    // Filter results: out 100, in 140 from 140 (brief motion table).
    animate({ key: 'results', from: 0, to: 280, dur: 280, ease: EASE.linear, apply: (v) => { fadeBox.style.opacity = v < 100 ? 1 - EASE.outCubic(v / 100) : v < 140 ? 0 : EASE.outCubic((v - 140) / 140); } });
  }
  const procs = m.procs.slice(0, 60);
  const empty = !m.groups.length && !procs.length;
  // An empty state is one island with one action (Packages `notice`). In the short band over the keys
  // there is no room for it: the field's own Close is right above.
  const emptyHtml = `<div class="island"><div class="empty"><div class="t1">Nothing matches "${esc(S.filter)}"</div><div class="t2">Try a pid or a user.</div>${columns ? '' : '<button class="btn plain" data-act="filter-clear">Clear the filter</button>'}</div></div>`;
  const H = columns ? 48 : P.listRowH;
  const tileSize = columns ? 32 : ctx.touch ? 40 : 32;
  const rowCtx = { ...ctx, m: S.measure, cols: null, keyPrefix: 'r', tileSize };
  const fill = (box, items) => {
    box.style.setProperty('--row-h', `${H}px`);
    box.style.setProperty('--tile', `${tileSize}px`);
    box.style.setProperty('--vw', `${S.measure === 'mem' ? 72 : 60}px`);
    reconcile(box, items, (x) => (x.g ? 'g' + x.g.id : 'p' + x.p.pid), () => createRow(), (el, x) => {
      if (x.g) updateGroupRow(el, x.g, { ...rowCtx, twoLines: !columns });
      else updateProcRow(el, x.p, { depth: 0, guides: [] }, { ...rowCtx, tileSize: 0 });
      if (columns) { el.querySelector('.second').style.display = 'none'; el.classList.add('one'); }
    });
  };
  if (columns) {
    const box = pane.querySelector('.results-grid');
    if (empty) { box._empty = true; setHtml(box, emptyHtml); return m; }
    if (box._empty) { box.innerHTML = ''; box._empty = false; box._h = null; }
    const cellW = (P.W - 2 * P.edge - (P.keys.cols - 1) * P.gap) / P.keys.cols;
    box.style.gridTemplateRows = `repeat(${P.keys.rows}, 48px)`;
    box.style.gridAutoColumns = `${cellW}px`;
    fill(box, [...m.groups.map((g) => ({ g })), ...procs.map((p) => ({ p }))]);
    return m;
  }
  setHtml(pane.querySelector('.res-empty'), empty ? emptyHtml : '');
  for (const [k, items, name] of [['groups', m.groups.map((g) => ({ g })), 'Apps'], ['procs', procs.map((p) => ({ p })), 'Processes']]) {
    const island = pane.querySelector(`.res-${k}`);
    island.hidden = !items.length;
    const n = k === 'procs' ? m.procs.length : items.length;
    setHtml(island.querySelector('.sec-label'), `<span class="sl-name">${name}</span><span class="sl-total">${n}</span>`);
    fill(island.querySelector('.rows'), items);
  }
  return m;
}

export { html };
