// PROTOTYPE — the detail sheet's content, for an app row or one process.
// Phone: a bottom sheet (modal_sheet, max 85% of h, dim 0.28). Wide: a 400
// side sheet that does not dim the table.
import { S } from './state.js?v=r6a';
import { BY_ID, BY_PID, FACT_TEXT, CORES, groupHistory } from './data.js?v=r6a';
import { closeVerb, canForce, groupOwner, needsPolkit, livePids } from './actions.js?v=r6a';
import { procState } from './tree.js?v=r6a';
import { HADES_COMMAND } from './procs.js?v=r6a';
import { pct, gb, esc, ago, DASH } from './format.js?v=r6a';
import { tile, sparkSvg } from './ui.js?v=r6a';
import { icon, ib } from './icons.js?v=r6a';
import { valueOf, hiddenBySystem } from './rows.js?v=r6a';

// One stat of the 2 × 2 panel: what it is, the number, one quiet line.
const stat = (k, v, s = '') => `<div class="stat"><div class="k">${k}</div><div class="v">${v}</div><div class="s">${s || '&nbsp;'}</div></div>`;
const fact = (ic, text) => `<div class="fact">${ib(ic, 18)}<span>${text}</span></div>`;
// Battery share is an estimate: the word stays, small, before the number.
const estimate = (v) => (v == null ? DASH : `<span class="q">${v < 1 ? 'under' : 'about'}</span>${v < 1 ? 1 : Math.round(v)}%`);

function factsFor(g, sg) {
  const out = [];
  for (const f of g.facts ?? []) {
    if (f === 'screenOn') out.push(fact('display', FACT_TEXT.screenOn));
    if (f === 'cpuFloor') out.push(fact('gamepad', FACT_TEXT.cpuFloor));
    if (f === 'paused') {
      out.push(fact('hold', `Paused by Denial ${ago(g.pausedMin * 60000)}. It does not draw until you open it.`));
      if (sg && sg.cpu >= 1) out.push(fact('alert', `It still uses ${Math.round(sg.cpu)}% CPU while paused.`));
    }
    if (f === 'delaysSleep') out.push(fact('recent', FACT_TEXT.delaysSleep));
    if (f === 'delaysSleepDenial') out.push(fact('recent', FACT_TEXT.delaysSleepDenial));
  }
  if (g.restarts) out.push(fact('recent', 'systemd starts it again when it stops.'));
  const owner = groupOwner(g);
  if (owner !== 'simon') out.push(fact('lock', /^\d+$/.test(owner) ? `Runs as Android user ${owner}` : `Runs as ${owner}`));
  if (g.unit) out.push(fact('settings', `Unit <span class="mono">${esc(g.unit).replace(/([-.])/g, "$1<wbr>")}</span>`));
  return out.join('');
}

function commandFor(g) {
  if (g.id === 'hades') return HADES_COMMAND;
  const p = BY_PID.get(g.pids[0]);
  return p?.cmd ?? g.name;
}

function actionsFor(g) {
  const v = closeVerb(g);
  const lock = needsPolkit(groupOwner(g)) ? icon('lock', 18) : '';
  if (!v) return g.close === 'none' ? '<p class="hint">Denial cannot close itself here. Processes → the signal menu keeps it.</p>' : '';
  if (g.close === 'session') return `<button class="btn primary" data-act="end-session">${lock}End game session</button>`;
  if (g.close === 'service') return `<div class="btn-row"><button class="btn primary" data-act="stop-service">${lock}Stop service</button><button class="btn plain" data-act="restart-service">Restart service</button></div>`;
  return `<button class="btn primary" data-act="close">Close</button>${canForce(g) ? `<button class="btn plain" data-act="force">${lock}Force close</button>` : ''}`;
}

export function groupSheet(g, ctx) {
  const sg = ctx.sample.groups.get(g.id);
  const L = ctx.loading;
  const cpu = valueOf(g, sg, 'cpu', L), mem = valueOf(g, sg, 'mem', L), gpu = valueOf(g, sg, 'gpu', L), bat = valueOf(g, sg, 'bat', L);
  const cores = cpu == null ? '' : `${((cpu * CORES) / 100).toFixed(1)} cores`;
  const pkg = BY_PID.get(g.pids[0])?.pkg;
  const sub = g.kind;
  const pkgLine = pkg && g.kind.startsWith('Android') && g.id !== 'androidsys' ? `<div class="t2">${esc(pkg)}</div>` : '';
  const pids = livePids(g.id);
  const showAll = ctx.ui.allProcs;
  const procs = pids.map((pid) => BY_PID.get(pid)).sort((a, b) => (ctx.sample.procs.get(b.pid)?.cpu ?? 0) - (ctx.sample.procs.get(a.pid)?.cpu ?? 0));
  const shown = showAll ? procs : procs.slice(0, 5);
  const hist = groupHistory(g.id, ctx.n, S.T.sparkSeconds, S.gone);
  const hidden = hiddenBySystem(g);
  const peak = Math.max(0, ...hist);
  return {
    head: `${tile(g, 46)}<div class="tt"><div class="t1">${esc(g.name)}</div><div class="t2">${esc(sub)}</div>${pkgLine}</div>
      <button class="ibtn" data-act="sheet-close" aria-label="Close details">${icon('close', 22)}</button>`,
    stats: `${stat('CPU', pct(cpu), cores)}${stat('Memory', gb(mem))}${stat('GPU', pct(gpu))}${stat('Battery', estimate(bat), 'since unplugged')}`,
    // The graph is scaled to this app's own peak, so the peak is said in words.
    spark: `<div class="lab"><span>CPU</span>${hidden || L ? '' : `<span class="note">peak ${pct(peak)}</span>`}</div>
      <div class="plot">${sparkSvg(hidden ? [] : hist, 300, 56, Math.max(5, peak) * 1.15, 'graph')}<div class="ends"><span>${S.T.sparkSeconds} s ago</span><span>Now</span></div></div>`,
    facts: `${hidden ? fact('lock', 'Hidden by the system. Denial cannot read other users’ processes without your password.') : ''}${factsFor(g, sg)}`,
    procsLab: `<span>Processes (${pids.length})</span>${procs.length > 5 ? `<button class="chip-link" data-act="all-procs">${showAll ? 'Show fewer' : 'Show all'}</button>` : ''}`,
    procs: shown.map((p) => `<div class="prow" data-pid="${p.pid}"><span class="pn">${esc(p.name)}</span><span class="pv">${pct(L ? null : ctx.sample.procs.get(p.pid)?.cpu)}</span></div>`).join(''),
    cmd: cmdIsland(commandFor(g), ctx),
    actions: actionsFor(g),
  };
}

