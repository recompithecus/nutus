// PROTOTYPE — ?view=tile: the quick-settings tile (QuickTileState holds only
// icon, title, subtitle, active, enabled, busy: so it is text) and the desk
// dashboard card (ShellDashboardCard builds any widget: meters + top 3).
import { S } from './state.js?v=r6a';
import { sampleCached, history, GROUPS } from './data.js?v=r6a';
import { onFrame } from './motion.js?v=r6a';
import { meter, tile, setHtml, html } from './ui.js?v=r6a';
import { icon } from './icons.js?v=r6a';
import { pct, esc } from './format.js?v=r6a';

export function renderTile(root) {
  root.innerHTML = `<div class="shade" style="height:100%;overflow:auto;background:var(--sh-panel-solid)">
    <div><p class="hint" style="margin:0 0 8px">Quick tile, wide span (shade, 340 × 62 lp)</p><div class="qt"></div>
      <p class="hint" style="margin:16px 0 8px">Idle</p><div class="qt-idle"></div></div>
    <div><p class="hint" style="margin:0 0 8px">Desk dashboard card</p><div class="dcard"></div></div></div>`;
  let lastN = -1;
  onFrame((t) => {
    const n = Math.floor(t / S.T.tickMs);
    if (n === lastN) return;
    lastN = n;
    const s = sampleCached(n);
    const ph = s.phone;
    const ranked = GROUPS.filter((g) => s.groups.has(g.id)).map((g) => ({ g, v: s.groups.get(g.id).cpu })).sort((a, b) => b.v - a.v);
    const topG = ranked[0];
    // active = some app above 50% CPU for 30 s; Hades is at about 25%, so off.
    const active = topG.v > 50;
    const level = S.T.tileLevel ? `<span class="liquid" style="height:${ph.cpu.toFixed(0)}%"></span>` : '';
    setHtml(root.querySelector('.qt'), `<div class="qtile${active ? ' active' : ''}">${level}<span class="ico">${icon('progress', 24)}</span><span class="tt"><div class="t1">${esc(topG.g.name)} ${pct(topG.v)}</div><div class="t2">CPU ${Math.round(ph.cpu)}%  Memory ${Math.round(ph.memPct)}%</div></span></div>`);
    setHtml(root.querySelector('.qt-idle'), `<div class="qtile"><span class="ico">${icon('progress', 24)}</span><span class="tt"><div class="t1">Nothing busy</div><div class="t2">CPU 4%  Memory 31%</div></span></div>`);
    const hist = { cpu: history(n, 90, (p) => p.cpu), gpu: history(n, 90, (p) => p.gpu), mem: history(n, 90, (p) => p.memPct) };
    const rows = ranked.slice(0, 3).map(({ g, v }) => `<div class="row one" style="--row-h:44px"><div class="fg"><span class="tl">${tile(g, 28)}</span><div class="text"><div class="name">${esc(g.name)}</div></div><div class="vcol"><span class="track"><i class="fill" style="--w:${(v / 100).toFixed(3)}"></i></span><div class="value">${pct(v)}</div></div></div></div>`).join('');
    setHtml(root.querySelector('.dcard'), `<div class="h">Phone</div><div class="meters">${meter({ caption: 'CPU', hist: hist.cpu, value: String(Math.round(ph.cpu)), w: 34 })}${meter({ caption: 'Memory', hist: hist.mem, value: String(Math.round(ph.memPct)), w: 34 })}${meter({ caption: 'GPU', hist: hist.gpu, value: String(Math.round(ph.gpu)), w: 34 })}</div>
      <div style="display:flex;flex-direction:column">${rows}</div>
      <button class="btn plain" onclick="location.href='./?tab=processes'">Open Processes</button>`);
  });
  return html('<span></span>');
}
