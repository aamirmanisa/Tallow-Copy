/**
 * Store logo resolver for HackTheCart.
 *
 * Tiered approach:
 *   1. Local cached logos (fetched at build time by scripts/fetch-logos.ts)
 *   2. Brandfetch CDN (free, 500K req/mo, high quality SVG/PNG)
 *   3. Google Favicon API (always free, lower quality)
 *   4. Styled text initials fallback (legally bulletproof)
 *
 * Legal basis: Nominative fair use under New Kids v. News America.
 * Logos displayed at small size (32-64px) as store identifiers only.
 * Disclaimer required on pages showing logos.
 *
 * Store names and logos are trademarks of their respective owners.
 * HackTheCart is not affiliated with or endorsed by any listed retailer.
 */

export interface StoreInfo {
  id: string;
  name: string;
  domain: string;
  color: string;       // Brand accent color for initials fallback
  initials: string;    // 1-2 letter fallback
  locationCount: number;
  hasSnap: boolean;
  deliveryPlatforms: string[];
}

export const HOUSTON_STORES: StoreInfo[] = [
  // === Major Chains ===
  { id: 'heb', name: 'H-E-B', domain: 'heb.com', color: '#cc1c18', initials: 'HEB', locationCount: 90, hasSnap: true, deliveryPlatforms: ['Favor', 'Shipt'] },
  { id: 'kroger', name: 'Kroger', domain: 'kroger.com', color: '#1952a0', initials: 'Kr', locationCount: 100, hasSnap: true, deliveryPlatforms: ['Instacart', 'Shipt'] },
  { id: 'walmart', name: 'Walmart', domain: 'walmart.com', color: '#0071dc', initials: 'Wm', locationCount: 80, hasSnap: true, deliveryPlatforms: ['Walmart+'] },
  { id: 'target', name: 'Target', domain: 'target.com', color: '#cc0000', initials: 'Tg', locationCount: 30, hasSnap: true, deliveryPlatforms: ['Shipt'] },
  { id: 'aldi', name: 'Aldi', domain: 'aldi.us', color: '#00447c', initials: 'Al', locationCount: 30, hasSnap: true, deliveryPlatforms: ['Instacart'] },
  { id: 'sams', name: "Sam's Club", domain: 'samsclub.com', color: '#006747', initials: 'SC', locationCount: 10, hasSnap: true, deliveryPlatforms: ['Instacart'] },
  { id: 'costco', name: 'Costco', domain: 'costco.com', color: '#e31837', initials: 'Co', locationCount: 10, hasSnap: true, deliveryPlatforms: ['Instacart'] },
  { id: 'wholefoods', name: 'Whole Foods', domain: 'wholefoodsmarket.com', color: '#004e2a', initials: 'WF', locationCount: 10, hasSnap: true, deliveryPlatforms: ['Amazon Fresh'] },
  { id: 'sprouts', name: 'Sprouts', domain: 'sprouts.com', color: '#4c8c2b', initials: 'Sp', locationCount: 10, hasSnap: true, deliveryPlatforms: ['Instacart'] },
  { id: 'traderjoes', name: "Trader Joe's", domain: 'traderjoes.com', color: '#b8292f', initials: 'TJ', locationCount: 5, hasSnap: false, deliveryPlatforms: [] },

  // === Hispanic ===
  { id: 'fiesta', name: 'Fiesta Mart', domain: 'fiestamart.com', color: '#e6332a', initials: 'FM', locationCount: 40, hasSnap: true, deliveryPlatforms: ['Instacart'] },
  { id: 'lamichoacana', name: 'La Michoacana', domain: 'lamichoacanameatmarket.com', color: '#d4421e', initials: 'LM', locationCount: 30, hasSnap: true, deliveryPlatforms: [] },
  { id: 'elrancho', name: 'El Rancho', domain: 'elranchoinc.com', color: '#c8102e', initials: 'ER', locationCount: 5, hasSnap: true, deliveryPlatforms: [] },
  { id: 'sellersbros', name: 'Sellers Bros', domain: 'sellersbros.com', color: '#1a5c2e', initials: 'SB', locationCount: 10, hasSnap: true, deliveryPlatforms: [] },
  { id: 'mitienda', name: 'Mi Tienda', domain: 'heb.com', color: '#cc1c18', initials: 'MT', locationCount: 4, hasSnap: true, deliveryPlatforms: ['Favor'] },

  // === Asian ===
  { id: 'hmart', name: 'H Mart', domain: 'hmart.com', color: '#e4002b', initials: 'HM', locationCount: 3, hasSnap: false, deliveryPlatforms: [] },
  { id: '99ranch', name: '99 Ranch Market', domain: '99ranch.com', color: '#d4161c', initials: '99', locationCount: 3, hasSnap: true, deliveryPlatforms: ['Instacart'] },
  { id: 'viethoa', name: 'Viet Hoa', domain: 'viethoa.com', color: '#cc0000', initials: 'VH', locationCount: 2, hasSnap: true, deliveryPlatforms: [] },
  { id: 'jusgo', name: 'Jusgo Supermarket', domain: 'jusgosupermarket.com', color: '#d42626', initials: 'Js', locationCount: 2, hasSnap: true, deliveryPlatforms: [] },
  { id: 'patel', name: 'Patel Brothers', domain: 'patelbros.com', color: '#ff6600', initials: 'PB', locationCount: 2, hasSnap: true, deliveryPlatforms: [] },

  // === Other ===
  { id: 'randalls', name: 'Randalls', domain: 'randalls.com', color: '#d32f2f', initials: 'Ra', locationCount: 25, hasSnap: true, deliveryPlatforms: ['Instacart', 'Shipt'] },
  { id: 'joevs', name: "Joe V's", domain: 'joevs.com', color: '#cc1c18', initials: 'JV', locationCount: 10, hasSnap: true, deliveryPlatforms: ['Shipt'] },
  { id: 'centralmarket', name: 'Central Market', domain: 'centralmarket.com', color: '#1a3a1a', initials: 'CM', locationCount: 2, hasSnap: true, deliveryPlatforms: ['Shipt'] },
  { id: 'foodtown', name: 'Food Town', domain: 'foodtownstores.com', color: '#e63946', initials: 'FT', locationCount: 10, hasSnap: true, deliveryPlatforms: [] },
  { id: 'savealot', name: 'Save A Lot', domain: 'savealot.com', color: '#ffc107', initials: 'SA', locationCount: 5, hasSnap: true, deliveryPlatforms: [] },
  { id: 'phoenicia', name: 'Phoenicia', domain: 'phoeniciafoods.com', color: '#8b4513', initials: 'Ph', locationCount: 2, hasSnap: true, deliveryPlatforms: [] },
];

