// Create context menu on install
chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: 'tallow-analyze',
    title: 'Analyze with Tallow',
    contexts: ['page', 'link']
  });
  chrome.contextMenus.create({
    id: 'tallow-scrape',
    title: 'Scrape with Tallow',
    contexts: ['page', 'link']
  });
});

// Handle context menu clicks
chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  const url = info.linkUrl || info.pageUrl;
  const { apiUrl, token } = await chrome.storage.sync.get(['apiUrl', 'token']);
  const base = apiUrl || 'http://localhost:3001/api/v1';

  if (info.menuItemId === 'tallow-analyze') {
    // Open Tallow analyze page
    chrome.tabs.create({ url: `${base.replace('/api/v1', '')}/analyze?url=${encodeURIComponent(url)}` });
  }

  if (info.menuItemId === 'tallow-scrape') {
    if (!token) {
      chrome.tabs.create({ url: `${base.replace('/api/v1', '')}/auth` });
      return;
    }
    // Create and start a scrape job
    try {
      const resp = await fetch(`${base}/jobs`, {
        method: 'POST',
        headers: { 'Authorization': `Bearer ${token}`, 'Content-Type': 'application/json' },
        body: JSON.stringify({ name: `Scrape ${new URL(url).hostname}`, config: { urls: [url], level: 'L2Standard' } })
      });
      const job = await resp.json();
      // Start the job
      await fetch(`${base}/jobs/${job.id}/start`, {
        method: 'POST',
        headers: { 'Authorization': `Bearer ${token}` }
      });
      // Open job page
      chrome.tabs.create({ url: `${base.replace('/api/v1', '')}/jobs/${job.id}` });
    } catch (e) {
      console.error('Tallow scrape failed:', e);
    }
  }
});
