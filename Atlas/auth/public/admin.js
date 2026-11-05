
const $ = (id) => document.getElementById(id);
const csrf = () => (document.cookie.match(/(?:^|; )atlas_csrf=([^;]+)/) || [])[1] || '';
const post = (p, b) => fetch(p, { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf() }, body: JSON.stringify(b || {}) });
const esc = (s) => String(s).replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const plural = (n, one, many) => `${n} ${n === 1 ? one : (many || one + 's')}`;
const getJSON = (p, f) => fetch(p).then(r => r.ok ? r.json() : f);

// tabs  — A11Y 2026-11-01 (F4): proper ARIA tabs pattern.
// Was: role=tablist on the <aside>, no aria-controls, every tab tabIndex=0, no keyboard
// support. Now: the tablist lives on .rail-tabs (direct parent of the tabs), each tab
// carries aria-controls -> its panel id, aria-selected reflects state, and tabindex is
// roving (selected tab = 0, the rest = -1) so Tab enters the tablist once and leaves it.
// ArrowLeft/ArrowRight (and Up/Down, since this tablist is vertical) move selection,
// Home/End jump to the ends. Activation follows focus, matching the click behaviour that
// was already there: the panel switches and load() refreshes it.
// ── Section routing ────────────────────────────────────────────────────────
// The rail is a list of links, not a tablist: a section survives reload, is
// shareable, and navigates without JS. Clicking one swaps the panel, sets the
// heading and refreshes that section's data.
const TITLES = {'overview': 'Overview', 'users': 'Users', 'invites': 'Invitations', 'analytics': 'Analytics', 'health': 'System health', 'support': 'Support'};
const panels = () => Array.from(document.querySelectorAll('.sec'));

function showSection(key, push) {
  const id = 'p-' + key;
  if (!document.getElementById(id)) key = 'overview';
  panels().forEach(s => { s.hidden = (s.id !== 'p-' + key); });
  document.querySelectorAll('.ws nav a[data-tab]').forEach(a => {
    if (a.dataset.tab === key) a.setAttribute('aria-current', 'page');
    else a.removeAttribute('aria-current');
  });
  const t = document.getElementById('ttl');
  if (t) t.textContent = TITLES[key] || 'Overview';
  if (push) history.replaceState(null, '', '#' + key);
  load();
}

document.querySelectorAll('.ws nav a[data-tab]').forEach(a => {
  a.addEventListener('click', (e) => {
    e.preventDefault();
    showSection(a.dataset.tab, true);
  });
});
window.addEventListener('hashchange', () => {
  showSection((location.hash || '#overview').slice(1), false);
});


/* ── Overview cards (Workspace shell) ────────────────────────────────────────
   These two cards did not exist in the old shell, so nothing filled them. Same
   endpoints and same escaping as every other table in this file. */
async function loadOverviewCards() {
  const u = await getJSON('/admin/users/list', { users: [] });
  const uv = document.getElementById('ov-users');
  if (uv && u && u.users) {
    uv.innerHTML = '<caption class="vh">Recent accounts</caption>'
      + '<thead><tr><th scope="col">Email</th><th scope="col">Role</th></tr></thead><tbody>'
      + u.users.slice(0, 5).map(x => `<tr><td>${esc(x.email)}</td><td>${esc(x.role)}</td></tr>`).join('')
      + '</tbody>';
  }
  const t = await getJSON('/admin/tickets/list?status=open', null);
  const tv = document.getElementById('ov-tickets');
  if (tv && t && t.tickets) {
    tv.innerHTML = '<caption class="vh">Open queue</caption>'
      + '<thead><tr><th scope="col">Ref</th><th scope="col">Subject</th></tr></thead><tbody>'
      + (t.tickets.length
          ? t.tickets.slice(0, 5).map(x => `<tr><td class="mono">${esc(x.ref)}</td><td>${esc(x.subject)}</td></tr>`).join('')
          : '<tr><td colspan="2">No open tickets.</td></tr>')
      + '</tbody>';
  }
  const cu = document.getElementById('c-users');
  if (cu && u && u.users) cu.textContent = u.users.length;
  const cf = document.getElementById('c-support');
  if (cf && t && t.counts) cf.textContent = t.counts.open || 0;
}

function kpi(box, items) {
  box.innerHTML = items.map(([v, l]) => `<div class="num"><b>${esc(v)}</b><span>${esc(l)}</span></div>`).join('');
}

