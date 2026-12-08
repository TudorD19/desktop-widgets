// A sticky note on your desktop. Text saves by itself a moment after you stop typing.
// It's stored encrypted (Windows protects it with your account), and only this widget can read it.
const $ = (id) => document.getElementById(id);
const MAX = 5000;
let timer = null;
let lastSaved = '';

function showCount() {
  const n = $('text').value.length;
  $('count').textContent = n > MAX * 0.8 ? `${n} / ${MAX}` : '';
}

async function save() {
  timer = null;
  const text = $('text').value;
  if (text === lastSaved) return;
  try {
    lastSaved = await window.widgets.saveNotes(text);
    $('saved').textContent = 'Saved';
    setTimeout(() => { if (!timer) $('saved').textContent = ''; }, 1500);
  } catch {
    $('saved').textContent = 'Not saved – try again';
  }
}

$('text').addEventListener('input', () => {
  showCount();
  $('saved').textContent = '';
  clearTimeout(timer);
  timer = setTimeout(save, 700);
});
// Save straight away when you click somewhere else.
$('text').addEventListener('blur', () => { if (timer) { clearTimeout(timer); save(); } });
window.addEventListener('beforeunload', () => { if (timer) save(); });

window.widgets.getNotes().then((t) => {
  lastSaved = t || '';
  $('text').value = lastSaved;
  showCount();
});
