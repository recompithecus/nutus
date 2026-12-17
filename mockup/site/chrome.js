// PROTOTYPE — what stays in place.
// Phone (Calls `top_area`): on a tab the top holds the tab's search bar, a glass
// group, and the round menu button, INSET apart; a tab without search shows only
// the button. The search field is that bar while it is in use, with Close at its
// end. The anchored tab bar (Packages and Calls `tab_bar`) and the keyboard stand-in.
// Desk from 800 wide: Settings' wide layout, a 320 list at the left: the search
// field and More in its top row, the views in its island. Under 800 a desk
// window takes the phone's layout, as Settings' narrow window does.
import { S } from './state.js?v=r6a';
import { K } from './plan.js?v=r6a';
import { matches, countText } from './filter.js?v=r6a';
import { GROUPS } from './data.js?v=r6a';
import { renderOsk } from './keyboard.js?v=r6a';
import { oskKey } from './controller.js?v=r6a';
import { iconButton, setHtml } from './ui.js?v=r6a';
import { icon } from './icons.js?v=r6a';
import { esc } from './format.js?v=r6a';
import { M, EASE, animate, reduced } from './motion.js?v=r6a';

const TITLE = { apps: 'Apps', processes: 'Processes', graphs: 'Graphs' };
const ICON = { apps: 'apps', processes: 'tree', graphs: 'graph' };
const MORE = () => iconButton('more', 'More', 'data-act="more-menu"');

// Calls' search bar (`search_bar`: glyph 22 at 16, gap 10, pr 16, or 4 with its Close).
// At rest it says what it filters; in use it is the field: what was typed, the
// count, and Close at its end (ends the search and clears it).
function searchGroup(ctx, pointer, desk) {
  const using = S.typing || !!S.filter;
  const txt = `${esc(S.filter)}${S.typing ? '<i class="caret"></i>' : ''}${S.filter ? '' : `<span class="ph">${desk ? 'Filter' : 'Filter apps and processes'}</span>`}`;
  const count = S.filter ? `<span class="count">${countText(matches(ctx.t))}</span>` : '';
  let end = '';
  if (!desk && using) end = iconButton('close', 'Close the filter', 'data-act="filter-close"');
  else if (desk && S.filter) end = iconButton('close', 'Clear the filter', 'data-act="filter-clear"');
  else if (desk && pointer === 'mouse') end = '<span class="kbd">/</span>';
  return `<div class="tgroup search${end.startsWith('<button') ? ' using' : ''}" data-act="filter" role="search">${icon('search', 22)}<span class="txt">${txt}</span>${count}${end}</div>`;
}

// The phone's top: the search bar and the round menu button, and a key that
// changes when the kind of content does (the groups fade what they hold).
function phoneContents(ctx, pointer) {
  const using = S.typing || !!S.filter;
  const bar = S.tab !== 'graphs' || using;
  const menu = `<div class="tgroup round">${MORE()}</div>`;
  return [bar ? (using ? 'field' : 'bar') : 'menu', `${bar ? searchGroup(ctx, pointer, false) : '<span class="grow"></span>'}${menu}`];
}

// A glass group stays in place and fades what it holds (lib.rs motion; Packages
// `top_group`): out over GROUP_OUT, in over GROUP_IN from GROUP_IN_DELAY.
// The old contents are held until the new ones come.
const fade = { key: null, held: null };
function crossFade(t, key, inner, invalidate) {
  if (fade.key === null) fade.key = key;
  if (key !== fade.key) {
    fade.key = key;
    fade.held = reduced() ? null : (t._h ?? '');
    const total = M.GROUP_IN_DELAY + M.GROUP_IN;
    animate({ key: 'group', from: 0, to: total, dur: total, ease: EASE.linear, apply: (v) => {
      if (v >= M.GROUP_IN_DELAY && fade.held !== null) { fade.held = null; invalidate(); }
      const o = v < M.GROUP_OUT ? 1 - EASE.outCubic(v / M.GROUP_OUT) : v < M.GROUP_IN_DELAY ? 0 : EASE.outCubic((v - M.GROUP_IN_DELAY) / M.GROUP_IN);
      if (o >= 1) t.style.removeProperty('--co'); else t.style.setProperty('--co', o.toFixed(3));
    } });
  }
  setHtml(t, fade.held ?? inner);
}

// Desk from 800: Settings' wide list. Its top row (56 high, INSET from the list's sides) holds the
// search field, filled, 40 high (Settings `home_top`), with Clear at its end while it holds text; More
// follows it (an icon button, as Settings' narrow top holds Search). The field stays while in use.
function wideTop(ctx, pointer) {
  const txt = `${esc(S.filter)}${S.typing ? '<i class="caret"></i>' : ''}${S.filter ? '' : '<span class="ph">Filter</span>'}`;
  const count = S.filter ? `<span class="count">${countText(matches(ctx.t))}</span>` : (pointer === 'mouse' ? '<span class="kbd">/</span>' : '');
  const clear = S.filter ? iconButton('close', 'Clear the filter', 'data-act="filter-clear"') : '';
  return `<div class="field wide-field" data-act="filter" role="search">${icon('search', 22)}<span class="txt">${txt}</span>${count}</div>${clear}${MORE()}`;
}

