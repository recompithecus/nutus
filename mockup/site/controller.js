// PROTOTYPE — taps on buttons, segments, headers and menu items, and the
// keys of the on-screen keyboard.
import { S, save, resetDemo } from './state.js?v=r6a';
import { BY_ID, GROUPS } from './data.js?v=r6a';
import { closeGroup, askConfirm, confirmForce, polkitDone, notice, livePids } from './actions.js?v=r6a';
import { best } from './filter.js?v=r6a';
import { now } from './motion.js?v=r6a';
import { forgetOrder } from './apps.js?v=r6a';
import { forgetProcOrder } from './tree.js?v=r6a';
import { HADES_COMMAND } from './procs.js?v=r6a';

export function oskKey(k, h) {
  if (k === '⌫') S.filter = S.filter.slice(0, -1);
  else if (k === 'space') S.filter += ' ';
  else if (k === 'hide') { S.typing = false; }
  else if (k === '⏎') {
    const b = best(now());
    if (b) { S.typing = false; h.openDetail(b.type, b.id); }
  } else if (k === '⇧' || k === '123') return;
  else S.filter += k;
  h.filterChanged();
}

// Copy: execCommand first (works from a tap on the phone), then the
// clipboard API, else the text is shown so it can be copied by hand.
function copy(text, said = () => {}) {
  const ta = document.getElementById('copybuf');
  ta.value = text;
  ta.select();
  ta.setSelectionRange(0, text.length);
  let ok = false;
  try { ok = document.execCommand('copy'); } catch { ok = false; }
  ta.blur();
  if (ok) { said(true); return true; }
  const show = () => {
    ta.style.cssText = 'position:fixed;left:8px;right:8px;top:8px;height:60%;z-index:99;background:var(--raised);color:var(--fg);font:12px monospace;border-radius:var(--r-control);padding:10px';
    ta.focus();
    ta.select();
    ta.addEventListener('blur', () => { ta.style.cssText = ''; }, { once: true });
    said(false);
  };
  if (navigator.clipboard?.writeText) navigator.clipboard.writeText(text).then(() => said(true), show);
  else show();
  return null;
}
export { copy };

function act(a, b, e, h) {
  const P = h.P();
  const sheetGroup = S.sheet?.type === 'group' ? S.sheet.id : null;
  const at = () => { const p = h.local(e); return [p.x + 24, p.y + 24]; };
  switch (a) {
    // More opens under the top at its right edge, as Calls' menu does; a small shape's at the button.
    case 'more-menu': { if (P.shape === 'full') h.openMenu('more', P.top.x + P.top.w, P.top.y + P.top.h + P.inset); else { const [x, y] = at(); h.openMenu('more', x, y); } break; }
    case 'sort-menu': { const [x, y] = at(); h.openMenu('sort', x, y); break; }
    case 'proc-sort-menu': { const [x, y] = at(); h.openMenu('proc-sort', x, y); break; }
    case 'columns-menu': h.openMenu('columns', S.menu?.x, S.menu?.y); break;
    case 'measure': S.measure = b.dataset.v; S.sortCol = b.dataset.v; S.sortDir = -1; S.menu = null; h.resortNow(); save(); break;
    case 'psort': S.procSort = b.dataset.v; S.menu = null; h.resortNow(); save(); break;
    case 'col': { const c = b.dataset.v; S.hiddenCols = S.hiddenCols.includes(c) ? S.hiddenCols.filter((x) => x !== c) : [...S.hiddenCols, c]; save(); break; }
    case 'idle': S.showIdle = !S.showIdle; S.menu = null; save(); break;
    case 'tree': S.tree = !S.tree; S.menu = null; if (S.tab !== 'processes') h.setTab('processes'); save(); break;
    case 'keys': h.openMenu('keys'); break;
    case 'tune': h.openTune(); break;
    case 'tab': h.setTab(b.dataset.v); break;
    case 'close-top': { const g = GROUPS.find((x) => x.section === 'open' && livePids(x.id).length); S.menu = null; if (g) closeGroup(g.id); break; }
    case 'filter': h.openFilter(); break;
    case 'filter-close': S.typing = false; S.filter = ''; break;
    case 'filter-clear': S.filter = ''; break;
    case 'expand': { const sec = b.dataset.sec; S.expanded[sec] = !S.expanded[sec]; save(); break; }
    case 'sheet-close': h.closeSheet(); break;
    case 'all-procs': S.ui.allProcs = !S.ui.allProcs; break;
    case 'cmd-all': S.ui.cmdAll = !S.ui.cmdAll; break;
    case 'copy-cmd': { const txt = b.closest('.sub-island').querySelector('[data-cmd]').textContent; copy(txt, (ok) => notice(ok ? 'Command copied' : 'Select the command and copy it', { short: ok ? undefined : 'Select it and copy' })); break; }
    case 'close': if (sheetGroup) { closeGroup(sheetGroup); h.closeSheet(); } break;
    case 'force': case 'end-session': case 'stop-service': if (sheetGroup) askConfirm('group', sheetGroup); break;
    case 'restart-service': if (sheetGroup) notice(`${BY_ID.get(sheetGroup).unit} restarted`, { short: `${BY_ID.get(sheetGroup).name} restarted` }); break;
    case 'proc-close': if (S.sheet) askConfirm('proc', S.sheet.id); break;
    case 'proc-force': if (S.sheet) askConfirm('proc', S.sheet.id); break;
    case 'show-parent': h.openDetail('proc', +b.dataset.pid); break;
    case 'confirm-cancel': S.confirm = null; break;
    case 'confirm-ok': confirmForce(); break;
    case 'polkit-cancel': polkitDone(false); break;
    case 'polkit-ok': polkitDone(!S.confirm?.wrong); break;
    case 'pw': if (S.confirm) S.confirm = { ...S.confirm, wrong: !S.confirm.wrong }; break;
    case 'details': h.openDetail('group', S.lift.id); break;
    case 'lift-close': { const id = S.lift.id; S.lift = null; closeGroup(id); break; }
    case 'lift-force': { const id = S.lift.id; S.lift = null; askConfirm('group', id); break; }
    case 'show-procs': { const g = BY_ID.get(S.lift.id); S.lift = null; S.filter = ''; h.setTab('processes'); h.focusRow('proc', g.pids[0]); h.moveFocus(0); break; }
    case 'signal': signal(b.dataset.v, h); break;
    case 'foot-details': { const id = b.dataset.id; if (S.footOpen.has(id)) S.footOpen.delete(id); else S.footOpen.add(id); break; }
    case 'foot-dismiss': { const id = b.dataset.id; const n = S.notices.find((x) => `n:${x.id}` === id); if (n) n.dismissed = true; else S.footHidden.add(id); S.footOpen.delete(id); break; }
    case 'foot-force': askConfirm('group', b.dataset.gid); break;
    default: return false;
  }
  return true;
}