async function load() {
  const st = await getJSON('/admin/stats', null);
  if (st) {
    $('stats').textContent = `${plural(st.disabled,'account')} disabled · request log ${plural(st.log_rows ?? 0,'row')} · last read ${new Date().toISOString().slice(11,16)}Z`;
    kpi($('kpis'), [[st.users, st.users === 1 ? 'user' : 'users'],[st.owners, st.owners === 1 ? 'owner' : 'owners'],[st.live_sessions, st.live_sessions === 1 ? 'live session' : 'live sessions'],[st.invites_open, st.invites_open === 1 ? 'open invite' : 'open invites'],[st.logins_24h,'logins · 24h'],[st.failed_24h, st.failed_24h === 1 ? 'failure · 24h' : 'failures · 24h']]);
  }
  await loadOverviewCards();
  const u = await getJSON('/admin/users/list', { users: [], me: 0 });
  $('users').innerHTML = '<caption class=\"vh\">Accounts on this Atlas instance</caption>'
    + '<thead><tr><th scope=\"col\">Email</th><th scope=\"col\">Role</th><th scope=\"col\">State</th><th scope=\"col\">2FA</th><th scope=\"col\"><span class=\"vh\">Actions</span></th></tr></thead>' + u.users.map(x => `
    <tr><td>${esc(x.email)}</td><td>${esc(x.role)}</td><td>${x.disabled ? '<span class="bad">disabled</span>' : '<span class="ok">active</span>'}</td><td>${x.totp_enabled ? '<span class="ok">on</span>' : '<span class="muted">off</span>'}</td>
    <td>${x.id === u.me ? '<span class="badge">you</span>' : `
      <button class="small" data-a="revoke" data-id="${x.id}">Revoke sessions</button>
      <button class="small" data-a="disable" data-id="${x.id}" data-d="${x.disabled ? '0' : '1'}">${x.disabled ? 'Enable' : 'Disable'}</button>
      ${x.role === 'owner' ? '' : `<button class="small" data-a="delete" data-id="${x.id}">Delete</button>`}`}</td></tr>`).join('');

  const inv = await getJSON('/admin/invites/list', { invites: [] });
  $('invites').innerHTML = '<caption class=\"vh\">Invitation codes</caption>'
    + '<thead><tr><th scope=\"col\">Hint</th><th scope=\"col\">State</th><th scope=\"col\">Expires</th></tr></thead>' +
    inv.invites.map(i => `<tr><td><code>${esc(i.hint)}…</code></td><td>${esc(i.state)}</td><td>${esc(i.expires_at)}</td></tr>`).join('');

  const an = await getJSON('/admin/analytics', null);
  if (an) {
    kpi($('akpis'), [[an.requests_24h,'requests 24h'],[an.unique_visitors,'sessions'],[an.errors_24h,'errors 24h'],[an.avg_ms+' ms','avg response'],[an.p95_ms+' ms','p95 response']]);
    $('paths').innerHTML = '<caption class=\"vh\">Most requested paths, last 24 hours</caption>'
      + '<thead><tr><th scope=\"col\">Path</th><th scope=\"col\">Hits</th><th scope=\"col\">Share</th></tr></thead>' + an.top_paths.map(p =>
      `<tr><td><code>${esc(p.path)}</code></td><td>${p.hits}</td><td>${p.pct}%<div class="bar" data-pct="${Math.max(2, p.pct)}"></div></td></tr>`).join('');
    // width via CSSOM, not a style= attribute: the CSP is style-src 'self', so an
    // inline style in the template string is dropped and every bar rendered empty
    // (measured on /admin 2026-10-28 — two CSP violations, no bar widths).
    $('paths').querySelectorAll('.bar').forEach(b => { b.style.width = `${Number(b.dataset.pct)}%`; });
    $('recent').innerHTML = '<caption class=\"vh\">Recent requests</caption>'
      + '<thead><tr><th scope=\"col\">When</th><th scope=\"col\">Path</th><th scope=\"col\">Status</th><th scope=\"col\">ms</th></tr></thead>' + an.recent.map(r =>
      `<tr><td>${esc(r.at)}</td><td><code>${esc(r.path)}</code></td><td class="${r.status >= 400 ? 'bad' : 'ok'}">${r.status}</td><td>${r.ms}</td></tr>`).join('');
  }
  const hl = await getJSON('/admin/health', null);
  if (hl) $('health').innerHTML = '<caption class=\"vh\">Service and storage checks</caption>'
    + '<thead><tr><th scope=\"col\">Check</th><th scope=\"col\">Value</th><th scope=\"col\">State</th></tr></thead>' + hl.checks.map(c =>
    `<tr><td>${esc(c.name)}</td><td>${esc(c.value)}</td><td class="${c.ok ? 'ok' : 'bad'}">${c.ok ? 'ok' : 'attention'}</td></tr>`).join('');
}

