// PROTOTYPE — the window-level layer: dim, the detail sheet (bottom or
// side), the confirm, menus, the long-press lift, notices. Each move is a
// seekable tween from motion.js, per the brief's motion table.
import { S } from './state.js?v=r6a';
import { BY_ID } from './data.js?v=r6a';
import { M, animate, EASE, SPRINGS, now } from './motion.js?v=r6a';
import { sheetParts, sheetSkeleton, SHEET_PARTS } from './sheets.js?v=r6a';
import { confirmHtml, menuHtml, keysHtml, liftHtml, noticesHtml } from './dialogs.js?v=r6a';
import { setHtml, html } from './ui.js?v=r6a';
import { shake } from './motion.js?v=r6a';

let L = null; // elements
let shownSheet = null, shownConfirm = null, shownMenu = null, shownLift = null, dimTo = 0;

export function mountOverlay(app) {
  const layer = html(`<div class="layer"><div class="dim"></div><div class="sheet-slot"></div><div class="lift-slot"></div><div class="confirm-slot"></div><div class="menu-slot"></div></div>`);
  app.appendChild(layer);
  const side = html('<div class="side" hidden><div class="sheet-body"></div></div>');
  app.appendChild(side);
  const notices = html('<div class="notices" aria-live="polite"></div>');
  app.appendChild(notices);
  L = { layer, dim: layer.querySelector('.dim'), slot: layer.querySelector('.sheet-slot'), liftSlot: layer.querySelector('.lift-slot'),
    confirmSlot: layer.querySelector('.confirm-slot'), menuSlot: layer.querySelector('.menu-slot'), side, notices, bsheet: null };
  return L;
}

const sheetKey = () => (S.sheet ? `${S.sheet.type}:${S.sheet.id}` : null);

function fillSheet(body, ctx) {
  const parts = sheetParts(ctx);
  if (!parts) return;
  if (!body.querySelector('[data-part]')) body.innerHTML = sheetSkeleton();
  for (const k of SHEET_PARTS) setHtml(body.querySelector(`[data-part="${k}"]`), parts[k]);
}

// The dim's target: long-press, a bottom sheet, the confirm.
function wantDim(P) {
  if (S.confirm || S.lift) return M.DIM_ALPHA;
  if (S.sheet && P.sheet === 'bottom') return M.DIM_ALPHA;
  if (S.menu && P.shape !== 'full') return 0;
  return 0;
}

export function renderOverlay(ctx) {
  const { P } = ctx;
  const key = sheetKey();
  // ---- detail sheet ----
  if (key !== shownSheet) {
    const was = shownSheet;
    shownSheet = key;
    if (was) closeSheetEl(P, !key);
    if (key) openSheetEl(P, ctx);
  }
  if (key) {
    const body = P.sheet === 'side' ? L.side.querySelector('.sheet-body') : L.bsheet?.querySelector('.sheet-body');
    if (body) fillSheet(body, ctx);
    if (P.sheet === 'side') placeSide(P);
  }
  // ---- dim ----
  const d = wantDim(P);
  if (d !== dimTo) {
    const from = +getComputedStyle(L.dim).opacity || 0;
    dimTo = d;
    animate({ key: 'dim', from, to: d, dur: M.DIM, ease: EASE.outCubic, apply: (v) => { L.dim.style.opacity = v; } });
  }
  L.dim.classList.toggle('on', d > 0 || !!S.menu);
  // ---- confirm ----
  const ck = S.confirm ? `${S.confirm.type}:${S.confirm.id}:${S.confirm.step}:${!!S.confirm.wrong}` : null;
  if (ck !== shownConfirm) {
    const fresh = !shownConfirm || !ck || shownConfirm.split(':').slice(0, 3).join() !== ck.split(':').slice(0, 3).join();
    shownConfirm = ck;
    L.confirmSlot.innerHTML = S.confirm ? confirmHtml(S.confirm) : '';
    const el = L.confirmSlot.firstElementChild;
    if (el) {
      placeConfirm(el, P);
      if (fresh) animate({ key: 'confirm', from: 0, to: 1, dur: M.IN, ease: EASE.decelerate, apply: (v) => { el.style.opacity = v; el.style.translate = `0 ${(1 - v) * M.IN_RISE}px`; } });
      if (S.focusVisible) el.querySelector('[data-autofocus]')?.focus({ preventScroll: true });
    }
  }
  if (S.confirm?.failed && S.confirm.failed !== L._shook) {
    L._shook = S.confirm.failed;
    const el = L.confirmSlot.firstElementChild;
    if (el) shake(el, 'confirm');
  }
  if (L.confirmSlot.firstElementChild) placeConfirm(L.confirmSlot.firstElementChild, P);
  renderMenu(P);
  renderLift(ctx);
  // ---- notices ----
  setHtml(L.notices, noticesHtml(now()));
  // Above the confirm when it is up, else above the tab bar or the bottom edge.
  const conf = L.confirmSlot.firstElementChild;
  L.notices.style.bottom = `${conf ? P.H - conf.offsetTop + P.inset : P.H - P.contentBottom + P.inset}px`;
}

