// PROTOTYPE — number format, one rule everywhere (brief §2).
// ≥ 10 → integer; 1 to 10 → one decimal; above 0 and below 0.1 → <0.1;
// exactly 0 → 0 (drawn in secondary); no sample → –.

export const DASH = '–';

export function num(v) {
  if (v == null || Number.isNaN(v)) return DASH;
  if (v === 0) return '0';
  if (v < 0.1) return '<0.1';
  if (v < 9.95) return (Math.round(v * 10) / 10).toFixed(1);
  return String(Math.round(v));
}

export const pct = (v) => (v == null ? DASH : `${num(v)}%`);

// Memory in decimal GB: below 1 GB two decimals (0.46 GB), up to 10 one
// decimal, then integers; 1000 GB and up in TB.
export function gb(v) {
  if (v == null) return DASH;
  if (v === 0) return '0 GB';
  if (v >= 1000) return `${(v / 1000).toFixed(1)} TB`;
  if (v >= 10) return `${Math.round(v)} GB`;
  if (v >= 1) return `${v.toFixed(1)} GB`;
  if (v < 0.01) return '<0.01 GB';
  return `${v.toFixed(2)} GB`;
}

// Battery share is an estimate. A view says "about" once (a column header,
// an island's total, the detail); the cells under it are plain numbers.
export const batt = (v) => (v == null ? DASH : v < 1 ? '<1%' : `${Math.round(v)}%`);
export const about = (v) => (v == null ? DASH : v < 1 ? 'under 1%' : `about ${Math.round(v)}%`);

export function measureText(m, v) {
  if (m === 'mem') return gb(v);
  if (m === 'bat') return batt(v);
  return pct(v);
}

export const thousands = (n) => n.toLocaleString('en-GB');

export function ago(ms) {
  const min = Math.round(ms / 60000);
  if (min < 1) return 'just now';
  if (min < 60) return `${min} min ago`;
  return `${Math.round(min / 60)} h ago`;
}

export const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
