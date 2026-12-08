const $ = (id) => document.getElementById(id);

// Open-Meteo weather codes -> [description, day icon, night icon, background style]
const CODES = {
  0: ['Clear', '☀️', '🌙', ''],
  1: ['Mostly Clear', '🌤️', '🌙', ''],
  2: ['Partly Cloudy', '⛅', '☁️', ''],
  3: ['Cloudy', '☁️', '☁️', 'cloudy'],
  45: ['Fog', '🌫️', '🌫️', 'cloudy'],
  48: ['Fog', '🌫️', '🌫️', 'cloudy'],
  51: ['Light Drizzle', '🌦️', '🌧️', 'rain'],
  53: ['Drizzle', '🌦️', '🌧️', 'rain'],
  55: ['Heavy Drizzle', '🌧️', '🌧️', 'rain'],
  56: ['Freezing Drizzle', '🌧️', '🌧️', 'rain'],
  57: ['Freezing Drizzle', '🌧️', '🌧️', 'rain'],
  61: ['Light Rain', '🌦️', '🌧️', 'rain'],
  63: ['Rain', '🌧️', '🌧️', 'rain'],
  65: ['Heavy Rain', '🌧️', '🌧️', 'rain'],
  66: ['Freezing Rain', '🌧️', '🌧️', 'rain'],
  67: ['Freezing Rain', '🌧️', '🌧️', 'rain'],
  71: ['Light Snow', '🌨️', '🌨️', 'snow'],
  73: ['Snow', '🌨️', '🌨️', 'snow'],
  75: ['Heavy Snow', '❄️', '❄️', 'snow'],
  77: ['Snow Grains', '🌨️', '🌨️', 'snow'],
  80: ['Showers', '🌦️', '🌧️', 'rain'],
  81: ['Showers', '🌧️', '🌧️', 'rain'],
  82: ['Heavy Showers', '🌧️', '🌧️', 'rain'],
  85: ['Snow Showers', '🌨️', '🌨️', 'snow'],
  86: ['Snow Showers', '🌨️', '🌨️', 'snow'],
  95: ['Thunderstorm', '⛈️', '⛈️', 'storm'],
  96: ['Thunderstorm', '⛈️', '⛈️', 'storm'],
  99: ['Thunderstorm', '⛈️', '⛈️', 'storm'],
};
const info = (code) => CODES[code] || ['—', '🌡️', '🌡️', ''];
const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

function showHint(text, button = 'Open Settings') {
  $('content').classList.add('hidden');
  $('hint').classList.remove('hidden');
  $('hintText').textContent = text;
  $('hintBtn').textContent = button || '';
  $('hintBtn').classList.toggle('hidden', !button);
}

function render(d) {
  if (d.needsCity) return showHint('Pick your city in Settings to see the weather.');
  $('hint').classList.add('hidden');
  $('content').classList.remove('hidden');

  const c = d.current;
  const [desc, dayIcon, nightIcon, style] = info(c.weather_code);
  const night = !c.is_day;
  $('w').className = 'widget ' + (style || '') + (night ? ' night' : '');
  $('city').textContent = d.city;
  $('temp').textContent = Math.round(c.temperature_2m) + '°';
  $('icon').textContent = night ? nightIcon : dayIcon;
  $('cond').textContent = desc;
  $('hilo').textContent = `H:${Math.round(d.daily.temperature_2m_max[0])}°  L:${Math.round(d.daily.temperature_2m_min[0])}°`;

  $('days').innerHTML = '';
  d.daily.time.forEach((t, i) => {
    const [y, m, day] = t.split('-').map(Number);
    const name = i === 0 ? 'Today' : DAYS[new Date(y, m - 1, day).getDay()];
    const el = document.createElement('div');
    el.className = 'day';
    el.innerHTML = `<span class="d"></span><span class="i"></span><span class="t"></span>`;
    el.querySelector('.d').textContent = name;
    el.querySelector('.i').textContent = info(d.daily.weather_code[i])[1];
    el.querySelector('.t').innerHTML =
      `${Math.round(d.daily.temperature_2m_max[i])}° <span class="lo">${Math.round(d.daily.temperature_2m_min[i])}°</span>`;
    $('days').appendChild(el);
  });
}

let lastGood = null;
async function refresh() {
  try {
    const d = await window.widgets.getWeather();
    lastGood = d;
    render(d);
  } catch (e) {
    // Keep showing the last weather if the internet drops for a moment.
    if (!lastGood) showHint('Waiting for internet…', null);
  }
}

$('hintBtn').onclick = () => window.widgets.openSettings();
// Only reload when the city or units change (settings also change for other reasons).
let weatherKey = null;
window.widgets.onSettings((s) => {
  const key = JSON.stringify([s.city, s.units]);
  if (weatherKey !== null && key !== weatherKey) refresh();
  weatherKey = key;
});
window.widgets.getSettings().then((s) => { weatherKey = JSON.stringify([s.city, s.units]); });
window.widgets.onRefresh(refresh);
window.addEventListener('online', refresh);
refresh();
setInterval(refresh, 15 * 60 * 1000); // every 15 minutes