function signal(v, h) {
  S.menu = null;
  const f = S.focus;
  if (!f) return;
  if (v === 'force' || v === 'close') {
    if (f.type === 'group' && v === 'close') closeGroup(f.id);
    else askConfirm(f.type, f.id);
  } else notice({ pause: 'Paused (SIGSTOP)', cont: 'Continued (SIGCONT)', hup: 'Sent hang up (SIGHUP)', other: 'Other signals: SIGUSR1, SIGUSR2, SIGINT…' }[v], { short: v === 'other' ? 'Not in the mock-up' : undefined });
  h.invalidate();
}

export function installClicks(app, h) {
  app.addEventListener('click', (e) => {
    const seg = e.target.closest('[data-seg] .seg');
    if (seg) {
      const name = seg.closest('[data-seg]').dataset.seg;
      if (name === 'tab') h.setTab(seg.dataset.v);
      if (name === 'measure') { S.measure = S.sortCol = seg.dataset.v; S.sortDir = -1; h.resortNow(); save(); }
      h.invalidate();
      return;
    }
    const tab = e.target.closest('.tabbar [data-tab]');
    if (tab) return h.setTab(tab.dataset.tab);
    const th = e.target.closest('[data-sort]');
    if (th) {
      const c = th.dataset.sort;
      if (S.sortCol === c) S.sortDir = -S.sortDir; else { S.sortCol = c; S.sortDir = c === 'name' || c === 'user' ? 1 : -1; }
      if (['cpu', 'mem', 'gpu', 'bat'].includes(c)) S.measure = c;
      h.resortNow(); save(); return;
    }
    const ps = e.target.closest('[data-psort]');
    if (ps) { S.procSort = ps.dataset.psort; h.resortNow(); save(); return; }
    const inline = e.target.closest('.inline-force');
    if (inline) { askConfirm('group', inline.closest('.row').dataset.gid); return; }
    const b = e.target.closest('[data-act]');
    if (b && act(b.dataset.act, b, e, h)) { h.invalidate(); return; }
    const sc = e.target.closest('.smallshape [data-gid]');
    if (sc && sc.dataset.gid) { h.openDetail('group', sc.dataset.gid); return; }
    const prow = e.target.closest('.prow[data-pid]');
    if (prow) { h.openDetail('proc', +prow.dataset.pid); return; }
    if (e.target.classList.contains('dim')) { h.back(); }
  });
}

export function resetAll(h) {
  resetDemo();
  forgetOrder();
  forgetProcOrder();
  h.invalidate();
}

export const _cmd = HADES_COMMAND;
