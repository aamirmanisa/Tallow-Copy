/* Atlas support chat — /contact only.
   CSP is script-src 'self', so this is an external file; no inline handlers.
   Every value from the server is escaped before it reaches the DOM. */
(function () {
  var box = document.getElementById('chat');
  if (!box) return;

  var log = document.getElementById('chat-log');
  var status = document.getElementById('chat-status');
  var startFields = document.getElementById('chat-start');
  var nameEl = document.getElementById('chat-name');
  var emailEl = document.getElementById('chat-email');
  var msgEl = document.getElementById('chat-msg');
  var sendBtn = document.getElementById('chat-send');
  var newBtn = document.getElementById('chat-new');

  var KEY = 'atlas.chat.v1';
  var token = null, ref = null, stream = null, poller = null, open = false;

  function esc(s) {
    return String(s).replace(/[&<>"]/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c];
    });
  }
  function setStatus(t) { if (status) status.textContent = t || ''; }

  function remember(r, t) {
    try { localStorage.setItem(KEY, JSON.stringify({ ref: r, token: t })); } catch (e) {}
  }
  function forget() {
    try { localStorage.removeItem(KEY); } catch (e) {}
    token = null; ref = null;
  }
  function recall() {
    try {
      var v = JSON.parse(localStorage.getItem(KEY) || 'null');
      if (v && v.token) { ref = v.ref; token = v.token; }
    } catch (e) {}
  }

  function paint(d) {
    var out = '';
    (d.events || []).forEach(function (e) {
      var who = e.kind === 'customer' ? 'You' : 'Atlas';
      var cls = e.kind === 'customer' ? 'msg me' : 'msg them';
      out += '<div class="' + cls + '"><b>' + who + '</b><span class="when">' + esc(e.at || '') +
             '</span><p>' + esc(e.detail || '').replace(/\n/g, '<br>') + '</p></div>';
    });
    log.innerHTML = out || '<p class="muted">No messages yet.</p>';
    if (d.status) setStatus('Conversation ' + d.status + (d.ref ? ' · ' + d.ref : ''));
  }

  function stopLive() {
    if (stream) { try { stream.close(); } catch (e) {} stream = null; }
    if (poller) { clearInterval(poller); poller = null; }
  }

  function fetchOnce() {
    if (!token) return Promise.resolve();
    return fetch('/support/chat?token=' + encodeURIComponent(token), { credentials: 'same-origin' })
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (d) { if (d) paint(d); })
      .catch(function () {});
  }

  function goLive() {
    stopLive();
    if (!token || !window.EventSource) { poller = setInterval(fetchOnce, 20000); return; }
    try {
      stream = new EventSource('/support/chat/stream?token=' + encodeURIComponent(token));
      var last = -1;
      stream.onmessage = function (e) {
        var n = parseInt(e.data, 10);
        if (n !== last) { last = n; fetchOnce(); }
      };
      stream.onerror = function () {
        // A proxy that buffers SSE will keep erroring; poll instead of retrying forever.
        stopLive();
        poller = setInterval(fetchOnce, 20000);
      };
    } catch (e) {
      poller = setInterval(fetchOnce, 20000);
    }
  }

  function enterConversation() {
    open = true;
    if (startFields) startFields.hidden = true;
    if (newBtn) newBtn.hidden = false;
    sendBtn.textContent = 'Send reply';
    fetchOnce(); goLive();
  }

  function send() {
    var message = (msgEl.value || '').trim();
    if (!message) { msgEl.focus(); return; }
    sendBtn.disabled = true;
    setStatus('Sending…');

    if (!token) {
      var payload = { message: message, name: (nameEl.value || '').trim(), email: (emailEl.value || '').trim() };
      fetch('/support/chat', {
        method: 'POST', credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(payload)
      }).then(function (r) { return r.json().then(function (d) { return { ok: r.ok, d: d }; }); })
        .then(function (x) {
          sendBtn.disabled = false;
          if (!x.ok) { setStatus(x.d && x.d.error === 'rate_limited' ? 'Too many messages — try again in a minute.' : 'Could not send that.'); return; }
          token = x.d.token; ref = x.d.ref; remember(ref, token);
          msgEl.value = ''; enterConversation();
        })
        .catch(function () { sendBtn.disabled = false; setStatus('Could not send that.'); });
      return;
    }

    fetch('/support/chat/reply', {
      method: 'POST', credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ token: token, message: message })
    }).then(function (r) { return r.json().then(function (d) { return { ok: r.ok, d: d }; }); })
      .then(function (x) {
        sendBtn.disabled = false;
        if (!x.ok) {
          setStatus(x.d && x.d.error === 'conversation_closed' ? 'This conversation is closed.' : 'Could not send that.');
          return;
        }
        msgEl.value = ''; fetchOnce();
      })
      .catch(function () { sendBtn.disabled = false; setStatus('Could not send that.'); });
  }

  sendBtn.addEventListener('click', send);
  msgEl.addEventListener('keydown', function (e) {
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) { e.preventDefault(); send(); }
  });
  newBtn.addEventListener('click', function () {
    stopLive(); forget();
    open = false;
    if (startFields) startFields.hidden = false;
    newBtn.hidden = true;
    sendBtn.textContent = 'Send message';
    log.innerHTML = ''; setStatus('');
  });

  recall();
  if (token) enterConversation();
})();