/**
 * Get logo URL for a store, with tiered fallback.
 * Returns the best available image source.
 */
export function getStoreLogoUrl(storeId: string, size: number = 64): string {
  const store = HOUSTON_STORES.find(s => s.id === storeId);
  if (!store) return '';

  // Tier 1: Local cached logo (fetched at build time)
  const localPath = `/img/store-logos/${storeId}.png`;
  // At runtime, this file may or may not exist. The <img> onerror
  // handler falls back to tier 2.

  return localPath;
}

/**
 * Brandfetch CDN URL (tier 2 fallback).
 */
export function getBrandfetchUrl(domain: string, size: number = 64): string {
  return `https://cdn.brandfetch.io/${domain}/w/${size}/h/${size}?c=1id_MvNd0Wz`;
}

/**
 * Google Favicon URL (tier 3 fallback — always works).
 */
export function getGoogleFaviconUrl(domain: string, size: number = 128): string {
  return `https://www.google.com/s2/favicons?domain=${domain}&sz=${size}`;
}

/**
 * Generate an SVG data URI for styled initials (tier 4 — legally bulletproof).
 */
export function getInitialsSvg(initials: string, color: string, size: number = 64): string {
  const fontSize = initials.length > 2 ? 20 : 24;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">
    <rect width="${size}" height="${size}" rx="8" fill="${color}"/>
    <text x="50%" y="50%" dominant-baseline="central" text-anchor="middle"
      font-family="system-ui,sans-serif" font-weight="700" font-size="${fontSize}" fill="#fff"
      letter-spacing="0.02em">${initials}</text>
  </svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

/**
 * Get the store info by ID.
 */
export function getStoreById(storeId: string): StoreInfo | undefined {
  return HOUSTON_STORES.find(s => s.id === storeId);
}

/**
 * Trademark disclaimer text (must appear on any page showing logos).
 */
export const TRADEMARK_DISCLAIMER =
  'Store names and logos are trademarks of their respective owners. ' +
  'HackTheCart is not affiliated with or endorsed by any listed retailer.';
