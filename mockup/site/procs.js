// PROTOTYPE — the process table: asama's real top 120 (data-seed.js) plus
// the rest of a 555-process phone, made up in the same shape (kernel
// threads, Android HALs, Wine helpers, systemd units). Each process gets
// its readable name (from the command line, never the 15-char comm) and
// the app row it belongs to.
import { PS } from './data-seed.js?v=r6a';
import { HADES_UNIT_CMD, HADES_LAUNCH_CMD } from './data-hades.js?v=r6a';

// Hades.exe's own argv was not captured (`ps` printed comm only), so it shows its name.
const HADES_CMD = 'Hades.exe';

// comm (truncated) → full Android package.
const PKG = {
  'gle.android.gms': 'com.google.android.gms', 'crime.securesms': 'org.thoughtcrime.securesms',
  'microsoft.teams': 'com.microsoft.teams', 'android.vending': 'com.android.vending',
  'ding:background': 'com.android.vending:background', 'droid.apps.maps': 'com.google.android.apps.maps',
  'id.gms.unstable': 'com.google.android.gms.unstable', 'egram.messenger': 'org.telegram.messenger',
  'ndroid.settings': 'com.android.settings', 'rs.media.module': 'com.android.providers.media.module',
  'id.ext.services': 'android.ext.services', 'd.process.acore': 'android.process.acore',
  'ndroid.systemui': 'com.android.systemui', 'rkstack.process': 'com.android.networkstack.process',
  '.droidloom.home': 'dev.droidloom.home', 'd.droidloom.ime': 'dev.droidloom.ime',
  'ssioncontroller': 'com.android.permissioncontroller', 'm.android.phone': 'com.android.phone',
  'igital.ballxpit': 'digital.ballxpit', 'receiver.module': 'com.android.cellbroadcastreceiver.module',
  'android.rkpdapp': 'com.android.rkpdapp', 'com.android.se': 'com.android.se',
  '.adservices': 'com.google.android.adservices', 'tatementservice': 'com.android.statementservice',
  'id.printspooler': 'com.android.printspooler', 'android.traceur': 'com.android.traceur',
  'nect.controller': 'com.android.nearby.connect.controller', 'd.process.media': 'android.process.media',
  'oid.photopicker': 'com.android.photopicker', 'viceentitlement': 'com.android.carrierdeviceentitlement',
  'viders.calendar': 'com.android.providers.calendar', 'vicediagnostics': 'com.android.devicediagnostics',
  'gedprovisioning': 'com.android.managedprovisioning', 'ndroid.keychain': 'com.android.keychain',
  'zation.services': 'com.android.virtualization.services', 'ackageinstaller': 'com.android.packageinstaller',
  'ystem:dynsystem': 'com.android.dynsystem:dynsystem', 'externalstorage': 'com.android.externalstorage',
  '.localtransport': 'com.android.localtransport', 'ompute.services': 'com.google.android.as.oss.compute.services',
  'm.android.shell': 'com.android.shell', 'droid.dynsystem': 'com.android.dynsystem',
};

