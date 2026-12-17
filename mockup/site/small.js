// PROTOTYPE — the two small shapes: the strip (wide and short: meters plus
// the top groups side by side, Filter and More) and tiny (one readout and
// More). Everything else is one tap away in More; the detail opens at
// window level.
import { S } from './state.js?v=r6a';
import { visibleGroups } from './actions.js?v=r6a';
import { valueOf, share, MEASURE_LABEL } from './rows.js?v=r6a';
import { measureText } from './format.js?v=r6a';
import { meter, iconButton, setHtml, html, tile } from './ui.js?v=r6a';
import { esc } from './format.js?v=r6a';

function top(ctx, k) {
  return visibleGroups(ctx.t)
    .map((g) => ({ g, v: valueOf(g, ctx.sample.groups.get(g.id), S.measure, ctx.loading) }))
    .sort((a, b) => (b.v ?? -1) - (a.v ?? -1)).slice(0, k);
}

export function renderSmall(app, ctx) {
  const { P } = ctx;
  let el = app.querySelector('.smallshape');
  if (!el) { el = html('<div class="smallshape"></div>'); app.insertBefore(el, app.querySelector('.top')); }
  const ph = ctx.sample.phone, h = ctx.hist;
  const v = (x) => (ctx.loading ? '–' : String(Math.round(x)));
  if (P.shape === 'strip') {
    // A cell is rounded by 18: a fill narrower than its corner is a sliver, so it is not drawn.
    const cellW = (P.W - P.strip.metersW - 2 * 48 - 5 * 12) / P.strip.cells - 8;
    const fillPct = (val) => { const s = share(S.measure, val); return s * cellW < 20 ? 0 : (s * 100).toFixed(1); };
    const cells = top(ctx, P.strip.cells).map(({ g, v: val }) =>
      `<div class="cell row" data-gid="${g.id}" role="button" tabindex="0"><span class="fill" style="width:${fillPct(val)}%"></span>${tile(g, 32)}<span class="nm">${esc(g.name)}</span><span class="vv">${measureText(S.measure, val)}</span></div>`).join('');
    setHtml(el, `<div class="strip"><div class="meters" style="width:${P.strip.metersW}px">
      ${meter({ caption: 'CPU', hist: h.cpu, value: v(ph.cpu), w: 80 })}${meter({ caption: 'Memory', hist: h.mem, value: v(ph.memPct), w: 80 })}${meter({ caption: 'GPU', hist: h.gpu, value: v(ph.gpu), w: 80 })}</div>
      <div class="cells">${cells}</div>${iconButton('search', 'Filter', 'data-act="filter"')}${iconButton('more', 'More', 'data-act="more-menu"')}</div>`);
  } else {
    const [first] = top(ctx, 1);
    setHtml(el, `<div class="tiny row" data-gid="${first?.g.id ?? ''}">${iconButton('more', 'More', 'data-act="more-menu"')}
      <span class="nm">${first ? esc(first.g.name) : 'Nothing busy'}</span><span class="vv">${first ? measureText(S.measure, first.v) : ''}</span>
      <span class="hint">${S.measure === 'bat' ? 'Battery, an estimate' : `${MEASURE_LABEL[S.measure]}, phone ${v({ cpu: ph.cpu, mem: ph.memPct, gpu: ph.gpu }[S.measure])}%`}</span></div>`);
  }
}
