// Reads your Google Calendar (or any calendar) through its private iCal address.
// No Google account sign-in or developer setup is needed: you paste the "Secret address
// in iCal format" from Google Calendar's settings, and the app reads it every few minutes.
const { net } = require('electron');
const IcalExpander = require('ical-expander');
const store = require('./store');

const COLORS = ['#ff453a', '#0a84ff', '#30d158', '#ff9f0a', '#bf5af2', '#64d2ff', '#ffd60a', '#ff375f'];
const cache = new Map(); // url -> { text, name }

function list() {
  return store.decrypt(store.get().calendars) || [];
}

function saveList(items) {
  store.set({ calendars: items.length ? store.encrypt(items) : null });
}

function normalizeUrl(raw) {
  let url = String(raw || '').trim();
  if (url.startsWith('webcal://')) url = 'https://' + url.slice('webcal://'.length);
  let u;
  try { u = new URL(url); } catch { throw new Error("That doesn't look like a link. Copy the whole address."); }
  if (u.protocol !== 'https:') throw new Error('The link should start with https://');
  return u.href;
}

async function download(url) {
  const r = await net.fetch(url, { headers: { Accept: 'text/calendar' } });
  if (r.status === 404 || r.status === 403) throw new Error('Google says this link is not valid anymore. Copy the secret address again.');
  if (!r.ok) throw new Error('Calendar error ' + r.status);
  const text = await r.text();
  if (!text.includes('BEGIN:VCALENDAR')) throw new Error("That link isn't a calendar. Use the \"Secret address in iCal format\".");
  const m = text.match(/^X-WR-CALNAME:(.*)$/m);
  const entry = { text, name: m ? m[1].trim() : 'Calendar', fetchedAt: Date.now() };
  cache.set(url, entry);
  return entry;
}

async function add(raw) {
  const url = normalizeUrl(raw);
  const items = list();
  if (items.some((c) => c.url === url)) throw new Error('That calendar is already added.');
  const { name } = await download(url);
  items.push({ url, name, color: COLORS[items.length % COLORS.length] });
  saveList(items);
  return publicList();
}

function remove(index) {
  const items = list();
  items.splice(index, 1);
  saveList(items);
  return publicList();
}

// What the settings page sees: names and colors only, never the secret links.
function publicList() {
  return list().map((c) => ({ name: c.name, color: c.color }));
}

function toEvent(item, ev, cal) {
  const allDay = ev.startDate.isDate;
  return {
    title: (item.summary || '(No title)').trim(),
    location: item.location || '',
    start: ev.startDate.toJSDate().getTime(),
    end: ev.endDate.toJSDate().getTime(),
    allDay,
    color: cal.color,
    calendar: cal.name,
  };
}

async function upcoming(days = 7) {
  const cals = list();
  if (!cals.length) return { needsSetup: true };
  const now = new Date();
  const from = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const to = new Date(from.getTime() + days * 86400000);
  const events = [];
  const errors = [];

  await Promise.all(cals.map(async (cal) => {
    let entry;
    try {
      entry = await download(cal.url);
    } catch (e) {
      entry = cache.get(cal.url); // keep showing the last copy if the internet drops
      if (!entry) { errors.push(`${cal.name}: ${e.message}`); return; }
    }
    try {
      const exp = new IcalExpander({ ics: entry.text, maxIterations: 0, skipInvalidDates: true });
      const r = exp.between(from, to);
      for (const e of r.events) events.push(toEvent(e, e, cal));
      for (const o of r.occurrences) events.push(toEvent(o.item, o, cal));
    } catch (e) {
      errors.push(`${cal.name}: could not read this calendar`);
    }
  }));

  events.sort((a, b) => (a.start - b.start) || (b.allDay - a.allDay));
  // Drop timed events that already finished.
  const t = Date.now();
  return {
    events: events.filter((e) => e.allDay ? e.end > from.getTime() : e.end > t),
    errors,
    checkedAt: t,
  };
}

module.exports = { add, remove, publicList, upcoming };
