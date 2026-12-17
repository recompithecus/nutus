// PROTOTYPE — Denial's look, resolved from Simon's settings by upstream's own
// rules, so the page reads as an app reads with his theme. Nothing here is a
// value of his: the settings file is the input, and every colour, alpha and
// radius below is a role of denial-look (`libraries/denial-look/src/lib.rs`,
// `Look::from_settings`, denial-apps 364d2bf) or, for the quick tile and the
// dashboard card, of the shell's theme (`denial_flutter_sdk` `shell_theme.dart`,
// `shell_color_scheme.dart`, `tokens.dart`, denial bff99b71).
// Where denial-look derives a colour from the accent: `on_accent` (the dark
// or light foreground that reads best on it, `on()`), `accent_text` (the
// accent moved toward the foreground until 4.5:1 on canvas,
// `readable_toward`). The shell derives its own: `onPrimary` (black or white),
// and `subtle` / `outline` / `selection` (the accent at 0.10 / 0.34 / 0.38).
// The meter caption is the shell's top-bar caption: secondary 35% toward the accent.
import { SETTINGS } from './theme-settings.js?v=r6a';

const PALETTE = { // denial-look palette::DARK and palette::LIGHT
  dark: { canvas: 0x22211f, raised: 0x2c2b29, control: 0x383734, glass: 0x000000, foreground: 0xf2f1ef, secondary: 0xbbb9b5,
    separator: 0xb5b2ab, separatorAlpha: 0x24 / 255, error: 0xff8a80, groupFloor: 0.30, chipFloor: 0.50, shadowAlpha: 0.18, edgeAlpha: 0.12, islandEdgeAlpha: 0 },
  light: { canvas: 0xf7f6f3, raised: 0xffffff, control: 0xeeece7, glass: 0xffffff, foreground: 0x292825, secondary: 0x625f59,
    separator: 0x625f59, separatorAlpha: 0.16, error: 0xb3261e, groupFloor: 0.50, chipFloor: 0.70, shadowAlpha: 0.08, edgeAlpha: 0.10, islandEdgeAlpha: 0.10 },
};
export const DESTRUCTIVE = 0xd2453b; // palette::DESTRUCTIVE: a confirm for what cannot be undone; nothing else is red
const DEFAULT_ACCENT = 0xd0bcff, BASE_RADIUS = 20, WINDOW_ROUNDNESS = 0.5, INTERFACE_ROUNDNESS = 1.2;
const GLASS_OPACITY = 0.4, MIN_WINDOW_ALPHA = 3 / 255, ACCENT_TEXT_CONTRAST = 4.5;
export const INSET = 6, MIN_RADIUS = 3, APP_ZOOM = 0.9; // lib.rs INSET, MIN_RADIUS, APP_ZOOM
const GROUP_SHARE = 0.7, NESTED_SHARE = 0.55;
export const CONTROL_FILL = 0.08, PRESSED_FILL = 0.16, HOVER_FILL = 0.05;
export const FLOATING = { EDGE_WIDTH: 0.5, SHADOW_BLUR: 17, SHADOW_OFFSET_Y: 4, LIFT_ALPHA: 0.35, LIFT_BLUR: 21, LIFT_Y: 7, BACKDROP_BLUR: 28 };

// lib.rs nested_radius: the corner follows its container's and stays round.
export const nestedRadius = (container, inset) => Math.max(container - inset, container * NESTED_SHARE, MIN_RADIUS);

const channel = (c, s) => (c >> s) & 0xff;
export function lerpRgb(a, b, t) {
  const ch = (s) => Math.round(channel(a, s) + (channel(b, s) - channel(a, s)) * t) << s;
  return ch(16) | ch(8) | ch(0);
}
function luminance(rgb) {
  const lin = (s) => { const c = channel(rgb, s) / 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
  return 0.2126 * lin(16) + 0.7152 * lin(8) + 0.0722 * lin(0);
}
export function contrast(a, b) { const la = luminance(a), lb = luminance(b); return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05); }
// lib.rs on(): the dark or light foreground that reads best on `fill`.
export const on = (fill) => (contrast(fill, PALETTE.dark.foreground) >= contrast(fill, PALETTE.light.foreground) ? PALETTE.dark.foreground : PALETTE.light.foreground);
function readableToward(color, toward, ground) {
  let c = color;
  for (let i = 0; i < 8 && contrast(c, ground) < ACCENT_TEXT_CONTRAST; i++) c = lerpRgb(c, toward, 0.18);
  return c;
}
const num = (v, d) => (typeof v === 'number' && Number.isFinite(v) ? v : d);

