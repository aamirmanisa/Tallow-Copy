/**
 * Multi-store parallel grocery scraper using Playwright.
 * Scrapes real product data (name, brand, price, image, size, UPC) from
 * Houston grocery store websites. Runs multiple browser contexts simultaneously.
 *
 * Usage: node scrape_stores.mjs
 * Output: /tmp/scraped_products.json
 */
import { chromium } from 'playwright-core';
import { writeFileSync } from 'fs';

const CATEGORIES = ['milk', 'eggs', 'bread', 'chicken', 'beef', 'rice', 'pasta', 'cheese', 'yogurt', 'butter', 'cereal', 'juice', 'chips', 'vegetables', 'fruit', 'beans', 'oil', 'peanut butter', 'bacon', 'salmon', 'ketchup', 'ice cream', 'coffee', 'tortilla', 'potatoes', 'onion', 'garlic', 'tomatoes', 'avocado', 'banana', 'broccoli', 'carrots'];

const STORES = [
  {
    id: 'heb', name: 'H-E-B',
    searchUrl: (q) => `https://www.heb.com/search?q=${encodeURIComponent(q)}`,
    extract: async (page) => {
      await page.waitForTimeout(4000);
      await page.evaluate(() => window.scrollBy(0, 3000));
      await page.waitForTimeout(2000);
      return page.evaluate(() => {
        const products = [];
        // H-E-B renders product cards with specific data attributes
        document.querySelectorAll('[class*="product"], [class*="Product"]').forEach(el => {
          const img = el.querySelector('img');
          const name = el.querySelector('[class*="title"], [class*="name"], h2, h3, a[href*="product"]');
          const price = el.querySelector('[class*="price"]');
          const size = el.querySelector('[class*="unit"], [class*="size"]');
          if (name && name.textContent.trim().length > 3 && img?.src?.includes('heb.com')) {
            products.push({
              name: name.textContent.trim().substring(0, 100),
              price: price ? price.textContent.trim().replace(/[^$0-9.]/g, ' ').trim().split(' ')[0] : '',
              image: img.src.split('?')[0],
              size: size ? size.textContent.trim() : '',
            });
          }
        });
        return products;
      });
    }
  },
  {
    id: 'kroger', name: 'Kroger',
    searchUrl: (q) => `https://www.kroger.com/search?query=${encodeURIComponent(q)}&searchType=default_search`,
    extract: async (page) => {
      await page.waitForTimeout(5000);
      return page.evaluate(() => {
        const products = [];
        document.querySelectorAll('[data-testid="ProductCard"], [class*="ProductCard"], [class*="product-card"]').forEach(el => {
          const img = el.querySelector('img');
          const name = el.querySelector('[class*="Description"], [class*="title"], [data-testid="product-title"]');
          const price = el.querySelector('[class*="Price"], [data-testid="product-price"]');
          const size = el.querySelector('[class*="Size"], [class*="size"]');
          if (name && name.textContent.trim().length > 3) {
            products.push({
              name: name.textContent.trim().substring(0, 100),
              price: price ? price.textContent.trim().replace(/[^$0-9.]/g, ' ').trim().split(' ')[0] : '',
              image: img ? img.src.split('?')[0] : '',
              size: size ? size.textContent.trim() : '',
            });
          }
        });
        return products;
      });
    }
  },
  {
    id: 'walmart', name: 'Walmart',
    searchUrl: (q) => `https://www.walmart.com/search?q=${encodeURIComponent(q)}&cat_id=976759`,
    extract: async (page) => {
      await page.waitForTimeout(5000);
      return page.evaluate(() => {
        const products = [];
        document.querySelectorAll('[data-item-id], [class*="product-tile"], [class*="search-result"]').forEach(el => {
          const img = el.querySelector('img');
          const name = el.querySelector('[data-automation-id="product-title"], span[data-automation-id], a[class*="product-title"]');
          const price = el.querySelector('[data-automation-id="product-price"], [class*="price-current"]');
          if (name && name.textContent.trim().length > 3) {
            products.push({
              name: name.textContent.trim().substring(0, 100),
              price: price ? price.textContent.trim().replace(/[^$0-9.]/g, ' ').trim().split(' ')[0] : '',
              image: img ? img.src.split('?')[0] : '',
              size: '',
            });
          }
        });
        return products;
      });
    }
  },
  {
    id: 'target', name: 'Target',
    searchUrl: (q) => `https://www.target.com/s?searchTerm=${encodeURIComponent(q)}&category=5xt1a`,
    extract: async (page) => {
      await page.waitForTimeout(5000);
      return page.evaluate(() => {
        const products = [];
        document.querySelectorAll('[data-test="product-card"], [class*="ProductCard"]').forEach(el => {
          const img = el.querySelector('img');
          const name = el.querySelector('a[class*="Link"], [data-test="product-title"]');
          const price = el.querySelector('[data-test="current-price"]');
          if (name && name.textContent.trim().length > 3) {
            products.push({
              name: name.textContent.trim().substring(0, 100),
              price: price ? price.textContent.trim().split(' ')[0] : '',
              image: img ? img.src.split('?')[0] : '',
              size: '',
            });
          }
        });
        return products;
      });
    }
  },
  {
    id: 'traderjoes', name: "Trader Joe's",
    searchUrl: (q) => `https://www.traderjoes.com/home/search?q=${encodeURIComponent(q)}&section=products`,
    extract: async (page) => {
      await page.waitForTimeout(5000);
      return page.evaluate(() => {
        const products = [];
        document.querySelectorAll('[class*="SearchResultCard"], [class*="ProductCard"], article').forEach(el => {
          const img = el.querySelector('img');
          const name = el.querySelector('h2, h3, [class*="title"]');
          const price = el.querySelector('[class*="price"]');
          if (name && name.textContent.trim().length > 3) {
            products.push({
              name: name.textContent.trim().substring(0, 100),
              price: price ? price.textContent.trim() : '',
              image: img ? img.src.split('?')[0] : '',
              size: '',
            });
          }
        });
        return products;
      });
    }
  },
];

