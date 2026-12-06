// A tiny settings store: saves everything to one JSON file in the app's data folder.
const fs = require('fs');
const path = require('path');
const { app } = require('electron');

const DEFAULTS = {
  units: 'fahrenheit',          // 'fahrenheit' or 'celsius'
  city: null,                   // { name, latitude, longitude, country }
  spotifyClientId: '',
  spotifyTokens: null,          // encrypted string (see spotify.js)
  photos: [],                   // file paths inside the app's data folder
  photoInterval: 15,            // seconds between photos when there is more than one
  startWithWindows: false,
  locked: false,                // true = widgets can't be dragged
  widgets: {
    spotify: { enabled: true, bounds: null },
    weather: { enabled: true, bounds: null },
    battery: { enabled: true, bounds: null },
    photo: { enabled: true, bounds: null },
    claude: { enabled: true, bounds: null },
  },
};

let file;
let data;

function load() {
  file = path.join(app.getPath('userData'), 'settings.json');
  try {
    const saved = JSON.parse(fs.readFileSync(file, 'utf8'));
    data = { ...DEFAULTS, ...saved, widgets: { ...DEFAULTS.widgets } };
    for (const k of Object.keys(DEFAULTS.widgets)) {
      data.widgets[k] = { ...DEFAULTS.widgets[k], ...(saved.widgets || {})[k] };
    }
  } catch {
    data = JSON.parse(JSON.stringify(DEFAULTS));
  }
  return data;
}

let saveTimer = null;
function save() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    try {
      fs.mkdirSync(path.dirname(file), { recursive: true });
      fs.writeFileSync(file, JSON.stringify(data, null, 2));
    } catch (e) {
      console.error('Could not save settings:', e);
    }
  }, 200);
}

function get() {
  return data;
}

function set(patch) {
  Object.assign(data, patch);
  save();
  return data;
}

module.exports = { load, get, set, save };
