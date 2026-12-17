// PROTOTYPE — the desk footer (GLASS_UI_DESIGN_SKILL.md, "Scrolling,
// transitions and bottom notices" and "Operation feedback inside the
// footer"). Errors and closes that are still under way live at the bottom,
// on an opaque continuation of the canvas across the whole window. A close
// under way shows a line that keeps moving and its elapsed seconds, never a
// made-up percentage. An error stays until it is dismissed, with its action
// and its details. There is no second floating notification on a desk.
// The phone keeps chips (MOBILE_APP_MATERIALS.md, Send states).
import { S } from './state.js?v=r6a';
import { BY_ID } from './data.js?v=r6a';
import { closingState, canForce, livePids } from './actions.js?v=r6a';
import { M, reduced } from './motion.js?v=r6a';
import { setHtml, reconcile, html } from './ui.js?v=r6a';
import { icon, ib } from './icons.js?v=r6a';
import { esc } from './format.js?v=r6a';

const VERB = { polite: 'Closing', force: 'Force closing', session: 'Ending the session of', stop: 'Stopping' };

// What the footer holds at time t, top to bottom: the newest short status,
// closes under way, then errors (an error sits below any pending group).
export function footerItems(t) {
  const pending = [], errors = [];
  for (const [gid, c] of S.closing) {
    const id = `c:${gid}`;
    const st = closingState(gid, t);
    if (!st || S.footHidden.has(id)) continue;
    const g = BY_ID.get(gid);
    const secs = Math.floor((t - c.start) / 1000);
    if (st.pulse) pending.push({ id, kind: 'pending', text: `${VERB[c.kind] ?? 'Closing'} ${g.name}…`, aside: secs >= 1 ? `${secs} s` : '' });
    else if (st.force) {
      errors.push({ id, kind: 'error', text: `${g.name} is not closing. It did not answer Close.`,
        action: canForce(g) ? { label: 'Force close', act: 'foot-force', gid } : null,
        detail: `Close was sent to ${livePids(gid).length === 1 ? "1 process" : `${livePids(gid).length} processes`} more than ${Math.round(S.T.closeGraceMs / 1000)} s ago. None has exited. (Mock-up detail.)` });
    } else if (st.wait) {
      errors.push({ id, kind: 'error', text: `${g.name} is still stopping. It waits on the kernel.`,
        detail: 'Its process is in state D (a kernel call that cannot be interrupted). It ends when that call returns. (Mock-up detail.)' });
    }
  }
  for (const n of S.notices) {
    if (n.fromState || n.dismissed || !(n.error || n.keep)) continue;
    errors.push({ id: `n:${n.id}`, kind: n.error ? 'error' : 'info', text: n.text, detail: n.detail });
  }
  const fresh = S.notices.filter((n) => !n.error && !n.keep && !n.fromState && t - n.start < M.NOTICE + M.CHIP_FADE).pop();
  return [...(fresh ? [{ id: 's', kind: 'status', text: fresh.text }] : []), ...pending, ...errors];
}

function noteHtml(it) {
  const open = S.footOpen.has(it.id);
  const lead = it.kind === 'error' ? ib('alert', 18) : it.kind === 'info' ? ib('info', 18) : '';
  const details = it.detail ? `<button class="flink" data-act="foot-details" data-id="${it.id}" aria-expanded="${open}">${open ? 'Hide details' : 'Details'}</button>` : '';
  const action = it.action ? `<button class="btn plain" data-act="${it.action.act}" data-gid="${it.action.gid}">${esc(it.action.label)}</button>` : '';
  const dismiss = it.kind === 'error' || it.kind === 'info' ? `<button class="ibtn sm" data-act="foot-dismiss" data-id="${it.id}" aria-label="Dismiss" title="Dismiss">${icon('close', 18)}</button>` : '';
  const line = it.kind === 'pending' ? `<div class="fprog" role="progressbar" aria-label="${esc(it.text)}"><i></i></div>` : '';
  return `<div class="fl">${lead}<span class="ft">${esc(it.text)}</span>${it.aside ? `<span class="fa">${it.aside}</span>` : ''}${details}${action}${dismiss}</div>
    ${open && it.detail ? `<div class="fdetail mono">${esc(it.detail)}</div>` : ''}${line}`;
}

export function renderFooter(el, P, t) {
  const items = P.shell === 'desk' ? footerItems(t) : [];
  el.hidden = !items.length;
  if (el.hidden) { el.innerHTML = ''; return; }
  el.style.maxHeight = `${P.footerMax}px`;
  // Over Tune too, so Copy still says what it did.
  el.classList.toggle('over', !!S.tune);
  // The line keeps moving while the work runs; it says nothing about how far it is.
  el.style.setProperty('--px', `${(reduced() ? 35 : ((t / 1400) % 1) * 130 - 30).toFixed(1)}%`);
  // Keyed, so a note that did not change keeps its buttons under the pointer.
  reconcile(el, items, (it) => it.id, () => html('<div class="fnote"></div>'), (node, it) => {
    node.className = `fnote ${it.kind}`;
    node.setAttribute('role', it.kind === 'error' ? 'alert' : 'status');
    setHtml(node, noteHtml(it));
  });
}
