// HackTheCart Service Worker — hand-rolled, Workbox-style strategies
const VERSION = 'hackthecart-v1';
const SHELL_CACHE = `${VERSION}-shell`;
const API_CACHE = `${VERSION}-api`;
const IMG_CACHE = `${VERSION}-img`;
const PAGE_CACHE = `${VERSION}-pages`;

const SHELL_ASSETS = [
  '/',
  '/offline',
  '/manifest.webmanifest',
];

// ---------- Install: precache app shell ----------
self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(SHELL_CACHE).then((cache) => cache.addAll(SHELL_ASSETS)).then(() => self.skipWaiting())
  );
});

// ---------- Activate: cleanup old caches ----------
self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(
        keys.filter((k) => !k.startsWith(VERSION)).map((k) => caches.delete(k))
      )
    ).then(() => self.clients.claim())
  );
});

// ---------- Fetch routing ----------
self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;
  const url = new URL(req.url);

  // Same-origin only for cache strategies
  if (url.origin !== self.location.origin) return;

  // /api/* -> network-first w/ cache fallback
  if (url.pathname.startsWith('/api/')) {
    event.respondWith(networkFirst(req, API_CACHE));
    return;
  }

  // Images -> cache-first w/ background update
  if (req.destination === 'image' || /\.(png|jpe?g|webp|avif|gif|svg|ico)$/i.test(url.pathname)) {
    event.respondWith(cacheFirst(req, IMG_CACHE));
    return;
  }

  // HTML/product pages -> stale-while-revalidate
  if (req.mode === 'navigate' || req.destination === 'document') {
    event.respondWith(staleWhileRevalidate(req, PAGE_CACHE));
    return;
  }

  // JS/CSS shell -> stale-while-revalidate
  if (['style', 'script', 'font'].includes(req.destination)) {
    event.respondWith(staleWhileRevalidate(req, SHELL_CACHE));
    return;
  }
});

async function networkFirst(req, cacheName) {
  const cache = await caches.open(cacheName);
  try {
    const fresh = await fetch(req);
    if (fresh && fresh.ok) cache.put(req, fresh.clone());
    return fresh;
  } catch (err) {
    const cached = await cache.match(req);
    if (cached) return cached;
    return new Response(JSON.stringify({ error: 'offline' }), {
      status: 503,
      headers: { 'Content-Type': 'application/json' },
    });
  }
}

async function cacheFirst(req, cacheName) {
  const cache = await caches.open(cacheName);
  const cached = await cache.match(req);
  if (cached) {
    // background refresh
    fetch(req).then((res) => { if (res && res.ok) cache.put(req, res.clone()); }).catch(() => {});
    return cached;
  }
  const fresh = await fetch(req);
  if (fresh && fresh.ok) cache.put(req, fresh.clone());
  return fresh;
}

async function staleWhileRevalidate(req, cacheName) {
  const cache = await caches.open(cacheName);
  const cached = await cache.match(req);
  const network = fetch(req).then((res) => {
    if (res && res.ok) cache.put(req, res.clone());
    return res;
  }).catch(() => null);
  return cached || (await network) || cache.match('/offline');
}

// ---------- Background sync for watchlist mutations ----------
self.addEventListener('sync', (event) => {
  if (event.tag === 'watchlist-sync') {
    event.waitUntil(flushWatchlistQueue());
  }
});

async function flushWatchlistQueue() {
  // Read pending mutations from IDB and POST them
  try {
    const db = await openQueueDB();
    const tx = db.transaction('queue', 'readwrite');
    const store = tx.objectStore('queue');
    const all = await idbReqToPromise(store.getAll());
    for (const item of all) {
      try {
        const res = await fetch(item.url, {
          method: item.method || 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(item.body),
        });
        if (res.ok) store.delete(item.id);
      } catch { /* keep in queue */ }
    }
  } catch (err) {
    console.error('watchlist-sync failed', err);
  }
}

function openQueueDB() {
  return new Promise((resolve, reject) => {
    const r = indexedDB.open('hackthecart-queue', 1);
    r.onupgradeneeded = () => {
      r.result.createObjectStore('queue', { keyPath: 'id', autoIncrement: true });
    };
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
}

function idbReqToPromise(req) {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

// ---------- Push notifications ----------
self.addEventListener('push', (event) => {
  let payload = { title: 'HackTheCart', body: 'Price drop alert' };
  try { if (event.data) payload = event.data.json(); } catch {}
  event.waitUntil(
    self.registration.showNotification(payload.title || 'HackTheCart', {
      body: payload.body || '',
      icon: '/icons/192.png',
      badge: '/icons/192.png',
      data: payload.data || {},
      tag: payload.tag || 'hackthecart',
      vibrate: [50, 30, 50],
    })
  );
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const url = (event.notification.data && event.notification.data.url) || '/';
  event.waitUntil(
    self.clients.matchAll({ type: 'window' }).then((clients) => {
      for (const c of clients) {
        if (c.url.includes(url) && 'focus' in c) return c.focus();
      }
      return self.clients.openWindow(url);
    })
  );
});
