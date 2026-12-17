// PROTOTYPE — the app's state. View choices and Tune values persist in the
// URL hash and localStorage; the closing/gone simulation lives in memory.
import { DEFAULTS } from './plan.js?v=r6a';

const STORE = 'asama-procmock-r1';
export const params = new URLSearchParams(location.search);

export const S = {
  T: { ...DEFAULTS },
  tab: 'apps', // apps | processes | graphs
  measure: 'cpu', // cpu | mem | gpu | bat (list), or the table's sort column
  sortCol: 'cpu', sortDir: -1, // table sort; name sorts A→Z
  procSort: 'cpu', tree: true, showIdle: true, hiddenCols: [],
  expanded: { background: false, system: false },
  // In memory only:
  filter: '', typing: false, keysUp: false,
  sheet: null, // { type: 'group'|'proc', id }
  confirm: null, // { type, id, step: 'ask'|'polkit', wrong }
  menu: null, // { kind: 'more'|'sort'|'signal'|'columns'|'keys', x, y }
  lift: null, // group id of a long-pressed row
  focus: null, // { type, id } desk focus row
  focusVisible: false,
  marked: new Set(),
  closing: new Map(), // gid → { start, kind: 'polite'|'force'|'session'|'stop', outcome }
  gone: new Set(), // pids that exited
  goneAt: new Map(), // gid → time its last pid exited
  notices: [], // { id, text, short, error, keep, detail, fromState, dismissed, start }
  shell: 'phone', // phone | desk: which of Denial's shells the window is under (set by app.js)
  footHidden: new Set(), footOpen: new Set(), // desk footer: dismissed closing notes, open details
  stress: params.get('stress') ?? '',
  tune: false,
  holdUntil: 0, lastSort: -1e9, fingerDown: false,
};

const PERSIST = ['T', 'tab', 'measure', 'sortCol', 'sortDir', 'procSort', 'tree', 'showIdle', 'hiddenCols', 'expanded'];

export function load() {
  try {
    const fromHash = location.hash.length > 1 ? JSON.parse(decodeURIComponent(location.hash.slice(1))) : null;
    const saved = fromHash ?? JSON.parse(localStorage.getItem(STORE) || '{}');
    // Round 2 changed the default row fill from 0.14 to 0.2. A 0.14 stored by round 1 was that default, not a choice.
    if (saved.T && saved.rev !== 2 && saved.T.fillAlpha === 0.14) delete saved.T.fillAlpha;
    // Round 4 replaced fillStyle ('pill' | 'row') with shareMark; the old key means nothing now.
    if (saved.T) delete saved.T.fillStyle;
    if (saved.T && !['meter', 'fill', 'none'].includes(saved.T.shareMark)) delete saved.T.shareMark;
    // Round 5 follows the written guide: the reveal gap is on by default and rows hold the 46 avatar.
    // Values stored under the old defaults were those defaults, not choices.
    if (saved.T && (saved.rev ?? 0) < 5) { if (saved.T.sheetTop === 'commands') delete saved.T.sheetTop; if (saved.T.rowTouch === 60) delete saved.T.rowTouch; }
    // Round 6 follows upstream's apps again: Packages' 60 row, the page at the top (no reveal gap), the
    // shell's 32 Back strip. Values stored under round 5's defaults were those defaults, not choices.
    if (saved.T && (saved.rev ?? 0) < 6) { if (saved.T.sheetTop === 'contract') delete saved.T.sheetTop; if (saved.T.rowTouch === 66) delete saved.T.rowTouch; if (saved.T.edgeDead === 24) delete saved.T.edgeDead; }
    for (const k of PERSIST) if (k in saved) S[k] = k === 'T' ? { ...DEFAULTS, ...saved.T } : saved[k];
  } catch { /* fresh */ }
  if (params.has('tab')) S.tab = params.get('tab');
  if (params.has('measure')) S.measure = S.sortCol = params.get('measure');
  if (params.has('tree')) S.tree = params.get('tree') !== '0';
  if (params.has('expand')) S.expanded = { background: true, system: true };
  if (params.has('reveal')) S.T.sheetTop = params.get('reveal');
  if (['meter', 'fill', 'none'].includes(params.get('mark'))) S.T.shareMark = params.get('mark');
  if (params.has('liquid')) S.T.liquid = params.get('liquid') !== '0';
}

export function save() {
  if (params.has('embed')) return;
  const out = {};
  for (const k of PERSIST) out[k] = S[k];
  out.rev = 6;
  const json = JSON.stringify(out);
  history.replaceState(null, '', location.pathname + location.search + '#' + encodeURIComponent(json));
  try { localStorage.setItem(STORE, json); } catch { /* private mode */ }
}

export function resetDemo() {
  S.closing.clear();
  S.gone.clear();
  S.goneAt.clear();
  S.notices = [];
  S.footHidden.clear();
  S.footOpen.clear();
  S.sheet = S.confirm = S.menu = S.lift = null;
  S.marked.clear();
}
