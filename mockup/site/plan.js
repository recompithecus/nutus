// PROTOTYPE — plan(width, height, T, o): the one layout rule (intrinsic-design).
// A pure function of the window size in app units, the Tune values T, and a
// few inputs that are state, not device: the pointer kind (density only), the
// keyboard's height, whether a sheet is open, whether the filter is typing,
// which of Denial's shells the window is under (`shell`: the phone's panel or
// a desk, docs/PHONE_AND_MONITOR.md) and the measured height of the desk footer.
// Round 6 follows Simon's Denial design skill: where Denial's docs and code
// differ, what upstream's apps do, which today is denial-look
// (libraries/denial-look/src/lib.rs) and the apps that use it. One app unit is
// APP_ZOOM 0.9 × the apps scale of the screen's lp (app.js); every number here
// is in app units. SKILL-ALIGN.md has each value with its source.

// denial-look's tokens and the apps' own constants (denial-apps 364d2bf).
export const K = {
  INSET: 6, // lib.rs INSET: the gutter around floating groups, from the window edge and between them
  CONTENT_EDGE: 12, // mobile::CONTENT_EDGE: a screen's islands from the window's sides
  ISLAND_GAP: 10, // mobile::ISLAND_GAP: between islands, and under the top group (content_top)
  TOUCH: 48, GROUP_HEIGHT: 56, TAB_BAR: 52, KEYBOARD_GAP: 6, // mobile::TOUCH, GROUP_HEIGHT, TAB_BAR, KEYBOARD_GAP
  GESTURE_INSET: 37 / 0.9, // mobile::GESTURE_INSET: the shell's gesture zone in app units, as every app uses it
  STATUS_LP: 34, // mobile::STATUS_STRIP × APP_ZOOM: the strip in the screen's lp; apps read it from the system insets
  ROW_TILE: 40, ROW_PAD: 12, ROW_GAP: 12, // Packages parts.rs: a list row's tile, pad and gap
  TABLE_TILE: 32, POINTER_TILE: 22, // a touch table row (48) and a desk row (30): the tile that fits with its margin
  SIDEBAR_W: 320, DETAIL_MIN_W: 480, DETAIL_MAX_W: 960, // Settings settings.rs: wide when width ≥ 320 + 480
};

export const C = {
  LENS_SEGMENT_MIN_W: 380, // measure as 4 segments; below, one `Sort by CPU` chip
  TABLE_MIN_W: 720, // default of T.tableMinW: columns instead of one measure per row
  SIDE_SHEET_MIN_W: 880, // 480 table + 400 sheet: detail as a side sheet
  GRAPHS_INLINE_W: 1100, // default of T.graphsInlineW (phone shell only; a desk has Graphs in its sidebar)
  GRAPHS_INLINE_H: 600,
  STRIP_MAX_H: 260, STRIP_MIN_W: 600, // the strip: meters plus the top groups side by side
  TINY_MAX: 240, // one readout and More
  KEYS_BAND_MIN_H: 160, // rows over the keys when the band under the top group holds this much
  SIDE_SHEET_W: 400, GRAPHS_W: 340,
  RESULT_CELL_MIN_W: 280,
  SHORT_H: 560, // phone: under this height no readouts island (Graphs keeps the readouts)
};

// Columns and the width each takes. Name and CPU never leave.
export const COLS = {
  apps: { order: ['cpu', 'mem', 'gpu', 'bat', 'state', 'user'], yieldOrder: ['user', 'state', 'bat', 'gpu', 'mem'] },
  procs: { order: ['cpu', 'mem', 'threads', 'pid', 'user', 'state'], yieldOrder: ['state', 'user', 'pid', 'threads', 'mem'] },
};
// bat is as wide as its header, `Battery estimate`: the word is said once, there.
export const COL_W = { cpu: 64, mem: 84, gpu: 60, bat: 116, state: 112, user: 84, threads: 76, pid: 76 };
export const NAME_MIN_W = 200;

export const DEFAULTS = {
  tickMs: 1000, resortMs: 3000, holdMs: 2000, swipeReveal: 35, swipeCommit: 70,
  edgeDead: 32, // the shell's Back strips, 32 lp at each side (reference_shell_metrics.dart, as Markup's EDGE_GUARD)
  closeGraceMs: 5000, fillAlpha: 0.2, shareMark: 'meter', fillScale: 'phone',
  rowTouch: 60, // Packages' row: the 40 tile and its two lines, 10 above and below
  rowPointer: 30,
  sparkSeconds: 90, tableMinW: 720, graphsInlineW: 1100, tileLevel: false,
  liquid: true, // appearance.liquidAnimations in Simon's theme: fills pour, the swipe stretches
  // shareMark: how a row shows its share (SPACING.md): 'meter' a 4-high level in a fixed 48 track
  // before the value; 'fill' the row's content box filled from the tile; 'none' one share bar.
  sheetTop: 'commands', // desk: 'commands' (the page starts at the top, as Settings') or 'contract' (the docs' reveal gap)
};

