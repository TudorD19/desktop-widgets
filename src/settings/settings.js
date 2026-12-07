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
