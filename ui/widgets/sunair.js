// Sunrise, sunset, UV index and air quality for your city (from Open-Meteo, free).
const $ = (id) => document.getElementById(id);
let data = null;
let h24 = false;
let cityKey = '';

const COLORS = { Good: '#30d158', Moderate: '#ffd60a', 'Unhealthy for some': '#ff9f0a', Unhealthy: '#ff453a', 'Very unhealthy': '#bf5af2', Hazardous: '#ff6482', Low: '#30d158', High: '#ff9f0a', 'Very high': '#ff453a', Extreme: '#bf5af2' };

function showHint(text, button) {
  $('content').classList.add('hidden');
  $('hint').classList.remove('hidden');
  $('hintText').textContent = text;
  $('hintBtn').textContent = button;
  $('hintBtn').onclick = button === 'Try again' ? load : () => window.widgets.openSettings();
}

// "2026-12-08T07:05" (the city's own time) -> minutes since midnight
const minutes = (iso) => {
  const m = /T(\d\d):(\d\d)/.exec(iso || '');
  return m ? Number(m[1]) * 60 + Number(m[2]) : null;
};
function clock(min) {
  if (min == null) return '–';
  const h = Math.floor(min / 60), m = String(min % 60).padStart(2, '0');
  return h24 ? `${String(h).padStart(2, '0')}:${m}` : `${h % 12 || 12}:${m} ${h < 12 ? 'AM' : 'PM'}`;
}

// Point on the arc (a quadratic curve) at fraction t.
function arcPoint(t) {
  const x = (1 - t) ** 2 * 10 + 2 * (1 - t) * t * 80 + t * t * 150;
  const y = (1 - t) ** 2 * 62 + 2 * (1 - t) * t * -18 + t * t * 62;
  return [x, y];
}

function draw() {
  if (!data) return;
  const rise = minutes(data.sunrise), set = minutes(data.sunset);
  // The time right now in that city.
  const off = Number(data.utcOffset) || 0;
  const cityNow = new Date(Date.now() + off * 1000);
  const now = cityNow.getUTCHours() * 60 + cityNow.getUTCMinutes();
  $('city').textContent = data.city;
  $('rise').textContent = clock(rise);
  $('set').textContent = clock(set);
  const isDay = rise != null && set != null && now >= rise && now < set;
  $('w').classList.toggle('night', !isDay);
  const len = 'M 10 62 Q 80 -18 150 62';
  const total = $('done').getTotalLength ? $('done').getTotalLength() : 170;
  let t = isDay ? (now - rise) / (set - rise) : now >= (set ?? 0) ? 1 : 0;
  t = Math.max(0, Math.min(1, t));
  $('done').setAttribute('d', len);
  $('done').style.strokeDasharray = total;
  $('done').style.strokeDashoffset = total * (1 - t);
  $('done').style.opacity = isDay ? 1 : 0.35;
  const [x, y] = arcPoint(t);
  $('ball').setAttribute('cx', x);
  $('ball').setAttribute('cy', y);
  $('ball').setAttribute('class', isDay ? 'ball' : 'moon');
  if (isDay) {
    const left = set - now;
    $('daylen').textContent = `${Math.floor(left / 60)}h ${left % 60}m of daylight left`;
  } else if (data.daylight) {
    const d = Math.round(data.daylight / 60);
    $('daylen').textContent = `${Math.floor(d / 60)}h ${d % 60}m of daylight today`;
  }
  const uv = data.uv ?? data.uvMax;
  $('uv').textContent = uv == null ? '–' : Math.round(uv);
  $('uvL').textContent = data.uvLabel || '';
  $('uvL').style.color = COLORS[data.uvLabel] || '';
  $('uvDot').style.left = Math.min(100, ((uv || 0) / 11) * 100) + '%';
  $('aqi').textContent = data.aqi == null ? '–' : data.aqi;
  $('aqiL').textContent = data.aqi == null ? 'Not available' : data.aqiLabel;
  $('aqiL').style.color = COLORS[data.aqiLabel] || '';
  $('aqiDot').style.left = Math.min(100, ((data.aqi || 0) / 300) * 100) + '%';
}

async function load() {
  try {
    const d = await window.widgets.getSunAir();
    if (d.needsCity) return showHint('Pick your city in Settings to see sunrise, sunset and air quality.', 'Open Settings');
    data = d;
    $('hint').classList.add('hidden');
    $('content').classList.remove('hidden');
    draw();
  } catch {
    if (!data) showHint('Could not load. Check your internet.', 'Try again');
  }
}

function apply(s) {
  h24 = !!s.clock24h;
  const key = s.city ? `${s.city.latitude},${s.city.longitude}` : '';
  if (key !== cityKey) { cityKey = key; load(); } else draw();
}
window.widgets.getSettings().then(apply);
window.widgets.onSettings(apply);
window.widgets.onRefresh(load);
setInterval(load, 30 * 60 * 1000); // every 30 minutes
setInterval(draw, 60 * 1000); // move the sun every minute
