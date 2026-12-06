// Reads your laptop's battery straight from Windows (through the built-in browser engine).
const $ = (id) => document.getElementById(id);
const C = 2 * Math.PI * 42;
const ring = $('level');
ring.style.strokeDasharray = C;
ring.style.strokeDashoffset = C;

function timeText(sec) {
  if (!isFinite(sec) || sec <= 0) return '';
  const h = Math.floor(sec / 3600);
  const m = Math.round((sec % 3600) / 60);
  return h ? `${h}h ${m}m` : `${m}m`;
}

function render(b) {
  const pct = Math.round(b.level * 100);
  $('pct').textContent = pct + '%';
  ring.style.strokeDashoffset = C * (1 - b.level);
  ring.style.stroke = b.charging ? '#34c759' : pct <= 10 ? '#ff3b30' : pct <= 20 ? '#ffcc00' : '#34c759';
  $('bolt').classList.toggle('hidden', !b.charging);
  if (b.charging) {
    $('sub').textContent = pct >= 100 ? 'Fully charged' : (timeText(b.chargingTime) ? timeText(b.chargingTime) + ' to full' : 'Charging');
  } else {
    $('sub').textContent = timeText(b.dischargingTime) ? timeText(b.dischargingTime) + ' left' : 'On battery';
  }
}

if (navigator.getBattery) {
  navigator.getBattery().then((b) => {
    const update = () => render(b);
    ['levelchange', 'chargingchange', 'chargingtimechange', 'dischargingtimechange'].forEach((ev) => b.addEventListener(ev, update));
    update();
    setInterval(update, 60 * 1000);
  });
} else {
  $('pct').textContent = 'N/A';
  $('sub').textContent = 'No battery found';
}
