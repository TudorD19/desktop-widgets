// A simple to-do list. Saved encrypted on this computer; only this widget can read it.
const $ = (id) => document.getElementById(id);
const MAX = 30;
let todos = [];

function render() {
  const list = $('list');
  list.innerHTML = '';
  if (!todos.length) {
    const e = document.createElement('div');
    e.className = 'empty';
    e.textContent = 'Nothing to do. Nice! 🎉';
    list.appendChild(e);
  }
  todos.forEach((t, i) => {
    const row = document.createElement('div');
    row.className = 'item' + (t.done ? ' done' : '');
    const tick = document.createElement('button');
    tick.className = 'tick';
    tick.title = t.done ? 'Mark as not done' : 'Mark as done';
    tick.onclick = () => { todos[i].done = !todos[i].done; save(); };
    const text = document.createElement('span');
    text.className = 'text';
    text.textContent = t.text; // never treated as HTML
    text.title = t.text;
    const del = document.createElement('button');
    del.className = 'del';
    del.textContent = '×';
    del.title = 'Delete';
    del.onclick = () => { todos.splice(i, 1); save(); };
    row.append(tick, text, del);
    list.appendChild(row);
  });
  const left = todos.filter((t) => !t.done).length;
  $('left').textContent = todos.length ? `${left} left` : '';
  $('clear').classList.toggle('hidden', !todos.some((t) => t.done));
  const full = todos.length >= MAX;
  $('input').disabled = full;
  $('input').placeholder = full ? 'List is full – clear some first' : 'Add a to-do and press Enter';
}

async function save() {
  render();
  try {
    todos = await window.widgets.saveTodos(todos);
  } catch {
    // keep what's on screen; the next change tries again
  }
  render();
}

$('input').addEventListener('keydown', (e) => {
  if (e.key !== 'Enter') return;
  const text = $('input').value.trim();
  if (!text || todos.length >= MAX) return;
  todos.push({ text, done: false });
  $('input').value = '';
  save();
  $('list').scrollTop = $('list').scrollHeight;
});
$('clear').onclick = () => { todos = todos.filter((t) => !t.done); save(); };

window.widgets.getTodos().then((t) => { todos = t || []; render(); });
