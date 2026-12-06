// Talks to Spotify using the official Spotify Web API.
// Sign-in uses "PKCE", which only needs your Client ID (no secret to keep safe).
const http = require('http');
const crypto = require('crypto');
const { shell, safeStorage, net } = require('electron');
const store = require('./store');

const REDIRECT_PORT = 8888;
const REDIRECT_URI = `http://127.0.0.1:${REDIRECT_PORT}/callback`;
const SCOPES = [
  'user-read-playback-state',
  'user-read-currently-playing',
  'user-modify-playback-state',
].join(' ');

let tokens = null; // { access_token, refresh_token, expires_at }
let authServer = null;

// ---------- token storage (encrypted with Windows' own protection when available) ----------
function saveTokens(t) {
  tokens = t;
  if (!t) return store.set({ spotifyTokens: null });
  const json = JSON.stringify(t);
  const value = safeStorage.isEncryptionAvailable()
    ? 'enc:' + safeStorage.encryptString(json).toString('base64')
    : 'raw:' + json;
  store.set({ spotifyTokens: value });
}

function loadTokens() {
  const v = store.get().spotifyTokens;
  if (!v) return null;
  try {
    if (v.startsWith('enc:')) return JSON.parse(safeStorage.decryptString(Buffer.from(v.slice(4), 'base64')));
    if (v.startsWith('raw:')) return JSON.parse(v.slice(4));
  } catch {}
  return null;
}

function isConnected() {
  if (!tokens) tokens = loadTokens();
  return !!(tokens && tokens.refresh_token);
}

function disconnect() {
  saveTokens(null);
}

// ---------- sign in ----------
function base64url(buf) {
  return buf.toString('base64').replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function connect() {
  const clientId = (store.get().spotifyClientId || '').trim();
  if (!clientId) return Promise.reject(new Error('Paste your Spotify Client ID first.'));

  const verifier = base64url(crypto.randomBytes(48));
  const challenge = base64url(crypto.createHash('sha256').update(verifier).digest());
  const state = base64url(crypto.randomBytes(12));

  if (authServer) { try { authServer.close(); } catch {} authServer = null; }

  return new Promise((resolve, reject) => {
    const finish = (err, res, html) => {
      if (res) {
        res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
        res.end(`<html><body style="font-family:Segoe UI,sans-serif;background:#121212;color:#fff;display:grid;place-items:center;height:100vh;margin:0"><div style="text-align:center"><h2>${html}</h2><p>You can close this tab.</p></div></body></html>`);
      }
      setTimeout(() => { try { authServer && authServer.close(); } catch {} authServer = null; }, 500);
      err ? reject(err) : resolve();
    };

    authServer = http.createServer(async (req, res) => {
      const url = new URL(req.url, REDIRECT_URI);
      if (url.pathname !== '/callback') { res.writeHead(404); return res.end(); }
      const code = url.searchParams.get('code');
      const error = url.searchParams.get('error');
      if (error || url.searchParams.get('state') !== state) {
        return finish(new Error(error || 'Sign-in did not match. Try again.'), res, 'Spotify sign-in was cancelled.');
      }
      try {
        const r = await net.fetch('https://accounts.spotify.com/api/token', {
          method: 'POST',
          headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
          body: new URLSearchParams({
            grant_type: 'authorization_code',
            code,
            redirect_uri: REDIRECT_URI,
            client_id: clientId,
            code_verifier: verifier,
          }),
        });
        const j = await r.json();
        if (!r.ok) throw new Error(j.error_description || j.error || 'Token request failed');
        saveTokens({
          access_token: j.access_token,
          refresh_token: j.refresh_token,
          expires_at: Date.now() + (j.expires_in - 60) * 1000,
        });
        finish(null, res, '✅ Spotify is connected!');
      } catch (e) {
        finish(e, res, 'Something went wrong: ' + e.message);
      }
    });

    authServer.on('error', (e) => reject(new Error(
      e.code === 'EADDRINUSE'
        ? `Port ${REDIRECT_PORT} is busy. Close other apps using it and try again.`
        : e.message)));

    authServer.listen(REDIRECT_PORT, '127.0.0.1', () => {
      const params = new URLSearchParams({
        client_id: clientId,
        response_type: 'code',
        redirect_uri: REDIRECT_URI,
        code_challenge_method: 'S256',
        code_challenge: challenge,
        scope: SCOPES,
        state,
      });
      shell.openExternal('https://accounts.spotify.com/authorize?' + params);
    });

    // Give up after 5 minutes.
    setTimeout(() => { if (authServer) finish(new Error('Sign-in timed out.')); }, 5 * 60 * 1000);
  });
}

// ---------- API calls ----------
async function accessToken() {
  if (!isConnected()) return null;
  if (tokens.access_token && Date.now() < tokens.expires_at) return tokens.access_token;
  const r = await net.fetch('https://accounts.spotify.com/api/token', {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    body: new URLSearchParams({
      grant_type: 'refresh_token',
      refresh_token: tokens.refresh_token,
      client_id: (store.get().spotifyClientId || '').trim(),
    }),
  });
  const j = await r.json();
  if (!r.ok) {
    if (j.error === 'invalid_grant') saveTokens(null); // sign-in was revoked, ask again
    throw new Error(j.error_description || 'Could not refresh Spotify sign-in');
  }
  saveTokens({
    access_token: j.access_token,
    refresh_token: j.refresh_token || tokens.refresh_token,
    expires_at: Date.now() + (j.expires_in - 60) * 1000,
  });
  return tokens.access_token;
}

async function api(method, path, body) {
  const token = await accessToken();
  if (!token) return { status: 0 };
  const r = await net.fetch('https://api.spotify.com/v1' + path, {
    method,
    headers: { Authorization: 'Bearer ' + token, ...(body ? { 'Content-Type': 'application/json' } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  let json = null;
  if (r.status !== 204) { try { json = await r.json(); } catch {} }
  return { status: r.status, json };
}

async function nowPlaying() {
  if (!isConnected()) return { connected: false };
  const { status, json } = await api('GET', '/me/player');
  if (status === 0) return { connected: false };
  if (status === 403) return { connected: true, error: 'Spotify said no. The developer app owner needs Premium, and your account must be added under User Management.' };
  if (status >= 400) return { connected: true, error: (json && json.error && json.error.message) || 'Spotify error ' + status };
  if (status === 204 || !json || !json.item) return { connected: true, idle: true };
  const item = json.item;
  const images = (item.album && item.album.images) || (item.images) || [];
  return {
    connected: true,
    isPlaying: json.is_playing,
    title: item.name,
    artist: (item.artists || []).map((a) => a.name).join(', ') || (item.show && item.show.name) || '',
    album: item.album ? item.album.name : '',
    art: images.length ? images[0].url : null,
    progressMs: json.progress_ms || 0,
    durationMs: item.duration_ms || 0,
    device: json.device ? json.device.name : '',
    fetchedAt: Date.now(),
  };
}

async function control(action) {
  const map = {
    play: ['PUT', '/me/player/play'],
    pause: ['PUT', '/me/player/pause'],
    next: ['POST', '/me/player/next'],
    previous: ['POST', '/me/player/previous'],
  };
  const m = map[action];
  if (!m) return;
  const { status, json } = await api(m[0], m[1]);
  if (status === 403) return { error: 'Controls need Spotify Premium.' };
  if (status === 404) return { error: 'Open Spotify on a device first.' };
  if (status >= 400) return { error: (json && json.error && json.error.message) || 'Spotify error ' + status };
  return { ok: true };
}

module.exports = { connect, disconnect, isConnected, nowPlaying, control, REDIRECT_URI };
