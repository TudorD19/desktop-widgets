// Shows your laptop's battery. The numbers come straight from Windows (see src-tauri/src/system.rs).
const $ = (id) => document.getElementById(id);
const C = 2 * Math.PI * 42;
const ring = $('level');
ring.style.strokeDasharray = C;
ring.style.strokeDashoffset = C;

function timeText(sec) {
  if (!Number.isFinite(sec) || sec <= 0) return '';
  const h = Math.floor(sec / 3600);
  const m = Math.round((sec % 3600) / 60);
  return h ? `${h}h ${m}m` : `${m}m`;
}

function render(b) {
  if (!b || !b.hasBattery) {
    $('pct').textContent = 'N/A';
    $('sub').textContent = 'No battery found';
    ring.style.strokeDashoffset = C;
    $('bolt').classList.add('hidden');
    return;
  }
  const pct = Math.round(b.level * 100);
  $('pct').textContent = pct + '%';
  ring.style.strokeDashoffset = C * (1 - b.level);
  const plugged = b.charging || b.pluggedIn;
  ring.style.stroke = plugged ? '#34c759' : pct <= 10 ? '#ff3b30' : pct <= 20 ? '#ffcc00' : '#34c759';
  $('bolt').classList.toggle('hidden', !plugged);
  if (b.charging) {
    $('sub').textContent = 'Charging';
  } else if (b.pluggedIn) {
    $('sub').textContent = pct >= 99 ? 'Fully charged' : 'Plugged in';
  } else {
    const left = timeText(b.dischargingTime);
    $('sub').textContent = left ? left + ' left' : 'On battery';
  }
}

async function refresh() {
  try {
    render(await window.widgets.getBattery());
  } catch {
    render(null);
  }
}

refresh();
setInterval(refresh, 30 * 1000); // every 30 seconds
// Update right away when the laptop wakes up or the widget comes back into view.
document.addEventListener('visibilitychange', () => { if (!document.hidden) refresh(); });
