// A kitchen-style timer. Scroll on the circle to set it, press play, and it chimes when done.
// It keeps counting even if the app restarts (the end time is remembered in this widget).
const $ = (id) => document.getElementById(id);
const C = 2 * Math.PI * 44;
const KEY = 'timer-state';
const MAX_SEC = 24 * 3600 - 1;

// total: length in seconds; endAt: when it finishes (ms) while running; left: seconds left while paused.
let st = { total: 300, left: 300, endAt: null };
try { st = { ...st, ...JSON.parse(localStorage.getItem(KEY) || '{}') }; } catch { /* use the default */ }
const store = () => localStorage.setItem(KEY, JSON.stringify(st));
let ringing = null;

$('arc').style.strokeDasharray = C;

function leftNow() {
  return st.endAt ? Math.max(0, (st.endAt - Date.now()) / 1000) : st.left;
}

function fmt(sec) {
  sec = Math.ceil(sec);
  const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
  const pad = (n) => String(n).padStart(2, '0');
  return h ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}

function draw() {
  const left = leftNow();
  $('t').textContent = fmt(left);
  $('t').style.fontSize = left >= 3600 ? '19px' : '';
  $('arc').style.strokeDashoffset = C * (1 - (st.total ? left / st.total : 0));
  const running = !!st.endAt;
  $('go').textContent = running ? '❚❚' : '▶';
  $('go').title = running ? 'Pause' : 'Start';
  $('go').classList.toggle('pause', running);
  $('lbl').textContent = ringing ? 'Done!' : running ? 'Running' : left < st.total ? 'Paused' : 'Timer';
}

// A soft three-note chime, made on the spot (no sound files needed).
let audio = null;
function chime() {
  try {
    audio = audio || new AudioContext();
    const t0 = audio.currentTime;
    [880, 1108.7, 1318.5].forEach((f, i) => {
      const o = audio.createOscillator(), g = audio.createGain();
      o.type = 'sine';
      o.frequency.value = f;
      g.gain.setValueAtTime(0.0001, t0 + i * 0.18);
      g.gain.exponentialRampToValueAtTime(0.25, t0 + i * 0.18 + 0.02);
      g.gain.exponentialRampToValueAtTime(0.0001, t0 + i * 0.18 + 1.2);
      o.connect(g).connect(audio.destination);
      o.start(t0 + i * 0.18);
      o.stop(t0 + i * 0.18 + 1.3);
    });
  } catch { /* no sound available */ }
}

function stopRinging() {
  if (!ringing) return;
  clearInterval(ringing);
  ringing = null;
  $('w').classList.remove('ringing');
}

function finish() {
  st.endAt = null;
  st.left = st.total;
  store();
  $('w').classList.add('ringing');
  chime();
  let n = 0;
  ringing = setInterval(() => { if (++n >= 5) stopRinging(); else chime(); }, 2500);
  setTimeout(stopRinging, 15000);
}

function setTotal(sec) {
  sec = Math.max(60, Math.min(MAX_SEC, Math.round(sec / 60) * 60));
  st = { total: sec, left: sec, endAt: null };
  store();
  draw();
}

$('go').onclick = () => {
  stopRinging();
  // Make the sound engine during a click, so Windows lets it play later.
  try { audio = audio || new AudioContext(); } catch { /* ignore */ }
  if (st.endAt) {
    st.left = leftNow();
    st.endAt = null;
  } else {
    if (st.left <= 0) st.left = st.total;
    st.endAt = Date.now() + st.left * 1000;
  }
  store();
  draw();
};
$('reset').onclick = () => { stopRinging(); st.left = st.total; st.endAt = null; store(); draw(); };
$('plus').onclick = () => {
  stopRinging();
  if (st.endAt) {
    st.endAt = Math.min(st.endAt + 60000, Date.now() + MAX_SEC * 1000);
    st.total = Math.min(MAX_SEC, Math.max(st.total, Math.ceil(leftNow())));
    store();
    draw();
  } else {
    setTotal((st.left < st.total ? st.left : st.total) + 60);
  }
};
// Scroll up/down on the circle: 1 minute per step (5 with Shift held).
$('ring').addEventListener('wheel', (e) => {
  e.preventDefault();
  if (st.endAt) return;
  stopRinging();
  const step = (e.shiftKey ? 5 : 1) * 60;
  setTotal(st.total + (e.deltaY < 0 ? step : -step));
}, { passive: false });

setInterval(() => {
  if (st.endAt && leftNow() <= 0) finish();
  draw();
}, 250);
// If it finished while the app was closed, just reset quietly.
if (st.endAt && leftNow() <= 0) { st.endAt = null; st.left = st.total; store(); }
draw();
