// PROTOTYPE — a stand-in for Denial's on-screen keyboard: two halves at the
// sides when the screen is wide (the split board), one board when it is
// tall. Only its rectangle matters to plan(); typing filters for real.
import { html } from './ui.js?v=r6a';

const LEFT = [['q', 'w', 'e', 'r', 't'], ['a', 's', 'd', 'f', 'g'], ['⇧', 'z', 'x', 'c', 'v'], ['123', 'space']];
const RIGHT = [['y', 'u', 'i', 'o', 'p'], ['h', 'j', 'k', 'l', '⌫'], ['b', 'n', 'm', '.', '⏎'], ['space', 'hide']];
const FULL = [['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'], ['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l'], ['⇧', 'z', 'x', 'c', 'v', 'b', 'n', 'm', '⌫'], ['123', 'hide', 'space', '.', '⏎']];
const LABEL = { space: ' ', hide: '⌄', '⏎': 'Go' };

// The keyboard's own rule (not the app's): split when the screen is wide.
// Sizes are the screen's lp (app.js turns them into app units). The app is told only `h`
// (denial-look bottom_inset); the halves are drawn for realism.
export function oskGeometry(W, H, insetBottom = 0) {
  const split = W > H * 1.3;
  if (split) {
    const h = Math.round(Math.min(200, H * 0.47));
    const halfW = Math.round(Math.min(340, W * 0.34));
    return { h, split, halfW, midW: W - 2 * halfW };
  }
  return { h: Math.round(Math.min(290, H * 0.34) + insetBottom), split: false, halfW: W, midW: 0, pad: insetBottom };
}

const keyHtml = (k) => `<button class="k${/^[a-z.]$/.test(k) ? '' : ' fn'}${k === 'space' ? ' wide' : ''}" data-key="${k}" tabindex="-1">${LABEL[k] ?? k}</button>`;
const board = (rows) => rows.map((r) => `<div class="krow">${r.map(keyHtml).join('')}</div>`).join('');

export function renderOsk(el, geo, onKey) {
  const sig = `${geo.split}|${geo.h}|${geo.halfW}`;
  if (el._sig !== sig) {
    el._sig = sig;
    el.innerHTML = '';
    if (geo.split) {
      const l = html(`<div class="half" style="left:0;width:${geo.halfW}px;height:${geo.h}px">${board(LEFT)}</div>`);
      const r = html(`<div class="half" style="right:0;width:${geo.halfW}px;height:${geo.h}px">${board(RIGHT)}</div>`);
      el.append(l, r);
    } else {
      el.append(html(`<div class="half" style="left:0;right:0;height:${geo.h}px;border-radius:22px 22px 0 0;padding-bottom:${(geo.pad ?? 0) + 8}px">${board(FULL)}</div>`));
    }
    el.onpointerdown = (e) => {
      const b = e.target.closest('[data-key]');
      if (!b) return;
      e.preventDefault();
      b.classList.add('down');
      setTimeout(() => b.classList.remove('down'), 90);
      onKey(b.dataset.key);
    };
  }
}
