// PROTOTYPE — Graphs, drawn as Sensors draws a reading: the label in accent
// text, the reading at 26, the graph with its ends named under it. The order
// is the measures' order everywhere: CPU, Memory, GPU, Battery. On the phone
// tab each is an island; in the desk column they are one Phone island with
// hairlines between (BRIEF §3 desk wireframe). Accent is the only data colour.
import { S } from './state.js?v=r6a';
import { MEM_TOTAL, SWAP_TOTAL } from './data.js?v=r6a';
import { sparkSvg, setHtml } from './ui.js?v=r6a';
import { gb } from './format.js?v=r6a';

const W = 300; // the sparkline's own units; it stretches to the island

const reading = (v, side = '') => `<div class="reading"><span class="big">${v == null ? '–' : `${Math.round(v)}%`}</span><span class="aside">${side}</span></div>`;
const ends = (a, b) => `<div class="ends"><span>${a}</span><span>${b}</span></div>`;
const bars = (cores) => cores.map((c, i) => `<i title="Core ${i}"><b style="height:${Math.round(c * 100)}%"></b></i>`).join('');

function parts(ctx, sparkH) {
  const ph = ctx.sample.phone, h = ctx.hist, L = ctx.loading;
  const ago = `${S.T.sparkSeconds} s ago`;
  const appsPct = (ph.mem / MEM_TOTAL) * 100, cachePct = (ph.cache / MEM_TOTAL) * 100;
  const hoursLeft = Math.max(1, Math.round((ph.battery / 100) * 24 / ph.watts)); // 24 Wh pack (inferred)
  return {
    cpu: `<span class="cap">CPU</span>${reading(L ? null : ph.cpu, `${Math.round(ph.tempCpu)} °C`)}
      ${sparkSvg(h.cpu, W, sparkH, 100, 'graph')}${ends(ago, 'Now')}
      <div class="cluster"><span>6 cores, 3.6 GHz</span><span class="cores">${bars(ph.cores.slice(0, 6))}</span></div>
      <div class="cluster"><span>2 cores, 4.6 GHz</span><span class="cores">${bars(ph.cores.slice(6))}</span></div>`,
    mem: `<span class="cap">Memory</span>${reading(L ? null : ph.memPct, `of ${MEM_TOTAL.toFixed(1)} GB`)}
      <div class="membar"><span class="apps" style="width:${appsPct.toFixed(1)}%"></span><span class="cache" style="width:${cachePct.toFixed(1)}%"></span></div>
      <div class="ends under"><span>Apps ${ph.mem.toFixed(1)} GB</span><span style="left:clamp(100px, ${appsPct.toFixed(1)}%, 100% - 96px)">Cache ${gb(ph.cache)}</span></div>
      <div class="swapline"><b style="width:${(ph.swap / SWAP_TOTAL) * 100}%"></b></div>
      <div class="sub">Swap ${ph.swap ? gb(ph.swap).replace(' GB', '') : 0} of ${SWAP_TOTAL.toFixed(1)} GB</div>`,
    gpu: `<span class="cap">GPU</span>${reading(L ? null : ph.gpu)}
      ${sparkSvg(h.gpu, W, sparkH, 100, 'graph')}${ends(ago, 'Now')}`,
    bat: `<span class="cap">Battery</span>${reading(ph.battery, `${ph.watts.toFixed(1)} W`)}
      ${ends(`About ${hoursLeft} h left`, `${Math.round(ph.tempBattery)} °C`)}`,
  };
}

const ORDER = ['cpu', 'mem', 'gpu', 'bat'];

export function graphsHtml(ctx, compact = false) {
  const p = parts(ctx, compact ? 48 : 64);
  if (compact) return `<div class="island graph all">${ORDER.map((k) => `<div class="part" data-g="${k}">${p[k]}</div>`).join('')}</div>`;
  return ORDER.map((k) => `<div class="island graph" data-g="${k}">${p[k]}</div>`).join('');
}

export function renderGraphs(el, ctx, compact = false) {
  if (!el.firstElementChild || !el.firstElementChild.classList.contains('pane-in')) el.innerHTML = '<div class="pane-in"></div>';
  const key = `${ctx.n}|${ctx.loading}|${compact}|${S.T.sparkSeconds}|${ctx.P.shell}`;
  if (el._k === key) return;
  el._k = key;
  setHtml(el.firstElementChild, graphsHtml(ctx, compact));
}
