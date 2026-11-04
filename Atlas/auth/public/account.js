
const $ = (id) => document.getElementById(id);
const csrf = () => (document.cookie.match(/(?:^|; )atlas_csrf=([^;]+)/) || [])[1] || '';
const say = (t, ok) => { $('msg').textContent = t; $('msg').className = 'msg' + (ok ? ' ok' : ''); };
const post = (p, b) => fetch(p, { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf() }, body: JSON.stringify(b || {}) });

$('start').onclick = async () => {
  const r = await post('/auth/otp/setup');
  const d = await r.json().catch(() => ({}));
  if (!r.ok) return say('Could not start setup (' + (d.error || r.status) + ').');
  $('secret').textContent = d.secret.replace(/(.{4})/g, '$1 ').trim();
  $('link').textContent = d.otpauth;
  $('step1').hidden = true; $('step2').hidden = false;
};

$('confirm').onclick = async () => {
  const r = await post('/auth/otp/confirm', { code: $('code').value.trim() });
  const d = await r.json().catch(() => ({}));
  if (!r.ok) return say('Rejected: ' + (d.error || r.status));
  $('step2').hidden = true; $('step3').hidden = false;
  $('codes').textContent = d.recovery_codes.join('\n');
  say('Two-factor is now required at sign-in.', true);
};