function cmdIsland(cmd, ctx) {
  return `<div class="sub-island"><div class="lab"><span>Command</span><span class="links"><button class="chip-link" data-act="cmd-all">${ctx.ui.cmdAll ? 'Show less' : 'Show all'}</button><button class="chip-link" data-act="copy-cmd">Copy</button></span></div>
    <div class="cmd mono${ctx.ui.cmdAll ? '' : ' clamp'}" data-cmd>${esc(cmd)}</div></div>`;
}

function chain(p) {
  const out = [];
  let q = p;
  for (let i = 0; q && i < 30; i++) { out.unshift(q); q = BY_PID.get(q.ppid); }
  return out;
}

export function procSheet(p, ctx) {
  const s = ctx.sample.procs.get(p.pid);
  const g = BY_ID.get(p.group);
  const L = ctx.loading;
  const z = p.stat.startsWith('Z');
  const hidden = S.stress === 'noaccess' && p.user !== 'simon' && !/^\d+$/.test(p.user);
  const cpu = L || hidden ? null : s?.cpu;
  const parent = BY_PID.get(p.ppid);
  const lock = needsPolkit(p.user) ? icon('lock', 18) : '';
  const denial = p.pid === 1980;
  const actions = z
    ? `<p class="hint">Ended. ${esc(parent?.name ?? 'Its parent')} has not collected it yet. Force close does nothing to an ended process.</p>${parent ? `<button class="btn plain" data-act="show-parent" data-pid="${parent.pid}">Show parent</button>` : ''}`
    : p.kernel ? '<p class="hint">A kernel thread. It cannot be closed.</p>'
      : `<button class="btn primary" data-act="proc-close">Close</button><button class="btn plain" data-act="proc-force">${lock}${denial ? 'Force close Denial' : 'Force close'}</button>`;
  return {
    head: `<div class="tt"><div class="t1">${esc(p.name)}</div><div class="t2">pid ${p.pid}, ${esc(p.user)}, ${procState(p)}, in ${esc(g.name)}</div></div>
      <button class="ibtn" data-act="sheet-close" aria-label="Close details">${icon('close', 22)}</button>`,
    stats: `${stat('CPU', pct(cpu), cpu == null ? '' : `${((cpu * CORES) / 100).toFixed(2)} cores`)}${stat('Memory', gb(L || hidden ? null : s?.mem))}${stat('Threads', String(p.threads))}${stat('Priority', `nice ${p.nice}`, 'F7 / F8')}`,
    spark: '',
    facts: needsPolkit(p.user) ? fact('lock', `Runs as ${esc(p.user)}`) : '',
    procsLab: '<span>Started by</span>',
    procs: chain(p).map((q, i) => `<div class="prow" data-pid="${q.pid}" style="padding-left:${12 + Math.min(i, 8) * 10}px"><span class="pn">${esc(q.name)}</span><span class="pv">${q.pid}</span></div>`).join(''),
    cmd: cmdIsland(p.cmd, ctx),
    actions,
  };
}

export const SHEET_PARTS = ['head', 'stats', 'spark', 'facts', 'procsLab', 'procs', 'cmd', 'actions'];
export const sheetSkeleton = () => `<div class="sheet-head" data-part="head"></div><div class="stats" data-part="stats"></div>
  <div class="sub-island" data-part="spark"></div><div class="facts" data-part="facts"></div>
  <div class="sub-island"><div class="lab" data-part="procsLab"></div><div data-part="procs"></div></div>
  <div data-part="cmd"></div><div class="actions" data-part="actions"></div>`;

// The parts of the open sheet, or null.
export function sheetParts(ctx) {
  const sh = S.sheet;
  if (!sh) return null;
  if (sh.type === 'group') {
    const g = BY_ID.get(sh.id);
    return g ? groupSheet(g, ctx) : null;
  }
  const p = BY_PID.get(sh.id);
  return p ? procSheet(p, ctx) : null;
}
