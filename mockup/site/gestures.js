// PROTOTYPE — touch on the rows (real pointer events): tap → details,
// swipe left → Close (reveal at 35%, commit at 70%, 24 lp dead zone at the
// side edges), long-press 400 ms → lift and actions, pull down 64 at the
// top → filter, drag the bottom sheet down → close.
import { S } from './state.js?v=r6a';
import { UNITS } from './units.js?v=r6a';
import { BY_ID } from './data.js?v=r6a';
import { closeGroup, askConfirm } from './actions.js?v=r6a';
import { animate, SPRINGS, rubber, now } from './motion.js?v=r6a';
import { sheetDrag, sheetRelease } from './overlay.js?v=r6a';

const LONG_PRESS = 400, SLOP = 10, PULL = 64;

let app, h;
let g = null; // the row gesture in progress
let revealed = null; // a row left open at its reveal
let sd = null; // the sheet drag in progress

const local = (e) => {
  const r = app.getBoundingClientRect(), z = h.zoom();
  return { x: (e.clientX - r.left) / z, y: (e.clientY - r.top) / z };
};

function setX(row, x) {
  const fg = row.querySelector('.fg');
  fg._x = x;
  fg.style.translate = x ? `${x}px 0` : '';
  const frac = -x / (row.offsetWidth || 1);
  const rv = S.T.swipeReveal / 100;
  row.querySelector('.swipe-close').style.opacity = String(Math.max(0, Math.min(1, (frac - rv * 0.6) / (rv * 0.4))));
}
function settle(row, to, v0 = 0) {
  const from = row.querySelector('.fg')._x ?? 0;
  animate({ key: 'swipe-' + row.dataset.key, from, to, v0, spring: SPRINGS.BOUNCY, apply: (v) => setX(row, v) });
}
function closeRevealed() {
  if (revealed) { settle(revealed, 0); revealed = null; }
}

function down(e) {
  if (e.button > 0) return;
  const sheet = e.target.closest('.bsheet');
  if (sheet) { sheetDown(e, sheet); return; }
  const row = e.target.closest('.row');
  const pane = e.target.closest('.pane');
  if (!row || !pane || e.target.closest('button:not(.fg)') || row.classList.contains('more-row')) {
    if (revealed && !e.target.closest('.swipe-close')) closeRevealed();
    return;
  }
  if (revealed && revealed !== row) closeRevealed();
  const p = local(e);
  g = { row, pane, id: e.pointerId, x0: p.x, y0: p.y, mode: 'pending', startX: row.querySelector('.fg')._x ?? 0, lastX: p.x, lastT: performance.now(), v: 0 };
  S.fingerDown = true;
  row.classList.add('pressed');
  const gs = g;
  gs.timer = setTimeout(() => longPress(gs), LONG_PRESS);
}

function longPress(gs) {
  if (gs !== g || gs.mode !== 'pending') return;
  gs.mode = 'lift';
  gs.row.classList.remove('pressed');
  if (gs.row.dataset.gid) { S.lift = { id: gs.row.dataset.gid, el: gs.row }; h.invalidate(); }
  else if (gs.row.dataset.pid) h.openDetail('proc', +gs.row.dataset.pid);
}

// The first move past the slop decides: swipe, pull, or the native scroll.
function decide(e, dx, dy) {
  clearTimeout(g.timer);
  g.row.classList.remove('pressed');
  // The dead zone is the shell's Back strip, in the screen's lp; the row is in app units.
  const W = h.P().W, dead = S.T.edgeDead / UNITS.unit;
  const inEdge = g.x0 < dead || g.x0 > W - dead;
  if (Math.abs(dx) > Math.abs(dy) && (dx < 0 || g.startX < 0) && !inEdge && g.row.dataset.gid && !g.row.closest('.results-grid')) {
    g.mode = 'swipe';
    // Where this row's swipe ends: a row that only reveals its action stops there.
    const gr = BY_ID.get(g.row.dataset.gid);
    g.end = gr.close === 'app' && !gr.reveal ? Infinity : revealAt(g.row);
    try { g.row.setPointerCapture(e.pointerId); } catch { /* synthetic events */ }
  } else if (dy > 0 && g.pane.scrollTop <= 0 && Math.abs(dy) > Math.abs(dx) && !S.typing) g.mode = 'pull';
  else g.mode = 'scroll';
}

function move(e) {
  if (!g || e.pointerId !== g.id) { sheetMove(e); return; }
  const p = local(e);
  const dx = p.x - g.x0, dy = p.y - g.y0;
  const t = performance.now();
  g.v = ((p.x - g.lastX) / Math.max(1, t - g.lastT)) * 1000;
  g.lastX = p.x; g.lastT = t;
  if (g.mode === 'pending') {
    if (Math.abs(dx) < SLOP && Math.abs(dy) < SLOP) return;
    decide(e, dx, dy);
  }
  if (g.mode === 'swipe') { e.preventDefault(); setX(g.row, swipeX(g, g.startX + dx)); }
  if (g.mode === 'pull' && dy >= PULL) { g.mode = 'done'; h.openFilter(); }
}