async function scrapeStore(browser, store, categories) {
  const context = await browser.newContext({
    userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
    viewport: { width: 1280, height: 720 },
  });
  const page = await context.newPage();
  const allProducts = [];

  for (const cat of categories) {
    try {
      console.log(`  [${store.id}] Searching: ${cat}`);
      await page.goto(store.searchUrl(cat), { waitUntil: 'domcontentloaded', timeout: 20000 });
      const products = await store.extract(page);
      for (const p of products) {
        p.store_id = store.id;
        p.store_name = store.name;
        p.category = cat;
      }
      allProducts.push(...products);
      console.log(`  [${store.id}] ${cat}: ${products.length} products`);
      // Rate limit
      await page.waitForTimeout(2000);
    } catch (e) {
      console.log(`  [${store.id}] ${cat}: ERROR ${e.message?.substring(0, 50)}`);
    }
  }

  await context.close();
  return allProducts;
}

async function main() {
  console.log(`Launching browser with ${STORES.length} store scrapers...`);
  const browser = await chromium.launch({
    headless: true,
    executablePath: 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  });

  // Run all stores in parallel
  const results = await Promise.all(
    STORES.map(store => scrapeStore(browser, store, CATEGORIES))
  );

  const allProducts = results.flat();
  console.log(`\nTotal products scraped: ${allProducts.length}`);

  // Deduplicate by name+store
  const seen = new Set();
  const unique = allProducts.filter(p => {
    const key = `${p.store_id}:${p.name}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  console.log(`Unique products: ${unique.length}`);

  // Save to file
  writeFileSync('/tmp/scraped_products.json', JSON.stringify(unique, null, 2));
  console.log('Saved to /tmp/scraped_products.json');

  // Print summary per store
  const byStore = {};
  for (const p of unique) {
    byStore[p.store_id] = (byStore[p.store_id] || 0) + 1;
  }
  console.log('\nPer-store counts:');
  for (const [store, count] of Object.entries(byStore)) {
    console.log(`  ${store}: ${count}`);
  }

  await browser.close();
}

main().catch(console.error);
