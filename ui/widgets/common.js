// Shared setup for every widget page: dragging, the right-click menu and the "locked" setting.
(function () {
  let locked = false;

  window.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    window.widgets.showMenu();
  });

  // Drag the widget by holding the left mouse button anywhere that isn't a button or link.
  window.addEventListener('mousedown', (e) => {
    if (e.button !== 0 || locked) return;
    if (e.target.closest('button, a, input, select, textarea, .no-drag')) return;
    e.preventDefault();
    window.widgets.startDrag();
  });

  // Stop the browser's own shortcuts (reload, print, find, zoom) from doing odd things in a widget.
  window.addEventListener('keydown', (e) => {
    const k = e.key.toLowerCase();
    if (k === 'f5' || ((e.ctrlKey || e.metaKey) && ['r', 'p', 'f', 'g', '+', '-', '=', '0'].includes(k))) e.preventDefault();
  });
  window.addEventListener('wheel', (e) => { if (e.ctrlKey) e.preventDefault(); }, { passive: false });

  const applyLock = (s) => {
    locked = !!s.locked;
    document.body.classList.toggle('locked', locked);
  };
  window.widgets.getSettings().then(applyLock);
  window.widgets.onSettings(applyLock);
})();