// pid → [readable name, command line] for the processes people look at.
const NAMED = {
  903941: ['Hades.exe', HADES_CMD], 1476: ['korrid', '/run/current-system/sw/bin/korrid serve'],
  21172: ['Chromium for Forgerie', 'chromium --app=https://forgerie.hummingbird-lake.ts.net/ --class=forgerie --ozone-platform=wayland'],
  21283: ['Chromium renderer for Forgerie', 'chromium --type=renderer --app-id=forgerie --renderer-client-id=7'],
  907422: ['Chromium renderer for Forgerie', 'chromium --type=renderer --app-id=forgerie --renderer-client-id=41'],
  21271: ['Chromium renderer for Forgerie', 'chromium --type=renderer --app-id=forgerie --renderer-client-id=5'],
  21299: ['Chromium renderer for Forgerie', 'chromium --type=renderer --extension-process --renderer-client-id=9'],
  31887: ['Chromium renderer for Forgerie', 'chromium --type=renderer --renderer-client-id=23'],
  21251: ['Chromium renderer for Forgerie', 'chromium --type=renderer --renderer-client-id=4'],
  21235: ['Chromium GPU process', 'chromium --type=gpu-process --ozone-platform=wayland'],
  21239: ['Chromium network service', 'chromium --type=utility --utility-sub-type=network.mojom.NetworkService'],
  21187: ['Chromium zygote', 'chromium --type=zygote --no-zygote-sandbox'], 21188: ['Chromium zygote', 'chromium --type=zygote'],
  21191: ['Chromium zygote', 'chromium --type=zygote'],
  903190: ['korri-steam-host', '/nix/store/5j8qbwral…-korri-steam-program/bin/korri-steam-host --commands /run/korri-steam-host-5631ec71…/channel/commands'],
  1980: ['deniald', '/run/current-system/sw/bin/deniald --session'], 2006: ['Xwayland for Denial', 'Xwayland :0 -rootless -core -listenfd 41'],
  824969: ['Android zygote (main)', '/system/bin/app_process64 -Xzygote /system/bin --zygote --start-system-server'],
  826338: ['com.microsoft.office.outlook', 'com.microsoft.office.outlook'], 902991: ['sway (Korri game display)', 'sway --config /run/korri/sway-game.conf'],
  903007: ['Xwayland for the game', 'Xwayland :1 -rootless'], 903071: ['korri-shell', '/run/current-system/sw/bin/korri-shell'],
  903121: ['pipewire-pulse (game audio)', 'pipewire-pulse'], 903181: ['korrid plugin-launch', HADES_LAUNCH_CMD],
  903193: ['hades-fill', 'hades-fill prepare --hades …/steamapps/common/Hades --width 2688 --height 1215'],
  903819: ['proton', 'python3 /var/lib/korri/cache/proton/cachyos/11.0-20260601-slr-arm64/proton waitforexitandrun'],
  1318: ['tailscaled', 'tailscaled --state=/var/lib/tailscale/tailscaled.state'], 1445: ['syncthing', 'syncthing serve --no-browser'],
  1390: ['syncthing monitor', 'syncthing serve --no-browser'], 2350: ['xdg-desktop-portal', 'xdg-desktop-portal'], 2325: ['xdg-desktop-portal-denial', 'xdg-desktop-portal-denial'],
  2594: ['automatic-timezoned', 'automatic-timezoned'], 1349: ['geoclue', 'geoclue'], 824587: ['droidloom-wayland', 'droidloom-wayland --display wayland-1'],
  1297: ['nx809j-privacy', 'python3.14 -m nx809j.privacy'], 1285: ['nx809j-sleep', 'python3 -m nx809j.sleep'],
  901: ['nx809j-charge', 'python3 -m nx809j.charge'], 929: ['nx809j-fan', 'python3 -m nx809j.fan'],
  1930: ['denial-notes-sync', 'python3 ~/.local/bin/notes-sync'], 2072: ['mpris-bridge', 'python3 ~/.local/bin/mpris-bridge'],
  907379: ['systemd (transient unit)', '/lib/systemd/systemd --unit=run-u4127.service'], 1124: ['systemd (korri user)', '/lib/systemd/systemd --user'],
  1878: ['systemd (your session)', '/lib/systemd/systemd --user'], 1: ['systemd', '/lib/systemd/systemd'],
};

