const $ = (id) => document.getElementById(id);
const PLAY = '<path d="M8 5v14l11-7z"/>';
const PAUSE = '<path d="M6 5h4v14H6zM14 5h4v14h-4z"/>';

let state = null;

function fmt(ms) {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

function showHint(text, button = 'Open Settings') {
  $('player').classList.add('hidden');
  $('hint').classList.remove('hidden');
  $('hintText').textContent = text;
  $('hintBtn').textContent = button;
  $('hintBtn').classList.toggle('hidden', !button);
  $('bg').style.backgroundImage = '';
}

function render(s) {
  state = s;
  if (!s || !s.connected) return showHint("Connect your Spotify account to see what's playing.");
  if (s.error) return showHint(s.error, null);
  if (s.idle) return showHint('Nothing playing right now.\nStart a song in Spotify.', null);

  $('hint').classList.add('hidden');
  $('player').classList.remove('hidden');
  $('title').textContent = s.title;
  $('artist').textContent = s.artist;
  $('status').textContent = s.isPlaying ? (s.device ? `Playing on ${s.device}` : 'Now Playing') : 'Paused';
  $('ppIcon').innerHTML = s.isPlaying ? PAUSE : PLAY;
  const art = s.art ? `url("${s.art}")` : '';
  if ($('art').style.backgroundImage !== art) {
    $('art').style.backgroundImage = art;
    $('art').querySelector('svg').style.display = s.art ? 'none' : '';
    $('bg').style.backgroundImage = art;
  }
  tick();
}

// Move the progress bar smoothly between updates.
function tick() {
  if (!state || !state.durationMs) return;
  let pos = state.progressMs + (state.isPlaying ? Date.now() - state.fetchedAt : 0);
  pos = Math.min(pos, state.durationMs);
  $('progress').style.width = (pos / state.durationMs) * 100 + '%';
  $('elapsed').textContent = fmt(pos);
  $('duration').textContent = fmt(state.durationMs);
}
setInterval(tick, 500);

let toastTimer;
function toast(msg) {
  $('toast').textContent = msg;
  $('toast').classList.add('show');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $('toast').classList.remove('show'), 3000);
}

async function control(action) {
  // Update the button right away so it feels instant.
  if (state && (action === 'play' || action === 'pause')) {
    state.isPlaying = action === 'play';
    state.progressMs += Date.now() - state.fetchedAt;
    state.fetchedAt = Date.now();
    render(state);
  }
  const r = await window.widgets.spotifyControl(action);
  if (r && r.error) toast(r.error);
}

$('prev').onclick = () => control('previous');
$('next').onclick = () => control('next');
$('playpause').onclick = () => control(state && state.isPlaying ? 'pause' : 'play');
$('hintBtn').onclick = () => window.widgets.openSettings();

window.widgets.onSpotify(render);
window.widgets.spotifyState().then((s) => s && render(s));
