// PROTOTYPE — asama process manager mock-up. Boot, size, plan, render loop.
// On the phone the page IS the app at true size: the app element is laid
// out in app units and zoomed to the screen's lp. One unit is denial-look's
// APP_ZOOM 0.9 × the apps scale of Simon's theme (1.25): 1.125 lp, as Denial
// draws an app's window (deniald app_scale.rs) and the app lays itself out.
import { S, params, load, save } from './state.js?v=r6a';
import { plan, C, K } from './plan.js?v=r6a';
import { LOOK, applyLook } from './look.js?v=r6a';
import { UNITS } from './units.js?v=r6a';
import { sampleCached, history } from './data.js?v=r6a';
import { now, onFrame, animate, cancel, running, M, EASE, reduced } from './motion.js?v=r6a';
import { stepClosing, onChange } from './actions.js?v=r6a';
import { renderApps } from './apps.js?v=r6a';
import { renderTree, procOrder, scrollProcIntoView } from './tree.js?v=r6a';
import { renderGraphs } from './graphs.js?v=r6a';
import { renderResults } from './filter.js?v=r6a';
import { mountOverlay, renderOverlay } from './overlay.js?v=r6a';
import { oskGeometry } from './keyboard.js?v=r6a';
import { installGestures } from './gestures.js?v=r6a';
import { installKeys } from './keys.js?v=r6a';
import { installClicks, oskKey } from './controller.js?v=r6a';
import { buildTune } from './tune.js?v=r6a';
import { renderTop, renderTabbar, renderOskLayer, renderNav, followScroll } from './chrome.js?v=r6a';
import { renderFooter } from './footer.js?v=r6a';
import { html, onSegmentMove } from './ui.js?v=r6a';


let E, dims, P, tune, h, label = null, smallMod = null;
let dirty = true, lastN = -1, resortReq = true, shownTab = S.tab, histN = null, histCache = null;
let footH = 0; // the desk footer's measured height, an input to plan()
let riseNext = null; // a desk page that arrived: its islands rise in after it is drawn

function touchDevice() {
  return matchMedia('(pointer: coarse)').matches || (navigator.maxTouchPoints > 0 && Math.min(screen.width, screen.height) < 600);
}

// Which of Denial's shells the window is under (docs/PHONE_AND_MONITOR.md): on
// the phone's panel the mobile shell reserves the status strip and the
// gesture zone; a window on a desk gets no insets (MOBILE_APP_INSETS.md).
const shellOf = (insets) => params.get('shell') ?? (insets ? 'phone' : 'desk');

// One app unit in the screen's lp, and the phone's output scale (units.js).
const UNIT = UNITS.unit, OUTPUT_SCALE = UNITS.outputScale;

// The window in lp, the scale to screen px, the pointer, the insets and the shell.
function measure() {
  const pw = +params.get('w'), ph = +params.get('h');
  const forced = params.get('pointer');
  if (pw && ph) {
    const embed = params.has('embed');
    const fit = embed ? innerWidth / pw : Math.min(1, (innerWidth - 24) / pw, (innerHeight - 40) / ph);
    const pointer = forced ?? (pw >= 1200 ? 'mouse' : 'touch');
    const insets = params.has('insets') ? params.get('insets') !== '0' : pointer === 'touch';
    return { lpW: pw, lpH: ph, fit, pointer, insets, shell: shellOf(insets), preview: !embed };
  }
  const touch = touchDevice();
  const s = touch ? OUTPUT_SCALE / (window.devicePixelRatio || OUTPUT_SCALE) : 1;
  const pointer = forced ?? (touch ? 'touch' : 'mouse');
  const insets = params.has('insets') ? params.get('insets') !== '0' : touch;
  return { lpW: innerWidth / s, lpH: innerHeight / s, fit: s, pointer, insets, shell: shellOf(insets), preview: false };
}

