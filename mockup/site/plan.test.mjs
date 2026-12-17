// PROTOTYPE — boundary checks for plan() (round 6: upstream's apps and tokens).
// One unit either side of every threshold, the phone's zones from denial-look,
// Settings' wide layout on a desk, the column yield order, the keys band. All in
// app units (the page turns lp into units). Run on aka:
//   timeout 120 nix shell nixpkgs#nodejs -c node plan.test.mjs
import { plan, fitColumns, revealGap, C, K, DEFAULTS, COL_W, NAME_MIN_W } from './plan.js';

let fails = 0, n = 0;
const ok = (cond, msg) => { n++; if (!cond) { fails++; console.log('FAIL', msg); } };
const near = (a, b) => Math.abs(a - b) < 1e-6;
const T = DEFAULTS;
const U = 1.125; // APP_ZOOM 0.9 × Simon's apps scale 1.25
const STATUS = K.STATUS_LP / U;
const phone = (w, h, o = {}) => plan(w, h, T, { insetTop: STATUS, insetBottom: K.GESTURE_INSET, shell: 'phone', ...o });
const desk = (w, h, o = {}, t = T) => plan(w, h, t, { shell: 'desk', pointer: 'mouse', ...o });

// Shapes.
ok(phone(360, 796).shape === 'full', 'portrait is full');
ok(plan(1280, 192, T).shape === 'strip' && plan(1280, 261, T).shape === 'full', 'the strip up to h 260');
ok(plan(599, 240, T).shape === 'tiny', 'w 599 h 240 is tiny, not strip');
ok(plan(240, 900, T).shape === 'tiny' && plan(241, 900, T).shape === 'full', 'tiny at w 240');

// The phone's zones: lib.rs mobile, Calls top_area, Packages tab_bar.
const port = phone(360, 796);
ok(port.top.x === 6 && near(port.top.y, STATUS + 6) && port.top.w === 360 - 12 && port.top.h === 56, 'top group INSET 6 in, at the strip + 6, 56 high');
ok(near(port.contentTop, STATUS + 6 + 56 + 10), 'first island ISLAND_GAP 10 under the top group (content_top)');
ok(port.edge === 12 && port.gap === 10 && port.inset === 6, 'CONTENT_EDGE 12, ISLAND_GAP 10, INSET 6');
ok(near(port.barsTop, 796 - K.GESTURE_INSET - 52) && near(port.padBottom, K.GESTURE_INSET + 52 + 6), 'tab bar 52 on the gesture zone 41.1; the last island INSET clear (content_bottom)');
ok(near(port.bottomZone, K.GESTURE_INSET), 'a confirmation sheet keeps its content over the gesture zone');
ok(near(port.paneTop, port.top.y), 'content runs from the top group\'s upper edge');
ok(port.tabs === 'bottom' && phone(796, 360).tabs === 'bottom' && phone(360, 559).tabs === 'bottom', 'tabs: the anchored bar on every phone shape (Packages, Calls)');
ok(port.filter === 'bar' && port.commands === 'one', 'phone: the search bar in the top (Calls)');
ok(port.metersCard && !port.topMeters, 'readouts are an island, never in the glass');
ok(!phone(796, 559).metersCard && phone(796, 560).metersCard, 'under 560 high: no readouts island');
ok(phone(880, 360).sheet === 'side' && phone(879, 900).sheet === 'bottom' && phone(796, 360).sheet === 'bottom', 'side sheet from 880 wide; the modal sheet below');

// Measure switch and table.
ok(phone(380, 900).measure === 'segments' && phone(379, 900).measure === 'chip', 'segments from 380');
ok(phone(720, 900).table && !phone(719, 900).table, 'phone table from 720');
ok(plan(700, 900, { ...T, tableMinW: 680 }, {}).table, 'tableMinW tunes it');

// Rows: Packages' 40 tile in a 60 row; a touch table row is a touch high.
ok(port.listRowH === 60 && port.rowH === 60, 'phone rows 10 + 40 + 10');
ok(port.procRowH === 60 && phone(796, 360).procRowH === 48 && phone(796, 360).rowH === 48, 'touch table rows 48');
ok(desk(1280, 800).rowH === T.rowPointer && desk(1280, 800, { pointer: 'touch' }).rowH === K.TOUCH, 'density from the pointer');
ok(T.edgeDead === 32, 'swipe dead zone: the shell\'s 32 Back strip');

