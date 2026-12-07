// A clock face for your own time, plus up to three other cities (chosen in Settings).
const $ = (id) => document.getElementById(id);
const SVG = 'http://www.w3.org/2000/svg';
let cities = [];
let h24 = false;

// Draw the hour marks and numbers once.
(function drawDial() {
  const g = $('ticks');
  for (let i = 0; i < 60; i++) {
    const major = i % 5 === 0;
    const a = (i / 60) * 2 * Math.PI;
    const r1 = major ? 41 : 44;
    const line = document.createElementNS(SVG, 'line');
    line.setAttribute('class', 'tick');
    line.setAttribute('x1', 50 + r1 * Math.sin(a));
    line.setAttribute('y1', 50 - r1 * Math.cos(a));
    line.setAttribute('x2', 50 + 46 * Math.sin(a));
    line.setAttribute('y2', 50 - 46 * Math.cos(a));
    line.setAttribute('stroke-width', major ? 1.6 : 0.6);
    if (!major) line.setAttribute('opacity', 0.45);
    g.appendChild(line);
  }
  for (let n = 1; n <= 12; n++) {
    const a = (n / 12) * 2 * Math.PI;
    const t = document.createElementNS(SVG, 'text');
    t.setAttribute('class', 'num');
    t.setAttribute('x', 50 + 33 * Math.sin(a));
    t.setAttribute('y', 50 - 33 * Math.cos(a));
    t.textContent = n;
    g.appendChild(t);
  }
})();

function rotate(id, deg) {
  $(id).setAttribute('transform', `rotate(${deg} 50 50)`);
}

const fmtCache = new Map();
function formatter(tz, opts) {
  const key = tz + JSON.stringify(opts) + h24;
  if (!fmtCache.has(key)) {
    try {
      fmtCache.set(key, new Intl.DateTimeFormat(undefined, { ...opts, hourCycle: h24 ? 'h23' : 'h12', timeZone: tz || undefined }));
    } catch {
      fmtCache.set(key, new Intl.DateTimeFormat(undefined, { ...opts, hourCycle: h24 ? 'h23' : 'h12' }));
    }
  }
  return fmtCache.get(key);
}

// Minutes between a time zone's clock and UTC at this moment (e.g. +60 for Paris in winter).
const offsetFmts = new Map();
function offsetMinutes(tz, date) {
  if (!offsetFmts.has(tz)) {
    offsetFmts.set(tz, new Intl.DateTimeFormat('en-US', {
      timeZone: tz, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric',
    }));
  }
  const parts = {};
  for (const p of offsetFmts.get(tz).formatToParts(date)) parts[p.type] = p.value;
  const asUtc = Date.UTC(Number(parts.year), Number(parts.month) - 1, Number(parts.day), Number(parts.hour) % 24, Number(parts.minute));
  return Math.round((asUtc - Math.floor(date.getTime() / 60000) * 60000) / 60000);
}

function dayWord(diffDays) {
  if (diffDays === 0) return 'Today';
  if (diffDays === 1) return 'Tomorrow';
  if (diffDays === -1) return 'Yesterday';
  return '';
}

function hoursText(mins) {
  if (mins === 0) return 'same time';
  const sign = mins > 0 ? '+' : '−';
  const a = Math.abs(mins);
  const h = Math.floor(a / 60);
  const m = a % 60;
  return `${sign}${h}${m ? ':' + String(m).padStart(2, '0') : ''}h`;
}

function buildSide() {
  const side = $('side');
  side.innerHTML = '';
  if (!cities.length) {
    side.innerHTML = '<div class="big" id="t0"></div><div class="date" id="d0"></div><div class="hintline muted">Add other cities in Settings → World Clock</div>';
    return;
  }
  cities.forEach((c, i) => {
    const row = document.createElement('div');
    row.className = 'city';
    row.innerHTML = `<div class="who"><div class="name ellipsis"></div><div class="diff muted ellipsis" id="diff${i}"></div></div><div class="time" id="time${i}"></div>`;
    row.querySelector('.name').textContent = c.name;
    side.appendChild(row);
  });
}

function tick() {
  const now = new Date();
  const s = now.getSeconds() + now.getMilliseconds() / 1000;
  const m = now.getMinutes() + s / 60;
  const h = (now.getHours() % 12) + m / 60;
  rotate('second', Math.floor(s) * 6);
  rotate('minute', m * 6);
  rotate('hour', h * 30);

  if (!cities.length) {
    $('t0').textContent = formatter('', { hour: 'numeric', minute: '2-digit' }).format(now);
    $('d0').textContent = now.toLocaleDateString(undefined, { weekday: 'long', month: 'long', day: 'numeric' });
    return;
  }
  const localOffset = -now.getTimezoneOffset();
  const localDay = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  cities.forEach((c, i) => {
    const off = offsetMinutes(c.timezone, now);
    const there = new Date(now.getTime() + (off - localOffset) * 60000);
    const thereDay = Date.UTC(there.getFullYear(), there.getMonth(), there.getDate());
    const word = dayWord(Math.round((thereDay - localDay) / 86400000));
    $(`time${i}`).textContent = formatter(c.timezone, { hour: 'numeric', minute: '2-digit' }).format(now);
    $(`diff${i}`).textContent = [word, hoursText(off - localOffset)].filter(Boolean).join(', ');
  });
}

let applied = null;
function apply(s) {
  const next = JSON.stringify([s.clockCities || [], !!s.clock24h]);
  if (next === applied) return;
  applied = next;
  cities = s.clockCities || [];
  h24 = !!s.clock24h;
  fmtCache.clear();
  buildSide();
  tick();
}

buildSide();
window.widgets.getSettings().then(apply);
window.widgets.onSettings(apply);
// Tick exactly on each new second.
(function loop() {
  tick();
  setTimeout(loop, 1000 - (Date.now() % 1000) + 5);
})();
