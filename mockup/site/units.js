// PROTOTYPE — the page's units. One app unit is denial-look's APP_ZOOM 0.9 × the apps
// scale of Simon's theme (apps.scale 1.25): Denial draws an app's window at the apps scale
// (deniald wayland_frontend/app_scale.rs) and the app lays itself out a tenth smaller
// (denial_look::app_zoom). So 1 unit = 1.125 of the screen's lp. `?unit=` overrides it
// (0.9 is rounds 1 to 4, which took the apps scale as 1; 1 is round 5).
// The phone's output scale, lp per device pixel: asama's outputs.conf says
// `scale=DSI-1,2` (1216 × 2688 px = 608 × 1344 lp, checked 2026-12-17); rounds 1 to 5 took 3.
// `?scale=` overrides it.
import { params } from './state.js?v=r6a';
import { LOOK, APP_ZOOM } from './look.js?v=r6a';

export const UNITS = {
  unit: +params.get('unit') || APP_ZOOM * LOOK.appsScale,
  outputScale: +params.get('scale') || 2,
};
