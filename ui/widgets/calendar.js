// Shows today's date and your next few events, like the macOS calendar widget.
const $ = (id) => document.getElementById(id);
let data = null;

const startOfDay = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
const timeFmt = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });

function dayLabel(ms) {
  const diff = Math.round((startOfDay(new Date(ms)) - startOfDay(new Date())) / 86400000);
  if (diff <= 0) return 'Today';
  if (diff === 1) return 'Tomorrow';
  return new Date(ms).toLocaleDateString(undefined, { weekday: 'long' });
}

function renderDate() {
  const d = new Date();
  $('dow').textContent = d.toLocaleDateString(undefined, { weekday: 'long' });
  $('num').textContent = d.getDate();
  $('month').textContent = d.toLocaleDateString(undefined, { month: 'long' });
}

function render() {
  renderDate();
  if (!data) return;
  $('hint').classList.toggle('hidden', !data.needsSetup);
  if (data.needsSetup) return;

  const now = Date.now();
  const todayEnd = startOfDay(new Date()) + 86400000;
  const events = data.events.filter((e) => (e.allDay ? e.end > startOfDay(new Date()) : e.end > now));
  const today = events.filter((e) => e.start < todayEnd);
  $('count').textContent = today.length ? `${today.length} event${today.length > 1 ? 's' : ''} today` : 'No events today';

  const list = $('list');
  list.innerHTML = '';
  if (!events.length) {
    const el = document.createElement('div');
    el.className = 'empty muted';
    el.textContent = data.errors && data.errors.length ? data.errors[0] : 'Nothing coming up this week. 🎉';
    list.appendChild(el);
    return;
  }

  // Fill the space: show as many upcoming events as fit (about 3–4), grouped by day.
  let lastLabel = null;
  for (const e of events) {
    const label = e.start < startOfDay(new Date()) ? 'Today' : dayLabel(e.start);
    let g = null;
    if (label !== lastLabel && !(label === 'Today' && lastLabel === null)) {
      g = document.createElement('div');
      g.className = 'group';
      g.textContent = label;
      list.appendChild(g);
    }
    lastLabel = label;
    const el = document.createElement('div');
    el.className = 'ev' + (!e.allDay && e.start <= now && e.end > now ? ' now' : '');
    el.innerHTML = '<span class="bar"></span><div class="ev-body"><div class="ev-title ellipsis"></div><div class="ev-time muted ellipsis"></div></div>';
    el.querySelector('.bar').style.background = e.color;
    el.querySelector('.ev-title').textContent = e.title;
    el.querySelector('.ev-time').textContent = e.allDay
      ? 'All day'
      : (e.start <= now ? 'Now · until ' + timeFmt.format(e.end) : `${timeFmt.format(e.start)} – ${timeFmt.format(e.end)}`);
    list.appendChild(el);
    // Stop when the widget is full.
    if (list.scrollHeight > list.clientHeight + 1) {
      el.remove();
      if (g) g.remove();
      break;
    }
  }
}

async function refresh() {
  try {
    data = await window.widgets.getCalendar();
  } catch {
    // keep the last events if something goes wrong
  }
  render();
}

$('hintBtn').onclick = () => window.widgets.openSettings();
// Only reload when a calendar is added or removed (settings also change for other reasons).
let calKey = null;
window.widgets.onSettings((s) => {
  const key = JSON.stringify(s.calendars);
  if (calKey !== null && key !== calKey) refresh();
  calKey = key;
});
window.widgets.getSettings().then((s) => { calKey = JSON.stringify(s.calendars); });
window.widgets.onRefresh(refresh);
window.addEventListener('online', refresh);
refresh();
setInterval(refresh, 5 * 60 * 1000); // check the calendar every 5 minutes
setInterval(render, 30 * 1000);      // keep "Now" and the date up to date
