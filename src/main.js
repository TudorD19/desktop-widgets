// Desktop Widgets: the "main" part of the app. It creates the widget windows,
// the tray icon (bottom-right of the taskbar), and the settings window.
const { app, BrowserWindow, Tray, Menu, ipcMain, dialog, screen, nativeImage, shell, net } = require('electron');
const path = require('path');
const fs = require('fs');
const { pathToFileURL } = require('url');
const store = require('./store');
const spotify = require('./spotify');
const calendar = require('./calendar');
const { pinToDesktop } = require('./desktop-pin');

const SMALL = 158;
const MEDIUM = 338;
const GAP = 16;
const MARGIN = 28;

const WIDGETS = {
  spotify: { title: 'Spotify', size: [MEDIUM, SMALL] },
  weather: { title: 'Weather', size: [MEDIUM, SMALL] },
  battery: { title: 'Battery', size: [SMALL, SMALL] },
  photo: { title: 'Photo', size: [SMALL, SMALL], large: [MEDIUM, MEDIUM + GAP] },
  claude: { title: 'Claude Status', size: [MEDIUM, SMALL] },
  calendar: { title: 'Calendar', size: [MEDIUM, SMALL] },
};

const windows = {}; // kind -> BrowserWindow
let tray = null;
let settingsWin = null;

// Only allow one copy of the app to run.
if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on('second-instance', () => openSettings());
  app.whenReady().then(start);
}

// Keep running in the tray when the settings window closes.
app.on('window-all-closed', () => { /* stay in the tray */ });

function start() {
  if (process.platform === 'win32') app.setAppUserModelId('com.desktopwidgets.app');
  store.load();
  createTray();
  for (const kind of Object.keys(WIDGETS)) {
    if (store.get().widgets[kind].enabled) createWidget(kind);
  }
  startSpotifyPolling();
  applyStartWithWindows();
  // First run: open settings so it's obvious what to do.
  if (!store.get().city && !store.get().spotifyClientId) openSettings();

  screen.on('display-removed', ensureAllOnScreen);
  screen.on('display-metrics-changed', ensureAllOnScreen);
}

// ---------------- widget windows ----------------
function defaultBounds(kind) {
  const wa = screen.getPrimaryDisplay().workArea;
  const right = wa.x + wa.width - MARGIN;
  const colX = right - MEDIUM;
  const top = wa.y + MARGIN;
  switch (kind) {
    case 'spotify': return { x: colX, y: top, width: MEDIUM, height: SMALL };
    case 'weather': return { x: colX, y: top + SMALL + GAP, width: MEDIUM, height: SMALL };
    case 'battery': return { x: colX, y: top + 2 * (SMALL + GAP), width: SMALL, height: SMALL };
    case 'photo': return { x: colX + SMALL + GAP + 6, y: top + 2 * (SMALL + GAP), width: SMALL, height: SMALL };
    case 'claude': return { x: colX, y: top + 3 * (SMALL + GAP), width: MEDIUM, height: SMALL };
    case 'calendar': return { x: colX - MEDIUM - GAP, y: top, width: MEDIUM, height: SMALL };
  }
}

function isOnScreen(b) {
  return screen.getAllDisplays().some((d) => {
    const a = d.workArea;
    return b.x + 40 > a.x && b.y + 40 > a.y && b.x < a.x + a.width - 40 && b.y < a.y + a.height - 40;
  });
}

function ensureAllOnScreen() {
  for (const [kind, win] of Object.entries(windows)) {
    if (win && !win.isDestroyed() && !isOnScreen(win.getBounds())) {
      const d = defaultBounds(kind);
      win.setPosition(d.x, d.y);
    }
  }
}

function sizeFor(kind) {
  const w = store.get().widgets[kind];
  const spec = WIDGETS[kind];
  return w.large && spec.large ? spec.large : spec.size;
}