// The docs' reveal gap (GLASS_UI_DESIGN_SKILL.md): kept behind Tune `sheetTop` only. No app has one.
export function revealGap(H, top) {
  const at = Math.min(280, Math.max(160, H * 0.36));
  return Math.max(56, at - top);
}

// Which columns fit in `avail` (the table's inner width, after the tile
// column and padding). Yields whole columns, last-listed first.
export function fitColumns(kind, avail, hidden = []) {
  const { order, yieldOrder } = COLS[kind];
  let shown = order.filter((c) => !hidden.includes(c));
  const width = (cols) => NAME_MIN_W + cols.reduce((s, c) => s + COL_W[c], 0);
  const dropped = [...hidden.filter((c) => order.includes(c))];
  for (const c of yieldOrder) {
    if (width(shown) <= avail) break;
    if (shown.includes(c)) { shown = shown.filter((x) => x !== c); dropped.push(c); }
  }
  return { shown, dropped };
}

function shapeOf(W, H) {
  if (H <= C.STRIP_MAX_H && W >= C.STRIP_MIN_W) return 'strip';
  if (W <= C.TINY_MAX || H <= C.TINY_MAX) return 'tiny';
  return 'full';
}

export function plan(W0, H0, T = DEFAULTS, o = {}) {
  const W = Math.round(W0), H = Math.round(H0);
  const insetTop = o.insetTop ?? 0;
  const P = {
    W, H, shape: shapeOf(W, H), pointer: o.pointer ?? 'touch', shell: o.shell ?? 'phone',
    insetTop, insetBottom: o.insetBottom ?? 0,
    edge: K.CONTENT_EDGE, gap: K.ISLAND_GAP, inset: K.INSET, reveal: 0, footerH: 0, footerMax: 0,
    top: { x: K.INSET, y: insetTop + K.INSET, w: W - 2 * K.INSET, h: K.GROUP_HEIGHT },
    more: [], why: [],
  };
  if (P.shape !== 'full') return smallShape(P, T);
  if (P.shell === 'desk') deskFooter(P, o);
  if (P.shell === 'desk' && W >= K.SIDEBAR_W + K.DETAIL_MIN_W) widePlan(P, T, o);
  else phonePlan(P, T, o);
  // A process row has no tile: its two lines (40) with the row's 10 above and below, or one 48 line in a touch table.
  const touch = P.pointer === 'touch';
  P.procRowH = touch ? (P.table ? K.TOUCH : T.rowTouch) : P.table ? T.rowPointer : K.TOUCH;
  P.more.push('Show idle processes', 'Tree');
  if (P.pointer !== 'touch' || P.table) P.more.push('Keys');
  P.more.push('Tune');
  return P;
}

// A desk keeps errors and closes under way in a footer at the window's foot, at most half the body
// (GLASS_UI_DESIGN_SKILL.md: no app shows a lasting error or a close under way, so the docs decide).
function deskFooter(P, o) {
  P.footerMax = Math.floor(P.H / 2);
  P.footerH = Math.min(o.footerH ?? 0, P.footerMax);
}