// Processes asama has that the top-120 snapshot cut off: [pid, ppid, user, nice, stat, cpu, rssKB, threads, name, group].
const EXTRA = [
  [1936, 1, 'simon', 0, 'Ss', 0, 4200, 1, 'denial-session', 'denial'],
  [824615, 1, 'root', 0, 'Ss', 0, 5200, 2, 'droidloom-container', 'androidsys'],
  [903110, 1, 'korri', 0, 'Ss', 0, 6200, 2, 'korri-nested-sandbox', 'hades'],
  [903118, 1, 'korri', 0, 'Ssl', 0.2, 12400, 4, 'korri-game-audio', 'hades'],
  [903196, 903193, 'korri', 0, 'S', 0.1, 18400, 3, 'steam-engine-session', 'hades'],
  [903810, 903196, 'korri', 0, 'S', 0, 4200, 1, 'srt-bwrap', 'hades'],
  [903816, 903810, 'korri', 0, 'S', 0, 9800, 2, 'pv-adverb', 'hades'],
  [903960, 903824, 'korri', 0, 'Z', 0, 0, 1, 'steamerrorreporter.exe', 'hades'],
  [1290, 1, 'root', 0, 'Ssl', 0.6, 22100, 5, 'steinerd', 'sensors'],
  [1943, 1, 'rtkit', 1, 'SNsl', 0, 3100, 3, 'rtkit-daemon', 'system'],
  [1012, 1, 'messagebus', 0, 'Ss', 0.1, 6100, 1, 'dbus-daemon', 'system'],
  [1088, 1, 'root', 0, 'Ss', 0, 9800, 1, 'systemd-logind', 'system'],
  [1101, 1, 'polkituser', 0, 'Ssl', 0, 12100, 4, 'polkitd', 'system'],
  [1140, 1, 'root', 0, 'Ssl', 0, 8900, 3, 'bluetoothd', 'system'],
  [1155, 1, 'root', 0, 'Ssl', 0.1, 9300, 4, 'upowerd', 'system'],
  [1170, 1, 'root', 0, 'Ss', 0, 7200, 1, 'sshd', 'system'],
  [1182, 1, 'chrony', 0, 'S', 0, 3900, 1, 'chronyd', 'system'],
  [1199, 1, 'root', 0, 'Ssl', 0, 10100, 6, 'korri-limits', 'korri'],
  [1203, 1, 'root', 0, 'Ssl', 0.3, 11800, 5, 'korri-inputd', 'korri'],
  [1207, 1, 'root', 0, 'Ssl', 0, 8800, 4, 'korri-input-seat-receiver', 'korri'],
  [1211, 1, 'korrid', 0, 'Ssl', 0, 9400, 3, 'korri-local-signer', 'korri'],
  [1215, 1, 'korrid', 0, 'Ssl', 0, 10600, 4, 'korri-plugin-admin', 'korri'],
  [1219, 1, 'root', 0, 'Ssl', 0, 6200, 2, 'korri-viewer-setup', 'korri'],
  [1260, 1, 'root', 0, 'Ss', 0, 3100, 1, 'agetty', 'system'],
  [1888, 1878, 'simon', 0, 'Ss', 0, 5100, 1, 'dbus-broker', 'session'],
  [1940, 1878, 'simon', 0, 'Ssl', 0, 7400, 4, 'gvfsd', 'session'],
  [1951, 1878, 'simon', 0, 'Ssl', 0, 9900, 4, 'xdg-document-portal', 'portals'],
  [2101, 1878, 'simon', 0, 'Ssl', 0, 6400, 3, 'mako', 'session'],
];

// Android's own daemons under the container's init (pid 824638).
const ANDROID_DAEMONS = ['servicemanager', 'hwservicemanager', 'vndservicemanager', 'logd', 'lmkd', 'vold', 'netd', 'installd',
  'statsd', 'credstore', 'gatekeeperd', 'incidentd', 'storaged', 'drmserver', 'media.metrics', 'gpuservice', 'tombstoned',
  'android.hardware.graphics.composer3-service', 'android.hardware.audio.service', 'android.hardware.sensors-service',
  'android.hardware.health-service', 'android.hardware.power-service', 'android.system.suspend-service', 'binder:234_2', 'ueventd'];
const WINE = ['conhost.exe', 'start.exe', 'winedevice.exe', 'rundll32.exe'];

const lines = PS.trim().split('\n').map((l) => l.trim().split(/\s+/));

function androidName(comm) {
  return PKG[comm] ?? (comm.includes('.') ? `com.android.${comm.replace(/^[.]+/, '')}` : comm);
}

// Which app row a real process belongs to.
function groupOfReal(p) {
  const pkg = p.pkg ?? '';
  if (p.user === 'korri' || p.pid === 903181) return 'hades';
  if (p.comm === 'chromium') return 'forgerie';
  if (pkg.startsWith('org.thoughtcrime')) return 'signal';
  if (pkg.startsWith('com.microsoft.teams')) return 'teams';
  if (pkg.startsWith('org.telegram')) return 'telegram';
  if (pkg.startsWith('com.google.android.apps.maps')) return 'maps';
  if (pkg.startsWith('digital.ballxpit')) return 'ballxpit';
  if (pkg.startsWith('com.microsoft.office')) return 'outlook';
  if (pkg.startsWith('com.android.vending')) return 'play';
  if (pkg === 'com.android.settings') return 'settings';
  if (pkg === 'dev.droidloom.home') return 'droidhome';
  if (pkg === 'dev.droidloom.ime') return 'droidime';
  if (p.android) return 'androidsys';
  const by = {
    korrid: 'korri', 'korri-shell': 'korri', forgerie: 'forgeriesvc', syncthing: 'syncthing', pipewire: 'audio',
    wireplumber: 'audio', 'pipewire-pulse': 'audio', deniald: 'denial', Xwayland: 'denial', '.xdg-desktop-po': 'portals',
    'droidloom-wayla': 'droidloomdisplay', '.tailscaled-wra': 'tailscale', NetworkManager: 'nm', ModemManager: 'modem',
    '.geoclue-wrappe': 'geoclue', 'beszel-agent': 'beszel', inputplumber: 'inputplumber', 'nix-daemon': 'nix',
    'systemd-journal': 'journal', 'automatic-timez': 'timezone', 'systemd-resolve': 'system', 'systemd-udevd': 'system',
  };
  if (by[p.comm]) return by[p.comm];
  if ([1297, 1285, 901, 929].includes(p.pid)) return 'nx809j';
  if ([1930, 2072].includes(p.pid)) return 'session';
  if (p.pid === 1878) return 'session';
  return 'system';
}