function createWidget(kind) {
  if (windows[kind] && !windows[kind].isDestroyed()) return windows[kind];
  const saved = store.get().widgets[kind].bounds;
  const [width, height] = sizeFor(kind);
  let b = saved ? { x: saved.x, y: saved.y, width, height } : { ...defaultBounds(kind), width, height };
  if (!isOnScreen(b)) b = { ...defaultBounds(kind), width, height };

  const win = new BrowserWindow({
    ...b,
    title: WIDGETS[kind].title,
    frame: false,
    transparent: true,
    backgroundColor: '#00000000',
    resizable: false,
    maximizable: false,
    minimizable: false,
    fullscreenable: false,
    skipTaskbar: true,
    hasShadow: false,
    show: false,
    type: process.platform === 'win32' ? 'toolbar' : undefined, // hides it from Alt+Tab
    icon: path.join(__dirname, '..', 'assets', 'icon.png'),
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      backgroundThrottling: false,
    },
  });
  win.setMenu(null);
  win.loadFile(path.join(__dirname, 'widgets', `${kind}.html`));
  win.once('ready-to-show', () => {
    win.showInactive();
    pinToDesktop(win);
  });
  win.on('moved', () => {
    const { x, y } = win.getBounds();
    store.get().widgets[kind].bounds = { x, y };
    store.save();
  });
  win.on('closed', () => { delete windows[kind]; });
  // On Windows, right-clicking a draggable area opens the system menu. Show ours instead.
  win.on('system-context-menu', (e) => { e.preventDefault(); showWidgetMenu(kind, win); });
  // Links inside widgets open in the normal browser.
  win.webContents.setWindowOpenHandler(({ url }) => { shell.openExternal(url); return { action: 'deny' }; });
  windows[kind] = win;
  return win;
}

function setWidgetEnabled(kind, enabled) {
  store.get().widgets[kind].enabled = enabled;
  store.save();
  if (enabled) createWidget(kind);
  else if (windows[kind]) windows[kind].close();
  refreshTray();
  broadcast();
}

function setPhotoLarge(large) {
  store.get().widgets.photo.large = large;
  store.save();
  const win = windows.photo;
  if (win) {
    const [w, h] = sizeFor('photo');
    win.setResizable(true);
    win.setSize(w, h);
    win.setResizable(false);
  }
}

// ---------------- settings & broadcast ----------------
function publicSettings() {
  const s = store.get();
  return {
    units: s.units,
    city: s.city,
    spotifyClientId: s.spotifyClientId,
    spotifyConnected: spotify.isConnected(),
    spotifyRedirectUri: spotify.REDIRECT_URI,
    photos: s.photos.filter((p) => fs.existsSync(p)).map((p) => pathToFileURL(p).href),
    photoInterval: s.photoInterval,
    calendars: calendar.publicList(),
    startWithWindows: s.startWithWindows,
    locked: s.locked,
    widgets: Object.fromEntries(Object.entries(s.widgets).map(([k, v]) => [k, { enabled: v.enabled, large: !!v.large }])),
    version: app.getVersion(),
  };
}

function broadcast() {
  const s = publicSettings();
  for (const w of BrowserWindow.getAllWindows()) {
    if (!w.isDestroyed()) w.webContents.send('settings-changed', s);
  }
}

function openSettings() {
  if (settingsWin && !settingsWin.isDestroyed()) {
    settingsWin.show();
    settingsWin.focus();
    return;
  }
  settingsWin = new BrowserWindow({
    width: 560,
    height: 760,
    minWidth: 480,
    minHeight: 500,
    title: 'Desktop Widgets – Settings',
    backgroundColor: '#1c1c1e',
    autoHideMenuBar: true,
    icon: path.join(__dirname, '..', 'assets', 'icon.png'),
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
    },
  });
  settingsWin.setMenu(null);
  settingsWin.loadFile(path.join(__dirname, 'settings', 'settings.html'));
  settingsWin.webContents.setWindowOpenHandler(({ url }) => { shell.openExternal(url); return { action: 'deny' }; });
  settingsWin.on('closed', () => { settingsWin = null; });
}

function applyStartWithWindows() {
  if (process.platform !== 'win32' && process.platform !== 'darwin') return;
  const on = !!store.get().startWithWindows;
  // When running from source (npm start) Windows has to launch electron.exe with this folder.
  const opts = app.isPackaged
    ? { openAtLogin: on }
    : { openAtLogin: on, path: process.execPath, args: [path.resolve(app.getAppPath())] };
  try { app.setLoginItemSettings(opts); } catch (e) { console.warn(e); }
}

// ---------------- tray icon ----------------
function createTray() {
  const img = nativeImage.createFromPath(path.join(__dirname, '..', 'assets', 'tray.png'));
  tray = new Tray(img);
  tray.setToolTip('Desktop Widgets');
  tray.on('click', openSettings);
  refreshTray();
}

function refreshTray() {
  if (!tray) return;
  const s = store.get();
  tray.setContextMenu(Menu.buildFromTemplate([
    { label: 'Settings…', click: openSettings },
    { type: 'separator' },
    ...Object.keys(WIDGETS).map((kind) => ({
      label: WIDGETS[kind].title,
      type: 'checkbox',
      checked: s.widgets[kind].enabled,
      click: (item) => setWidgetEnabled(kind, item.checked),
    })),
    { type: 'separator' },
    {
      label: 'Lock widget positions', type: 'checkbox', checked: s.locked,
      click: (item) => { store.set({ locked: item.checked }); broadcast(); },
    },
    {
      label: 'Start with Windows', type: 'checkbox', checked: s.startWithWindows,
      click: (item) => { store.set({ startWithWindows: item.checked }); applyStartWithWindows(); broadcast(); },
    },
    { label: 'Reset widget positions', click: resetPositions },
    { type: 'separator' },
    { label: 'Quit Desktop Widgets', click: () => app.exit(0) },
  ]));
}

