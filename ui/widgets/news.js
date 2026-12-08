// Shows the latest headlines from the news sources you picked in Settings.
// It shows as many as fit, then flips to the next ones every 20 seconds.
const $ = (id) => document.getElementById(id);
let items = [];
let errors = [];
let start = 0;   // index of the first headline on screen
let shown = 0;   // how many fit on screen
let loaded = false;

function ago(ms) {
  if (!ms) return '';
  const m = Math.round((Date.now() - ms) / 60000);
  if (m < 1) return 'just now';
  if (m < 60) return `${m}m ago`;
  const h = Math.round(m / 60);
  if (h < 24) return `${h}h ago`;
  const d = Math.round(h / 24);
  return `${d}d ago`;
}

function showHint(text, button) {
  $('hint').classList.remove('hidden');
  $('hintText').textContent = text;
  $('hintBtn').classList.toggle('hidden', !button);
}

function render() {
  const list = $('list');
  list.innerHTML = '';
  $('page').textContent = '';
  if (!items.length) {
    if (!loaded) return;
    const el = document.createElement('div');
    el.className = 'empty muted';
    el.textContent = errors.length ? errors[0] : 'No headlines right now.';
    list.appendChild(el);
    return;
  }
  if (start >= items.length) start = 0;
  shown = 0;
  for (let i = start; i < items.length; i++) {
    const it = items[i];
    const a = document.createElement('a');
    a.className = 'item';
    a.title = it.title;
    a.innerHTML = '<div class="meta"><span class="src"></span><span class="when"></span></div><div class="title"></div>';
    a.querySelector('.src').textContent = it.source;
    a.querySelector('.when').textContent = it.time ? ' · ' + ago(it.time) : '';
    a.querySelector('.title').textContent = it.title;
    a.onclick = (e) => { e.preventDefault(); window.widgets.openExternal(it.url); };
    list.appendChild(a);
    // Stop when the widget is full.
    if (list.scrollHeight > list.clientHeight + 1) {
      if (shown > 0) a.remove(); else shown = 1;
      break;
    }
    shown++;
  }
  if (items.length > shown) {
    const pages = Math.ceil(items.length / Math.max(shown, 1));
    const page = Math.floor(start / Math.max(shown, 1)) + 1;
    $('page').textContent = `${Math.min(page, pages)}/${pages}`;
  }
}

function next() {
  if (!shown || items.length <= shown) return;
  start += shown;
  if (start >= items.length) start = 0;
  render();
}

async function refresh() {
  try {
    const d = await window.widgets.getNews();
    loaded = true;
    if (d.needsSetup) {
      items = [];
      showHint('Pick your news sources in Settings.', true);
      render();
      return;
    }
    $('hint').classList.add('hidden');
    const firstUrl = items[start] && items[start].url;
    items = d.items || [];
    errors = d.errors || [];
    // Stay on the same headline if it's still there, otherwise start from the top.
    const i = items.findIndex((x) => x.url === firstUrl);
    start = i >= 0 ? i : 0;
    render();
  } catch {
    if (!items.length) showHint('Waiting for internet…', false);
  }
}

$('hintBtn').onclick = () => window.widgets.openSettings();
window.widgets.onRefresh(refresh);
// Re-fit the headlines when the widget changes size ("Large size").
window.addEventListener('resize', () => { start = 0; render(); });
let lastSources = null;
window.widgets.onSettings((s) => {
  const key = JSON.stringify([s.newsPresets, s.newsCustom]);
  if (lastSources !== null && key !== lastSources) refresh();
  lastSources = key;
});
window.widgets.getSettings().then((s) => { lastSources = JSON.stringify([s.newsPresets, s.newsCustom]); });
window.addEventListener('online', refresh);
refresh();
setInterval(refresh, 15 * 60 * 1000); // new headlines every 15 minutes
setInterval(next, 20 * 1000);         // flip to the next headlines every 20 seconds
setInterval(() => { if (items.length) render(); }, 60 * 1000); // keep "5m ago" current