// The phone, and a desk window under 800 (Settings' narrow layout is its phone layout). The top group at
// the status strip + INSET, 56 high, INSET from the sides (Calls `top_area`: the tab's search bar and the
// round menu button); the anchored tab bar on the gesture zone (Packages, Calls: on every shape); islands
// CONTENT_EDGE from the sides and ISLAND_GAP apart, the first ISLAND_GAP under the group (content_top),
// the last INSET clear of the bars or the keys (content_bottom).
function phonePlan(P, T, o) {
  const { W, H } = P;
  const touch = P.pointer === 'touch';
  P.table = W >= (T.tableMinW ?? C.TABLE_MIN_W);
  P.why.push(P.table ? `w ${W} ≥ ${T.tableMinW}: table` : `w ${W} < ${T.tableMinW}: list`);
  P.graphs = W >= (T.graphsInlineW ?? C.GRAPHS_INLINE_W) && H >= C.GRAPHS_INLINE_H ? 'column' : 'tab';
  P.tabList = P.graphs === 'column' ? ['apps', 'processes'] : ['apps', 'processes', 'graphs'];
  P.nav = 'tabbar';
  P.tabs = 'bottom';
  P.commands = 'one';
  P.measure = P.table ? 'headers' : W >= C.LENS_SEGMENT_MIN_W ? 'segments' : 'chip';
  P.sortChip = false;
  P.filter = 'bar';
  P.title = false;
  P.topMeters = false;
  // Under 560 high the readouts give the list their room and stay one tap away in Graphs.
  const short = H < C.SHORT_H;
  P.metersCard = P.graphs !== 'column' && !short;
  if (short) P.why.push(`h ${H} < ${C.SHORT_H}: no readouts island`);
  P.sheet = W >= C.SIDE_SHEET_MIN_W ? 'side' : 'bottom';
  P.sheetW = P.sheet === 'side' ? C.SIDE_SHEET_W : W;
  P.rowH = touch ? (P.table ? K.TOUCH : T.rowTouch) : P.table ? T.rowPointer : K.TOUCH;
  P.listRowH = touch ? T.rowTouch : K.TOUCH;
  P.bottomBar = K.TAB_BAR;
  P.paneTop = P.top.y; // a screen starts at the top group's upper edge; what scrolls passes under it
  P.contentTop = P.top.y + K.GROUP_HEIGHT + K.ISLAND_GAP;
  P.barsTop = H - P.insetBottom - P.footerH - P.bottomBar;
  P.contentBottom = P.barsTop;
  P.padBottom = H - P.barsTop + K.INSET; // content_bottom(0, TAB_BAR, 0)
  P.bottomZone = P.insetBottom + P.footerH; // a confirmation is a sheet on the window's edge, its content above this
  P.graphsX = K.CONTENT_EDGE;
  P.mainX = P.graphs === 'column' ? K.CONTENT_EDGE + C.GRAPHS_W : 0;
  P.sideOpen = !!o.sheetOpen && P.sheet === 'side';
  P.mainW = W - P.mainX - (P.sideOpen ? C.SIDE_SHEET_W + K.ISLAND_GAP : 0);
  P.contentW = P.mainW - 2 * K.CONTENT_EDGE;
  if (P.table) {
    const inner = P.contentW - 2 * K.ROW_PAD - (touch ? K.TABLE_TILE : K.POINTER_TILE) - K.ROW_GAP;
    P.cols = { apps: fitColumns('apps', inner, o.hiddenCols ?? []), procs: fitColumns('procs', inner, o.hiddenCols ?? []) };
    P.more.push('Columns');
  }
  if (o.keys) keysPlan(P, o.keys);
}

// A desk window from 800 wide: Settings' wide layout. A 320 list at the left (its top row holds the
// search field, its island the views); the page beside it at most 960 wide and centred, INSET from the
// pane's edges and its parts INSET apart. The page is named by its row in the list, so it has no heading.
function widePlan(P, T, o) {
  const { W, H } = P;
  const touch = P.pointer === 'touch';
  P.nav = 'sidebar';
  P.tabs = 'sidebar';
  P.commands = 'sidebar';
  P.graphs = 'tab';
  P.tabList = ['apps', 'processes', 'graphs'];
  P.why.push(`w ${W} ≥ ${K.SIDEBAR_W + K.DETAIL_MIN_W}: Settings' wide layout, a ${K.SIDEBAR_W} list beside the page`);
  P.sidebar = { x: 0, y: 0, w: K.SIDEBAR_W, h: H - P.footerH };
  P.top = { x: K.INSET, y: 0, w: K.SIDEBAR_W - 2 * K.INSET, h: K.GROUP_HEIGHT };
  P.navTop = K.GROUP_HEIGHT + K.INSET;
  P.filter = 'field';
  P.paneTop = 0;
  P.reveal = T.sheetTop === 'contract' ? Math.round(revealGap(H, 0)) : 0;
  if (P.reveal) P.why.push(`the docs' reveal gap (Tune): page at ${P.reveal}`);
  P.contentBottom = H - P.footerH;
  P.barsTop = P.contentBottom;
  P.padBottom = K.INSET;
  P.bottomZone = P.footerH;
  P.bottomBar = 0;
  const A0 = W - K.SIDEBAR_W;
  P.table = A0 - 2 * K.INSET >= (T.tableMinW ?? C.TABLE_MIN_W);
  P.why.push(P.table ? `page ${A0} ≥ ${T.tableMinW}: table` : `page ${A0} < ${T.tableMinW}: list`);
  P.sheet = A0 >= C.SIDE_SHEET_MIN_W ? 'side' : 'bottom';
  P.sheetW = P.sheet === 'side' ? C.SIDE_SHEET_W : W;
  P.sideOpen = !!o.sheetOpen && P.sheet === 'side';
  const A = A0 - (P.sideOpen ? C.SIDE_SHEET_W + K.INSET : 0);
  P.contentW = Math.min(K.DETAIL_MAX_W, A - 2 * K.INSET);
  P.contentX = K.SIDEBAR_W + K.INSET + Math.max(0, (A - 2 * K.INSET - P.contentW) / 2); // mx_auto
  P.mainX = K.SIDEBAR_W;
  P.mainW = A;
  P.measure = P.table ? 'headers' : P.contentW >= C.LENS_SEGMENT_MIN_W ? 'segments' : 'chip';
  P.sortChip = false;
  P.title = false;
  P.topMeters = false;
  P.metersCard = true;
  P.rowH = P.table ? (touch ? K.TOUCH : T.rowPointer) : (touch ? T.rowTouch : K.TOUCH);
  P.listRowH = touch ? T.rowTouch : K.TOUCH;
  P.contentTop = K.INSET + P.reveal;
  P.graphsX = 0;
  if (P.table) {
    const inner = P.contentW - 2 * K.ROW_PAD - (touch ? K.TABLE_TILE : K.POINTER_TILE) - K.ROW_GAP;
    P.cols = { apps: fitColumns('apps', inner, o.hiddenCols ?? []), procs: fitColumns('procs', inner, o.hiddenCols ?? []) };
    P.more.push('Columns');
  }
}

