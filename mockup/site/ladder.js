// PROTOTYPE — ?view=ladder: the real page in frames at each size of the
// ladder (intrinsic-design: the mock-up is the algorithm). Each frame runs
// the same plan() and the same code, at its true size in lp, scaled to fit.
import { plan, K } from './plan.js?v=r6a';
import { UNITS } from './units.js?v=r6a';
import { S } from './state.js?v=r6a';
import { oskGeometry } from './keyboard.js?v=r6a';

export const LADDER = [
  ['Phone, portrait', 405, 896, 'touch', ''],
  ['Phone, landscape', 896, 405, 'touch', ''],
  ['Landscape, split keyboard up, filtering “sig”', 896, 405, 'touch', '&filter=sig'],
  ['Desk: 2880 × 1800 monitor at scale 2', 1440, 900, 'mouse', ''],
  ['Desk, detail open', 1440, 900, 'mouse', '&sheet=hades&focus=hades'],
  ['Narrow and tall pane', 324, 900, 'touch', ''],
  ['Desk window under 800 units: the phone layout, as Settings narrow', 760, 700, 'mouse', ''],
  ['Narrow desk window', 420, 700, 'mouse', ''],
  ['asama portrait at its true scale 2 (608 × 1344 lp)', 608, 1344, 'touch', ''],
  ['asama landscape at its true scale 2', 1344, 608, 'touch', ''],
  ['Wide and short pane', 1440, 216, 'mouse', ''],
  ['Tiny', 200, 200, 'touch', ''],
];

export function renderLadder(root) {
  document.body.classList.add('scrolls');
  document.documentElement.style.overflow = 'auto';
  root.style.position = 'static';
  root.style.overflow = 'visible';
  const maxW = Math.min(innerWidth - 32, 1100);
  root.innerHTML = `<div class="ladder"><h1>plan(width, height) across the ladder</h1>
    <p>PROTOTYPE. Each frame is the live page at its true size, scaled to fit; the caption is what plan() decided. Frames are the screen's lp; the app inside lays out in app units of ${UNITS.unit} lp (APP_ZOOM 0.9 × apps scale ${UNITS.unit / 0.9}). Tap a caption to open that size alone.</p><div class="cells"></div></div>`;
  const cells = root.querySelector('.cells');
  for (const [name, w, h, pointer, extra] of LADDER) {
    const W = w, H = h;
    const insets = pointer === 'touch';
    const u = UNITS.unit, k = extra.includes('filter') && pointer === 'touch' ? oskGeometry(W, H, insets ? K.GESTURE_INSET * u : 0) : null;
    const keys = k ? { ...k, h: k.h / u, halfW: k.halfW / u, pad: (k.pad ?? 0) / u } : null;
    const P = plan(W / u, H / u, S.T, { pointer, shell: insets ? 'phone' : 'desk', insetTop: insets ? K.STATUS_LP / u : 0, insetBottom: insets ? K.GESTURE_INSET : 0, keys, typing: !!keys, sheetOpen: extra.includes('sheet') });
    const scale = Math.min(1, maxW / w, 760 / h);
    const url = `?w=${w}&h=${h}&pointer=${pointer}${extra}`;
    const cell = document.createElement('div');
    cell.className = 'cell';
    cell.innerHTML = `<div class="cap"><a href="${url}"><b>${name}</b></a>, ${w} × ${h} lp, ${P.shell} shell, shown at ${Math.round(scale * 100)}%. ${P.why.join('; ')}${P.tabs ? `; tabs ${P.tabs}` : ''}${P.sheet ? `; ${P.sheet} sheet` : ''}${P.cols ? `; columns ${P.cols.apps.shown.join(', ')}` : ''}.</div>
      <div class="frame" style="width:${w * scale}px;height:${h * scale}px"><iframe src="${url}&embed=1" width="${w}" height="${h}" style="transform:scale(${scale})" title="${name}"></iframe></div>`;
    cells.appendChild(cell);
  }
}