function openSheetEl(P, ctx) {
  if (P.sheet === 'side') {
    L.side.hidden = false;
    L.side.querySelector('.sheet-body').innerHTML = '';
    fillSheet(L.side.querySelector('.sheet-body'), ctx);
    placeSide(P);
    animate({ key: 'side', from: 0, to: 1, dur: M.IN, ease: EASE.decelerate, apply: (v) => { L.side.style.opacity = v; L.side.style.translate = `${(1 - v) * M.TRAVEL}px 0`; } });
    return;
  }
  // denial-look-gpui modal_sheet: from the window's bottom edge, the whole width, its top corners
  // rounded; it runs under the gesture zone, so what it shows keeps GESTURE_INSET clear at its bottom.
  const el = html(`<div class="bsheet" role="dialog" aria-label="Details"><div class="grab"><i></i></div><div class="sheet-body"></div></div>`);
  el.style.bottom = `${P.footerH ?? 0}px`;
  el.style.paddingBottom = `${P.insetBottom}px`;
  el.style.maxHeight = `${Math.min(0.85 * P.H, P.H - (P.footerH ?? 0) - P.top.y)}px`;
  L.slot.innerHTML = '';
  L.slot.appendChild(el);
  L.bsheet = el;
  fillSheet(el.querySelector('.sheet-body'), ctx);
  const h = (el.offsetHeight || P.H * 0.6) + (P.footerH ?? 0);
  animate({ key: 'bsheet', from: h, to: 0, dur: M.SLIDE, ease: EASE.decelerate, apply: (v) => { el.style.translate = `0 ${v}px`; } });
}

function closeSheetEl(P, animateOut) {
  if (!L.side.hidden) {
    const side = L.side;
    animate({ key: 'side', from: 1, to: 0, dur: M.OUT, ease: EASE.easeIn, apply: (v) => { side.style.opacity = v; side.style.translate = `${(1 - v) * M.TRAVEL}px 0`; }, done: () => { if (!S.sheet || P.sheet !== 'side') side.hidden = true; } });
  }
  const el = L.bsheet;
  if (el) {
    L.bsheet = null;
    const from = parseFloat(el.style.translate?.split(' ')[1]) || 0;
    animate({ key: 'bsheet-out', from, to: el.offsetHeight + (parseFloat(el.style.bottom) || 0), dur: M.OUT, ease: EASE.easeIn, apply: (v) => { el.style.translate = `0 ${v}px`; }, done: () => el.remove() });
  }
}

// The sheet drag: follow the finger down; past a quarter or a flick, close.
export function sheetDrag(dy) { if (L.bsheet) L.bsheet.style.translate = `0 ${Math.max(0, dy)}px`; }
export function sheetRelease(dy, vy, close) {
  const el = L.bsheet;
  if (!el) return;
  if (dy > el.offsetHeight * 0.25 || vy > 0.6) { close(); return; }
  animate({ key: 'bsheet', from: dy, to: 0, spring: SPRINGS.SNAPPY, apply: (v) => { el.style.translate = `0 ${v}px`; } });
}

// Beside the content. Phone: CONTENT_EDGE from the window's side, from the first island's top to
// INSET above the bars. Desk from 800: INSET in the page pane, as the page's own parts are.
function placeSide(P) {
  const s = L.side.style;
  const wide = P.nav === 'sidebar';
  s.right = `${wide ? P.inset : P.edge}px`;
  s.top = `${wide ? P.inset : P.contentTop}px`;
  s.bottom = `${P.H - P.contentBottom + P.inset}px`;
  s.width = `${Math.min(P.sheetW, P.W - 2 * P.edge)}px`;
}

