/* Preview renderer for the admin redesign mockup.
   Mirrors what admin.js does against the real API, but reads the DATA block
   baked into admin.html. No endpoint is contacted from this file. */
(function () {
  var D = window.DATA || {};
  var $ = function (id) { return document.getElementById(id); };
  var esc = function (s) { return String(s).replace(/[&<>"]/g, function (c) { return ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'})[c]; }); };
  var plural = function (n, one, many) { return n + ' ' + (n === 1 ? one : (many || one + 's')); };

  function kpi(box, items) {
    if (!box) return;
    box.innerHTML = items.map(function (it) {
      return '<div class="num"><b>' + esc(it[0]) + '</b><span>' + esc(it[1]) + '</span></div>';
    }).join('');
  }

  /* rail */
  var rail = document.querySelector('.arail');
  if (rail) {
    rail.addEventListener('click', function (e) {
      var b = e.target.closest('button[data-tab]'); if (!b) return;
      rail.querySelectorAll('button[data-tab]').forEach(function (x) {
        x.setAttribute('aria-selected', String(x === b));
      });
      document.querySelectorAll('section[role=tabpanel]').forEach(function (s) {
        s.hidden = (s.id !== 'p-' + b.dataset.tab);
      });
    });
  }

  var st = D.stats;
  if (st) {
    var stamp = $('stats');
    if (stamp) stamp.textContent = plural(st.users, 'account') + ' · ' + st.live_sessions +
      ' live sessions · ' + plural(st.failed_24h, 'failed attempt', 'failed attempts') + ' in 24h';
    kpi($('kpis'), [[st.users, 'accounts'], [st.owners, 'owner'], [st.admins, 'admin'],
      [st.live_sessions, 'live sessions'], [st.logins_24h, 'logins · 24h'], [st.failed_24h, 'failures · 24h']]);
    var cu = $('count-users'); if (cu) cu.textContent = st.users;
  }

  var u = D.users;
  if (u && $('users')) {
    $('users').innerHTML =
      '<tr><th>Email</th><th>Role</th><th>State</th><th class="n">Actions</th></tr>' +
      u.users.map(function (x) {
        var acts = x.id === u.me
          ? '<span class="badge">you</span>'
          : '<div class="acts">' +
            '<button class="btn btn-quiet btn-sm" type="button">Revoke sessions</button>' +
            '<button class="btn btn-quiet btn-sm" type="button">' + (x.disabled ? 'Enable' : 'Disable') + '</button>' +
            (x.role === 'owner' ? '' : '<button class="btn btn-quiet btn-sm" type="button">Delete</button>') +
            '</div>';
        return '<tr><td>' + esc(x.email) + '</td><td><span class="badge">' + esc(x.role) + '</span></td>' +
          '<td>' + (x.disabled
            ? '<span class="badge bad">disabled</span>'
            : '<span class="badge ok">active</span>') + '</td>' +
          '<td class="n">' + acts + '</td></tr>';
      }).join('');
  }

  var inv = D.invites;
  if (inv && $('invites')) {
    $('invites').innerHTML = inv.invites.length
      ? '<tr><th>Hint</th><th>State</th><th>Expires</th></tr>' + inv.invites.map(function (i) {
          return '<tr><td><code>' + esc(i.hint) + '…</code></td><td>' + esc(i.state) +
            '</td><td>' + esc(i.expires_at) + '</td></tr>';
        }).join('')
      : '<tr><td class="pf-empty">No open invitations. Codes appear here the moment they are issued.</td></tr>';
  }

  var an = D.analytics;
  if (an) {
    kpi($('akpis'), [[an.requests_24h, 'requests · 24h'], [an.unique_visitors, 'sessions'],
      [an.errors_24h, 'errors · 24h'], [an.avg_ms + ' ms', 'avg response'], [an.p95_ms + ' ms', 'p95']]);

    if ($('paths')) {
      $('paths').innerHTML = an.top_paths.map(function (p) {
        return '<tr><td><code class="path">' + esc(p.path) + '</code></td>' +
          '<td class="n">' + p.hits + '</td>' +
          '<td>' + p.pct + '%<div class="bar" data-pct="' + Math.max(2, p.pct) + '"></div></td></tr>';
      }).join('');
      $('paths').querySelectorAll('.bar').forEach(function (b) {
        b.style.width = Number(b.dataset.pct) + '%';
      });
    }

    var rows = function (r) {
      return '<tr><td>' + esc(r.at) + '</td><td><code class="path">' + esc(r.path) + '</code></td>' +
        '<td class="n ' + (r.status >= 400 ? 'bad' : 'ok') + '">' + r.status + '</td>' +
        '<td class="n">' + r.ms + '</td></tr>';
    };
    if ($('recent')) $('recent').innerHTML = an.recent.map(rows).join('');
    if ($('recent2')) $('recent2').innerHTML = an.recent.map(rows).join('');
  }

  var hl = D.health;
  if (hl && $('health')) {
    $('health').innerHTML = hl.checks.map(function (c) {
      return '<tr><td>' + esc(c.name) + '</td><td>' + esc(c.value) + '</td>' +
        '<td><span class="badge ' + (c.ok ? 'ok' : 'bad') + '">' + (c.ok ? 'ok' : 'attention') +
        '</span></td></tr>';
    }).join('');
  }

  /* forms are inert in the preview: say so rather than pretend */
  document.querySelectorAll('form[data-a]').forEach(function (f) {
    f.addEventListener('submit', function (e) {
      e.preventDefault();
      var t = $('err') || $('out');
      if (t) { t.textContent = 'Preview only — this form posts to /admin/' + f.dataset.a + ' on the live surface.'; }
    });
  });
})();
