const $ = (id) => document.getElementById(id);
const api = window.widgets;
let s = null;

function render(next) {
  s = next;
  document.querySelectorAll('[data-widget]').forEach((el) => { el.checked = s.widgets[el.dataset.widget].enabled; });
  $('locked').checked = s.locked;
  $('startWithWindows').checked = s.startWithWindows;
  $('cityName').textContent = s.city ? s.city.name + (s.city.region ? ', ' + s.city.region : '') : 'Not set';
  document.querySelectorAll('[data-units]').forEach((b) => b.classList.toggle('on', b.dataset.units === s.units));
  if (document.activeElement !== $('clientId')) $('clientId').value = s.spotifyClientId || '';
  $('redirect').textContent = s.spotifyRedirectUri;
  $('spStatus').textContent = s.spotifyConnected ? '✅ Connected' : 'Not connected';
  $('spConnect').textContent = s.spotifyConnected ? 'Reconnect' : 'Connect Spotify';
  $('spDisconnect').classList.toggle('hidden', !s.spotifyConnected);
  $('thumbs').innerHTML = '';
  for (const url of s.photos) {
    const img = document.createElement('img');
    img.src = url;
    $('thumbs').appendChild(img);
  }
  $('clearPhotos').classList.toggle('hidden', !s.photos.length);
  $('photoLarge').checked = s.widgets.photo.large;
  $('photoInterval').value = String(s.photoInterval);
  $('version').textContent = s.version;
  $('version2').textContent = s.version;
  renderNews();
  renderClock();
  renderCountdowns();
  renderCurrency();
  renderNotion();
  renderUpdate();
  $('calList').innerHTML = '';
  s.calendars.forEach((c, i) => {
    const row = document.createElement('div');
    row.className = 'cal-item';
    row.innerHTML = '<span class="swatch"></span><span class="name"></span><button>Remove</button>';
    row.querySelector('.swatch').style.background = c.color;
    row.querySelector('.name').textContent = c.name;
    row.querySelector('button').onclick = async () => render(await api.calendarRemove(i));
    $('calList').appendChild(row);
  });
}

const update = async (patch) => render(await api.updateSettings(patch));

// Makes a "name  [Remove]" row like the calendar list.
function listRow(name, onRemove, color) {
  const row = document.createElement('div');
  row.className = 'cal-item';
  row.innerHTML = '<span class="swatch"></span><span class="name"></span><button>Remove</button>';
  const sw = row.querySelector('.swatch');
  if (color) sw.style.background = color; else sw.remove();
  row.querySelector('.name').textContent = name;
  row.querySelector('button').onclick = onRemove;
  return row;
}

// News
function newsMsg(text, kind = '') {
  $('newsMsg').textContent = text;
  $('newsMsg').className = 'msg ' + kind;
}
function renderNews() {
  $('newsPresets').innerHTML = '';
  for (const p of s.newsPresets) {
    const b = document.createElement('button');
    b.textContent = p.name;
    b.classList.toggle('on', p.enabled);
    b.onclick = async () => {
      try {
        render(await api.newsSetPreset(p.id, !p.enabled));
        newsMsg('');
      } catch (e) {
        newsMsg(String(e), 'err');
      }
    };
    $('newsPresets').appendChild(b);
  }
  $('newsCustom').innerHTML = '';
  for (const c of s.newsCustom) {
    $('newsCustom').appendChild(listRow(c.name, async () => render(await api.newsRemove(c.url))));
  }
  $('newsLarge').checked = s.widgets.news.large;
}
async function addNews() {
  const url = $('newsUrl').value.trim();
  if (!url) return newsMsg('Paste the feed link first.', 'err');
  newsMsg('Checking the link…');
  const r = await api.newsAdd(url);
  if (r.error) return newsMsg(r.error, 'err');
  $('newsUrl').value = '';
  newsMsg('News source added! 🎉', 'ok');
  render(r.settings);
}
$('newsAdd').onclick = addNews;
$('newsUrl').onkeydown = (e) => { if (e.key === 'Enter') addNews(); };
$('newsLarge').onchange = (e) => update({ widgets: { news: { large: e.target.checked } } });