function placeConfirm(el, P) {
  // Messages `confirm_sheet` (Settings `dialog_sheet` on a desk): a modal sheet on the window's edge,
  // the whole width (of the page pane beside Settings' list), running on under the gesture zone while
  // what it shows stays above it (pb bottom_inset); its dialog INSET in from the sheet's sides.
  const s = el.style;
  const left = P.nav === 'sidebar' ? P.mainX : 0;
  s.left = `${left}px`;
  s.width = `${P.W - left}px`;
  s.right = 'auto';
  s.bottom = `${P.footerH ?? 0}px`;
  s.paddingBottom = `${16 + (P.insetBottom || (P.nav === 'sidebar' ? P.inset : 0))}px`;
}

function renderMenu(P) {
  const mk = S.menu ? `${S.menu.kind}:${S.menu.x}:${S.menu.y}:${S.showIdle}:${S.tree}:${S.measure}:${S.procSort}:${S.hiddenCols.join()}` : null;
  if (mk === shownMenu) return;
  shownMenu = mk;
  if (!S.menu) { L.menuSlot.innerHTML = ''; return; }
  L.menuSlot.innerHTML = S.menu.kind === 'keys' ? keysHtml() : menuHtml(S.menu.kind, P);
  const el = L.menuSlot.firstElementChild;
  const w = el.offsetWidth, h = el.offsetHeight;
  // A menu stays INSET inside the window; More opens INSET under the top group at its right (Calls `menu`).
  const g = P.inset;
  const x = Math.max(g, Math.min(P.W - w - g, (S.menu.x ?? P.top.x + P.top.w) - w));
  const y = Math.max(g, Math.min(P.H - h - g, S.menu.y ?? P.top.y + P.top.h + g));
  el.style.left = `${x}px`;
  el.style.top = `${y}px`;
  if (S.menu.kind === 'keys') { el.style.left = `${(P.W - w) / 2}px`; el.style.top = `${Math.max(g, (P.H - h) / 2)}px`; }
  animate({ key: 'menu', from: 0, to: 1, dur: M.CHIP_FADE, ease: EASE.outCubic, apply: (v) => { el.style.opacity = v; } });
  if (S.focusVisible) el.querySelector('button')?.focus({ preventScroll: true });
}

// Long-press: the row lifts (1 → 1.03, floating → lift shadow, 120 ms),
// the rest dims, the action group fades in after 140 ms.
function renderLift(ctx) {
  const key = S.lift ? `${S.lift.id}` : null;
  if (key === shownLift) return;
  shownLift = key;
  L.liftSlot.innerHTML = '';
  if (!S.lift) return;
  const g = BY_ID.get(S.lift.id);
  const src = S.lift.el;
  if (!src?.isConnected) return;
  const appRect = ctx.app.getBoundingClientRect();
  const z = ctx.zoom;
  const r = src.getBoundingClientRect();
  const x = (r.left - appRect.left) / z, y = (r.top - appRect.top) / z, w = r.width / z, h = r.height / z;
  const clone = src.cloneNode(true);
  clone.style.translate = '';
  clone.querySelector('.fg').style.translate = '';
  const lifted = html('<div class="lifted"></div>');
  Object.assign(lifted.style, { left: `${x}px`, top: `${y}px`, width: `${w}px`, height: `${h}px` });
  lifted.appendChild(clone);
  clone.style.position = 'relative';
  clone.style.height = `${h}px`;
  L.liftSlot.appendChild(lifted);
  const group = html(liftHtml(g));
  L.liftSlot.appendChild(group);
  const e = ctx.P.inset, gh = group.offsetHeight, below = y + h + e + gh < ctx.P.contentBottom;
  group.style.left = `${Math.max(e, Math.min(ctx.P.W - group.offsetWidth - e, x + w - group.offsetWidth - e))}px`;
  group.style.top = `${below ? y + h + e : y - gh - e}px`;
  animate({ key: 'lift', from: 0, to: 1, dur: M.LIFT, ease: EASE.outCubic, apply: (v) => { lifted.style.scale = String(1 + 0.03 * v); lifted.style.boxShadow = v > 0.5 ? 'var(--lift)' : 'var(--shadow)'; } });
  animate({ key: 'liftgroup', from: 0, to: 1, delay: M.GROUP_IN_DELAY, dur: M.GROUP_IN, ease: EASE.outCubic, apply: (v) => { group.style.opacity = v; } });
  if (S.focusVisible) group.querySelector('button')?.focus({ preventScroll: true });
}

export const overlayEls = () => L;
