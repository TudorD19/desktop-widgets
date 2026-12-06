// Shared setup for every widget page: right-click menu and the "locked" setting.
(function () {
  const kind = document.body.dataset.kind;
  window.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    window.widgets.showMenu(kind);
  });
  const applyLock = (s) => document.body.classList.toggle('locked', !!s.locked);
  window.widgets.getSettings().then(applyLock);
  window.widgets.onSettings(applyLock);
})();