function relayout() {
  dims = measure();
  dims.W = dims.lpW / UNIT;
  dims.H = dims.lpH / UNIT;
  dims.zoom = UNIT * dims.fit;
  const W = dims.W, H = dims.H;
  const zoom = dims.zoom;
  Object.assign(E.app.style, { width: `${W}px`, height: `${H}px`, zoom: String(zoom) });
  E.app.classList.toggle('pointer', dims.pointer === 'mouse');
  E.app.classList.toggle('desk', dims.shell === 'desk');
  document.body.classList.toggle('desk', dims.shell === 'desk');
  S.shell = dims.shell;
  E.root.classList.toggle('previewing', dims.preview);
  if (dims.preview) {
    E.app.style.left = `${Math.max(0, (innerWidth - W * zoom) / 2) / zoom}px`;
    E.app.style.top = `${30 / zoom}px`;
    if (!label) { label = html('<div class="preview-label"></div>'); E.root.appendChild(label); }
    label.innerHTML = `<b>${dims.lpW} × ${dims.lpH} lp</b> (${Math.round(W)} × ${Math.round(H)} app units at ${UNIT} lp), ${dims.shell} shell, shown at ${Math.round(dims.fit * 100)}%, ${dims.pointer}. <a style="color:var(--accent)" href="?view=ladder">Ladder</a>`;
  }
  dirty = true;
}

// The phone shell's insets in app units: the status strip, 34 of the screen's lp, reaches the app
// through the system insets at its scale (gpui under_status_bar); the gesture zone is
// mobile::GESTURE_INSET, as every app uses it.
const insetTop = () => (dims.insets ? K.STATUS_LP / UNIT : 0);
const insetBottom = () => (dims.insets ? K.GESTURE_INSET : 0);
// The keyboard is the shell's, sized in the screen's lp; the app knows only its height, in its units.
function keysGeo() {
  const g = oskGeometry(dims.lpW, dims.lpH, insetBottom() * UNIT);
  return { ...g, h: g.h / UNIT, halfW: g.halfW / UNIT, midW: g.midW / UNIT, pad: (g.pad ?? 0) / UNIT };
}
// The on-screen keyboard shows only on the phone; a field on a desk never opens it (PHONE_AND_MONITOR.md, Input).
const keysUp = () => S.typing && dims.pointer === 'touch' && dims.shell === 'phone';

function makePlan() {
  const W = dims.W, H = dims.H;
  const geo = keysUp() ? keysGeo() : null;
  return plan(W, H, S.T, { pointer: dims.pointer, shell: dims.shell, insetTop: insetTop(), insetBottom: insetBottom(), keys: geo, sheetOpen: !!S.sheet, typing: S.typing, hiddenCols: S.hiddenCols, footerH: footH });
}

function placePanes() {
  const sideW = P.sideOpen ? C.SIDE_SHEET_W + K.ISLAND_GAP : 0;
  const wide = P.nav === 'sidebar' && P.shape === 'full';
  // Phone: a screen starts at the top group's upper edge. Content passes under the group, the bars and
  // the gesture zone; its first island is ISLAND_GAP under the group (content_top), its last INSET
  // clear of the bars or the keys (content_bottom).
  // Desk from 800: Settings' page pane beside the 320 list, padded INSET (wide_scroll), the page at
  // most 960 and centred in it (style: .wide .pane-in).
  const paneTop = P.shape !== 'full' ? 0 : P.paneTop;
  const padTop = P.contentTop - paneTop, padBottom = P.padBottom ?? K.INSET;
  for (const el of [...Object.values(E.panes), E.results]) {
    const h = P.H - paneTop - (wide ? P.footerH : 0);
    if (wide) Object.assign(el.style, { left: `${P.mainX}px`, top: `${paneTop}px`, width: `${P.mainW}px`, height: `${h}px`, paddingTop: `${padTop}px`, paddingBottom: `${padBottom}px`, paddingLeft: `${K.INSET}px`, paddingRight: `${K.INSET}px` });
    else Object.assign(el.style, { left: `${P.mainX}px`, top: `${paneTop}px`, width: `${P.W - P.mainX - sideW}px`, height: `${h}px`, paddingTop: `${padTop}px`, paddingBottom: `${padBottom}px`, paddingLeft: '', paddingRight: '' });
    el.classList.toggle('wide', wide);
    el.style.setProperty('--reveal', '0px');
    el.style.setProperty('--sheet-min', '0px');
  }
  E.graphsCol.hidden = P.graphs !== 'column';
  if (P.graphs === 'column') Object.assign(E.graphsCol.style, { left: '0px', top: `${paneTop}px`, width: `${P.mainX}px`, height: `${P.H - paneTop}px`, paddingTop: `${padTop}px`, paddingBottom: `${padBottom}px` });
  E.app.style.setProperty('--fill-alpha', S.T.fillAlpha);
  E.app.dataset.mark = S.T.shareMark;
  followPane();
}

