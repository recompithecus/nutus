// PROTOTYPE — ?guides=1: draws the layout's sources over the live app, so it
// can be judged on the phone (SKILL-ALIGN.md). Everything is in app units.
//   grey grid   every 2 units, darker every 6 (INSET)
//   orange      the zones and lines, each named with its value and its source in
//               upstream's code: phone: the status strip (system insets), INSET 6,
//               the top group at the strip + 6 and 56 high, CONTENT_EDGE 12, the
//               first island ISLAND_GAP 10 under it (content_top), the tab bar 52,
//               the gesture zone 41.1, the last island INSET clear (content_bottom);
//               desk from 800: Settings' 320 list, its 56 top row, the page pane's
//               INSET and the 960 page centred in it
//   cyan        each surface's edge, with its corner radius written at its corner
//   magenta     a list's alignment lines: tile edge, text edge, value edge, meter start
//   yellow      the name's line box in each row; the value must sit in it
// Nothing here takes a pointer; it redraws as the app moves.

const NS = 'http://www.w3.org/2000/svg';
const SURFACES = '.island, .tgroup, .navcard, .tabbar, .bsheet, .side, .confirm, .menu, .lift-group, .tune:not([hidden]), .strip .cell, .fnote, .chip';

export function installGuides(app) {
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('class', 'guides-layer');
  svg.setAttribute('aria-hidden', 'true');
  app.append(svg);
  let last = 0;
  const loop = (now) => {
    if (now - last > 120) { last = now; draw(app, svg); }
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
}

const shown = (el) => { const b = el.getBoundingClientRect(); return b.width > 0 && b.height > 0 && !el.closest('[hidden]'); };
const r1 = (v) => Math.round(v * 100) / 100;

function draw(app, svg) {
  const Z = parseFloat(app.style.zoom) || 1;
  const A = app.getBoundingClientRect();
  const W = A.width / Z, H = A.height / Z;
  const P = window.app?.plan?.();
  const r = (el) => { const b = el.getBoundingClientRect(); return { l: (b.left - A.left) / Z, t: (b.top - A.top) / Z, r: (b.right - A.left) / Z, b: (b.bottom - A.top) / Z }; };
  const out = [];
  const line = (x1, y1, x2, y2, c, dash = '') => out.push(`<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" class="${c}"${dash ? ` stroke-dasharray="${dash}"` : ''}/>`);
  const box = (x, y, w, h, c, dash = '') => w > 0 && h > 0 && out.push(`<rect x="${x}" y="${y}" width="${w}" height="${h}" class="${c}"${dash ? ` stroke-dasharray="${dash}"` : ''}/>`);
  const text = (x, y, s, c = 'gt', anchor = 'start') => out.push(`<text x="${x}" y="${y}" class="${c}" text-anchor="${anchor}">${s}</text>`);
  const hline = (y, label, right = false) => { line(0, y, W, y, 'gl', '4 3'); text(right ? W - 4 : 4, y - 2, label, 'gt', right ? 'end' : 'start'); };
  const vline = (x, label, y = 14) => { line(x, 0, x, H, 'gl', '4 3'); if (label) text(x + 3, y, label); };
  svg.setAttribute('viewBox', `0 0 ${W} ${H}`);
  svg.setAttribute('width', W);
  svg.setAttribute('height', H);
  for (let x = 0; x <= W; x += 2) line(x, 0, x, H, x % 6 ? 'g4' : 'g8');
  for (let y = 0; y <= H; y += 2) line(0, y, W, y, y % 6 ? 'g4' : 'g8');
  if (P && P.shape === 'full' && P.nav !== 'sidebar') phoneLines(P, W, H, hline, vline);
  if (P && P.shape === 'full' && P.nav === 'sidebar') deskLines(app, P, W, H, r, hline, vline);
  for (const el of app.querySelectorAll(SURFACES)) {
    if (!shown(el) || el.closest('.guides-layer')) continue;
    const b = r(el);
    box(b.l, b.t, b.r - b.l, b.b - b.t, 'sf');
    const rad = parseFloat(getComputedStyle(el).borderTopLeftRadius) || parseFloat(getComputedStyle(el).borderTopRightRadius) || 0;
    if (!el.matches('.chip') && b.b - b.t > 20) text(b.l + 3, b.t + 10, `r ${rad >= Math.min(b.r - b.l, b.b - b.t) / 2 - 0.5 ? 'round' : r1(rad)}`, 'rt');
  }
  rowLines(app, r, H, line, box);
  svg.innerHTML = out.join('');
}

const n1 = (v) => `${Math.round(v * 10) / 10}`;
function phoneLines(P, W, H, hline, vline) {
  vline(P.top.x, 'INSET 6 (lib.rs)', 30);
  vline(W - P.top.x, '');
  vline(P.edge, 'CONTENT_EDGE 12 (mobile)', 44);
  vline(W - P.edge, '');
  if (P.insetTop) hline(P.insetTop, `status strip ${n1(P.insetTop)}: 34 lp at the client scale (system insets)`);
  hline(P.top.y, `top group: strip + INSET (Calls top_area)`, true);
  hline(P.top.y + P.top.h, 'GROUP_HEIGHT 56', true);
  hline(P.contentTop, 'first island: ISLAND_GAP 10 under it (content_top)');
  if (P.keys) hline(P.keys.bandBottom, `keyboard: only its height, ${n1(P.keys.h)} (bottom_inset)`, true);
  else {
    hline(P.barsTop, 'TAB_BAR 52 (Packages tab_bar)', true);
    if (P.insetBottom) hline(H - P.insetBottom, 'GESTURE_INSET 41.1', true);
  }
  hline(H - (P.padBottom ?? 6), 'last island: INSET clear (content_bottom)');
}

function deskLines(app, P, W, H, r, hline, vline) {
  vline(P.sidebar.w, `Settings SIDEBAR_WIDTH ${P.sidebar.w}`, 30);
  vline(P.top.x, 'INSET 6', 44);
  hline(P.top.h, 'top row GROUP_HEIGHT 56 (home_top)', false);
  const pane = app.querySelector('.pane:not([hidden])');
  const col = pane?.querySelector('.pane-in');
  if (col && shown(col)) {
    const c = r(col);
    vline(c.l, `page ${Math.round(c.r - c.l)} (DETAIL_MAX_WIDTH 960, centred)`, 58);
    vline(c.r, '');
    vline(P.mainX + P.inset, 'pane INSET 6 (wide_scroll)', 72);
    hline(P.contentTop, 'page top: INSET (wide_scroll pt)', true);
  }
  if (P.reveal) hline(P.contentTop, `the docs' reveal gap (Tune): ${P.reveal}`, true);
  if (P.footerH) hline(H - P.footerH, 'footer: canvas, full width (the docs; no app has one)');
}

function rowLines(app, r, H, line, box) {
  for (const rows of app.querySelectorAll('.island .rows, .results-grid, .vlist')) {
    if (!shown(rows)) continue;
    const pane = rows.closest('.pane');
    const P = pane ? r(pane) : { t: 0, b: H };
    for (const bar of app.querySelectorAll('.tabbar, .osk .half, .foot')) if (shown(bar)) P.b = Math.min(P.b, r(bar).t);
    const R0 = r(rows);
    const R = { ...R0, t: Math.max(R0.t, P.t), b: Math.min(R0.b, P.b) };
    if (R.b <= R.t) continue;
    const first = [...rows.querySelectorAll('.row:not(.more-row)')].find(shown);
    if (!first) continue;
    const F = r(first.querySelector('.fg') ?? first);
    const pad = parseFloat(getComputedStyle(first.querySelector('.fg') ?? first).paddingRight) || 16;
    const tile = first.querySelector('.tile');
    const name = first.querySelector('.name');
    if (tile) line(r(tile).l, R.t, r(tile).l, R.b, 'al');
    if (name) line(r(name).l, R.t, r(name).l, R.b, 'al');
    line(F.r - pad, R.t, F.r - pad, R.b, 'al');
    const track = first.querySelector('.track');
    if (track && shown(track)) line(r(track).l, R.t, r(track).l, R.b, 'al', '2 2');
    for (const row of rows.querySelectorAll('.row:not(.more-row)')) {
      const n = row.querySelector('.name');
      if (!n || !shown(n)) continue;
      const N = r(n), G = r(row);
      if (N.t < R.t || N.b > R.b) continue;
      box(G.l, N.t, G.r - G.l, N.b - N.t, 'lb');
      const t = row.querySelector('.tile');
      if (t) { const T = r(t); box(T.l, T.t, T.r - T.l, T.b - T.t, 'tb'); }
    }
  }
}
