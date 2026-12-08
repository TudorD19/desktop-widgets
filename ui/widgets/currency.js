// Converts an amount into up to 3 other currencies. Rates come from the European Central Bank
// (through the free Frankfurter service) and update once each working day.
const $ = (id) => document.getElementById(id);
let data = null;
let names = {};
let key = '';
const AMOUNT_KEY = 'currency-amount';

function showHint(text, button) {
  $('content').classList.add('hidden');
  $('hint').classList.remove('hidden');
  $('hintText').textContent = text;
  $('hintBtn').textContent = button;
  $('hintBtn').onclick = button === 'Try again' ? load : () => window.widgets.openSettings();
}

function amount() {
  const n = parseFloat(($('amount').value || '').replace(/,/g, ''));
  return Number.isFinite(n) && n >= 0 ? n : 0;
}

function money(v, code) {
  try {
    return new Intl.NumberFormat(undefined, { style: 'currency', currency: code, maximumFractionDigits: v >= 1000 ? 0 : 2 }).format(v);
  } catch {
    return v.toFixed(2) + ' ' + code;
  }
}

function draw() {
  if (!data) return;
  $('base').textContent = data.base;
  $('rows').innerHTML = '';
  for (const code of data.targets || []) {
    const rate = data.rates[code];
    const row = document.createElement('div');
    row.className = 'r';
    const c = document.createElement('span');
    c.className = 'c';
    c.textContent = code;
    const n = document.createElement('span');
    n.className = 'n ellipsis';
    n.textContent = names[code] || '';
    const v = document.createElement('span');
    v.className = 'v';
    v.textContent = rate ? money(amount() * rate, code) : '–';
    row.append(c, n, v);
    $('rows').appendChild(row);
  }
  if (data.date) {
    const d = new Date(data.date + 'T12:00:00');
    $('foot').textContent = `European Central Bank rate · ${d.toLocaleDateString(undefined, { month: 'short', day: 'numeric' })}`;
  }
}

async function load() {
  try {
    const d = await window.widgets.getRates();
    if (d.needsSetup) return showHint('Pick the currencies you want in Settings.', 'Open Settings');
    data = d;
    $('hint').classList.add('hidden');
    $('content').classList.remove('hidden');
    draw();
  } catch {
    if (!data) showHint('Could not load exchange rates. Check your internet.', 'Try again');
  }
}

$('amount').value = localStorage.getItem(AMOUNT_KEY) || '1';
$('amount').addEventListener('input', () => {
  // Only digits, one dot and commas.
  const clean = $('amount').value.replace(/[^\d.,]/g, '').replace(/(\..*)\./g, '$1');
  if (clean !== $('amount').value) $('amount').value = clean;
  localStorage.setItem(AMOUNT_KEY, clean);
  draw();
});
$('amount').addEventListener('focus', () => $('amount').select());

function apply(s) {
  names = Object.fromEntries((s.currencies || []).map((c) => [c.code, c.name]));
  const k = s.currencyBase + ':' + (s.currencyTargets || []).join(',');
  if (k !== key) { key = k; load(); }
}
window.widgets.getSettings().then(apply);
window.widgets.onSettings(apply);
window.widgets.onRefresh(load);
setInterval(load, 60 * 60 * 1000); // every hour