// What follows the shown pane's scroll: on the phone the top group leaves with the content
// (chrome.js followScroll), and a table's header then sticks that much higher; on a desk in the
// contract's layout the graph column rides up with the sheet until the gap is gone.
function followPane() {
  if (!P) return;
  const pane = S.filter.trim() ? E.results : E.panes[shownTab];
  const by = followScroll(E, P, pane);
  // A table's header sticks at the viewport's top edge on a desk; on the phone under the top group,
  // and higher by as much as the group has left.
  const lift = P.nav === 'sidebar' ? 0 : Math.min(by, Math.max(0, P.contentTop - P.top.y));
  E.app.style.setProperty('--away', `${lift}px`);
}

// Desk from 800 (Settings `wide_layout`, arrival `fading` and `rising`): the page that leaves fades
// out over OUT 160; then the arriving page's islands rise in, the nearest first: IN 240, IN_RISE 17,
// IN_STEP 18 apart (at most 12), decelerate. The list stays. A change made during the fade resolves
// to the latest tab; going back to the tab that is leaving cancels it. What leaves takes no input.
function riseIn(pane) {
  const items = [...pane.querySelectorAll(':scope > .pane-in > *')];
  items.forEach((el, i) => animate({ key: 'rise-' + i, from: 0, to: 1, delay: M.IN_STEP * Math.min(i, 12), dur: M.IN, ease: EASE.decelerate,
    apply: (v) => { el.style.opacity = v >= 1 ? '' : v; el.style.translate = v >= 1 ? '' : `0 ${(1 - v) * M.IN_RISE}px`; } }));
}
function fadePanes() {
  const out = E.panes[shownTab];
  const content = (pane) => pane.firstElementChild;
  for (const [k, el] of Object.entries(E.panes)) el.hidden = k !== shownTab;
  if (S.tab === shownTab) {
    if (running('tabs')) { cancel('tabs'); out.style.pointerEvents = ''; if (content(out)) content(out).style.opacity = ''; }
    return;
  }
  if (running('tabs')) return;
  out.style.pointerEvents = 'none';
  animate({ key: 'tabs', from: 1, to: 0, dur: M.OUT, ease: EASE.outCubic, apply: (v) => { if (content(out)) content(out).style.opacity = v; },
    done: () => {
      out.hidden = true;
      out.style.pointerEvents = '';
      if (content(out)) content(out).style.opacity = '';
      shownTab = S.tab;
      const inn = E.panes[shownTab];
      inn.hidden = false;
      dirty = true;
      riseNext = inn; // its islands rise once the next frame has drawn them
    } });
}

// Phone: the tabs slide side by side, 300 ms, decelerate, nothing fading.
function switchPanes() {
  const filtering = !!S.filter.trim();
  E.results.hidden = !filtering;
  if (filtering) { for (const p of Object.values(E.panes)) p.hidden = true; return; }
  if (S.tab === 'graphs' && P.graphs === 'column') S.tab = 'apps';
  if (P.nav === 'sidebar') { fadePanes(); return; }
  const from = shownTab, to = S.tab;
  shownTab = to;
  const tabs = ['apps', 'processes', 'graphs'];
  for (const [k, el] of Object.entries(E.panes)) if (k !== from && k !== to) el.hidden = true;
  E.panes[to].hidden = false;
  if (from === to || !E.panes[from]) return;
  const dir = Math.sign(tabs.indexOf(to) - tabs.indexOf(from));
  const out = E.panes[from], inn = E.panes[to], w = P.W;
  out.hidden = false;
  animate({ key: 'tabs', from: 0, to: 1, dur: M.SLIDE, ease: EASE.decelerate,
    apply: (v) => { out.style.translate = `${-dir * w * v}px 0`; inn.style.translate = `${dir * w * (1 - v)}px 0`; },
    done: () => { out.hidden = shownTab !== from; out.style.translate = ''; inn.style.translate = ''; } });
}