function end(e, cancelled) {
  if (!g || e.pointerId !== g.id) { sheetUp(e); return; }
  clearTimeout(g.timer);
  const gs = g;
  g = null;
  S.fingerDown = false;
  S.holdUntil = now() + S.T.holdMs;
  gs.row.classList.remove('pressed');
  if (gs.mode === 'pending' && !cancelled) {
    const type = gs.row.dataset.gid ? 'group' : 'proc';
    const id = type === 'group' ? gs.row.dataset.gid : +gs.row.dataset.pid;
    // Desk: a click moves the focus row; double-click or Enter opens it.
    if (h.P().pointer === 'mouse' && e.pointerType === 'mouse' && !S.sheet) h.focusRow(type, id);
    else h.openDetail(type, id);
    return;
  }
  if (gs.mode === 'swipe') releaseSwipe(gs);
}

// How far the row's reveal is: the brief's share, or the button and a gap.
const revealAt = (row) => Math.max((S.T.swipeReveal / 100) * row.offsetWidth, row.querySelector('.swipe-close').offsetWidth + 12);

// The finger is direct: the row is set from it, 1:1. Past either end it
// stretches like rubber and gives one haptic pulse (LIQUID_MOTION.md,
// principle 5); the spring takes over at release. With Liquid animations
// off the ends are plain stops on the right, and the row follows as before.
function swipeX(gs, x) {
  const liquid = S.T.liquid;
  const past = x > 0 ? x : -x > gs.end ? -x - gs.end : 0;
  if (!past || !liquid) return Math.min(0, x);
  if (!gs.pulsed) { gs.pulsed = true; try { navigator.vibrate?.(8); } catch { /* no haptics here */ } }
  return x > 0 ? rubber(past) : -(gs.end + rubber(past));
}

function releaseSwipe(gs) {
  const row = gs.row, x = row.querySelector('.fg')._x ?? 0;
  const w = row.offsetWidth, frac = -x / w;
  const gr = BY_ID.get(row.dataset.gid);
  const full = gr.close === 'app' && !gr.reveal;
  const rv = S.T.swipeReveal / 100, commit = S.T.swipeCommit / 100;
  if (full && frac >= commit) {
    closeGroup(gr.id);
    settle(row, 0, gs.v);
    revealed = null;
  } else if (frac >= rv) {
    // Stays open at the reveal; games, Denial and system rows stop here.
    settle(row, -revealAt(row), gs.v);
    revealed = row;
  } else {
    settle(row, 0, gs.v);
    if (revealed === row) revealed = null;
  }
  h.invalidate();
}

// ---- bottom sheet drag: from the grab bar or the head, or the body at its top ----
function sheetDown(e, sheet) {
  const body = sheet.querySelector('.sheet-body');
  const onGrab = !!e.target.closest('.grab, .sheet-head') && !e.target.closest('button');
  if (!onGrab && (body.scrollTop > 0 || e.target.closest('button, .prow, .cmd'))) return;
  const p = local(e);
  sd = { id: e.pointerId, y0: p.y, dy: 0, active: false, lastY: p.y, lastT: performance.now(), v: 0 };
}
function sheetMove(e) {
  if (!sd || e.pointerId !== sd.id) return;
  const p = local(e);
  const dy = p.y - sd.y0, t = performance.now();
  sd.v = (p.y - sd.lastY) / Math.max(1, t - sd.lastT);
  sd.lastY = p.y; sd.lastT = t;
  if (!sd.active && dy > SLOP) sd.active = true;
  if (!sd.active) return;
  sd.dy = dy;
  sheetDrag(dy);
}
function sheetUp(e) {
  if (!sd || e.pointerId !== sd.id) return;
  const s = sd;
  sd = null;
  if (s.active) sheetRelease(s.dy, s.v, () => h.closeSheet());
}

// Double-click opens; the context menu is the long-press group; the Close
// action behind a revealed row.
function installClicks() {
  app.addEventListener('dblclick', (e) => {
    const row = e.target.closest('.pane .row');
    if (!row || row.classList.contains('more-row')) return;
    if (row.dataset.gid) h.openDetail('group', row.dataset.gid);
    else if (row.dataset.pid) h.openDetail('proc', +row.dataset.pid);
  });
  app.addEventListener('contextmenu', (e) => {
    const row = e.target.closest('.pane .row');
    if (!row) return;
    e.preventDefault();
    if (row.dataset.gid) { S.lift = { id: row.dataset.gid, el: row }; h.invalidate(); }
    else if (row.dataset.pid) h.openDetail('proc', +row.dataset.pid);
  });
  app.addEventListener('click', (e) => {
    const b = e.target.closest('.swipe-close');
    if (!b) return;
    const gr = BY_ID.get(b.closest('.row').dataset.gid);
    closeRevealed();
    if (gr.close === 'app') closeGroup(gr.id);
    else if (gr.close === 'session' || gr.close === 'service') askConfirm('group', gr.id);
    else h.openDetail('group', gr.id);
  });
}

export function installGestures(appEl, helpers) {
  app = appEl;
  h = helpers;
  app.addEventListener('pointerdown', down);
  app.addEventListener('pointermove', move);
  app.addEventListener('pointerup', (e) => end(e, false));
  app.addEventListener('pointercancel', (e) => end(e, true));
  installClicks();
  return { closeRevealed };
}
