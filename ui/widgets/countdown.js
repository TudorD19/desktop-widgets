// Days left until the dates you pick in Settings (up to 3). The nearest one is shown big.
const $ = (id) => document.getElementById(id);
let list = [];

const DAY = 86400000;
const midnight = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate());

// Days from today to an event. Yearly events roll over to next year once they pass.
function daysLeft(c, today) {
  const [y, m, d] = c.date.split('-').map(Number);
  let when = new Date(y, m - 1, d);
  if (c.yearly) {
    when = new Date(today.getFullYear(), m - 1, d);
    if (when < today) when = new Date(today.getFullYear() + 1, m - 1, d);
  }
  return Math.round((midnight(when) - today) / DAY);
}

function render() {
  const today = midnight(new Date());
  const items = list
    .map((c) => ({ ...c, days: daysLeft(c, today) }))
    .filter((c) => c.days >= 0)
    .sort((a, b) => a.days - b.days);
  $('hint').classList.toggle('hidden', items.length > 0);
  $('content').classList.toggle('hidden', items.length === 0);
  if (!items.length) {
    $('hint').querySelector('div').textContent = list.length
      ? 'Your dates have passed. Add a new one in Settings.'
      : 'Count down to a birthday, trip or exam.';
    return;
  }
  const [first, ...rest] = items;
  $('what').textContent = first.name;
  if (first.days === 0) {
    $('num').textContent = 'Today!';
    $('num').style.fontSize = '32px';
    $('unit').textContent = '🎉';
  } else {
    $('num').textContent = first.days;
    $('num').style.fontSize = first.days >= 1000 ? '36px' : '';
    $('unit').textContent = first.days === 1 ? 'day to go' : 'days to go';
  }
  $('others').innerHTML = '';
  for (const c of rest) {
    const row = document.createElement('div');
    row.className = 'o';
    const n = document.createElement('span');
    n.className = 'n ellipsis';
    n.textContent = c.name;
    const v = document.createElement('span');
    v.className = 'v';
    v.textContent = c.days === 0 ? 'Today' : c.days + 'd';
    row.append(n, v);
    $('others').appendChild(row);
  }
}

const apply = (s) => { list = s.countdowns || []; render(); };
window.widgets.getSettings().then(apply);
window.widgets.onSettings(apply);
$('open').onclick = () => window.widgets.openSettings();
setInterval(render, 60000);