function histFor(n, len) {
  const k = `${n}|${len}|${S.gone.size}`;
  if (histN !== k) {
    histN = k;
    histCache = { cpu: history(n, len, (p) => p.cpu, S.gone), gpu: history(n, len, (p) => p.gpu, S.gone), mem: history(n, len, (p) => p.memPct, S.gone) };
  }
  return histCache;
}

function ctxAt(t) {
  const n = Math.floor(t / S.T.tickMs);
  const sample = sampleCached(n, S.gone);
  const loading = S.stress === 'loading' || t < S.T.tickMs;
  const len = (S.T.sparkSeconds * 1000 / S.T.tickMs) | 0;
  const hist = loading ? { cpu: [], gpu: [], mem: [] } : histFor(n, len);
  return { P, t, n, sample, loading, hist, touch: dims.pointer === 'touch', app: E.app, zoom: dims.zoom, ui: S.ui ?? (S.ui = {}), invalidate: () => { dirty = true; } };
}

function render(t) {
  P = makePlan();
  // The footer's height comes from what it holds: draw it, measure it, and plan again if it changed.
  renderFooter(E.foot, P, t);
  // A short status ("Hades closed") passes over the foot of the sheet for 1.8 s; only what stays
  // (a close under way, an error) takes room from the content.
  const passing = E.foot.querySelector('.fnote.status');
  const stays = !E.foot.hidden && E.foot.querySelector('.fnote:not(.status)');
  const fh = stays ? Math.ceil(E.foot.offsetHeight - (passing ? passing.offsetHeight + 24 : 0)) : 0;
  if (fh !== footH) { footH = fh; P = makePlan(); }
  placePanes();
  const ctx = ctxAt(t);
  ctx.resort = resortReq || (t - S.lastSort >= S.T.resortMs && t >= S.holdUntil && !S.fingerDown);
  if (ctx.resort) { S.lastSort = t; resortReq = false; }
  switchPanes();
  renderTop(E, P, ctx, dims.pointer);
  renderNav(E, P, ctx);
  renderTabbar(E, P);
  renderOskLayer(E, P, h, keysUp());
  if (P.shape !== 'full') { renderSmall(ctx); return; }
  E.app.querySelector('.smallshape')?.remove();
  if (S.filter.trim()) renderResults(E.results, ctx);
  else {
    if (!E.panes.apps.hidden) renderApps(E.panes.apps, ctx);
    if (!E.panes.processes.hidden) renderTree(E.panes.processes, ctx);
    if (!E.panes.graphs.hidden) renderGraphs(E.panes.graphs, ctx);
  }
  if (P.graphs === 'column') renderGraphs(E.graphsCol, ctx, true);
  if (riseNext) { riseIn(riseNext); riseNext = null; }
  renderOverlay(ctx);
  if (S.tune) tune.refresh(P);
}

function renderSmall(ctx) {
  for (const p of [...Object.values(E.panes), E.results]) p.hidden = true;
  if (!smallMod) { import('./small.js?v=r6a').then((m) => { smallMod = m; dirty = true; }); return; }
  smallMod.renderSmall(E.app, ctx);
  renderOverlay(ctx);
}

