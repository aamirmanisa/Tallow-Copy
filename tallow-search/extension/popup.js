const $ = (id) => document.getElementById(id);

// Toast helper
function toast(msg, duration = 1800) {
  const el = $('toast');
  el.textContent = msg;
  el.classList.add('show');
  setTimeout(() => el.classList.remove('show'), duration);
}

// Load saved settings
chrome.storage.sync.get(['apiUrl', 'token'], (data) => {
  if (data.apiUrl) $('apiUrl').value = data.apiUrl;
  if (data.token) $('token').value = data.token;
  checkConnection(data.apiUrl || 'http://localhost:3001/api/v1');
});

// Check connection status
async function checkConnection(base) {
  const dot = $('statusDot');
  const text = $('statusText');
  try {
    const resp = await fetch(`${base}/health`, { method: 'GET', signal: AbortSignal.timeout(3000) });
    if (resp.ok) {
      dot.className = 'status-dot connected';
      text.textContent = 'connected';
    } else {
      dot.className = 'status-dot error';
      text.textContent = 'error';
    }
  } catch {
    dot.className = 'status-dot';
    text.textContent = 'offline';
  }
}

// Save settings
$('saveBtn').addEventListener('click', () => {
  const apiUrl = $('apiUrl').value.trim() || 'http://localhost:3001/api/v1';
  const token = $('token').value.trim();
  chrome.storage.sync.set({ apiUrl, token }, () => {
    toast('Settings saved');
    checkConnection(apiUrl);
  });
});

// Get current tab URL helper
async function getCurrentTabUrl() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  return tab?.url || '';
}

// Analyze current page
$('analyzeBtn').addEventListener('click', async () => {
  const url = await getCurrentTabUrl();
  if (!url) { toast('No active tab'); return; }
  const apiUrl = $('apiUrl').value.trim() || 'http://localhost:3001/api/v1';
  const base = apiUrl.replace('/api/v1', '');
  chrome.tabs.create({ url: `${base}/analyze?url=${encodeURIComponent(url)}` });
  window.close();
});

// Scrape current page
$('scrapeBtn').addEventListener('click', async () => {
  const url = await getCurrentTabUrl();
  if (!url) { toast('No active tab'); return; }
  const apiUrl = $('apiUrl').value.trim() || 'http://localhost:3001/api/v1';
  const token = $('token').value.trim();

  if (!token) {
    const base = apiUrl.replace('/api/v1', '');
    chrome.tabs.create({ url: `${base}/auth` });
    window.close();
    return;
  }

  try {
    toast('Creating job...');
    const hostname = new URL(url).hostname;
    const resp = await fetch(`${apiUrl}/jobs`, {
      method: 'POST',
      headers: { 'Authorization': `Bearer ${token}`, 'Content-Type': 'application/json' },
      body: JSON.stringify({ name: `Scrape ${hostname}`, config: { urls: [url], level: 'L2Standard' } })
    });
    const job = await resp.json();

    await fetch(`${apiUrl}/jobs/${job.id}/start`, {
      method: 'POST',
      headers: { 'Authorization': `Bearer ${token}` }
    });

    const base = apiUrl.replace('/api/v1', '');
    chrome.tabs.create({ url: `${base}/jobs/${job.id}` });
    window.close();
  } catch (e) {
    toast('Scrape failed');
    console.error('Tallow scrape failed:', e);
  }
});
