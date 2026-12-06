// Shows whether Claude is up, using Anthropic's public status page. No account, no tokens.
const $ = (id) => document.getElementById(id);
const IND = { none: 'ok', minor: 'minor', major: 'major', critical: 'critical', maintenance: 'maint' };
const COMP = {
  operational: 'ok', degraded_performance: 'minor', partial_outage: 'major',
  major_outage: 'critical', under_maintenance: 'maint',
};
// Show the parts people care about most first.
const PRIORITY = ['claude.ai', 'claude code', 'claude api', 'api', 'console', 'platform'];
const rank = (n) => { const i = PRIORITY.findIndex((p) => n.toLowerCase().includes(p)); return i < 0 ? 99 : i; };

let pageUrl = 'https://status.claude.com';
let incidentUrl = null;
let lastCheck = null;

function render(d) {
  pageUrl = d.url || pageUrl;
  $('dot').className = 'dot ' + (IND[d.indicator] || '');
  $('overall').textContent = d.indicator === 'none' ? 'All systems normal' : d.description;
  const inc = d.incidents[0];
  incidentUrl = inc ? inc.url : null;
  $('incident').classList.toggle('hidden', !inc);
  if (inc) $('incident').textContent = '⚠️ ' + inc.name + (d.incidents.length > 1 ? ` (+${d.incidents.length - 1} more)` : '');
  const comps = d.components.slice().sort((a, b) => rank(a.name) - rank(b.name)).slice(0, inc ? 2 : 4);
  $('comps').innerHTML = '';
  for (const c of comps) {
    const el = document.createElement('div');
    el.className = 'comp';
    el.innerHTML = '<span class="dot"></span><span class="ellipsis"></span>';
    el.querySelector('.dot').classList.add(COMP[c.status] || 'x');
    el.querySelector('.ellipsis').textContent = c.name.replace(/\s*\(.*\)$/, '');
    $('comps').appendChild(el);
  }
  lastCheck = d.checkedAt;
  ago();
}

function ago() {
  if (!lastCheck) return;
  const m = Math.round((Date.now() - lastCheck) / 60000);
  $('checked').textContent = m < 1 ? 'Updated just now' : `Updated ${m} min ago`;
}

async function refresh() {
  try {
    render(await window.widgets.getClaudeStatus());
  } catch {
    if (!lastCheck) { $('dot').className = 'dot'; $('overall').textContent = 'Waiting for internet…'; }
  }
}

$('open').onclick = () => window.widgets.openExternal(pageUrl);
$('incident').onclick = () => window.widgets.openExternal(incidentUrl || pageUrl);
window.widgets.onRefresh(refresh);
window.addEventListener('online', refresh);
refresh();
setInterval(refresh, 2 * 60 * 1000); // every 2 minutes
setInterval(ago, 30 * 1000);