// Launch: the top group fades in (GROUP_FADE 160); islands rise in, 120 + 45·i, 380 (lib.rs motion).
// A desk launches as Settings does (arrival `item`): the same rise.
function launch() {
  if (reduced()) return;
  animate({ key: 'launch-top', at: 0, from: 0, to: 1, dur: M.OUT, apply: (v) => { E.top.style.opacity = v; } });
  const items = [...E.app.querySelectorAll('.navcard:not([hidden]), .pane:not([hidden]):not(.results) .pane-in > *, .graphs-col:not([hidden]) .pane-in > *')];
  items.forEach((el, i) => animate({ key: 'launch-' + i, at: 0, delay: M.LAUNCH_DELAY + M.LAUNCH_STEP * Math.min(i, 8), from: 0, to: 1, dur: M.LAUNCH, ease: EASE.outCubic,
    apply: (v) => { el.style.opacity = v; el.style.translate = v >= 1 ? '' : `0 ${(1 - v) * M.LAUNCH_RISE}px`; } }));
}

function rowsInView() {
  if (S.filter.trim()) return [...E.results.querySelectorAll('.row')].map((el) => (el.dataset.gid ? { type: 'group', id: el.dataset.gid } : { type: 'proc', id: +el.dataset.pid }));
  if (S.tab === 'processes') return procOrder({ sample: ctxAt(now()).sample }).map((r) => ({ type: 'proc', id: r.pid }));
  return [...E.panes.apps.querySelectorAll('.row[data-gid]')].map((el) => ({ type: 'group', id: el.dataset.gid }));
}
function moveFocus(d) {
  const list = rowsInView();
  if (!list.length) return;
  let i = S.focus ? list.findIndex((r) => r.type === S.focus.type && r.id === S.focus.id) : -1;
  i = Math.max(0, Math.min(list.length - 1, i < 0 ? 0 : i + d));
  S.focus = list[i];
  S.focusVisible = true;
  dirty = true;
  requestAnimationFrame(scrollFocus);
}
function scrollFocus() {
  if (!S.focus) return;
  if (S.focus.type === 'proc' && S.tab === 'processes') { scrollProcIntoView(E.panes.processes, S.focus.id, P.procRowH); dirty = true; return; }
  E.app.querySelector(`.pane:not([hidden]) .row[data-gid="${S.focus.id}"]`)?.scrollIntoView({ block: 'nearest' });
}

// Back / Escape: the innermost first.
function back() {
  if (S.tune) return h.closeTune();
  if (S.menu) S.menu = null;
  else if (S.confirm) S.confirm = null;
  else if (S.lift) S.lift = null;
  else if (S.sheet) h.closeSheet();
  // The keyboard goes first and the field lets go of the focus; the next Back ends the filter and
  // clears it (MOBILE_APP_MATERIALS.md, Keyboard and Back).
  else if (S.typing && keysUp() && S.filter) S.typing = false;
  else if (S.typing || S.filter) { S.typing = false; S.filter = ''; }
  else if (S.tab !== 'apps') h.setTab('apps');
  else if (S.focusVisible) S.focusVisible = false;
  S.holdUntil = now() + S.T.holdMs;
  dirty = true;
}

function helpers() {
  return {
    P: () => P, zoom: () => dims.zoom, invalidate: () => { dirty = true; }, resortNow: () => { resortReq = true; dirty = true; },
    openDetail(type, id) { S.sheet = { type, id }; S.lift = null; S.focus = { type, id }; S.ui = {}; dirty = true; },
    closeSheet() { S.sheet = null; S.holdUntil = now() + S.T.holdMs; dirty = true; requestAnimationFrame(scrollFocus); },
    focusRow(type, id) { S.focus = { type, id }; S.focusVisible = true; dirty = true; },
    showFocus() { if (!S.focusVisible) { S.focusVisible = true; if (!S.focus) moveFocus(0); } },
    moveFocus,
    openFilter() { S.typing = true; S.menu = null; dirty = true; },
    filterChanged() { dirty = true; },
    oskKey: (k) => oskKey(k, h),
    setTab(tab) { if (S.tab !== tab) { S.tab = tab; S.focus = null; } S.menu = null; save(); dirty = true; },
    openMenu(kind, x, y) { S.menu = { kind, x, y }; dirty = true; },
    back,
    openTune() { S.tune = true; E.tune.hidden = false; S.menu = null; tune.refresh(P); },
    closeTune() { S.tune = false; E.tune.hidden = true; save(); dirty = true; },
    tuneChanged() { save(); histN = null; dirty = true; },
    local(e) { const r = E.app.getBoundingClientRect(), z = dims.zoom; return { x: (e.clientX - r.left) / z, y: (e.clientY - r.top) / z }; },
  };
}