// World clock
function renderClock() {
  $('clockList').innerHTML = '';
  s.clockCities.forEach((c, i) => {
    $('clockList').appendChild(listRow(c.name, () => update({ clockCities: s.clockCities.filter((_, j) => j !== i) })));
  });
  $('clock24h').checked = s.clock24h;
  const full = s.clockCities.length >= 3;
  $('clockInput').disabled = full;
  $('clockSearch').disabled = full;
  $('clockInput').placeholder = full ? 'Remove a city to add another' : 'Type a city, e.g. Tokyo';
}
async function searchClock() {
  const q = $('clockInput').value.trim();
  if (!q) return;
  $('clockResults').innerHTML = '<span class="muted">Searching…</span>';
  try {
    const results = (await api.searchCity(q)).filter((r) => r.timezone);
    $('clockResults').innerHTML = results.length ? '' : '<span class="muted">No places found. Try another spelling.</span>';
    for (const r of results) {
      const b = document.createElement('button');
      b.textContent = `${r.name} — ${r.region}`;
      b.onclick = async () => {
        if (s.clockCities.length >= 3) return;
        await update({ clockCities: [...s.clockCities, { name: r.name, timezone: r.timezone }] });
        $('clockResults').innerHTML = '';
        $('clockInput').value = '';
      };
      $('clockResults').appendChild(b);
    }
  } catch {
    $('clockResults').innerHTML = '<span class="muted">Could not search. Check your internet.</span>';
  }
}
$('clockSearch').onclick = searchClock;
$('clockInput').onkeydown = (e) => { if (e.key === 'Enter') searchClock(); };
$('clock24h').onchange = (e) => update({ clock24h: e.target.checked });

// Countdown
function cdMsg(text, kind = '') {
  $('cdMsg').textContent = text;
  $('cdMsg').className = 'msg ' + kind;
}
function renderCountdowns() {
  $('cdList').innerHTML = '';
  s.countdowns.forEach((c, i) => {
    const when = new Date(c.date + 'T12:00:00').toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
    const label = `${c.name} · ${when}${c.yearly ? ' · every year' : ''}`;
    $('cdList').appendChild(listRow(label, () => update({ countdowns: s.countdowns.filter((_, j) => j !== i) })));
  });
  const full = s.countdowns.length >= 3;
  for (const id of ['cdName', 'cdDate', 'cdAdd']) $(id).disabled = full;
  $('cdName').placeholder = full ? 'Remove a date to add another' : "What's happening? e.g. Mom's birthday";
}
async function addCountdown() {
  const name = $('cdName').value.trim();
  const date = $('cdDate').value;
  if (!name) return cdMsg('Give it a name first.', 'err');
  if (!date) return cdMsg('Pick a date.', 'err');
  const before = s.countdowns.length;
  await update({ countdowns: [...s.countdowns, { name, date, yearly: $('cdYearly').checked }] });
  if (s.countdowns.length === before) return cdMsg('That date doesn\'t look right.', 'err');
  $('cdName').value = '';
  $('cdDate').value = '';
  $('cdYearly').checked = false;
  cdMsg('');
}
$('cdAdd').onclick = addCountdown;
$('cdName').onkeydown = (e) => { if (e.key === 'Enter') addCountdown(); };

// Currency
function fillSelect(sel, value, allowNone) {
  if (!sel.options.length) {
    if (allowNone) sel.add(new Option('—', ''));
    for (const c of s.currencies) sel.add(new Option(`${c.code} – ${c.name}`, c.code));
  }
  sel.value = value || '';
}
function renderCurrency() {
  fillSelect($('curBase'), s.currencyBase, false);
  document.querySelectorAll('.curT').forEach((sel, i) => fillSelect(sel, s.currencyTargets[i], true));
}
$('curBase').onchange = (e) => update({ currencyBase: e.target.value });
document.querySelectorAll('.curT').forEach((sel) => {
  sel.onchange = () => update({ currencyTargets: [...document.querySelectorAll('.curT')].map((x) => x.value).filter(Boolean) });
});

// Notion
function noMsg(text, kind = '') {
  $('noMsg').textContent = text;
  $('noMsg').className = 'msg ' + kind;
}
function renderNotion() {
  $('noStatus').textContent = s.notionConnected ? '✅ Connected' : 'Not connected';
  $('noSetup').classList.toggle('hidden', !!s.notionConnected);
  $('noConnected').classList.toggle('hidden', !s.notionConnected);
  $('noName').textContent = s.notionTitle ? `Showing “${s.notionTitle}”` : '';
}
$('noHelp').onclick = (e) => { e.preventDefault(); api.openExternal('https://www.notion.so/my-integrations'); };
async function connectNotion() {
  const token = $('noToken').value.trim();
  const link = $('noLink').value.trim();
  if (!token) return noMsg('Paste the integration secret first.', 'err');
  if (!link) return noMsg('Paste the link to your database.', 'err');
  noMsg('Checking with Notion…');
  const r = await api.notionConnect(token, link);
  if (r.error) return noMsg(r.error, 'err');
  $('noToken').value = '';
  $('noLink').value = '';
  noMsg('Notion is connected! Turn on the Notion widget above if it isn\'t showing. 🎉', 'ok');
  render(r.settings);
}
$('noConnect').onclick = connectNotion;
$('noLink').onkeydown = (e) => { if (e.key === 'Enter') connectNotion(); };
$('noDisconnect').onclick = async () => { render(await api.notionDisconnect()); noMsg(''); };

