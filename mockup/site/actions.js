// PROTOTYPE — what Close, Force close, End session and Stop service do in
// the mock. The row stays until its processes exit (brief: honest state).
import { S } from './state.js?v=r6a';
import { BY_ID, BY_PID, GROUPS } from './data.js?v=r6a';
import { now, M } from './motion.js?v=r6a';

const EXIT_POLITE = 900, EXIT_FORCE = 350, EXIT_SESSION = 1400, EXIT_STOP = 600, RESTART = 2400;

let invalidate = () => {};
export const onChange = (fn) => { invalidate = fn; };

export const isAndroidUid = (u) => /^\d{4,5}$/.test(u);
// Another user than simon (korri, root, a system user): Denial asks Polkit.
export function needsPolkit(owner) {
  return owner !== 'simon' && !isAndroidUid(owner);
}
export const groupOwner = (g) => g.owner ?? 'simon';

// A notice. On the phone it is a chip for 1.8 s: one line of about 24
// characters (MOBILE_APP_MATERIALS.md, Composition contract), so a longer
// sentence gives a `short` form for the chip. On a desk it goes to the
// footer in full; an error, or a notice to `keep`, stays there until it is
// dismissed. `fromState`: the desk footer reads this one from the closing
// state itself. `o` may be `true` for an error.
let noticeId = 0;
export function notice(text, o = {}) {
  const opt = typeof o === 'object' ? o : { error: !!o };
  const t = now();
  const stays = (n) => S.shell === 'desk' && (n.error || n.keep) && !n.dismissed;
  S.notices = S.notices.filter((n) => stays(n) || t - n.start < M.NOTICE + 2 * M.CHIP_FADE);
  S.notices.push({ id: ++noticeId, text, short: opt.short, error: !!opt.error, keep: !!opt.keep, detail: opt.detail, fromState: !!opt.fromState, start: t });
  invalidate();
}

export function livePids(gid) {
  return BY_ID.get(gid).pids.filter((p) => !S.gone.has(p));
}

// What Close does for this row: polite for apps, the confirm for the rest.
export function closeVerb(g) {
  if (g.close === 'session') return 'End game session';
  if (g.close === 'service') return 'Stop service';
  if (g.close === 'app') return 'Close';
  return null;
}
export const canForce = (g) => g.close === 'app' || g.close === 'session';

// Polite close: the row waits for the exit.
export function closeGroup(gid) {
  const g = BY_ID.get(gid);
  if (g.close !== 'app') { askConfirm('group', gid); return; }
  if (S.closing.has(gid)) return;
  S.footHidden.delete(`c:${gid}`);
  S.closing.set(gid, { start: now(), kind: 'polite', outcome: g.polite ?? 'exit' });
  invalidate();
}

export function askConfirm(type, id) {
  S.confirm = { type, id, step: 'ask', opened: now() };
  S.lift = null;
  invalidate();
}

// The confirm's destructive button.
export function confirmForce() {
  const c = S.confirm;
  if (!c) return;
  const owner = c.type === 'group' ? groupOwner(BY_ID.get(c.id)) : BY_PID.get(c.id).user;
  if (c.step === 'ask' && needsPolkit(owner)) {
    S.confirm = { ...c, step: 'polkit', opened: now(), wrong: false };
    invalidate();
    return;
  }
  doForce(c);
  S.confirm = null;
  invalidate();
}

// Polkit: `ok` false is a cancel or a wrong password; the confirm shakes.
export function polkitDone(ok) {
  const c = S.confirm;
  if (!c) return;
  if (!ok) {
    S.confirm = { ...c, step: 'ask', failed: now() };
    notice('Not closed. The password was not accepted.', { error: true, short: 'Password not accepted',
      detail: 'polkit: authentication failed. No signal was sent. (Mock-up detail.)' });
    return;
  }
  doForce(c);
  S.confirm = null;
  invalidate();
}

function doForce(c) {
  if (c.type === 'proc') return forceProc(c.id);
  const g = BY_ID.get(c.id);
  if (g.close === 'none') { notice('The mock-up keeps your session.', { short: 'Mock-up: session kept' }); return; }
  const kind = g.close === 'session' ? 'session' : g.close === 'service' ? 'stop' : 'force';
  S.footHidden.delete(`c:${g.id}`);
  S.closing.set(g.id, { start: now(), kind, outcome: kind === 'force' ? (g.force ?? 'exit') : 'exit' });
  if (S.sheet?.type === 'group' && S.sheet.id === g.id) S.sheet = null;
}

function forceProc(pid) {
  const p = BY_PID.get(pid);
  if (p.stat.startsWith('Z')) return;
  if (p.group === 'denial' && p.pid === 1980) { notice('The mock-up keeps your session.', { short: 'Mock-up: session kept' }); return; }
  S.gone.add(pid);
  if (S.sheet?.type === 'proc' && S.sheet.id === pid) S.sheet = null;
  notice(`${p.name} closed`);
  const g = BY_ID.get(p.group);
  if (!livePids(g.id).length) S.goneAt.set(g.id, now());
}

// Runs every frame: closing processes exit on their schedule.
export function stepClosing(t) {
  for (const [gid, c] of S.closing) {
    const g = BY_ID.get(gid);
    const age = t - c.start;
    if (c.outcome === 'ignore' || c.outcome === 'stuck') {
      if (c.outcome === 'stuck' && !c.told && age > 600) { c.told = true; notice('Still stopping. It waits on the kernel.', { short: 'Still stopping', fromState: true }); }
      continue;
    }
    const delay = { polite: EXIT_POLITE, force: EXIT_FORCE, session: EXIT_SESSION, stop: EXIT_STOP }[c.kind];
    if (age >= delay && !c.exited) {
      c.exited = true;
      for (const pid of g.pids) S.gone.add(pid);
      S.goneAt.set(gid, t);
      notice(`${g.name} closed`);
      if (g.restarts) c.restartAt = t + RESTART;
      else S.closing.delete(gid);
      invalidate();
    }
    if (c.restartAt && t >= c.restartAt) {
      for (const pid of g.pids) S.gone.delete(pid);
      S.goneAt.delete(gid);
      S.closing.delete(gid);
      notice('tailscaled started again. systemd restarts it.', { short: 'tailscaled started again', keep: true,
        detail: 'tailscaled.service restarts by itself after it stops. (Mock-up detail.)' });
      invalidate();
    }
  }
}

// Second-line state for a closing row, or null.
export function closingState(gid, t) {
  const c = S.closing.get(gid);
  if (!c || c.exited) return null;
  if (c.outcome === 'stuck') return { text: 'Still stopping. It waits on the kernel.', wait: true };
  if (c.kind === 'polite' && t - c.start >= S.T.closeGraceMs) return { text: 'Not closing', force: true };
  return { text: 'Closing…', pulse: true };
}

// Groups (rows) still on screen: those with a live process, or that left
// less than the vanish time ago (the row is still closing up).
export function visibleGroups(t) {
  return GROUPS.filter((g) => {
    if (livePids(g.id).length) return true;
    const at = S.goneAt.get(g.id);
    return at != null && t - at < M.VANISH + M.IN;
  });
}
