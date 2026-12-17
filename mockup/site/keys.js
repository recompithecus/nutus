// PROTOTYPE — desk keys, htop-like (brief §5). `k` moves up (vim), so kill
// is capital K, F9 or Shift+Delete. Escape and Back close the innermost.
import { S } from './state.js?v=r6a';
import { BY_ID, BY_PID } from './data.js?v=r6a';
import { closeGroup, askConfirm, confirmForce, canForce, notice } from './actions.js?v=r6a';
import { now } from './motion.js?v=r6a';

// One Back action for `escape` and the shell's Back swipe (evdev KEY_BACK; a
// browser names it BrowserBack or GoBack): MOBILE_APP_MATERIALS.md, Back.
const BACK = new Set(['Escape', 'BrowserBack', 'GoBack']);
const APP_COLS = ['name', 'cpu', 'mem', 'gpu', 'bat', 'state', 'user'];
const PROC_COLS = ['cpu', 'mem', 'threads', 'pid', 'user', 'name'];

export function installKeys(h) {
  document.addEventListener('keydown', (e) => {
    if (e.target.closest?.('.tune')) return;
    if (S.typing && typeKey(e, h)) return;
    if (handle(e, h)) { e.preventDefault(); S.holdUntil = now() + S.T.holdMs; h.invalidate(); }
  });
}

// Typing into the filter field from a hardware keyboard.
function typeKey(e, h) {
  if (e.ctrlKey || e.metaKey || e.altKey) return false;
  if (BACK.has(e.key)) { e.preventDefault(); h.back(); return true; }
  if (e.key === 'Enter') { e.preventDefault(); h.oskKey('⏎'); return true; }
  if (e.key === 'Backspace') { e.preventDefault(); h.oskKey('⌫'); return true; }
  if (e.key.length === 1) { e.preventDefault(); S.filter += e.key; h.filterChanged(); return true; }
  return false;
}

function focused() {
  const f = S.focus;
  if (!f) return null;
  return f.type === 'group' ? { g: BY_ID.get(f.id) } : { p: BY_PID.get(f.id) };
}

function forceFocused() {
  const f = focused();
  if (!f) return;
  if (f.g && canForce(f.g)) askConfirm('group', f.g.id);
  else if (f.g) askConfirm('group', f.g.id);
  else if (f.p) askConfirm('proc', f.p.pid);
}

function cycleSort(h, d) {
  if (S.tab === 'processes') {
    const i = PROC_COLS.indexOf(S.procSort);
    S.procSort = PROC_COLS[(i + d + PROC_COLS.length) % PROC_COLS.length];
  } else if (h.P().table) {
    const i = APP_COLS.indexOf(S.sortCol);
    S.sortCol = APP_COLS[(i + d + APP_COLS.length) % APP_COLS.length];
    S.sortDir = S.sortCol === 'name' ? 1 : -1;
    if (['cpu', 'mem', 'gpu', 'bat'].includes(S.sortCol)) S.measure = S.sortCol;
  } else {
    const ms = ['cpu', 'mem', 'gpu', 'bat'];
    S.measure = ms[(ms.indexOf(S.measure) + d + 4) % 4];
  }
  h.resortNow();
}

// A menu opened by a key still opens at the control it belongs to: the sorted
// column's header, the focused row (GLASS_UI_DESIGN_SKILL.md: menus stay
// anchored to the originating control).
const MENU_W = 232; // a menu is placed by its right edge (overlay.js renderMenu)
function openAt(h, kind, selector, from = 'right') {
  const r = document.querySelector(selector)?.getBoundingClientRect();
  if (!r) { h.openMenu(kind); return; }
  const p = h.local({ clientX: from === 'right' ? r.right : r.left, clientY: r.bottom });
  h.openMenu(kind, from === 'right' ? p.x : p.x + MENU_W, p.y + 4);
}

function handle(e, h) {
  const k = e.key;
  if (BACK.has(k)) { h.back(); return true; }
  if (S.confirm) {
    if (k === 'Enter' && document.activeElement?.dataset.act === 'confirm-ok') { confirmForce(); return true; }
    return false; // Tab moves between Cancel and the destructive button; Enter on Cancel cancels
  }
  if (S.menu || S.lift) return false;
  if (k === '/' || k === 'F3' || k === 'F4' || (k === 'f' && e.ctrlKey)) { h.openFilter(); return true; }
  if (e.ctrlKey || e.metaKey || e.altKey) return false;
  if (/^[0-9]$/.test(k) || k === 'Shift') return false;
  h.showFocus();
  switch (k) {
    case 'ArrowDown': case 'j': h.moveFocus(1); return true;
    case 'ArrowUp': case 'k': h.moveFocus(-1); return true;
    case 'PageDown': h.moveFocus(10); return true;
    case 'PageUp': h.moveFocus(-10); return true;
    case 'Home': h.moveFocus(-1e6); return true;
    case 'End': h.moveFocus(1e6); return true;
    case 'Enter': {
      const f = S.focus;
      if (f) h.openDetail(f.type, f.id);
      return true;
    }
    case '>': cycleSort(h, 1); return true;
    case '<': cycleSort(h, -1); return true;
    case 'F6': openAt(h, S.tab === 'processes' ? 'proc-sort' : 'sort', '.pane:not([hidden]) .thead button.on'); return true;
    case 't': case 'F5': S.tree = !S.tree; h.setTab('processes'); return true;
    case 'Tab': h.setTab(S.tab === 'apps' ? 'processes' : 'apps'); return true;
    case 'Delete': {
      const f = focused();
      if (!f) return true;
      if (e.shiftKey) forceFocused();
      else if (f.g) closeGroup(f.g.id);
      else askConfirm('proc', f.p.pid);
      return true;
    }
    case 'K': forceFocused(); return true;
    case 'F9': if (S.focus) openAt(h, 'signal', '.pane:not([hidden]) .row.focus .name', 'left'); return true;
    case 'F7': case 'F8': {
      const f = focused();
      if (f?.p) {
        const up = k === 'F7';
        if (up && f.p.nice - 1 < 0) notice('Denial asks for your password to raise the priority.', { short: 'Needs your password' });
        else { f.p.nice += up ? -1 : 1; notice(`${f.p.name}: nice ${f.p.nice}`); }
      }
      return true;
    }
    case ' ': {
      const f = S.focus;
      if (f) { if (S.marked.has(f.id)) S.marked.delete(f.id); else S.marked.add(f.id); h.moveFocus(1); }
      return true;
    }
    case 'H': S.showIdle = !S.showIdle; return true;
    case '?': h.openMenu('keys'); return true;
    default: return false;
  }
}