// URL parameters that open a state directly (for review and screenshots).
function applyParams() {
  const id = (v) => (/^\d+$/.test(v) ? ['proc', +v] : ['group', v]);
  if (params.has('sheet')) h.openDetail(...id(params.get('sheet')));
  if (params.has('filter')) { S.filter = params.get('filter'); S.typing = true; }
  if (params.has('menu')) S.menu = { kind: params.get('menu') };
  if (params.has('confirm')) { const [type, cid] = id(params.get('confirm')); S.confirm = { type, id: cid, step: params.get('step') ?? 'ask' }; }
  if (params.has('focus')) { S.focus = { type: 'group', id: params.get('focus') }; S.focusVisible = true; }
  if (params.get('tune') === '1') h.openTune();
}

function start() {
  const root = document.getElementById('root');
  root.innerHTML = `<div class="app" tabindex="-1">
    <div class="pane graphs-col" hidden></div>
    <div class="pane apps" data-tab="apps"></div><div class="pane processes" data-tab="processes" hidden></div>
    <div class="pane graphs" data-tab="graphs" hidden></div><div class="pane results" hidden></div>
    <div class="top"></div><nav class="navcard" hidden aria-label="Views"></nav><div class="tabbar" hidden><div class="tabs"></div></div><div class="osk" hidden></div>
    <div class="foot" hidden aria-live="polite"></div>
    <div class="tune" hidden></div></div>`;
  const app = root.querySelector('.app');
  E = {
    root, app, top: app.querySelector('.top'), nav: app.querySelector('.navcard'), tabbar: app.querySelector('.tabbar'), osk: app.querySelector('.osk'), tune: app.querySelector('.tune'), foot: app.querySelector('.foot'),
    panes: { apps: app.querySelector('.pane.apps'), processes: app.querySelector('.pane.processes'), graphs: app.querySelector('.pane.graphs') },
    results: app.querySelector('.pane.results'), graphsCol: app.querySelector('.graphs-col'),
  };
  mountOverlay(app);
  h = helpers();
  onChange(() => { dirty = true; });
  installGestures(app, h);
  installKeys(h);
  installClicks(app, h);
  tune = buildTune(E.tune, h);
  for (const el of [...Object.values(E.panes), E.results]) el.addEventListener('scroll', () => { S.holdUntil = now() + S.T.holdMs; followPane(); }, { passive: true });
  onSegmentMove(() => { dirty = true; });
  shownTab = S.tab; // the tab the page opens on is shown as it is: no slide, no fade
  relayout();
  addEventListener('resize', relayout);
  let launched = false;
  onFrame((t) => {
    stepClosing(t);
    const n = Math.floor(t / S.T.tickMs);
    const busy = S.closing.size || [...S.goneAt.values()].some((at) => t - at < M.VANISH + M.IN + 100) || S.notices.some((x) => t - x.start < M.NOTICE + 2 * M.CHIP_FADE + 50);
    if (!(dirty || n !== lastN || busy || t - S.lastSort >= S.T.resortMs)) return;
    dirty = false;
    lastN = n;
    render(t);
    if (!launched) { launched = true; launch(); }
  });
  window.app = { S, h, plan: () => P, dims: () => dims, unit: UNIT, look: LOOK };
  if (params.get('guides') === '1') import('./guides.js?v=r6a').then((m) => m.installGuides(app));
  if (params.has('demo')) import('./demo.js?v=r6a').then((m) => m.installDemo(app, h));
  applyParams();
}

applyLook();
load();
const view = params.get('view');
if (view === 'ladder') import('./ladder.js?v=r6a').then((m) => m.renderLadder(document.getElementById('root')));
else if (view === 'tile') import('./tile.js?v=r6a').then((m) => m.renderTile(document.getElementById('root')));
else start();