// With the on-screen keys up the app knows only their height (lib.rs bottom_inset and
// content_bottom take the keyboard's height alone): nothing moves out of the keys' way, the tab
// bar stays under them, and the last island scrolls INSET clear of them. Rows when the band above
// the keys holds them, else results in columns that spend the width.
function keysPlan(P, k) {
  const bandBottom = P.H - k.h;
  const avail = bandBottom - P.contentTop - K.KEYBOARD_GAP;
  P.keys = { h: k.h, split: !!k.split, halfW: k.halfW, pad: k.pad, bandBottom, avail };
  P.contentBottom = Math.min(P.barsTop, bandBottom);
  P.padBottom = Math.max(P.padBottom, k.h + K.INSET);
  if (avail >= C.KEYS_BAND_MIN_H) {
    P.keys.mode = 'rows';
    P.why.push(`keys up, band ${Math.round(avail)} ≥ ${C.KEYS_BAND_MIN_H}: rows over the keys`);
  } else {
    P.keys.mode = 'columns';
    const cols = Math.max(1, Math.floor((P.W - 2 * K.CONTENT_EDGE + K.ISLAND_GAP) / (C.RESULT_CELL_MIN_W + K.ISLAND_GAP)));
    const rows = Math.max(1, Math.floor((avail + K.INSET) / (K.TOUCH + K.INSET)));
    P.keys.cols = cols;
    P.keys.rows = rows;
    P.why.push(`keys up, band ${Math.round(avail)} < ${C.KEYS_BAND_MIN_H}: results in ${cols} columns × ${rows} rows`);
  }
}

// The strip (wide and short) and tiny shapes: everything else is in More.
function smallShape(P, T) {
  const touch = P.pointer === 'touch';
  P.tabs = 'more';
  P.nav = 'more';
  P.measure = 'more';
  P.filter = P.shape === 'strip' ? 'icon' : 'more';
  P.sheet = P.W >= C.SIDE_SHEET_MIN_W ? 'side' : 'bottom';
  P.sheetW = P.sheet === 'side' ? C.SIDE_SHEET_W : P.W;
  P.rowH = touch ? K.TOUCH : T.rowPointer;
  P.listRowH = P.rowH;
  P.procRowH = P.rowH;
  P.paneTop = 0;
  P.contentTop = P.insetTop + K.INSET;
  P.contentBottom = P.H - P.insetBottom - K.INSET;
  P.padBottom = K.INSET;
  P.barsTop = P.H - P.insetBottom;
  P.bottomZone = P.insetBottom;
  P.mainX = 0;
  P.mainW = P.W;
  P.table = false;
  P.graphs = 'more';
  if (P.shape === 'strip') {
    const metersW = Math.min(420, P.W * 0.3);
    const buttons = 2 * K.TOUCH + K.INSET;
    P.strip = { metersW, cells: Math.max(1, Math.min(5, Math.floor((P.W - metersW - buttons - 3 * K.CONTENT_EDGE) / 220))) };
    P.why.push(`h ${P.H} ≤ ${C.STRIP_MAX_H} and w ≥ ${C.STRIP_MIN_W}: strip with ${P.strip.cells} cells`);
  } else {
    P.why.push(`${P.W <= C.TINY_MAX ? 'w' : 'h'} ≤ ${C.TINY_MAX}: one readout and More`);
  }
  P.more = ['Apps', 'Processes', 'Graphs', 'Sort by', ...(P.shape === 'tiny' ? ['Filter', 'Close top app'] : []), 'Show idle processes', 'Tree', 'Keys', 'Tune'];
  return P;
}
