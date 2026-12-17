// PROTOTYPE — the Force close confirm (Denial's island above the gesture
// zone), the Polkit step, menus, the long-press action group, notices.
import { S } from './state.js?v=r6a';
import { BY_ID, BY_PID } from './data.js?v=r6a';
import { needsPolkit, groupOwner, livePids, canForce, closeVerb } from './actions.js?v=r6a';
import { M, now, EASE } from './motion.js?v=r6a';
import { esc } from './format.js?v=r6a';
import { icon, ib } from './icons.js?v=r6a';
import { MEASURES } from './rows.js?v=r6a';

const MESSAGING = new Set(['signal', 'telegram', 'teams']);

export function confirmCopy(c) {
  if (c.type === 'proc') {
    const p = BY_PID.get(c.id);
    if (p.pid === 1980) return { title: 'Force close Denial?', body: 'This ends your session and closes every app.', button: 'Force close', owner: p.user };
    return { title: `Force close ${p.name}?`, body: `${p.name} stops at once. Work it has not saved is lost.`, button: 'Force close', owner: p.user };
  }
  const g = BY_ID.get(c.id);
  const owner = groupOwner(g);
  if (g.close === 'session') return { title: `End the ${g.name} session?`, body: 'Korri stops the game, Steam and the game’s audio. Progress since its last save is lost.', button: 'End session', owner };
  if (g.close === 'service') return { title: `Stop ${g.name}?`, body: `${g.unit ?? 'The service'} stops.${g.restarts ? '' : ' Apps that use it stop working until you start it again.'}`, button: 'Stop service', owner };
  if (g.close === 'none') return { title: `Force close ${g.name}?`, body: 'This ends your session and closes every app.', button: 'Force close', owner };
  const n = livePids(g.id).length;
  const body = MESSAGING.has(g.id) ? `${g.name} stops at once. Messages arrive again when you open it.`
    : `${g.name} stops at once. Work since its last save is lost.${n > 1 ? ` ${n} processes end with it.` : ''}`;
  return { title: `Force close ${g.name}?`, body, button: 'Force close', owner };
}

export function confirmHtml(c) {
  const k = confirmCopy(c);
  const other = needsPolkit(k.owner);
  if (c.step === 'polkit') {
    return `<div class="confirm" data-dialog="polkit" role="dialog" aria-label="Authentication">
      <h2>Administrator authentication required.</h2>
      <p>Authentication is required to end a process that runs as ${esc(k.owner)}.</p>
      <div class="pw${c.wrong ? ' wrong' : ''}" data-act="pw">${icon('key', 20)}<span>${c.wrong ? '••••' : '••••••••••'}</span></div>
      <button class="hint" data-act="pw" style="text-align:left">${c.wrong ? 'Mock-up: the password is now wrong. Tap to use the right one.' : 'Mock-up: tap to type a wrong password.'}</button>
      <div class="btn-row"><button class="btn plain" data-act="polkit-cancel">Cancel</button><button class="btn primary" data-act="polkit-ok">Confirm</button></div></div>`;
  }
  return `<div class="confirm" data-dialog="confirm" role="alertdialog" aria-label="${esc(k.title)}">
    <h2>${esc(k.title)}</h2><p>${esc(k.body)}</p>
    ${other ? `<p class="who">${ib('lock', 16)}<span>It runs as ${esc(k.owner)}. Denial asks for your password first.</span></p>` : ''}
    <div class="btn-row"><button class="btn plain" data-act="confirm-cancel" data-autofocus>Cancel</button><button class="btn danger" data-act="confirm-ok">${esc(k.button)}</button></div></div>`;
}