// Look::from_settings (wallpaper accent: none is read here; Simon's source is custom).
export function resolveLook(settings) {
  const a = settings.appearance ?? {};
  const light = a.colorSchemePreference === 'preferLight';
  const p = light ? PALETTE.light : PALETTE.dark;
  const accent = a.accentSource === 'custom' && typeof a.customAccentColor === 'number' ? a.customAccentColor % 0x1000000 : DEFAULT_ACCENT;
  const glass = a.glass ?? {};
  const gnum = (k, d) => num(glass[k], num(glass.opacity, d));
  let windowAlpha = 1, panelAlpha = 1;
  if (a.transparencyMode === 'glass' || a.transparencyMode == null) { windowAlpha = gnum('windowOpacity', GLASS_OPACITY); panelAlpha = gnum('appPanelOpacity', GLASS_OPACITY); }
  else if (a.transparencyMode === 'blur') { windowAlpha = gnum('windowOpacity', MIN_WINDOW_ALPHA); panelAlpha = Math.min(1, Math.max(0.05, num(a.panelOpacity, 0.5))); }
  windowAlpha = Math.min(1, Math.max(MIN_WINDOW_ALPHA, windowAlpha));
  const interfaceRadius = BASE_RADIUS * Math.max(0, num(a.interfaceCornerRadiusScale, INTERFACE_ROUNDNESS));
  const groupRadius = Math.max(nestedRadius(interfaceRadius, INSET), interfaceRadius * GROUP_SHARE);
  const appsScale = num(settings.apps?.scale, 1);
  return {
    light, palette: p, accent, onAccent: on(accent), accentText: readableToward(accent, p.foreground, p.canvas),
    windowAlpha, panelAlpha: Math.min(1, Math.max(0, panelAlpha)), opaque: windowAlpha >= 1,
    windowRadius: BASE_RADIUS * Math.max(0, num(a.windowCornerRadiusScale, WINDOW_ROUNDNESS)), interfaceRadius, groupRadius,
    controlRadius: nestedRadius(groupRadius, INSET), // denial-look-gpui control_radius
    durationScale: Math.min(4, Math.max(0, num(settings.animations?.durationScale, 1))),
    // Denial draws an app's window at the apps scale (deniald app_scale.rs) and the app lays out a tenth
    // smaller (APP_ZOOM): one app unit is this many of the screen's lp.
    appsScale: appsScale >= 1 && appsScale <= 3 ? appsScale : 1,
    liquid: settings.appearance?.liquidAnimations !== false,
  };
}

export const hex = (rgb) => `#${rgb.toString(16).padStart(6, '0')}`;
export const rgba = (rgb, alpha) => `rgba(${channel(rgb, 16)}, ${channel(rgb, 8)}, ${channel(rgb, 0)}, ${+alpha.toFixed(3)})`;

// The shell's dark scheme (shell_color_scheme.dart ShellColorScheme.dark): what the quick tile and
// the dashboard card are drawn with. With transparency off a card's colour keeps its hue at the
// user's card opacity (shell_theme.dart cardColor, effectiveCardOpacity).
const SHELL_DARK = { background: 0x0f1115, panelText: 0xf4eff4, textSecondary: 0xcac4d0, textTertiary: 0xa9a3af,
  surfaceContainerLow: 0x1a1d23, tileOff: 0x2a2f38, panelBackground: 0x14171d, panelBackgroundBottom: 0x1b1f27,
  hairline: [0x938f99, 0x3d / 255], hairlineSoft: [0x938f99, 0x26 / 255] };
