
// Atlas auth UI. No inline handlers, no third-party code.
const form = document.querySelector('form');
const msg = document.querySelector('.msg');
const btn = document.querySelector('button');

function say(text, ok) {
  msg.textContent = text;
  msg.className = 'msg' + (ok ? ' ok' : '');
}

form.addEventListener('submit', async (e) => {
  e.preventDefault();
  btn.disabled = true;
  say('');
  const mode = form.dataset.mode;
  const body = Object.fromEntries(new FormData(form));
  try {
    const res = await fetch(mode === 'login' ? '/auth/login' : '/auth/register', {
      method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body),
    });
    const data = await res.json().catch(() => ({}));
    if (res.ok) {
      if (mode === 'login') { location.href = '/'; return; }
      say('Account created. You can sign in now.', true);
      return;
    }
    // Name the exact cause: the server already knows it.
    if (data.error === 'invite_required') { say('Invitation code is invalid, used, or expired.'); }
    else if (data.error === 'otp_required') {
      document.getElementById('otpwrap').hidden = false;
      document.getElementById('recwrap').hidden = false;
      say('Enter the code from your authenticator app.');
    }
    else if (data.error === 'invalid_credentials') { say('Email or password is incorrect.'); }
    else if (data.error === 'rate_limited') { say('Too many attempts. Wait a minute.'); }
    else if (data.error === 'invalid_input') {
      const f = (data.fields || []).join(', ');
      const d = (data.detail || []).join(', ');
      say('Invalid ' + (f || 'input') + (d ? ': ' + d : '') + '.');
    }
    else { say('Rejected: ' + (data.error || res.status)); }
  } catch (err) {
    say('Network error. Try again.');
  } finally {
    btn.disabled = false;
  }
});
