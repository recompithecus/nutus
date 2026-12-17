// PROTOTYPE — denial-look-gpui icons.rs: 24-unit stroked outlines in one colour.
const P = {
  check: '<path d="M4.5 12.5l5 5L20 7"/>',
  alert: '<circle cx="12" cy="12" r="9"/><path d="M12 7v6M12 16.5v.5"/>',
  android: '<path d="M4.5 18a7.5 7.5 0 0115 0z"/><path d="M8 11.5L6 8.5M16 11.5l2-3M9.5 14.5v.5M14.5 14.5v.5"/>',
  apps: '<circle cx="7" cy="7" r="2.5"/><circle cx="17" cy="7" r="2.5"/><circle cx="7" cy="17" r="2.5"/><circle cx="17" cy="17" r="2.5"/>',
  back: '<path d="M15 5l-7 7 7 7"/>',
  battery: '<rect x="7" y="4" width="10" height="17" rx="2"/><path d="M10 2.5h4M10 13h4M10 17h4"/>',
  chevron: '<path d="M9 5l7 7-7 7"/>',
  down: '<path d="M5 9l7 7 7-7"/>',
  up: '<path d="M5 15l7-7 7 7"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  computer: '<rect x="3" y="4.5" width="18" height="12" rx="1.5"/><path d="M8.5 20h7M12 16.5V20"/>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M4 16V4h12"/>',
  display: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
  gamepad: '<path d="M7 7h10a4.5 4.5 0 014.4 5.5l-1 4.3a2.5 2.5 0 01-4.2 1.2L14 16h-4l-2.2 2a2.5 2.5 0 01-4.2-1.2l-1-4.3A4.5 4.5 0 017 7z"/><path d="M8 10v4M6 12h4M16 11v.5M17.5 13v.5"/>',
  hold: '<path d="M9 5v14M15 5v14"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5v.5"/>',
  keyboard: '<rect x="2.5" y="6" width="19" height="12" rx="1.5"/><path d="M6 9.5h.5M9.5 9.5h.5M13.5 9.5h.5M17.5 9.5h.5M6 12h.5M9.5 12h.5M13.5 12h.5M17.5 12h.5M8 15h8"/>',
  language: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.6 3.8 5.6 3.8 9s-1.3 6.4-3.8 9c-2.5-2.6-3.8-5.6-3.8-9S9.5 5.6 12 3z"/>',
  lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 018 0v3"/>',
  message: '<path d="M4 5h16v11H9l-5 4z"/>',
  location: '<path d="M12 21s-6.5-6-6.5-11a6.5 6.5 0 0113 0c0 5-6.5 11-6.5 11z"/><circle cx="12" cy="10" r="2.5"/>',
  more: '<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>',
  network: '<path d="M5 19v-3M10 19v-7M15 19v-10M20 19V5"/>',
  person: '<circle cx="12" cy="8" r="4"/><path d="M4 20a8 8 0 0116 0"/>',
  phone: '<path d="M6 3h3l2 5-2.5 1.5a11 11 0 006 6L16 13l5 2v3a2 2 0 01-2 2A16 16 0 014 5a2 2 0 012-2z"/>',
  power: '<path d="M12 3.5v8M7 6.5a8 8 0 1010 0"/>',
  progress: '<path d="M12 3a9 9 0 1 1-9 9"/>',
  recent: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  retry: '<path d="M4 12a8 8 0 1 0 2.5-5.8M4 4v5h5"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>',
  send: '<path d="M5 12h13M13 6l6 6-6 6"/>',
  settings: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
  shield: '<path d="M12 3l7.5 3v5.5c0 4.5-3.2 8.2-7.5 9.5-4.3-1.3-7.5-5-7.5-9.5V6z"/>',
  speaker: '<path d="M4 9h4l5-4v14l-5-4H4z"/><path d="M16.5 8.5a5 5 0 010 7M19 6a8.5 8.5 0 010 12"/>',
  storage: '<ellipse cx="12" cy="6" rx="7.5" ry="2.5"/><path d="M4.5 6v12c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5V6M4.5 12c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5"/>',
  sync: '<path d="M19.5 10A8 8 0 0 0 5.7 7M4.5 14a8 8 0 0 0 13.8 3"/><path d="M5 3v4h4M19 21v-4h-4"/>',
  code: '<path d="M8.5 7.5L4 12l4.5 4.5M15.5 7.5L20 12l-4.5 4.5M13.5 5l-3 14"/>',
  device: '<rect x="7" y="3" width="10" height="18" rx="2"/><path d="M11 18h2"/>',
  key: '<circle cx="8" cy="16" r="4"/><path d="M11 13l8.5-8.5M16 8l2.5 2.5"/>',
  layout: '<rect x="3.5" y="4" width="17" height="16" rx="2"/><path d="M3.5 9h17M10 9v11"/>',
  photos: '<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/>',
  tree: '<path d="M5 4v14h5M5 11h5"/><rect x="12" y="8" width="7" height="6" rx="1.5"/><rect x="12" y="15" width="7" height="6" rx="1.5"/>',
  graph: '<path d="M3.5 17l5-6 4 3 7-9"/><path d="M3.5 20.5h17"/>',
  mail: '<rect x="3" y="5.5" width="18" height="13" rx="2"/><path d="M3.5 7l8.5 6 8.5-6"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.6 3.8 5.6 3.8 9s-1.3 6.4-3.8 9c-2.5-2.6-3.8-5.6-3.8-9S9.5 5.6 12 3z"/>',
  store: '<path d="M5 8h14l-1 12H6z"/><path d="M9 8V6a3 3 0 016 0v2"/>',
  fingerprint: '<path d="M4.5 9a8.5 8.5 0 0115 0M6 16.5c.6-1.5 1-3 1-4.5a5 5 0 0110 0c0 1.5-.1 3-.4 4.4M9.5 20.5c1-2 1.5-4.5 1.5-8.5a1 1 0 012 0c0 2-.2 3.8-.6 5.5"/>',
};

export function icon(name, size = 22, cls = '') {
  return `<svg class="ic ${cls}" width="${size}" height="${size}" viewBox="0 0 24 24" aria-hidden="true">${P[name] ?? P.apps}</svg>`;
}

// An icon beside a line of text: in a box one line high (.ib), so it
// centres on the first line however the text wraps.
export const ib = (name, size = 18) => `<span class="ib">${icon(name, size)}</span>`;
