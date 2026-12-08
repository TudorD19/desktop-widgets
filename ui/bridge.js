// The safe bridge between the widget pages and the Rust side of the app.
// Every page uses `window.widgets.something()`. Each call goes to a function in
// src-tauri/src/commands.rs.
(function () {
  const T = window.__TAURI__;
  const invoke = T.core.invoke;
  const listen = T.event.listen;

  // Photos are files on this computer. Pages can only show them through Tauri's
  // "asset" links, so turn file paths into those links here.
  const fix = (s) => {
    if (s && Array.isArray(s.photos)) s.photos = s.photos.map((p) => T.core.convertFileSrc(p));
    if (s && s.settings) fix(s.settings);
    return s;
  };
  const on = (name, map = (x) => x) => (cb) => { listen(name, (e) => cb(map(e.payload))); };
  const kind = () => document.body && document.body.dataset.kind;

  window.widgets = {
    getSettings: () => invoke('get_settings').then(fix),
    updateSettings: (patch) => invoke('update_settings', { patch }).then(fix),
    onSettings: on('settings-changed', fix),
    // Only refresh the widget the "Refresh now" menu item was clicked on.
    onRefresh: (cb) => { listen('refresh', (e) => { if (e.payload === kind()) cb(); }); },
    showMenu: () => invoke('show_widget_menu'),
    openSettings: () => invoke('open_settings'),
    openExternal: (url) => invoke('open_external', { url }),
    startDrag: () => T.window.getCurrentWindow().startDragging(),

    searchCity: (q) => invoke('search_city', { q }),
    getWeather: () => invoke('get_weather'),
    getClaudeStatus: () => invoke('get_claude_status'),
    getCalendar: () => invoke('get_calendar'),
    calendarAdd: (url) => invoke('calendar_add', { url }).then(fix),
    calendarRemove: (index) => invoke('calendar_remove', { index }).then(fix),

    getNews: () => invoke('get_news'),
    newsSetPreset: (id, enabled) => invoke('news_set_preset', { id, enabled }).then(fix),
    newsAdd: (url) => invoke('news_add', { url }).then(fix),
    newsRemove: (url) => invoke('news_remove', { url }).then(fix),

    getBattery: () => invoke('get_battery'),
    getSystemStats: () => invoke('get_system_stats'),

    spotifyConnect: () => invoke('spotify_connect'),
    spotifyDisconnect: () => invoke('spotify_disconnect').then(fix),
    spotifyState: () => invoke('spotify_state'),
    spotifyControl: (action) => invoke('spotify_control', { action }),
    onSpotify: on('spotify-state'),

    choosePhotos: () => invoke('choose_photos').then(fix),
    clearPhotos: () => invoke('clear_photos').then(fix),

    getNotes: () => invoke('get_notes'),
    saveNotes: (text) => invoke('save_notes', { text }),
    getTodos: () => invoke('get_todos'),
    saveTodos: (todos) => invoke('save_todos', { todos }),
    getSunAir: () => invoke('get_sun_air'),
    getRates: () => invoke('get_rates'),
    getNotion: () => invoke('get_notion'),
    notionSetDone: (id, done) => invoke('notion_set_done', { id, done }),
    notionConnect: (token, link) => invoke('notion_connect', { token, link }).then((r) => (r.settings && fix(r.settings), r)),
    notionDisconnect: () => invoke('notion_disconnect').then(fix),

    checkUpdate: () => invoke('check_update'),
    installUpdate: () => invoke('install_update'),
  };
})();
