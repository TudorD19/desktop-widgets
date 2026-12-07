// Shows how busy your computer is: processor (CPU), memory, main disk and internet speed.
// The numbers come from Windows through the Rust side (src-tauri/src/system.rs).
const $ = (id) => document.getElementById(id);
const C = 2 * Math.PI * 40;
for (const id of ['cpuRing', 'memRing', 'diskRing']) {
  $(id).style.strokeDasharray = C;
  $(id).style.strokeDashoffset = C;
}

const GB = 1024 ** 3;
const gb = (b) => (b / GB >= 100 ? Math.round(b / GB) : (b / GB).toFixed(1)) + ' GB';

function speed(bytesPerSec) {
  const bits = (bytesPerSec || 0) * 8;
  if (bits >= 1e9) return (bits / 1e9).toFixed(1) + ' Gb/s';
  if (bits >= 1e6) return (bits / 1e6).toFixed(1) + ' Mb/s';
  if (bits >= 1e3) return Math.round(bits / 1e3) + ' Kb/s';
  return Math.round(bits) + ' b/s';
}

function uptimeText(sec) {
  const d = Math.floor(sec / 86400);
  const h = Math.floor((sec % 86400) / 3600);
  const m = Math.floor((sec % 3600) / 60);
  return 'Up ' + (d ? `${d}d ${h}h` : h ? `${h}h ${m}m` : `${m}m`);
}

function setRing(ringId, textId, fraction, warnAt) {
  const f = Math.max(0, Math.min(1, fraction || 0));
  $(ringId).style.strokeDashoffset = C * (1 - f);
  $(textId).textContent = Math.round(f * 100) + '%';
  $(textId).style.color = f >= warnAt ? '#ff9f0a' : '';
}

function render(s) {
  setRing('cpuRing', 'cpu', s.cpu / 100, 0.9);
  setRing('memRing', 'mem', s.memTotal ? s.memUsed / s.memTotal : 0, 0.9);
  setRing('diskRing', 'disk', s.diskTotal ? s.diskUsed / s.diskTotal : 0, 0.9);
  $('memSub').textContent = s.memTotal ? `${gb(s.memUsed)} of ${gb(s.memTotal)}` : '\u00a0';
  $('diskSub').textContent = s.diskTotal ? gb(s.diskTotal - s.diskUsed) + ' free' : '\u00a0';
  $('down').textContent = speed(s.netDown);
  $('up').textContent = speed(s.netUp);
  $('uptime').textContent = s.uptime ? uptimeText(s.uptime) : '';
}

async function refresh() {
  try {
    render(await window.widgets.getSystemStats());
  } catch {
    // try again next time
  }
}

refresh();
setInterval(refresh, 2000); // every 2 seconds