// A desk: Settings' wide layout from 320 + 480.
const d = desk(1280, 800);
ok(d.nav === 'sidebar' && d.sidebar.x === 0 && d.sidebar.w === 320 && d.sidebar.h === 800, 'the 320 list at the left');
ok(desk(800, 700).nav === 'sidebar' && desk(799, 700).nav === 'tabbar', 'under 800: the phone layout (Settings narrow)');
ok(d.top.x === 6 && d.top.y === 0 && d.top.w === 308 && d.top.h === 56 && d.navTop === 62, 'list top row 56, INSET in; the views island under it');
ok(d.contentW === 948 && d.contentX === 326 && d.contentTop === 6, 'page: the pane less INSET, at most 960');
ok(desk(1600, 800).contentW === 960 && near(desk(1600, 800).contentX, 320 + 6 + (1280 - 12 - 960) / 2), 'page 960, centred (mx_auto)');
ok(d.reveal === 0 && desk(1280, 800, {}, { ...T, sheetTop: 'contract' }).reveal === 280, 'no reveal gap (no app has one); the docs\' gap behind Tune');
ok(near(revealGap(700, 0), 252) && near(revealGap(400, 150), 56), 'the docs\' reveal gap: 36% less the top, at least 56');
const dOpen = desk(1280, 800, { sheetOpen: true });
ok(dOpen.sideOpen && dOpen.contentW === 960 - 406 - 12 && dOpen.table, 'side sheet open: the page in what is left; the table keeps its columns that fit');
ok(desk(1052, 900).table && !desk(1051, 900).table, 'desk table from 720 of page');
ok(desk(1200, 900).sheet === 'side' && desk(1199, 900).sheet === 'bottom', 'desk side sheet from 880 of page');
ok(d.graphs === 'tab' && d.tabList.includes('graphs') && d.metersCard, 'desk: Graphs in the list, readouts on the page');
const foot = desk(1280, 800, { footerH: 60 });
ok(foot.contentBottom === 740 && foot.sidebar.h === 740, 'the footer shortens the page and the list');
ok(desk(1280, 800, { footerH: 9999 }).footerH === 400, 'the footer takes at most half the window');
ok(phone(360, 796, { footerH: 60 }).footerH === 0, 'no footer on the phone');
const narrowDesk = desk(760, 700, { footerH: 50 });
ok(narrowDesk.tabs === 'bottom' && narrowDesk.barsTop === 700 - 50 - 52, 'narrow desk: the tab bar above the footer');

// Column yield: User goes first, CPU never.
const widths = (cols) => NAME_MIN_W + cols.reduce((s, c) => s + COL_W[c], 0);
const all = ['cpu', 'mem', 'gpu', 'bat', 'state', 'user'];
ok(fitColumns('apps', widths(all)).shown.length === 6, 'all columns fit exactly');
ok(!fitColumns('apps', widths(all) - 1).shown.includes('user') && fitColumns('apps', widths(all) - 1).shown.includes('state'), 'user yields first');
ok(JSON.stringify(fitColumns('apps', 100).shown) === '["cpu"]' && fitColumns('apps', 100).dropped.length === 5, 'only CPU at the smallest; dropped stay listed');
ok(!fitColumns('apps', 9999, ['gpu']).shown.includes('gpu'), 'a hidden column stays hidden');
ok(d.cols.apps.shown.length === 6 && dOpen.cols.apps.shown.length < 6, 'desk: all columns on the page, fewer with the sheet');

// Keys: the app knows only the height (bottom_inset); rows or columns from the band alone.
const pk = phone(360, 796, { keys: { h: 304, split: false, halfW: 360 }, typing: true });
ok(pk.keys.mode === 'rows' && pk.contentBottom === 796 - 304 && pk.tabs === 'bottom' && pk.padBottom === 304 + 6, 'portrait keys: rows; the bar stays under the keys; the last island INSET clear');
const lk = phone(796, 360, { keys: { h: 169, split: true, halfW: 271 }, typing: true });
ok(lk.keys.mode === 'columns' && lk.keys.cols === 2 && lk.keys.rows === 1, `landscape keys: columns (${lk.keys.cols} × ${lk.keys.rows})`);
ok(!('sortIn' in lk.keys) && !('midW' in lk.keys), 'nothing is laid out around the split halves');
const top = STATUS + 6 + 56 + 10;
const bandAt = (avail) => phone(996, 1000, { keys: { h: 1000 - (avail + top + 6) - 1e-9, split: true, halfW: 300 } }).keys.mode; // 1e-9: the strip's height is not a whole number
ok(bandAt(160) === 'rows' && bandAt(159) === 'columns', 'band 160 is rows, 159 columns');

// Nothing unreachable: every shape offers Tune and Tree, and every view.
for (const [w, h, o] of [[360, 796, {}], [796, 360, {}], [288, 800, {}], [1280, 800, { shell: 'desk', pointer: 'mouse' }], [676, 622, { shell: 'desk', pointer: 'mouse' }], [373, 622, { shell: 'desk', pointer: 'mouse' }], [1280, 192, {}], [178, 178, {}], [540, 1195, {}], [1195, 540, {}]]) {
  const P = plan(w, h, T, o);
  ok(P.more.includes('Tune') && P.more.includes('Tree'), `More holds Tune and Tree at ${w}×${h}`);
  if (P.shape !== 'full') ok(['Apps', 'Processes', 'Graphs', 'Sort by'].every((x) => P.more.includes(x)), `small shape ${w}×${h} keeps the views and sort in More`);
  else ok(['apps', 'processes', 'graphs'].every((v) => P.tabList.includes(v) || (v === 'graphs' && P.graphs === 'column')), `every view reachable at ${w}×${h}`);
}

console.log(`${n - fails} of ${n} passed`);
process.exit(fails ? 1 : 0);