// Menus open at window level, unclipped (intrinsic rule 8).
export function menuItems(kind, P) {
  const tick = (on) => (on ? `<span class="tick">${icon('chevron', 16)}</span>` : '');
  if (kind === 'sort') return MEASURES.map(([v, l]) => ({ label: l, act: 'measure', v, on: S.measure === v }));
  if (kind === 'proc-sort') return [['cpu', 'CPU'], ['mem', 'Memory'], ['threads', 'Threads'], ['pid', 'PID'], ['user', 'User'], ['name', 'Name']].map(([v, l]) => ({ label: l, act: 'psort', v, on: S.procSort === v }));
  if (kind === 'columns') return ['mem', 'gpu', 'bat', 'state', 'user'].map((c) => ({ label: { mem: 'Memory', gpu: 'GPU', bat: 'Battery', state: 'State', user: 'User' }[c], act: 'col', v: c, on: !S.hiddenCols.includes(c) && !(P.cols?.apps.dropped ?? []).includes(c), note: (P.cols?.apps.dropped ?? []).includes(c) && !S.hiddenCols.includes(c) ? 'no room' : '' }));
  if (kind === 'signal') return [['close', 'Close'], ['force', 'Force close'], ['pause', 'Pause'], ['cont', 'Continue'], ['hup', 'Hang up'], ['other', 'Other signal…']].map(([v, l]) => ({ label: l, act: 'signal', v }));
  // More
  const items = [];
  if (P.shape !== 'full') {
    items.push({ label: 'Apps', act: 'tab', v: 'apps', icon: 'apps' }, { label: 'Processes', act: 'tab', v: 'processes', icon: 'tree' }, { label: 'Graphs', act: 'tab', v: 'graphs', icon: 'graph' });
    items.push({ label: 'Sort by', act: 'sort-menu', icon: 'settings' });
    if (P.shape === 'tiny') items.push({ label: 'Filter', act: 'filter', icon: 'search' }, { label: 'Close top app', act: 'close-top', icon: 'close' });
  }
  if (P.table) items.push({ label: 'Columns', act: 'columns-menu', icon: 'layout' });
  items.push({ label: 'Show idle processes', act: 'idle', on: S.showIdle, icon: 'hold' });
  items.push({ label: 'Tree', act: 'tree', on: S.tree, icon: 'tree' });
  if (P.more.includes('Keys')) items.push({ label: 'Keys', act: 'keys', icon: 'keyboard' });
  items.push({ label: 'Tune', act: 'tune', icon: 'settings' });
  return items.map((i) => ({ ...i, tick }));
}

export function menuHtml(kind, P) {
  const items = menuItems(kind, P);
  const head = { sort: 'Sort by', 'proc-sort': 'Sort by', columns: 'Columns', signal: 'Send a signal' }[kind];
  return `<div class="menu" role="menu">${head ? `<div class="mh">${head}</div>` : ''}${items.map((i) =>
    `<button role="menuitem" data-act="${i.act}" ${i.v ? `data-v="${i.v}"` : ''}>${i.icon ? icon(i.icon, 20) : ''}<span>${esc(i.label)}</span>${i.note ? `<span class="hint">${i.note}</span>` : ''}${i.on ? `<span class="tick">${icon('check', 18)}</span>` : ''}</button>`).join('')}</div>`;
}

export function keysHtml() {
  const rows = [['↑ ↓  j k', 'Move'], ['PgUp PgDn  Home End', 'Jump'], ['Enter', 'Details'], ['/  F3  Ctrl+F', 'Filter'], ['>  <  F6', 'Sort column'],
    ['t  F5', 'Tree on or off'], ['Tab', 'Apps ↔ Processes'], ['Delete', 'Close'], ['Shift+Delete  K', 'Force close'], ['F9', 'Send a signal'],
    ['F7  F8', 'Priority up, down'], ['Space', 'Mark a row'], ['H', 'Show idle processes'], ['?', 'Keys'], ['Escape', 'Back']];
  return `<div class="menu keys" role="dialog" aria-label="Keys"><div class="mh">Keys</div><div class="keys-list">${rows.map(([k, v]) => `<kbd>${k}</kbd><span>${v}</span>`).join('')}</div></div>`;
}

export function liftHtml(g) {
  const lock = needsPolkit(groupOwner(g)) ? `<span class="lock">${icon('lock', 16)}</span>` : '';
  const verb = closeVerb(g);
  return `<div class="lift-group" role="menu">
    <button data-act="details">${icon('info', 20)}Details</button>
    ${verb ? `<button data-act="lift-close">${icon('close', 20)}${verb}${g.close === 'app' ? '' : lock}</button>` : ''}
    ${canForce(g) && g.close === 'app' ? `<button data-act="lift-force">${icon('power', 20)}Force close${lock}</button>` : ''}
    <button data-act="show-procs">${icon('tree', 20)}Show processes</button></div>`;
}

// Notice chips: 160 in, 1800 hold, 160 out, as a function of the clock.
export function noticeOpacity(n, t) {
  const a = t - n.start;
  if (a < 0) return 0;
  if (a < M.CHIP_FADE) return EASE.outCubic(a / M.CHIP_FADE);
  if (a < M.CHIP_FADE + M.NOTICE) return 1;
  return 1 - EASE.outCubic((a - M.CHIP_FADE - M.NOTICE) / M.CHIP_FADE);
}
// A chip is one short line: the notice's `short` form. A desk has no chips:
// its footer holds the notices (footer.js).
export function noticesHtml(t) {
  if (S.shell === 'desk') return '';
  return S.notices.map((n) => ({ n, o: noticeOpacity(n, t) })).filter((x) => x.o > 0)
    .map(({ n, o }) => `<span class="chip${n.error ? ' error' : ''}" style="opacity:${o.toFixed(3)}">${n.error ? icon('alert', 14) : ''}${esc(n.short ?? n.text)}</span>`).join('');
}

export const nowMs = now;
