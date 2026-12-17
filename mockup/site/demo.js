// PROTOTYPE — ?demo=1: number keys play a gesture with synthetic pointer
// events through the same handlers a finger uses, so a headless take can
// record it. 1 swipe-to-close Signal · 2 open Hades · 3 sort by Memory ·
// 4 long-press Signal · 5 swipe Hades (reveal only) · 6 Force close Hades ·
// 0 bring closed apps back.
import { S } from './state.js?v=r6a';
import { resetAll } from './controller.js?v=r6a';

function fire(el, type, x, y) {
  el.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, pointerId: 7, pointerType: 'touch', isPrimary: true, clientX: x, clientY: y, button: 0, buttons: type === 'pointerup' ? 0 : 1 }));
}
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

async function drag(el, from, to, ms) {
  const steps = Math.max(2, Math.round(ms / 16));
  fire(el, 'pointerdown', from[0], from[1]);
  for (let i = 1; i <= steps; i++) {
    await wait(16);
    const k = i / steps;
    fire(el, 'pointermove', from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k);
  }
  await wait(16);
  fire(el, 'pointerup', to[0], to[1]);
}

const row = (app, gid) => app.querySelector(`.pane:not([hidden]) .row[data-gid="${gid}"] .fg`);

export function installDemo(app, h) {
  document.addEventListener('keydown', async (e) => {
    const fg = (gid) => row(app, gid);
    if (e.key === '1' || e.key === '5') {
      const el = fg(e.key === '1' ? 'signal' : 'hades');
      if (!el) return;
      const r = el.getBoundingClientRect();
      const y = r.top + r.height / 2;
      await drag(el, [r.right - 60, y], [r.right - 60 - r.width * 0.78, y], 420);
    }
    if (e.key === '2') {
      const el = fg('hades');
      if (!el) return;
      const r = el.getBoundingClientRect();
      fire(el, 'pointerdown', r.left + r.width / 2, r.top + r.height / 2);
      await wait(80);
      fire(el, 'pointerup', r.left + r.width / 2, r.top + r.height / 2);
    }
    if (e.key === '3') {
      const b = app.querySelector(`[data-seg="measure"] .seg[data-v="${S.measure === 'mem' ? 'cpu' : 'mem'}"]`);
      b?.click();
    }
    if (e.key === '4') {
      const el = fg('signal');
      if (!el) return;
      const r = el.getBoundingClientRect();
      fire(el, 'pointerdown', r.left + r.width / 2, r.top + r.height / 2);
      await wait(700);
      fire(el, 'pointerup', r.left + r.width / 2, r.top + r.height / 2);
    }
    if (e.key === '6') { S.sheet = null; h.invalidate(); setTimeout(() => { S.confirm = { type: 'group', id: 'hades', step: 'ask' }; h.invalidate(); }, 50); }
    if (e.key === '0') resetAll(h);
  });
}
