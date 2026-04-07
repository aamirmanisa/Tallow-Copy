// Lightweight IndexedDB wrapper for HackTheCart offline cache.
// No external dependencies — Dexie-lite hand-rolled.

export interface Product {
  id: number;
  upc?: string;
  name: string;
  brand?: string;
  image?: string;
  price_cents?: number;
  store_id?: number;
  store_name?: string;
  updated_at?: number;
  [k: string]: any;
}

const DB_NAME = 'hackthecart-cache';
const DB_VERSION = 1;
const STORE_PRODUCTS = 'products';
const STORE_RECENT = 'recent';
const STORE_WATCH = 'watchlist';

function openDB(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE_PRODUCTS)) {
        const s = db.createObjectStore(STORE_PRODUCTS, { keyPath: 'id' });
        s.createIndex('upc', 'upc', { unique: false });
      }
      if (!db.objectStoreNames.contains(STORE_RECENT)) {
        db.createObjectStore(STORE_RECENT, { keyPath: 'id' });
      }
      if (!db.objectStoreNames.contains(STORE_WATCH)) {
        db.createObjectStore(STORE_WATCH, { keyPath: 'userId' });
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

function reqToPromise<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

export class ProductCache {
  private dbPromise: Promise<IDBDatabase>;

  constructor() {
    this.dbPromise = openDB();
  }

  async getProduct(id: number): Promise<Product | null> {
    const db = await this.dbPromise;
    const tx = db.transaction(STORE_PRODUCTS, 'readonly');
    const result = await reqToPromise(tx.objectStore(STORE_PRODUCTS).get(id));
    return (result as Product) || null;
  }

  async getProductByUpc(upc: string): Promise<Product | null> {
    const db = await this.dbPromise;
    const tx = db.transaction(STORE_PRODUCTS, 'readonly');
    const idx = tx.objectStore(STORE_PRODUCTS).index('upc');
    const result = await reqToPromise(idx.get(upc));
    return (result as Product) || null;
  }

  async setProduct(p: Product): Promise<void> {
    const db = await this.dbPromise;
    const tx = db.transaction([STORE_PRODUCTS, STORE_RECENT], 'readwrite');
    tx.objectStore(STORE_PRODUCTS).put({ ...p, updated_at: Date.now() });
    tx.objectStore(STORE_RECENT).put({ id: p.id, viewed_at: Date.now() });
    return new Promise((resolve, reject) => {
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  }

  async getLastViewed(limit = 20): Promise<Product[]> {
    const db = await this.dbPromise;
    const tx = db.transaction([STORE_RECENT, STORE_PRODUCTS], 'readonly');
    const recent = (await reqToPromise(tx.objectStore(STORE_RECENT).getAll())) as Array<{ id: number; viewed_at: number }>;
    recent.sort((a, b) => b.viewed_at - a.viewed_at);
    const slice = recent.slice(0, limit);
    const products: Product[] = [];
    for (const r of slice) {
      const p = await reqToPromise(tx.objectStore(STORE_PRODUCTS).get(r.id));
      if (p) products.push(p as Product);
    }
    return products;
  }

  async getWatchlist(userId: string): Promise<Product[]> {
    const db = await this.dbPromise;
    const tx = db.transaction(STORE_WATCH, 'readonly');
    const row = (await reqToPromise(tx.objectStore(STORE_WATCH).get(userId))) as { userId: string; items: Product[] } | undefined;
    return row?.items || [];
  }

  async setWatchlist(userId: string, items: Product[]): Promise<void> {
    const db = await this.dbPromise;
    const tx = db.transaction(STORE_WATCH, 'readwrite');
    tx.objectStore(STORE_WATCH).put({ userId, items, updated_at: Date.now() });
    return new Promise((resolve, reject) => {
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  }

  async clear(): Promise<void> {
    const db = await this.dbPromise;
    const tx = db.transaction([STORE_PRODUCTS, STORE_RECENT, STORE_WATCH], 'readwrite');
    tx.objectStore(STORE_PRODUCTS).clear();
    tx.objectStore(STORE_RECENT).clear();
    tx.objectStore(STORE_WATCH).clear();
    return new Promise((resolve, reject) => {
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    });
  }
}

// Queue mutations for background sync (used by service worker)
export async function queueMutation(url: string, body: any, method = 'POST'): Promise<void> {
  const db = await new Promise<IDBDatabase>((resolve, reject) => {
    const r = indexedDB.open('hackthecart-queue', 1);
    r.onupgradeneeded = () => r.result.createObjectStore('queue', { keyPath: 'id', autoIncrement: true });
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error);
  });
  const tx = db.transaction('queue', 'readwrite');
  tx.objectStore('queue').add({ url, body, method, queued_at: Date.now() });
}

export const productCache = typeof indexedDB !== 'undefined' ? new ProductCache() : null;