// Updates
function renderUpdate() {
  const u = s.update || {};
  let text;
  if (u.installing) text = u.progress != null ? `Downloading the update… ${Math.round(u.progress * 100)}%` : 'Installing the update…';
  else if (u.checking) text = 'Checking for updates…';
  else if (u.available) text = `Version ${u.available} is available.` + (u.notes ? ' ' + u.notes.slice(0, 300) : '');
  else if (u.error) text = u.error;
  else if (u.lastChecked) text = `You have the newest version. (Checked ${new Date(u.lastChecked).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })})`;
  else text = 'The app checks for updates by itself every few hours.';
  $('updStatus').textContent = text;
  $('updInstall').classList.toggle('hidden', !u.available || u.installing);
  $('updCheck').disabled = !!(u.checking || u.installing);
}
$('updCheck').onclick = async () => { await api.checkUpdate(); render(await api.getSettings()); };
$('updInstall').onclick = async () => {
  const r = await api.installUpdate();
  if (r && r.error) $('updStatus').textContent = r.error;
};

// Widgets on/off
document.querySelectorAll('[data-widget]').forEach((el) => {
  el.onchange = () => update({ widgets: { [el.dataset.widget]: { enabled: el.checked } } });
});
$('locked').onchange = (e) => update({ locked: e.target.checked });
$('startWithWindows').onchange = (e) => update({ startWithWindows: e.target.checked });

// Weather
async function searchCity() {
  const q = $('cityInput').value.trim();
  if (!q) return;
  $('cityResults').innerHTML = '<span class="muted">Searching…</span>';
  try {
    const results = await api.searchCity(q);
    $('cityResults').innerHTML = results.length ? '' : '<span class="muted">No places found. Try another spelling.</span>';
    for (const r of results) {
      const b = document.createElement('button');
      b.textContent = `${r.name} — ${r.region}`;
      b.onclick = async () => {
        await update({ city: r });
        $('cityResults').innerHTML = '';
        $('cityInput').value = '';
      };
      $('cityResults').appendChild(b);
    }
  } catch {
    $('cityResults').innerHTML = '<span class="muted">Could not search. Check your internet.</span>';
  }
}
$('citySearch').onclick = searchCity;
$('cityInput').onkeydown = (e) => { if (e.key === 'Enter') searchCity(); };
document.querySelectorAll('[data-units]').forEach((b) => { b.onclick = () => update({ units: b.dataset.units }); });

// Calendar
function calMsg(text, kind = '') {
  $('calMsg').textContent = text;
  $('calMsg').className = 'msg ' + kind;
}
$('calHelp').onclick = (e) => { e.preventDefault(); api.openExternal('https://calendar.google.com/calendar/r/settings'); };
async function addCalendar() {
  const url = $('calUrl').value.trim();
  if (!url) return calMsg('Paste the secret iCal link first.', 'err');
  calMsg('Checking the link…');
  const r = await api.calendarAdd(url);
  if (r.error) return calMsg(r.error, 'err');
  $('calUrl').value = '';
  calMsg('Calendar added! 🎉', 'ok');
  render(r.settings);
}
$('calAdd').onclick = addCalendar;
$('calUrl').onkeydown = (e) => { if (e.key === 'Enter') addCalendar(); };

// Spotify
function msg(text, kind = '') {
  $('spMsg').textContent = text;
  $('spMsg').className = 'msg ' + kind;
}
$('spHelp').onclick = (e) => { e.preventDefault(); api.openExternal('https://developer.spotify.com/dashboard'); };
$('copyRedirect').onclick = () => {
  navigator.clipboard.writeText(s.spotifyRedirectUri);
  $('copyRedirect').textContent = 'Copied!';
  setTimeout(() => { $('copyRedirect').textContent = 'Copy'; }, 1500);
};
$('saveClient').onclick = async () => {
  await update({ spotifyClientId: $('clientId').value.trim() });
  msg('Saved. Now click Connect Spotify.', 'ok');
};
$('spConnect').onclick = async () => {
  const id = $('clientId').value.trim();
  if (!id) return msg('Paste your Client ID first.', 'err');
  if (id !== s.spotifyClientId) await update({ spotifyClientId: id });
  msg('Your browser opened. Log in to Spotify and click Agree…');
  const r = await api.spotifyConnect();
  if (r.error) msg(r.error, 'err');
  else msg('Spotify is connected! 🎉', 'ok');
  render(await api.getSettings());
};
$('spDisconnect').onclick = async () => { render(await api.spotifyDisconnect()); msg(''); };

// Photos
$('choosePhotos').onclick = async () => render(await api.choosePhotos());
$('clearPhotos').onclick = async () => render(await api.clearPhotos());
$('photoLarge').onchange = (e) => update({ widgets: { photo: { large: e.target.checked } } });
$('photoInterval').onchange = (e) => update({ photoInterval: Number(e.target.value) });

api.onSettings(render);
api.getSettings().then(render);

// No browser right-click menu (except in text boxes, for copy/paste).
window.addEventListener('contextmenu', (e) => {
  if (!e.target.closest('input, textarea, code')) e.preventDefault();
});