export function resolveShell(settings, look) {
  const a = settings.appearance ?? {};
  const glass = a.transparencyMode === 'glass';
  const panel = glass ? num(a.glass?.opacity, 0.2) : Math.min(1, Math.max(0.05, num(a.panelOpacity, 0.75)));
  const card = glass ? panel : Math.min(1, Math.max(0, num(a.cardOpacity, 0.95)));
  const primary = look.accent; // _accentColorScheme keeps the seed as primary
  const black = 0x000000, white = 0xffffff;
  const onPrimary = contrast(primary, black) >= contrast(primary, white) ? black : white; // _contrastForeground
  const roundness = num(a.interfaceCornerRadiusScale, 1), windowRoundness = num(a.windowCornerRadiusScale, 1);
  return { s: SHELL_DARK, panel, card, primary, onPrimary, tileRadius: 20 * roundness, cardRadius: 20 * roundness, panelRadius: 28 * windowRoundness };
}

export const LOOK = resolveLook(SETTINGS);
export const SHELL = resolveShell(SETTINGS, LOOK);

// Writes the resolved roles as CSS custom properties. Every colour and corner the stylesheets use
// comes from here; the stylesheets keep only geometry that is a denial-look constant.
export function applyLook(el = document.documentElement) {
  const L = LOOK, p = L.palette, sh = SHELL, s = sh.s;
  const fg = p.foreground;
  const glassAlpha = Math.max(L.panelAlpha, p.groupFloor), chipAlpha = Math.max(L.panelAlpha, p.chipFloor);
  const v = {
    '--canvas': L.opaque ? hex(p.canvas) : rgba(p.glass, Math.max(L.windowAlpha, 0.77)), // Look::backing
    '--raised': L.opaque ? hex(p.raised) : rgba(fg, 0.06), // Look::island_fill (a lit pane when not opaque, dark)
    '--fg': hex(fg), '--fg2': hex(p.secondary), '--sep': rgba(p.separator, p.separatorAlpha), '--error': hex(p.error),
    '--accent': hex(L.accent), '--on-accent': hex(L.onAccent), '--accent-text': hex(L.accentText), '--destructive': hex(DESTRUCTIVE),
    '--on-destructive': hex(on(DESTRUCTIVE)), '--control-solid': hex(p.control),
    '--glass': rgba(p.glass, glassAlpha), '--chip-glass': rgba(p.glass, chipAlpha),
    '--edge': rgba(fg, p.edgeAlpha), '--control': rgba(fg, CONTROL_FILL), '--pressed': rgba(fg, PRESSED_FILL), '--hover': rgba(fg, HOVER_FILL),
    '--panel': rgba(fg, 0.05), // Settings PANEL_FILL
    '--caption': hex(lerpRgb(p.secondary, L.accent, 0.35)),
    '--shadow': `0 ${FLOATING.SHADOW_OFFSET_Y}px ${FLOATING.SHADOW_BLUR}px ${rgba(0, p.shadowAlpha)}`,
    '--lift': `0 ${FLOATING.LIFT_Y}px ${FLOATING.LIFT_BLUR}px ${rgba(0, FLOATING.LIFT_ALPHA)}`,
    '--r-island': `${L.groupRadius}px`, '--r-control': `${L.controlRadius}px`,
    '--r-seg': `${nestedRadius(L.controlRadius, 3)}px`, // Settings' segment marker, 3 inside its track
    '--r-panel': `${nestedRadius(L.groupRadius, 8)}px`, // Settings panel: CARD_INSET 8 inside the island
    '--r-min': `${MIN_RADIUS}px`,
    '--sh-text': hex(s.panelText), '--sh-text2': hex(s.textSecondary), '--sh-text3': hex(s.textTertiary),
    '--sh-tile-off': rgba(s.tileOff, sh.card), '--sh-card': rgba(s.surfaceContainerLow, sh.card), '--sh-panel': rgba(s.panelBackground, sh.panel), '--sh-panel-solid': hex(s.panelBackground),
    '--sh-hairline': rgba(...s.hairline), '--sh-hairline-soft': rgba(...s.hairlineSoft),
    '--sh-accent': hex(sh.primary), '--sh-on-accent': hex(sh.onPrimary), '--sh-on-accent2': rgba(sh.onPrimary, 0.78),
    '--sh-subtle': rgba(sh.primary, 0.10), '--sh-tile-r': `${sh.tileRadius}px`, '--sh-card-r': `${sh.cardRadius}px`,
  };
  for (const [k, val] of Object.entries(v)) el.style.setProperty(k, val);
  window.__look = { LOOK, SHELL, hex, nestedRadius };
  document.querySelector('meta[name="theme-color"]')?.setAttribute('content', hex(p.canvas));
}
