#!/usr/bin/env node
/**
 * Build-time logo fetcher for HackTheCart.
 *
 * Fetches store logos from Brandfetch CDN → Google Favicon → generates
 * styled initials SVG. Caches results in public/img/store-logos/ so the
 * Astro build serves them as static assets with zero runtime API calls.
 *
 * Run: node hackthecart/web/scripts/fetch-logos.mjs
 * Schedule: once during CI/CD build, or manually when adding new stores.
 */

import { writeFileSync, mkdirSync, existsSync } from 'fs';
import { join } from 'path';

const OUT_DIR = join(import.meta.dirname, '..', 'public', 'img', 'store-logos');
mkdirSync(OUT_DIR, { recursive: true });

const STORES = [
  { id: 'heb', domain: 'heb.com', color: '#cc1c18', initials: 'HEB' },
  { id: 'kroger', domain: 'kroger.com', color: '#1952a0', initials: 'Kr' },
  { id: 'walmart', domain: 'walmart.com', color: '#0071dc', initials: 'Wm' },
  { id: 'target', domain: 'target.com', color: '#cc0000', initials: 'Tg' },
  { id: 'aldi', domain: 'aldi.us', color: '#00447c', initials: 'Al' },
  { id: 'sams', domain: 'samsclub.com', color: '#006747', initials: 'SC' },
  { id: 'costco', domain: 'costco.com', color: '#e31837', initials: 'Co' },
  { id: 'wholefoods', domain: 'wholefoodsmarket.com', color: '#004e2a', initials: 'WF' },
  { id: 'sprouts', domain: 'sprouts.com', color: '#4c8c2b', initials: 'Sp' },
  { id: 'traderjoes', domain: 'traderjoes.com', color: '#b8292f', initials: 'TJ' },
  { id: 'fiesta', domain: 'fiestamart.com', color: '#e6332a', initials: 'FM' },
  { id: 'lamichoacana', domain: 'lamichoacanameatmarket.com', color: '#d4421e', initials: 'LM' },
  { id: 'elrancho', domain: 'elranchoinc.com', color: '#c8102e', initials: 'ER' },
  { id: 'sellersbros', domain: 'sellersbros.com', color: '#1a5c2e', initials: 'SB' },
  { id: 'mitienda', domain: 'heb.com', color: '#cc1c18', initials: 'MT' },
  { id: 'hmart', domain: 'hmart.com', color: '#e4002b', initials: 'HM' },
  { id: '99ranch', domain: '99ranch.com', color: '#d4161c', initials: '99' },
  { id: 'viethoa', domain: 'viethoa.com', color: '#cc0000', initials: 'VH' },
  { id: 'jusgo', domain: 'jusgosupermarket.com', color: '#d42626', initials: 'Js' },
  { id: 'patel', domain: 'patelbros.com', color: '#ff6600', initials: 'PB' },
  { id: 'randalls', domain: 'randalls.com', color: '#d32f2f', initials: 'Ra' },
  { id: 'joevs', domain: 'joevs.com', color: '#cc1c18', initials: 'JV' },
  { id: 'centralmarket', domain: 'centralmarket.com', color: '#1a3a1a', initials: 'CM' },
  { id: 'foodtown', domain: 'foodtownstores.com', color: '#e63946', initials: 'FT' },
  { id: 'savealot', domain: 'savealot.com', color: '#ffc107', initials: 'SA' },
  { id: 'phoenicia', domain: 'phoeniciafoods.com', color: '#8b4513', initials: 'Ph' },
];

function generateInitialsSvg(initials, color, size = 128) {
  const fontSize = initials.length > 2 ? 40 : 48;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">
  <rect width="${size}" height="${size}" rx="12" fill="${color}"/>
  <text x="50%" y="50%" dominant-baseline="central" text-anchor="middle"
    font-family="system-ui,-apple-system,sans-serif" font-weight="700" font-size="${fontSize}" fill="#fff"
    letter-spacing="0.02em">${initials}</text>
</svg>`;
}

async function fetchLogo(store) {
  const outPath = join(OUT_DIR, `${store.id}.png`);

  // Skip if already cached
  if (existsSync(outPath)) {
    console.log(`  [cached] ${store.id}`);
    return;
  }

  // Tier 1: Brandfetch CDN
  try {
    const url = `https://cdn.brandfetch.io/${store.domain}/w/128/h/128`;
    const resp = await fetch(url, { signal: AbortSignal.timeout(8000) });
    if (resp.ok) {
      const buf = Buffer.from(await resp.arrayBuffer());
      if (buf.length > 500) { // Skip tiny/empty responses
        writeFileSync(outPath, buf);
        console.log(`  [brandfetch] ${store.id} (${buf.length} bytes)`);
        return;
      }
    }
  } catch (e) {
    // Fall through
  }

  // Tier 2: Google Favicon
  try {
    const url = `https://www.google.com/s2/favicons?domain=${store.domain}&sz=128`;
    const resp = await fetch(url, { signal: AbortSignal.timeout(8000) });
    if (resp.ok) {
      const buf = Buffer.from(await resp.arrayBuffer());
      if (buf.length > 200) {
        writeFileSync(outPath, buf);
        console.log(`  [favicon] ${store.id} (${buf.length} bytes)`);
        return;
      }
    }
  } catch (e) {
    // Fall through
  }

  // Tier 3: Generate initials SVG and save as SVG (rename to .png for consistency,
  // or save as .svg and update the component). We'll save as SVG.
  const svgPath = join(OUT_DIR, `${store.id}.svg`);
  const svg = generateInitialsSvg(store.initials, store.color);
  writeFileSync(svgPath, svg);
  // Also write a .png placeholder marker so the component knows to use initials
  writeFileSync(outPath, Buffer.alloc(0));
  console.log(`  [initials] ${store.id} (SVG generated)`);
}

async function main() {
  console.log(`Fetching logos for ${STORES.length} Houston stores...`);
  console.log(`Output: ${OUT_DIR}\n`);

  for (const store of STORES) {
    await fetchLogo(store);
    // Rate limit: 200ms between requests to be polite
    await new Promise(r => setTimeout(r, 200));
  }

  console.log(`\nDone. Logos cached in ${OUT_DIR}`);
  console.log('Run "astro build" to include them in the static build.');
}

main().catch(console.error);