function resetPositions() {
  for (const kind of Object.keys(WIDGETS)) {
    store.get().widgets[kind].bounds = null;
    const win = windows[kind];
    if (win) { const d = defaultBounds(kind); win.setPosition(d.x, d.y); }
  }
  store.save();
}

// ---------------- photos ----------------
async function choosePhotos(parent) {
  const r = await dialog.showOpenDialog(parent && !parent.isDestroyed() ? parent : undefined, {
    title: 'Choose photos for your photo widget',
    properties: ['openFile', 'multiSelections'],
    filters: [{ name: 'Pictures', extensions: ['jpg', 'jpeg', 'png', 'gif', 'webp', 'bmp', 'avif'] }],
  });
  if (r.canceled || !r.filePaths.length) return publicSettings();
  // Copy the pictures into the app's own folder so they keep working if the originals move.
  const dir = path.join(app.getPath('userData'), 'photos');
  fs.mkdirSync(dir, { recursive: true });
  for (const old of store.get().photos) { try { if (old.startsWith(dir)) fs.unlinkSync(old); } catch {} }
  const copied = r.filePaths.map((src, i) => {
    const dest = path.join(dir, `${Date.now()}-${i}${path.extname(src).toLowerCase()}`);
    fs.copyFileSync(src, dest);
    return dest;
  });
  store.set({ photos: copied });
  if (!store.get().widgets.photo.enabled) setWidgetEnabled('photo', true);
  broadcast();
  return publicSettings();
}

// ---------------- weather (Open-Meteo, free, no key) ----------------
async function searchCity(q) {
  const url = 'https://geocoding-api.open-meteo.com/v1/search?count=6&language=en&format=json&name=' + encodeURIComponent(q);
  const j = await (await net.fetch(url)).json();
  return (j.results || []).map((r) => ({
    name: r.name,
    region: [r.admin1, r.country].filter(Boolean).join(', '),
    latitude: r.latitude,
    longitude: r.longitude,
  }));
}

async function getWeather() {
  const s = store.get();
  if (!s.city) return { needsCity: true };
  const p = new URLSearchParams({
    latitude: s.city.latitude,
    longitude: s.city.longitude,
    current: 'temperature_2m,apparent_temperature,weather_code,is_day,relative_humidity_2m,wind_speed_10m',
    daily: 'weather_code,temperature_2m_max,temperature_2m_min',
    temperature_unit: s.units === 'celsius' ? 'celsius' : 'fahrenheit',
    wind_speed_unit: s.units === 'celsius' ? 'kmh' : 'mph',
    timezone: 'auto',
    forecast_days: '6',
  });
  const r = await net.fetch('https://api.open-meteo.com/v1/forecast?' + p);
  if (!r.ok) throw new Error('Weather service error ' + r.status);
  const j = await r.json();
  return { city: s.city.name, units: s.units, current: j.current, daily: j.daily };
}

// ---------------- Claude status (public status page, no account needed) ----------------
const STATUS_PAGES = ['https://status.claude.com', 'https://status.anthropic.com'];
async function getClaudeStatus() {
  let lastErr;
  for (const base of STATUS_PAGES) {
    try {
      const r = await net.fetch(base + '/api/v2/summary.json');
      if (!r.ok) throw new Error('Status page error ' + r.status);
      const j = await r.json();
      return {
        url: base,
        indicator: (j.status && j.status.indicator) || 'none',
        description: (j.status && j.status.description) || 'Unknown',
        components: (j.components || [])
          .filter((c) => !c.group && c.showcase !== false)
          .map((c) => ({ name: c.name, status: c.status })),
        incidents: (j.incidents || [])
          .filter((i) => i.status !== 'resolved' && i.status !== 'postmortem')
          .map((i) => ({ name: i.name, impact: i.impact, status: i.status, url: i.shortlink })),
        checkedAt: Date.now(),
      };
    } catch (e) { lastErr = e; }
  }
  throw lastErr;
}