export function renderTop(E, P, ctx, pointer) {
  const t = E.top;
  if (P.shape !== 'full') { t.hidden = true; return; }
  t.hidden = false;
  Object.assign(t.style, { left: `${P.top.x}px`, top: `${P.top.y}px`, width: `${P.top.w}px`, height: `${P.top.h}px` });
  const wide = P.commands === 'sidebar';
  t.classList.toggle('wide-top', wide);
  if (wide) { setHtml(t, wideTop(ctx, pointer)); return; }
  const [key, inner] = phoneContents(ctx, pointer);
  crossFade(t, key, inner, ctx.invalidate);
}

// The views in Settings' wide list: one island of rows (`nav_row` beside a page: the 33 tile on the
// control fill, 12 from the side, 4 above and below, title and a line of what the view holds); the
// shown view's row filled with the control fill and marked by a 3-wide accent bar at 4 from its side
// (`page_row`); a hairline between rows from the text's edge.
export function renderNav(E, P, ctx) {
  const n = E.nav;
  n.hidden = P.shape !== 'full' || P.nav !== 'sidebar';
  if (n.hidden) return;
  Object.assign(n.style, { left: `${K.INSET}px`, top: `${P.navTop}px`, width: `${P.sidebar.w - 2 * K.INSET}px` });
  const sum = navSummary(ctx);
  setHtml(n, P.tabList.map((v) => `<button class="nrow${v === S.tab ? ' on' : ''}" data-act="tab" data-v="${v}" aria-current="${v === S.tab ? 'page' : 'false'}"><span class="ntile">${icon(ICON[v], 19)}</span><span class="ntext"><span class="nt">${TITLE[v]}</span><span class="nd">${sum[v]}</span></span></button>`).join(''));
}
// What each view holds, said once in its row (Settings' rows say what their page found).
function navSummary(ctx) {
  const s = ctx.sample;
  if (!s || ctx.loading) return { apps: 'Loading', processes: 'Loading', graphs: 'Loading' };
  const open = GROUPS.filter((g) => g.section === 'open' && s.groups.has(g.id)).length;
  return { apps: `${open} open, ${s.groups.size} in all`, processes: `${s.procs.size} processes`, graphs: `CPU ${Math.round(s.phone.cpu)}%, memory ${Math.round(s.phone.memPct)}%` };
}

// mobile::ScrollAway (lib.rs): on the phone the top leaves with the content
// as it scrolls on, one to one, and comes back the same way as soon as it scrolls
// back, wherever the list is. It stays while the filter is in use.
const SHADOW_REACH = 24; // the shadow (y 4, blur 17) leaves too
const away = { pane: null, last: 0, by: 0 };
export function followScroll(E, P, pane) {
  const stay = P.nav === 'sidebar' || P.shape !== 'full' || S.typing || !!S.filter || !pane;
  const offset = Math.max(0, pane?.scrollTop ?? 0);
  if (stay || pane !== away.pane) away.by = 0;
  else away.by = Math.max(0, Math.min(P.top.h + SHADOW_REACH, offset, away.by + offset - away.last));
  away.pane = pane;
  away.last = offset;
  const s = E.top.style;
  s.translate = away.by ? `0 ${-away.by}px` : '';
  s.clipPath = away.by ? `inset(${away.by}px -40px -60px -40px)` : '';
  return away.by;
}

// The tab bar (Packages `tab_bar`): full width from the bottom edge, the gesture zone under
// the tabs, the shown tab's icon on the accent pill. The pill slides along with
// the screens: SLIDE 300 ms, decelerate.
export function renderTabbar(E, P) {
  const tb = E.tabbar;
  tb.hidden = P.tabs !== 'bottom' || P.shape !== 'full';
  if (tb.hidden) return;
  tb.style.height = `${K.TAB_BAR + P.insetBottom}px`;
  tb.style.bottom = `${P.footerH ?? 0}px`;
  const list = [['apps', 'Apps', 'apps'], ['processes', 'Processes', 'tree'], ['graphs', 'Graphs', 'graph']].filter(([v]) => P.tabList.includes(v));
  const i = list.findIndex(([v]) => v === S.tab);
  const cell = P.W / list.length;
  const x = i * cell + (cell - 56) / 2;
  const place = (v) => { tb._x = v; const p = tb.querySelector('.pill'); if (p) p.style.left = `${v}px`; };
  setHtml(tb.querySelector('.tabs'), `<span class="pill"></span>${list.map(([v, l, ic]) =>
    `<button class="${v === S.tab ? 'on' : ''}" data-tab="${v}" role="tab" aria-selected="${v === S.tab}"><span class="ico">${icon(ic, 20)}</span>${l}</button>`).join('')}`);
  if (tb._to == null || tb._w !== P.W) { tb._to = x; tb._w = P.W; place(x); return; }
  if (tb._to !== x) {
    const from = tb._x ?? tb._to;
    tb._to = x;
    animate({ key: 'pill', from, to: x, dur: M.SLIDE, ease: EASE.decelerate, apply: place });
  }
  place(tb._x ?? x);
}

// The keyboard stand-in. The app is told only its height (bottom_inset); nothing is
// laid out around the split halves, so the middle strip shows the app beneath.
export function renderOskLayer(E, P, h, up) {
  const on = up && P.keys;
  E.osk.hidden = !on;
  if (!on) return;
  renderOsk(E.osk, P.keys, (k) => oskKey(k, h));
}
