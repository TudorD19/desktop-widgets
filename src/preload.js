// The safe bridge between the widget pages and the main app.
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('widgets', {
  getSettings: () => ipcRenderer.invoke('get-settings'),
  updateSettings: (patch) => ipcRenderer.invoke('update-settings', patch),
  onSettings: (cb) => ipcRenderer.on('settings-changed', (_e, s) => cb(s)),
  onRefresh: (cb) => ipcRenderer.on('refresh', () => cb()),
  showMenu: (kind) => ipcRenderer.send('widget-menu', kind),
  openSettings: () => ipcRenderer.invoke('open-settings'),
  openExternal: (url) => ipcRenderer.invoke('open-external', url),

  searchCity: (q) => ipcRenderer.invoke('search-city', q),
  getWeather: () => ipcRenderer.invoke('get-weather'),
  getClaudeStatus: () => ipcRenderer.invoke('get-claude-status'),
  getCalendar: () => ipcRenderer.invoke('get-calendar'),
  calendarAdd: (url) => ipcRenderer.invoke('calendar-add', url),
  calendarRemove: (index) => ipcRenderer.invoke('calendar-remove', index),

  spotifyConnect: () => ipcRenderer.invoke('spotify-connect'),
  spotifyDisconnect: () => ipcRenderer.invoke('spotify-disconnect'),
  spotifyState: () => ipcRenderer.invoke('spotify-state'),
  spotifyControl: (action) => ipcRenderer.invoke('spotify-control', action),
  onSpotify: (cb) => ipcRenderer.on('spotify-state', (_e, s) => cb(s)),

  choosePhotos: () => ipcRenderer.invoke('choose-photos'),
  clearPhotos: () => ipcRenderer.invoke('clear-photos'),
});