function makeReal([pid, ppid, user, ni, stat, cpu, rss, , nlwp, comm]) {
  const p = { pid: +pid, ppid: +ppid, user, nice: ni === '-' ? 0 : +ni, stat, cpu: +cpu, rss: +rss, threads: +nlwp, comm };
  p.android = /^\d{4,5}$/.test(user) || (+ppid === 824969) || (+ppid === 824638) || +pid === 824638;
  if (p.android && PKG[comm]) p.pkg = androidName(comm);
  else if (p.android && comm.includes('.')) p.pkg = androidName(comm);
  const named = NAMED[p.pid];
  p.name = named?.[0] ?? p.pkg ?? comm;
  p.cmd = named?.[1] ?? p.pkg ?? comm;
  if (comm === 'Hades.exe') p.name = 'Hades.exe';
  return p;
}

let seed = 7;
const rnd = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };

export function buildProcesses() {
  seed = 7;
  const procs = lines.map(makeReal);
  for (const p of procs) p.group = groupOfReal(p);
  for (const [pid, ppid, user, nice, stat, cpu, rss, threads, name, group] of EXTRA) {
    procs.push({ pid, ppid, user, nice, stat, cpu, rss, threads, comm: name.slice(0, 15), name, cmd: name, group });
  }
  const p903007 = procs.find((p) => p.pid === 903007); if (p903007) p903007.ppid = 902991;
  // Android daemons and a few more app processes.
  let pid = 824700;
  for (const name of ANDROID_DAEMONS) {
    procs.push({ pid: pid += 7, ppid: 824638, user: String(1000 + Math.floor(rnd() * 90)), nice: 0, stat: 'Ssl', cpu: rnd() < 0.2 ? 0.1 : 0,
      rss: 4000 + Math.floor(rnd() * 30000), threads: 2 + Math.floor(rnd() * 12), comm: name.slice(-15), name, cmd: `/system/bin/${name}`, group: 'androidsys', android: true });
  }
  for (const name of WINE) {
    procs.push({ pid: pid = 903930 + WINE.indexOf(name), ppid: 903816, user: 'korri', nice: 0, stat: 'Ssl', cpu: 0, rss: 9000 + Math.floor(rnd() * 20000),
      threads: 3 + Math.floor(rnd() * 5), comm: name, name, cmd: `C:\\windows\\system32\\${name}`, group: 'hades' });
  }
  // Kernel threads under kthreadd until the phone has 555 processes.
  procs.push({ pid: 2, ppid: 0, user: 'root', nice: 0, stat: 'S', cpu: 0, rss: 0, threads: 1, comm: 'kthreadd', name: 'kthreadd', cmd: '[kthreadd]', group: 'kernel' });
  const kinds = ['kworker/%c:1H', 'ksoftirqd/%c', 'migration/%c', 'cpuhp/%c', 'kworker/u16:%n', 'irq/%n-msm_drm', 'irq/%n-qcom-pcie',
    'kworker/%c:2', 'rcuop/%c', 'jbd2/sda%n-8', 'kswapd0', 'zram%c', 'kcompactd0', 'oom_reaper', 'irq/%n-adsp', 'kgsl_worker_thr', 'kworker/R-mm_pe', 'f2fs_ckpt-%n'];
  let k = 3, i = 0;
  while (procs.length < 555) {
    const name = kinds[i % kinds.length].replace('%c', String(i % 8)).replace('%n', String(10 + (i * 7) % 290));
    procs.push({ pid: k, ppid: 2, user: 'root', nice: name.endsWith('H') ? -20 : 0, stat: 'I', cpu: i % 23 === 0 ? 0.2 : 0, rss: 0, threads: 1, comm: name.slice(0, 15), name, cmd: `[${name}]`, group: 'kernel', kernel: true });
    k += 1 + (i % 3);
    i++;
  }
  // Threads add up to asama's 2,789.
  const total = procs.reduce((s, p) => s + p.threads, 0);
  const bump = procs.find((p) => p.pid === 826737); // Signal, 190 threads
  if (bump) bump.threads = Math.max(20, bump.threads + 2789 - total);
  return procs;
}

// The Hades row is the Korri game session: its command is the unit's.
export const HADES_COMMAND = HADES_UNIT_CMD;
