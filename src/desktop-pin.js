// Keeps widget windows on the desktop layer (behind your normal apps), like macOS widgets.
//
// How it works: Windows draws the desktop wallpaper and icons in a window called "Progman".
// We make each widget an "owned" window of Progman. Owned windows always sit just above
// their owner, so the widgets stay right above the wallpaper, every normal app window
// covers them, and they stay put when you press Win+D ("show desktop").
//
// This uses the small "koffi" library to call two built-in Windows functions.
// If anything goes wrong, the widgets still work; they just behave like normal windows.

let api = null;

const GWLP_HWNDPARENT = -8;
const HWND_BOTTOM = 1;
const SWP_NOSIZE = 0x0001;
const SWP_NOMOVE = 0x0002;
const SWP_NOACTIVATE = 0x0010;

function init() {
  if (api !== null) return api;
  api = false;
  if (process.platform !== 'win32') return api;
  try {
    const koffi = require('koffi');
    const user32 = koffi.load('user32.dll');
    api = {
      FindWindowW: user32.func('intptr __stdcall FindWindowW(str16 cls, str16 name)'),
      SetWindowLongPtrW: user32.func('intptr __stdcall SetWindowLongPtrW(intptr hwnd, int index, intptr value)'),
      SetWindowPos: user32.func('bool __stdcall SetWindowPos(intptr hwnd, intptr after, int x, int y, int cx, int cy, uint flags)'),
    };
  } catch (e) {
    console.warn('Desktop pinning not available:', e.message);
    api = false;
  }
  return api;
}

function hwndOf(win) {
  const buf = win.getNativeWindowHandle();
  return buf.length >= 8 ? buf.readBigUInt64LE(0) : BigInt(buf.readUInt32LE(0));
}

function sendToBottom(win) {
  const a = init();
  if (!a || win.isDestroyed()) return;
  try {
    a.SetWindowPos(hwndOf(win), HWND_BOTTOM, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE);
  } catch (e) {
    console.warn('sendToBottom failed:', e.message);
  }
}

function pinToDesktop(win) {
  const a = init();
  if (!a) return false;
  try {
    const progman = a.FindWindowW('Progman', null);
    if (progman) a.SetWindowLongPtrW(hwndOf(win), GWLP_HWNDPARENT, progman);
    sendToBottom(win);
    // If a widget gets clicked, Windows brings it to the front. Push it back down.
    win.on('focus', () => setTimeout(() => sendToBottom(win), 50));
    return true;
  } catch (e) {
    console.warn('pinToDesktop failed:', e.message);
    return false;
  }
}

module.exports = { pinToDesktop, sendToBottom };