document.addEventListener('click', async (e) => {
  const b = e.target.closest('button[data-a]'); if (!b) return;
  const id = Number(b.dataset.id), a = b.dataset.a;
  const map = { revoke: ['/admin/users/revoke', { id }], delete: ['/admin/users/delete', { id }],
                disable: ['/admin/users/disable', { id, disabled: b.dataset.d === '1' }] };
  const [path, body] = map[a];
  if (a === 'delete' && !confirm('Delete this account permanently?')) return;
  const r = await post(path, body); const d = await r.json().catch(() => ({}));
  $('err').textContent = r.ok ? '' : 'Refused: ' + (d.error || r.status);
  load();
});
$('create').addEventListener('submit', async (e) => {
  e.preventDefault();
  const r = await post('/admin/users/create', Object.fromEntries(new FormData(e.target)));
  const d = await r.json().catch(() => ({}));
  $('err').textContent = r.ok ? 'User created.' : 'Refused: ' + (d.error || r.status);
  e.target.reset(); load();
});
$('gen').addEventListener('click', async () => {
  const r = await post('/admin/invites', {}); const d = await r.json().catch(() => ({}));
  $('out').textContent = r.ok ? `New code (shown once): ${d.code}` : 'Could not generate a code.';
  load();
});
$('lo').addEventListener('click', async (e) => { e.preventDefault(); await post('/auth/logout'); location.href = '/login'; });
load();


/* ── Support (customer service) ──────────────────────────────────────────────
   Rows are built with the same esc()/getJSON()/post() helpers the rest of this
   file uses. No inline styles: the admin CSP is style-src 'self', so a style=
   attribute in a template string is silently dropped. */

const tkState = { id: null, agents: [] };

const TICKET_STATUS_CLASS = { open: 'bad', pending: 'badge', resolved: 'ok', closed: 'muted' };

function tkList() {
  const status = document.getElementById('tk-status').value;
  const mine = document.getElementById('tk-mine').checked ? '1' : '';
  const qs = '?status=' + encodeURIComponent(status) + '&mine=' + mine;
  return getJSON('/admin/tickets/list' + qs, null);
}

function tkRenderList(d) {
  if (!d) return;
  tkState.agents = d.agents || [];
  const c = d.counts || {};
  kpi(document.getElementById('tk-counts'), [
    [c.open || 0, 'open'], [c.pending || 0, 'pending'],
    [c.resolved || 0, 'resolved'], [c.closed || 0, 'closed'],
    [d.total || 0, 'total'],
  ]);
  document.getElementById('tk-note').textContent =
    d.tickets.length === 200 ? 'Showing the 200 most urgent / most recent.' : '';

  const t = document.getElementById('tickets');
  if (!d.tickets.length) {
    t.innerHTML = '<caption class="vh">Support tickets</caption>'
      + '<thead><tr><th scope="col">Reference</th><th scope="col">Subject</th>'
      + '<th scope="col">Requester</th><th scope="col">Status</th><th scope="col">Priority</th>'
      + '<th scope="col">Assigned</th></tr></thead>'
      + '<tbody><tr><td colspan="6">No tickets match this filter.</td></tr></tbody>';
    return;
  }
  t.innerHTML = '<caption class="vh">Support tickets</caption>'
    + '<thead><tr><th scope="col">Reference</th><th scope="col">Subject</th>'
    + '<th scope="col">Requester</th><th scope="col">Status</th><th scope="col">Priority</th>'
    + '<th scope="col">Assigned</th></tr></thead><tbody>'
    + d.tickets.map(x => `<tr>
        <td><button class="small" type="button" data-tk="${x.id}">${esc(x.ref)}</button></td>
        <td>${esc(x.subject)}</td>
        <td>${esc(x.requester || '—')}${x.requester_email ? '<br><span class="muted">' + esc(x.requester_email) + '</span>' : ''}</td>
        <td><span class="${TICKET_STATUS_CLASS[x.status] || ''}">${esc(x.status)}</span></td>
        <td>${esc(x.priority)}</td>
        <td>${esc(x.assignee_email || 'unassigned')}</td></tr>`).join('') + '</tbody>';
}

function tkAgentOptions(sel) {
  const s = document.getElementById('tk-assign');
  s.innerHTML = '<option value="0">Unassigned</option>'
    + tkState.agents.map(a => `<option value="${a.id}"${String(a.id) === String(sel) ? ' selected' : ''}>${esc(a.email)} (${esc(a.role)})</option>`).join('');
}

