// PROTOTYPE — the Tune sheet (house pattern from /tmp/split-osk-mock/tune.js):
// the brief's §9 values, Copy as JSON, Reset; plus preview links and the
// stress cases, so Simon can judge them on the phone.
import { S, save, params } from './state.js?v=r6a';
import { DEFAULTS } from './plan.js?v=r6a';
import { copy, resetAll } from './controller.js?v=r6a';
import { notice } from './actions.js?v=r6a';

const SLIDERS = [
  ['tickMs', 'Update every', 500, 3000, 100, (v) => `${v} ms`],
  ['resortMs', 'Re-sort every', 1000, 10000, 500, (v) => `${v} ms`],
  ['holdMs', 'Hold order after touch', 0, 5000, 250, (v) => `${v} ms`],
  ['swipeReveal', 'Show Close at', 20, 60, 1, (v) => `${v}% of row`],
  ['swipeCommit', 'Close at', 50, 90, 1, (v) => `${v}% of row`],
  ['edgeDead', 'Swipe dead zone at edges (the shell\'s Back strip)', 0, 48, 1, (v) => `${v} lp`],
  ['closeGraceMs', 'Offer Force close after', 2000, 15000, 500, (v) => `${(v / 1000).toFixed(1)} s`],
  ['fillAlpha', 'Fill strength (Row content fills)', 0.06, 0.3, 0.01, (v) => v.toFixed(2)],
  ['rowTouch', 'Phone row height', 56, 84, 1, (v) => `${v}`],
  ['rowPointer', 'Desk row height', 24, 40, 1, (v) => `${v}`],
  ['sparkSeconds', 'Graph length', 30, 300, 10, (v) => `${v} s`],
  ['tableMinW', 'Columns from width', 560, 960, 10, (v) => `${v}`],
  ['graphsInlineW', 'Graph column from width (phone shell)', 960, 1400, 10, (v) => `${v}`],
];

const STRESS = [['', 'Live'], ['loading', 'Loading'], ['noaccess', 'No access to other users'], ['noapps', 'No apps open'], ['oneapp', 'One app']];

