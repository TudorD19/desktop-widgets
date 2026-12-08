// Your open Notion tasks. Tick one off and it's marked done in Notion too.
const $ = (id) => document.getElementById(id);
let data = null;
let connected = null;
const busy = new Set();

function showHint(text, button) {
  $('content').classList.add('hidden');
  $('hint').classList.remove('hidden');
  $('hintText').textContent = text;
  $('hintBtn').textContent = button;
  $('hintBtn').onclick = button === 'Try again' ? load : () => window.widgets.openSettings();
}

// "2026-12-09" or "2026-12-09T15:00:00.000-05:00" -> "Today", "Tomorrow", "Dec 9"
function dueText(due) {
  const day = new Date(due.length <= 10 ? due + 'T00:00:00' : due);
  if (isNaN(day)) return ['', ''];
  const start = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
  const diff = Math.round((start(day) - start(new Date())) / 86400000);
  if (diff < 0) return [diff === -1 ? 'Yesterday' : day.toLocaleDateString(undefined, { month: 'short', day: 'numeric' }), 'late'];
  if (diff === 0) return ['Today', 'today'];
  if (diff === 1) return ['Tomorrow', ''];
  if (diff < 7) return [day.toLocaleDateString(undefined, { weekday: 'short' }), ''];
  return [day.toLocaleDateString(undefined, { month: 'short', day: 'numeric' }), ''];
}

function render() {
  $('hint').classList.add('hidden');
  $('content').classList.remove('hidden');
  $('title').textContent = data.title;
  const list = $('list');
  list.innerHTML = '';
  if (!data.items.length) {
    const e = document.createElement('div');
    e.className = 'empty';
    e.textContent = 'All done. Nothing open in this list 🎉';
    list.appendChild(e);
  }
  for (const it of data.items) {
    const row = document.createElement('div');
    row.className = 'item' + (it.done ? ' done' : '');
    const tick = document.createElement('button');
    tick.className = 'tick';
    tick.title = data.canComplete ? (it.done ? 'Mark as not done' : 'Mark as done') : 'This list has no Done column';
    tick.disabled = !data.canComplete;
    tick.onclick = () => toggle(it, row);
    const text = document.createElement('button');
    text.className = 'text';
    text.textContent = it.title; // shown as text, never as HTML
    text.title = it.url ? 'Open in Notion' : it.title;
    if (it.url) text.onclick = () => window.widgets.openExternal(it.url);
    row.append(tick, text);
    if (it.due) {
      const [label, cls] = dueText(it.due);
      const d = document.createElement('span');
      d.className = 'due ' + cls;
      d.textContent = label;
      row.appendChild(d);
    }
    list.appendChild(row);
  }
  const open = data.items.filter((i) => !i.done).length;
  $('left').textContent = open ? `${open} open` : '';
  $('foot').textContent = '';
}

async function toggle(it, row) {
  if (busy.has(it.id)) return;
  busy.add(it.id);
  it.done = !it.done;
  row.classList.toggle('done', it.done);
  try {
    await window.widgets.notionSetDone(it.id, it.done);
    // Let you see the tick, then tidy finished items away (click again within 3 s to undo).
    if (it.done) {
      setTimeout(() => {
        if (!it.done) return;
        row.classList.add('gone');
        setTimeout(() => { data.items = data.items.filter((x) => x !== it); render(); }, 400);
      }, 3000);
    }
  } catch {
    it.done = !it.done;
    row.classList.toggle('done', it.done);
    $('foot').textContent = "Couldn't update Notion. Check your internet.";
  } finally {
    busy.delete(it.id);
  }
}

async function load() {
  try {
    const d = await window.widgets.getNotion();
    if (d.needsSetup) return showHint('Show your Notion tasks here. Connect a Notion list in Settings.', 'Open Settings');
    data = d;
    $('open').onclick = () => window.widgets.openExternal(d.link);
    render();
  } catch (e) {
    if (!data) showHint(String(e || 'Could not reach Notion. Check your internet.'), 'Try again');
    else $('foot').textContent = "Couldn't refresh. Showing the last list.";
  }
}

function apply(s) {
  if (s.notionConnected !== connected) { connected = s.notionConnected; data = null; load(); }
}
window.widgets.getSettings().then(apply);
window.widgets.onSettings(apply);
window.widgets.onRefresh(load);
setInterval(() => { if (!busy.size) load(); }, 5 * 60 * 1000); // every 5 minutes