// ---------------- Spotify polling ----------------
let pollTimer = null;
let lastSpotify = null;
async function pollSpotify() {
  clearTimeout(pollTimer);
  let state;
  try {
    state = await spotify.nowPlaying();
  } catch (e) {
    state = { connected: spotify.isConnected(), error: navigatorOffline(e) };
  }
  lastSpotify = state;
  if (windows.spotify) windows.spotify.webContents.send('spotify-state', state);
  // Poll faster while music is playing.
  const delay = !state.connected ? 10000 : state.isPlaying ? 3000 : 6000;
  pollTimer = setTimeout(pollSpotify, delay);
}
function navigatorOffline(e) {
  return /fetch failed|ENOTFOUND|ECONN/i.test(String(e && e.message)) ? 'No internet connection' : String(e.message || e);
}
function startSpotifyPolling() { pollSpotify(); }

// ---------------- IPC (messages from the widget pages) ----------------
ipcMain.handle('get-settings', () => publicSettings());

ipcMain.handle('update-settings', (_e, patch) => {
  const allowed = ['units', 'city', 'spotifyClientId', 'photoInterval', 'startWithWindows', 'locked'];
  const clean = {};
  for (const k of allowed) if (k in patch) clean[k] = patch[k];
  store.set(clean);
  if ('startWithWindows' in clean) applyStartWithWindows();
  if (patch.widgets) {
    for (const [kind, v] of Object.entries(patch.widgets)) {
      if (!WIDGETS[kind]) continue;
      if ('enabled' in v) setWidgetEnabled(kind, !!v.enabled);
      if (kind === 'photo' && 'large' in v) setPhotoLarge(!!v.large);
    }
  }
  if ('spotifyClientId' in clean) pollSpotify();
  refreshTray();
  broadcast();
  return publicSettings();
});

ipcMain.handle('search-city', (_e, q) => searchCity(String(q || '')));
ipcMain.handle('get-weather', () => getWeather());
ipcMain.handle('get-claude-status', () => getClaudeStatus());
ipcMain.handle('get-calendar', () => calendar.upcoming());
ipcMain.handle('calendar-add', async (_e, url) => {
  try {
    await calendar.add(url);
    broadcast();
    return { ok: true, settings: publicSettings() };
  } catch (e) {
    return { error: e.message };
  }
});
ipcMain.handle('calendar-remove', (_e, index) => { calendar.remove(Number(index)); broadcast(); return publicSettings(); });

ipcMain.handle('spotify-connect', async () => {
  try {
    await spotify.connect();
    pollSpotify();
    broadcast();
    return { ok: true };
  } catch (e) {
    return { error: e.message };
  }
});
ipcMain.handle('spotify-disconnect', () => { spotify.disconnect(); pollSpotify(); broadcast(); return publicSettings(); });
ipcMain.handle('spotify-state', () => lastSpotify);
ipcMain.handle('spotify-control', async (_e, action) => {
  try {
    const r = await spotify.control(action);
    setTimeout(pollSpotify, 350);
    return r;
  } catch (e) {
    return { error: e.message };
  }
});

ipcMain.handle('choose-photos', (e) => choosePhotos(BrowserWindow.fromWebContents(e.sender)));
ipcMain.handle('clear-photos', () => {
  const dir = path.join(app.getPath('userData'), 'photos');
  for (const old of store.get().photos) { try { if (old.startsWith(dir)) fs.unlinkSync(old); } catch {} }
  store.set({ photos: [] });
  broadcast();
  return publicSettings();
});

ipcMain.handle('open-settings', () => openSettings());
ipcMain.handle('open-external', (_e, url) => {
  if (/^https:\/\//.test(url)) shell.openExternal(url);
});

ipcMain.on('widget-menu', (e, kind) => showWidgetMenu(kind, BrowserWindow.fromWebContents(e.sender)));

function showWidgetMenu(kind, win) {
  if (!win || win.isDestroyed()) return;
  const extra = [];
  if (kind === 'photo') {
    extra.push({ label: 'Choose photos…', click: () => choosePhotos(win) });
    extra.push({
      label: 'Large size', type: 'checkbox', checked: !!store.get().widgets.photo.large,
      click: (item) => setPhotoLarge(item.checked),
    });
    extra.push({ type: 'separator' });
  }
  if (kind === 'weather' || kind === 'claude' || kind === 'calendar') {
    extra.push({ label: 'Refresh now', click: () => win.webContents.send('refresh') });
    extra.push({ type: 'separator' });
  }
  Menu.buildFromTemplate([
    ...extra,
    {
      label: 'Lock widget positions', type: 'checkbox', checked: store.get().locked,
      click: (item) => { store.set({ locked: item.checked }); refreshTray(); broadcast(); },
    },
    { label: `Hide ${WIDGETS[kind] ? WIDGETS[kind].title : ''} widget`, click: () => setWidgetEnabled(kind, false) },
    { type: 'separator' },
    { label: 'Settings…', click: openSettings },
  ]).popup({ window: win });
}
