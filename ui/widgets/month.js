// This month at a glance, with today circled. Updates itself at midnight.
const $ = (id) => document.getElementById(id);

// Sunday or Monday first, the way Windows' language settings do it.
function firstDay() {
  try {
    const l = new Intl.Locale(navigator.language);
    const info = l.getWeekInfo ? l.getWeekInfo() : l.weekInfo;
    if (info && info.firstDay) return info.firstDay % 7; // 7 = Sunday -> 0
  } catch { /* fall back */ }
  return 0;
}

function render() {
  const now = new Date();
  const y = now.getFullYear(), m = now.getMonth();
  $('mon').textContent = now.toLocaleDateString(undefined, { month: 'long' });
  const start = firstDay();
  const grid = $('grid');
  grid.innerHTML = '';
  // Day-of-week letters, starting at the right day.
  for (let i = 0; i < 7; i++) {
    const d = new Date(2023, 0, 1 + ((start + i) % 7)); // 1 Jan 2023 was a Sunday
    const el = document.createElement('div');
    el.className = 'dow';
    el.textContent = d.toLocaleDateString(undefined, { weekday: 'narrow' });
    grid.appendChild(el);
  }
  const first = new Date(y, m, 1);
  const lead = (first.getDay() - start + 7) % 7;
  const daysIn = new Date(y, m + 1, 0).getDate();
  const cells = Math.ceil((lead + daysIn) / 7) * 7;
  for (let i = 0; i < cells; i++) {
    const date = new Date(y, m, 1 - lead + i);
    const el = document.createElement('div');
    const inMonth = date.getMonth() === m;
    const dow = date.getDay();
    el.className = 'd' + (inMonth ? '' : ' other') + (dow === 0 || dow === 6 ? ' weekend' : '') + (inMonth && date.getDate() === now.getDate() ? ' today' : '');
    const span = document.createElement('span');
    span.textContent = inMonth ? date.getDate() : '';
    el.appendChild(span);
    grid.appendChild(el);
  }
  // Six-week months need the rows a bit tighter.
  grid.classList.toggle('six', cells > 35);
}

let shown = '';
setInterval(() => {
  const key = new Date().toDateString();
  if (key !== shown) { shown = key; render(); }
}, 30000);
shown = new Date().toDateString();
render();