export function buildTune(el, h) {
  el.innerHTML = `
    <div class="grip" data-t="grip" aria-label="Drag to resize the Tune panel"><span></span></div>
    <div class="head"><h1>Tune</h1><button class="btn plain" data-t="fold">Fold</button><button class="btn primary" data-t="copy">Copy</button><button class="btn plain" data-t="done">Done</button></div>
    <div class="body">
    <p class="note">The app stays live above this panel: drag a dial and watch it change. Drag the grip to resize; Fold keeps only this bar.</p>
    <p class="note">PROTOTYPE. Every value is a guess until you judge it on the phone. Copy puts them all on the clipboard as JSON.</p>
    <div class="grid sliders"></div>
    <h2>Share mark</h2>
    <div class="rowb" data-seg="shareMark"><button class="btn plain" data-v="meter">Meter by the value</button><button class="btn plain" data-v="fill">Row content fills</button><button class="btn plain" data-v="none">Value only, one bar</button></div>
    <h2>Share mark measures</h2>
    <div class="rowb" data-seg="fillScale"><button class="btn plain" data-v="phone">Share of phone</button><button class="btn plain" data-v="top">Share of top row</button></div>
    <h2>Liquid animations (Denial setting; yours is on)</h2>
    <div class="rowb" data-seg="liquid"><button class="btn plain" data-v="true">On: levels pour</button><button class="btn plain" data-v="false">Off: values settle</button></div>
    <h2>Desk: where the page starts</h2>
    <div class="rowb" data-seg="sheetTop"><button class="btn plain" data-v="commands">At the top (Settings)</button><button class="btn plain" data-v="contract">36% down (the docs)</button></div>
    <h2>Quick tile</h2>
    <div class="rowb" data-seg="tileLevel"><button class="btn plain" data-v="false">Text only</button><button class="btn plain" data-v="true">Load as liquid (needs an SDK change)</button></div>
    <h2>Stress cases</h2>
    <div class="rowb" data-seg="stress">${STRESS.map(([v, l]) => `<button class="btn plain" data-v="${v}">${l}</button>`).join('')}</div>
    <h2>Plan now</h2>
    <p class="why" data-o="why"></p>
    <h2>Preview</h2>
    <div class="rowb">
      <a class="btn plain" href="?view=ladder" target="_blank">Size ladder</a>
      <a class="btn plain" href="?view=tile" target="_blank">Quick tile and desk card</a>
      <a class="btn plain" href="?w=1440&h=900&pointer=mouse" target="_blank">Desk 1440 × 900</a>
      <button class="btn plain" data-t="demo">Bring closed apps back</button>
      <button class="btn plain" data-t="reset">Reset to defaults</button>
    </div>
    </div>`;
  dock(el);
  const slider = ([k, label, min, max, step]) =>
    `<label class="sl">${label}<output data-o="${k}"></output><input type="range" min="${min}" max="${max}" step="${step}" data-k="${k}"></label>`;
  el.querySelector('.sliders').innerHTML = SLIDERS.map(slider).join('');
  el.addEventListener('input', (e) => {
    const k = e.target.dataset.k;
    if (!k) return;
    S.T[k] = parseFloat(e.target.value);
    h.tuneChanged();
    refresh(h.P());
  });
  el.addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b) return;
    const seg = b.closest('[data-seg]')?.dataset.seg;
    if (seg === 'fillScale') S.T.fillScale = b.dataset.v;
    else if (seg === 'shareMark') S.T.shareMark = b.dataset.v;
    else if (seg === 'tileLevel') S.T.tileLevel = b.dataset.v === 'true';
    else if (seg === 'liquid') S.T.liquid = b.dataset.v === 'true';
    else if (seg === 'sheetTop') S.T.sheetTop = b.dataset.v;
    else if (seg === 'stress') S.stress = b.dataset.v;
    else if (b.dataset.t === 'copy') {
      const json = JSON.stringify({ source: 'asama-procmock, round 5', tune: S.T, seenAt: h.P() && [Math.round(h.P().W), Math.round(h.P().H)], pointer: h.P()?.pointer }, null, 2);
      copy(json, (ok) => notice(ok ? `Copied ${Object.keys(S.T).length} values as JSON` : 'Copy failed: the JSON is shown. Select it and copy it.', { short: ok ? `Copied ${Object.keys(S.T).length} values` : 'Select the JSON and copy' }));
    } else if (b.dataset.t === 'done') return h.closeTune();
    else if (b.dataset.t === 'reset') Object.assign(S.T, DEFAULTS);
    else if (b.dataset.t === 'demo') resetAll(h);
    else if (b.dataset.t === 'fold') { el.classList.toggle('folded'); b.textContent = el.classList.contains('folded') ? 'Unfold' : 'Fold'; return; }
    h.tuneChanged();
    refresh(h.P());
  });

  function refresh(P) {
    for (const [k, , , , , fmt] of SLIDERS) {
      const input = el.querySelector(`[data-k="${k}"]`);
      if (document.activeElement !== input) input.value = S.T[k];
      el.querySelector(`[data-o="${k}"]`).textContent = fmt(S.T[k]);
    }
    const on = (seg, v) => { for (const b of el.querySelectorAll(`[data-seg="${seg}"] button`)) { b.classList.toggle('sel', b.dataset.v === v); b.setAttribute('aria-pressed', String(b.dataset.v === v)); }; };
    on('fillScale', S.T.fillScale);
    on('shareMark', S.T.shareMark);
    on('tileLevel', String(S.T.tileLevel));
    on('liquid', String(S.T.liquid));
    on('sheetTop', S.T.sheetTop);
    on('stress', S.stress);
    if (P) el.querySelector('[data-o="why"]').textContent = `${Math.round(P.W)} × ${Math.round(P.H)} lp, ${P.pointer}, ${P.shell} shell. ${P.why.join('. ')}. Tabs: ${P.tabs}. Detail: ${P.sheet} sheet.${P.cols ? ` Columns: ${P.cols.apps.shown.join(', ')}${P.cols.apps.dropped.length ? ` (in More: ${P.cols.apps.dropped.join(', ')})` : ''}.` : ''}`;
  }
  return { refresh };
}

// Dock: a bottom drawer when the app is taller than wide, a side panel
// otherwise, so the live app stays visible while the dials move.
const DOCK_KEY = 'asama-procmock-tune-dock';
function dock(el) {
  const host = el.parentElement;
  let frac = parseFloat(localStorage.getItem(DOCK_KEY)) || 0.42;
  const apply = () => {
    const r = host.getBoundingClientRect();
    el.dataset.dock = r.width > r.height ? 'side' : 'bottom';
    el.style.setProperty('--tune-frac', String(frac));
  };
  new ResizeObserver(apply).observe(host);
  apply();
  const grip = el.querySelector('.grip');
  grip.addEventListener('pointerdown', (e) => {
    e.stopPropagation();
    grip.setPointerCapture(e.pointerId);
    el.classList.remove('folded');
    const r = host.getBoundingClientRect();
    const side = el.dataset.dock === 'side';
    const move = (m) => {
      const f = side ? (r.right - m.clientX) / r.width : (r.bottom - m.clientY) / r.height;
      frac = Math.min(0.8, Math.max(0.2, f));
      el.style.setProperty('--tune-frac', String(frac));
    };
    const up = () => {
      grip.removeEventListener('pointermove', move);
      localStorage.setItem(DOCK_KEY, String(frac));
    };
    grip.addEventListener('pointermove', move);
    grip.addEventListener('pointerup', up, { once: true });
    grip.addEventListener('pointercancel', up, { once: true });
  });
}

export const _p = params;
export const _s = save;