function tkRenderDetail(d) {
  const box = document.getElementById('tk-detail');
  const empty = document.getElementById('tk-empty');
  if (!d || !d.ticket) { box.hidden = true; if (empty) empty.hidden = false; return; }
  empty.hidden = true; box.hidden = false;
  const t = d.ticket;
  document.getElementById('tk-head').innerHTML =
    `<b>${esc(t.ref)}</b> · ${esc(t.subject)}<br>`
    + `<span class="muted">${esc(t.requester || 'unknown')}${t.requester_email ? ' · ' + esc(t.requester_email) : ''}`
    + ` · opened ${esc(t.created_at)} via ${esc(t.channel)}</span>`
    + (t.body ? `<br><br>${esc(t.body).replace(/\n/g, '<br>')}` : '');
  tkAgentOptions(t.assignee_id);
  document.getElementById('tk-pri').value = t.priority;

  const th = document.getElementById('tk-thread');
  th.innerHTML = '<caption class="vh">Conversation on this ticket</caption>'
    + '<thead><tr><th scope="col">When</th><th scope="col">Who</th><th scope="col">Kind</th><th scope="col">Detail</th></tr></thead><tbody>'
    + d.events.map(e => `<tr><td>${esc(e.at)}</td><td>${esc(e.actor)}</td>`
      + `<td>${esc(e.kind)}</td><td>${esc(e.detail).replace(/\n/g, '<br>')}</td></tr>`).join('')
    + '</tbody>';

  const kb = document.getElementById('tk-kb');
  const kbNote = document.getElementById('tk-kb-note');
  if (d.kb && d.kb.length) {
    kbNote.textContent = 'Related articles:';
    kb.innerHTML = '<caption class="vh">Suggested knowledge-base articles</caption>'
      + '<thead><tr><th scope="col">Article</th></tr></thead><tbody>'
      + d.kb.map(a => `<tr><td>${esc(a.title)} <span class="muted">(${esc(a.slug)})</span></td></tr>`).join('')
      + '</tbody>';
  } else {
    kbNote.textContent = 'Nothing matched this ticket yet.';
    kb.innerHTML = '';
  }
}

async function tkLoadDetail(id) {
  tkState.id = id;
  const d = await getJSON('/admin/tickets/get?id=' + encodeURIComponent(id), null);
  tkRenderDetail(d);
}

async function tkRefresh() {
  tkRenderList(await tkList());
}

async function tkAct(body) {
  if (!tkState.id) return;
  body.id = tkState.id;
  const r = await post('/admin/tickets/update', body);
  const d = await r.json().catch(() => ({}));
  document.getElementById('err').textContent = r.ok ? '' : 'Refused: ' + (d.error || r.status);
  await tkRefresh();
  await tkLoadDetail(tkState.id);
}

document.addEventListener('click', async (e) => {
  const b = e.target.closest('button[data-tk]');
  if (b) { await tkLoadDetail(Number(b.dataset.tk)); return; }

  switch (e.target.id) {
    case 'tk-claim':
      return tkAct({ action: 'claim' });
    case 'tk-open':
      return tkAct({ action: 'status', status: 'open' });
    case 'tk-pend':
      return tkAct({ action: 'status', status: 'pending' });
    case 'tk-resolve':
      return tkAct({ action: 'status', status: 'resolved' });
    case 'tk-close':
      return tkAct({ action: 'status', status: 'closed' });
    case 'tk-send': {
      const el = document.getElementById('tk-reply');
      const note = el.value.trim();
      if (!note) { el.focus(); return; }
      await tkAct({ action: 'reply', note });
      el.value = '';
      return;
    }
  }
});

document.addEventListener('change', async (e) => {
  if (e.target.id === 'tk-assign') return tkAct({ action: 'assign', assignee_id: Number(e.target.value) });
  if (e.target.id === 'tk-pri') return tkAct({ action: 'priority', priority: e.target.value });
  if (e.target.id === 'tk-status' || e.target.id === 'tk-mine') return tkRefresh();
});

/* The panel is rebuilt by admin.js's own load() on every tab switch. Rather than
   rely on reassigning the load binding, listen for the Support tab directly: a
   click or a keyboard activation both end with that tab selected. */
document.addEventListener('click', (e) => {
  const b = e.target.closest('[role=tab][data-tab="support"]');
  if (b) setTimeout(() => { tkRefresh().catch(() => {}); }, 0);
});
document.addEventListener('keydown', (e) => {
  if (e.key !== 'Enter' && e.key !== ' ') return;
  const b = e.target.closest('[role=tab][data-tab="support"]');
  if (b) setTimeout(() => { tkRefresh().catch(() => {}); }, 0);
});
// boot from the URL hash so a reload keeps the section
showSection((location.hash || "#overview").slice(1), false);
