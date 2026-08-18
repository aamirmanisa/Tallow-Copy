// Target Redsky 5-level executor (parallel HTTP, hardened)
// Produces the same directory shape consumed by target_5levels_process.mjs

import fs from 'fs';
import path from 'path';
import https from 'https';
import zlib from 'zlib';
import { fileURLToPath } from 'url';
import { SocksProxyAgent } from 'socks-proxy-agent';

function toInt(raw, fallback, min = Number.MIN_SAFE_INTEGER, max = Number.MAX_SAFE_INTEGER) {
  const n = Number(raw);
  if (!Number.isFinite(n)) return fallback;
  return Math.max(min, Math.min(max, Math.floor(n)));
}

function toBool(raw, fallback = true) {
  if (raw == null) return fallback;
  const v = String(raw).trim().toLowerCase();
  if (['1', 'true', 'yes', 'y', 'on'].includes(v)) return true;
  if (['0', 'false', 'no', 'n', 'off'].includes(v)) return false;
  return fallback;
}

function jitter(maxMs) {
  if (maxMs <= 0) return 0;
  return Math.floor(Math.random() * maxMs);
}

function sleep(ms) {
  return new Promise((r) => setTimeout(r, ms));
}

function tryParseJson(raw) {
  try {
    return JSON.parse(raw);
  } catch {
    return null;
  }
}

function looksLikeJson(raw) {
  const s = String(raw || '').trimStart();
  return s.startsWith('{') || s.startsWith('[');
}

function ungzipIfNeeded(rawBuffer, contentEncoding) {
  const enc = String(contentEncoding || '').toLowerCase();
  if (!enc) return rawBuffer;
  try {
    if (enc.includes('gzip')) return zlib.gunzipSync(rawBuffer);
    if (enc.includes('deflate')) return zlib.inflateSync(rawBuffer);
    if (enc.includes('br')) return zlib.brotliDecompressSync(rawBuffer);
  } catch {
    // Fallback to raw body
  }
  return rawBuffer;
}

function extractProductsFromBody(bodyJson) {
  const candidates = [
    bodyJson?.data?.search?.products,
    bodyJson?.data?.search?.search_response?.products,
    bodyJson?.data?.search?.search_response?.items,
    bodyJson?.data?.products,
    bodyJson?.search?.products,
    bodyJson?.search_response?.products,
    bodyJson?.products,
    bodyJson?.data?.category?.products,
    bodyJson?.data?.plp?.products,
  ];
  for (const c of candidates) {
    if (Array.isArray(c)) return c;
  }
  return [];
}

const KEY = process.env.TARGET_API_KEY || 'ff457966e64d5e877fdbad070f276d18ecec4a01';
const STORE = process.env.TARGET_STORE_ID || '2868';
const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(SCRIPT_DIR, '..', '..');
const DEFAULT_ROOT = path.join(REPO_ROOT, 'infra', 'scripts', 'target_data', '5levels');
const ROOT = path.resolve(process.env.TARGET_OUT_DIR || DEFAULT_ROOT);
const TARGET_LEVEL = String(process.env.TARGET_LEVEL || 'all').toLowerCase();

const BATCH_SAVE_SIZE = toInt(process.env.TARGET_SAVE_BATCH_SIZE, 100, 1, 2000);
const MAX_CONCURRENCY = toInt(process.env.TARGET_MAX_CONCURRENCY, 0, 0, 2000);
const MIN_CONCURRENCY = toInt(process.env.TARGET_MIN_CONCURRENCY, 20, 1, 1000);
const RETRY_MAX = toInt(process.env.TARGET_RETRY_MAX, 4, 0, 12);
const REQUEST_TIMEOUT_MS = toInt(process.env.TARGET_TIMEOUT_MS, 25000, 1500, 120000);
const BACKOFF_BASE_MS = toInt(process.env.TARGET_BACKOFF_BASE_MS, 220, 10, 15000);
const BACKOFF_MAX_MS = toInt(process.env.TARGET_BACKOFF_MAX_MS, 5000, 50, 120000);
const BATCH_GAP_MS = toInt(process.env.TARGET_BATCH_GAP_MS, 45, 0, 30000);
const BLOCK_COOLDOWN_MS = toInt(process.env.TARGET_BLOCK_COOLDOWN_MS, 1600, 0, 120000);
const FAILURE_SAMPLE_LIMIT = toInt(process.env.TARGET_FAILURE_SAMPLE_LIMIT, 3000, 0, 1000000);
const AUTO_THROTTLE = toBool(process.env.TARGET_AUTO_THROTTLE, true);
const VERBOSE = toBool(process.env.TARGET_VERBOSE, false);

const RETRYABLE_STATUSES = new Set([0, 403, 408, 409, 425, 429, 500, 502, 503, 504, 520, 522, 524]);
const BLOCKY_STATUSES = new Set([403, 429]);

const UAS = [
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36',
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36',
  'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36',
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36',
];
const ACCEPT_LANGS = [
  'en-US,en;q=0.9',
  'en-US,en;q=0.8',
  'en-US,en;q=0.9,es;q=0.6',
  'en-GB,en;q=0.9',
];
let uaIdx = 0;
let langIdx = 0;
const nextUA = () => UAS[(uaIdx++) % UAS.length];
const nextLang = () => ACCEPT_LANGS[(langIdx++) % ACCEPT_LANGS.length];

const LEVELS = [
  { id: 1, name: 'L1_SCOUT', termLimit: 80, pageOffsets: [24], categoryPages: 0, concurrency: 40 },
  { id: 2, name: 'L2_WARM', termLimit: 180, pageOffsets: [24, 48], categoryPages: 0, concurrency: 80 },
  { id: 3, name: 'L3_COOL', termLimit: 320, pageOffsets: [24, 48, 72], categoryPages: 10, concurrency: 160 },
  { id: 4, name: 'L4_PRIME', termLimit: 0, pageOffsets: [24, 48, 72, 96], categoryPages: 20, concurrency: 300 },
  { id: 5, name: 'L5_MAX', termLimit: 0, pageOffsets: [24, 48, 72, 96, 120, 144, 168, 192, 216, 240, 264, 288, 312, 336, 360, 384, 408, 432, 456, 480, 504, 528, 552, 576], categoryPages: 200, concurrency: 500 },
];

const DIRECT_AGENT = new https.Agent({
  keepAlive: true,
  keepAliveMsecs: 1000,
  maxSockets: 4096,
  maxFreeSockets: 512,
});

function loadProxyPool() {
  const rawEnv = String(process.env.TARGET_PROXY_URLS || '');
  const filePath = process.env.TARGET_PROXY_FILE ? path.resolve(process.env.TARGET_PROXY_FILE) : '';
  let rawFile = '';
  if (filePath) {
    try {
      rawFile = fs.readFileSync(filePath, 'utf8');
    } catch (err) {
      console.warn(`Proxy file read failed: ${filePath} (${String(err?.message || err)})`);
    }
  }

  const tokens = `${rawEnv}\n${rawFile}`
    .split(/[\r\n,;\t ]+/)
    .map((x) => x.trim())
    .filter(Boolean);

  const dedup = [...new Set(tokens)];
  const pool = [];
  for (const proxyUrl of dedup) {
    const proto = proxyUrl.toLowerCase();
    if (!proto.startsWith('socks4://') && !proto.startsWith('socks4a://') && !proto.startsWith('socks5://') && !proto.startsWith('socks5h://') && !proto.startsWith('socks://')) {
      console.warn(`Skipping unsupported proxy protocol (socks only): ${proxyUrl}`);
      continue;
    }
    try {
      const agent = new SocksProxyAgent(proxyUrl, {
        keepAlive: true,
        maxSockets: 512,
      });
      pool.push({
        proxy: proxyUrl,
        agent,
        ok: 0,
        fail: 0,
        blocked: 0,
        cooldown_until: 0,
      });
    } catch (err) {
      console.warn(`Proxy init failed: ${proxyUrl} (${String(err?.message || err)})`);
    }
  }
  return pool;
}

const PROXY_POOL = loadProxyPool();
let proxyCursor = 0;

function pickProxy() {
  if (!PROXY_POOL.length) return null;
  const now = Date.now();
  for (let i = 0; i < PROXY_POOL.length; i += 1) {
    const idx = (proxyCursor++) % PROXY_POOL.length;
    const p = PROXY_POOL[idx];
    if (p.cooldown_until <= now) return p;
  }
  const idx = proxyCursor++ % PROXY_POOL.length;
  return PROXY_POOL[idx];
}

function recordProxyOutcome(proxyRef, { blocked, ok }) {
  if (!proxyRef) return;
  if (ok) {
    proxyRef.ok += 1;
    return;
  }
  proxyRef.fail += 1;
  if (blocked) {
    proxyRef.blocked += 1;
    proxyRef.cooldown_until = Date.now() + BLOCK_COOLDOWN_MS + jitter(800);
  }
}

function classifyBlocked(status, body) {
  if (BLOCKY_STATUSES.has(Number(status || 0))) return true;
  const s = String(body || '').toLowerCase();
  if (!s) return false;
  return (
    s.includes('captcha') ||
    s.includes('verify you are human') ||
    s.includes('verify you\'re a human') ||
    s.includes('access denied') ||
    s.includes('automated access') ||
    s.includes('temporarily unavailable') ||
    s.includes('robot')
  );
}

function retryDelayMs(attempt, blocked) {
  const exp = Math.min(BACKOFF_MAX_MS, BACKOFF_BASE_MS * (2 ** Math.max(0, attempt - 1)));
  const extra = blocked ? BLOCK_COOLDOWN_MS : 0;
  return exp + extra + jitter(220);
}

function buildHeaders() {
  return {
    Accept: 'application/json,text/plain,*/*',
    'Accept-Language': nextLang(),
    'Accept-Encoding': 'gzip, deflate, br',
    'User-Agent': nextUA(),
    DNT: '1',
    Referer: 'https://www.target.com/',
    Origin: 'https://www.target.com',
    Connection: 'keep-alive',
  };
}

function httpGetText(url, { timeoutMs, headers, agent }) {
  return new Promise((resolve, reject) => {
    const u = new URL(url);
    const req = https.request({
      protocol: u.protocol,
      hostname: u.hostname,
      port: u.port ? Number(u.port) : 443,
      path: `${u.pathname}${u.search}`,
      method: 'GET',
      headers,
      agent: agent || DIRECT_AGENT,
      timeout: timeoutMs,
    }, (res) => {
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('end', () => {
        const raw = chunks.length ? Buffer.concat(chunks) : Buffer.alloc(0);
        const inflated = ungzipIfNeeded(raw, res.headers['content-encoding']);
        const body = inflated.toString('utf8');
        resolve({
          status: Number(res.statusCode || 0),
          body,
          headers: res.headers,
          bytes: raw.byteLength,
        });
      });
    });
    req.on('timeout', () => {
      req.destroy(new Error(`timeout after ${timeoutMs}ms`));
    });
    req.on('error', reject);
    req.end();
  });
}

async function fetchWithRetry(url) {
  let attempts = 0;
  let last = { status: 0, body: '', error: 'unknown' };
  const started = Date.now();

  while (attempts <= RETRY_MAX) {
    attempts += 1;
    const proxyRef = pickProxy();
    const agent = proxyRef?.agent || DIRECT_AGENT;
    let status = 0;
    let body = '';
    let bytes = 0;
    let error = '';

    try {
      const res = await httpGetText(url, {
        timeoutMs: REQUEST_TIMEOUT_MS,
        headers: buildHeaders(),
        agent,
      });
      status = res.status;
      body = res.body;
      bytes = res.bytes;
    } catch (err) {
      error = String(err?.message || err);
    }

    const blocked = classifyBlocked(status, body);
    const ok = status === 200 && looksLikeJson(body) && !blocked;
    recordProxyOutcome(proxyRef, { blocked, ok });

    if (ok) {
      return {
        status,
        url,
        body,
        attempts,
        blocked,
        bytes,
        elapsed_ms: Date.now() - started,
        proxy: proxyRef?.proxy || null,
      };
    }

    const retryable = RETRYABLE_STATUSES.has(status) || blocked || !looksLikeJson(body) || !status || Boolean(error);
    last = {
      status,
      body,
      error: error || (blocked ? 'blocked' : retryable ? 'retryable' : 'non_retryable'),
      proxy: proxyRef?.proxy || null,
      blocked,
      bytes,
    };
    if (!retryable || attempts > RETRY_MAX) break;
    await sleep(retryDelayMs(attempts, blocked));
  }

  return {
    status: Number(last.status || 0),
    url,
    body: String(last.body || ''),
    error: String(last.error || 'failed'),
    attempts,
    blocked: Boolean(last.blocked),
    bytes: Number(last.bytes || 0),
    elapsed_ms: Date.now() - started,
    proxy: last.proxy || null,
  };
}

function buildTerms() {
  const all = [];
  const letters = 'abcdefghijklmnopqrstuvwxyz'.split('');
  all.push(...letters);

  const starters = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'r', 's', 't', 'u', 'v', 'w', 'y', 'z'];
  const vowels = ['a', 'e', 'i', 'o', 'u'];
  for (const s of starters) for (const v of vowels) all.push(s + v);

  all.push(...[
    'bl', 'br', 'ch', 'cl', 'cr', 'dr', 'fl', 'fr', 'gl', 'gr',
    'pl', 'pr', 'sc', 'sh', 'sk', 'sl', 'sm', 'sn', 'sp', 'st',
    'sw', 'th', 'tr', 'tw', 'wh', 'wr', 'qu', 'ph', 'kn', 'gn',
  ]);

  all.push(...[
    'milk', 'cheese', 'yogurt', 'butter', 'eggs', 'cream cheese',
    'sour cream', 'cottage cheese', 'heavy cream', 'half and half',
    'almond milk', 'oat milk', 'whipped cream', 'string cheese',
    'shredded cheese', 'cream', 'eggnog', 'buttermilk',
    'chicken', 'beef', 'pork', 'turkey', 'bacon', 'sausage',
    'ground beef', 'chicken breast', 'steak', 'ham', 'hot dogs',
    'lunch meat', 'deli meat', 'ground turkey', 'ribs', 'roast',
    'lamb', 'brisket', 'meatballs', 'pepperoni', 'salami',
    'shrimp', 'salmon', 'tuna', 'tilapia', 'crab', 'lobster',
    'fish', 'cod', 'catfish', 'fish sticks',
    'apple', 'banana', 'orange', 'strawberry', 'blueberry',
    'grape', 'watermelon', 'lemon', 'lime', 'avocado',
    'tomato', 'potato', 'onion', 'garlic', 'lettuce',
    'spinach', 'broccoli', 'carrot', 'celery', 'cucumber',
    'pepper', 'mushroom', 'corn', 'green beans', 'asparagus',
    'sweet potato', 'zucchini', 'cauliflower', 'cabbage', 'kale',
    'cilantro', 'jalapeno', 'ginger', 'basil', 'mango',
    'pineapple', 'peach', 'pear', 'cherry', 'raspberry',
    'blackberry', 'cantaloupe', 'honeydew',
    'bread', 'tortilla', 'bagel', 'muffin', 'croissant',
    'buns', 'rolls', 'english muffin', 'pita', 'naan',
    'sourdough', 'wheat bread', 'white bread', 'cake',
    'donuts', 'pie', 'cookies', 'brownies',
    'rice', 'pasta', 'cereal', 'oatmeal', 'flour',
    'sugar', 'salt', 'pepper spice', 'olive oil', 'vegetable oil',
    'cooking spray', 'vinegar', 'soy sauce', 'hot sauce',
    'ketchup', 'mustard', 'mayonnaise', 'salsa', 'bbq sauce',
    'peanut butter', 'jelly', 'honey', 'syrup', 'nutella',
    'canned tomatoes', 'canned beans', 'canned corn', 'canned soup',
    'chicken broth', 'tomato sauce', 'tomato paste', 'coconut milk',
    'beans', 'lentils', 'quinoa', 'couscous',
    'chips', 'crackers', 'pretzels', 'popcorn', 'nuts',
    'trail mix', 'granola bars', 'fruit snacks', 'jerky',
    'goldfish', 'cheez-it', 'doritos', 'lays', 'ruffles',
    'tortilla chips', 'salsa chips', 'rice cakes',
    'frozen pizza', 'ice cream', 'frozen vegetables', 'frozen fruit',
    'frozen chicken', 'frozen shrimp', 'frozen waffles', 'popsicles',
    'frozen meals', 'frozen burritos', 'frozen fries', 'frozen fish',
    'gelato', 'sorbet', 'frozen breakfast',
    'water', 'soda', 'juice', 'coffee', 'tea',
    'sparkling water', 'energy drink', 'sports drink', 'lemonade',
    'apple juice', 'orange juice', 'coconut water', 'kombucha',
    'creamer', 'k-cups', 'cold brew', 'iced tea',
    'pancake mix', 'waffle mix', 'granola', 'protein bar',
    'breakfast sausage', 'hashbrowns',
    'ranch', 'italian dressing', 'caesar dressing', 'balsamic',
    'sriracha', 'teriyaki', 'worcestershire', 'cayenne',
    'cinnamon', 'cumin', 'paprika', 'oregano', 'chili powder',
    'garlic powder', 'onion powder', 'black pepper', 'seasoning',
    'taco seasoning', 'italian seasoning',
    'baby food', 'baby formula', 'diapers', 'baby wipes',
    'kids snacks', 'juice boxes', 'lunchables',
    'paper towels', 'toilet paper', 'napkins', 'trash bags',
    'aluminum foil', 'plastic wrap', 'ziploc bags', 'paper plates',
    'dish soap', 'laundry detergent', 'bleach', 'cleaning spray',
    'sponge', 'dryer sheets',
    'shampoo', 'conditioner', 'body wash', 'soap', 'toothpaste',
    'toothbrush', 'deodorant', 'lotion', 'sunscreen', 'razors',
    'floss', 'mouthwash',
    'dog food', 'cat food', 'cat litter', 'dog treats', 'pet food',
    'vitamins', 'ibuprofen', 'tylenol', 'allergy medicine', 'bandages', 'first aid',
    'good gather', 'market pantry', 'favorite day', 'up and up',
    'kindfull', 'threshold', 'smartly',
    'coca cola', 'pepsi', 'gatorade', 'nestle', 'kraft',
    'general mills', 'kelloggs', 'frito lay', 'nabisco',
    'oscar mayer', 'tyson', 'perdue', 'hormel',
    'organic', 'gluten free', 'vegan', 'keto', 'sugar free',
    'plant based', 'non gmo', 'whole grain', 'low sodium', 'high protein',
  ]);
  return all;
}

function buildUrlsForLevel(level, terms) {
  const base = 'https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2';
  const categoryBase = `${base}?key=${KEY}&channel=WEB&count=24&store_id=${STORE}&pricing_store_id=${STORE}&default_purchasability_filter=true&visitor_id=5lvl_category&category=5xt1a&page=%2Fc%2Fgrocery%2F-%2FN-5xt1a`;
  const selected = level.termLimit > 0 ? terms.slice(0, level.termLimit) : [...terms];

  const urls = [];
  let i = 0;
  for (const term of selected) {
    const q = encodeURIComponent(term);
    urls.push(`${base}?key=${KEY}&channel=WEB&count=24&store_id=${STORE}&pricing_store_id=${STORE}&default_purchasability_filter=true&visitor_id=lv${level.id}_${i}&keyword=${q}&page=%2Fs%2F${q}&offset=0`);
    for (const offset of level.pageOffsets) {
      urls.push(`${base}?key=${KEY}&channel=WEB&count=24&store_id=${STORE}&pricing_store_id=${STORE}&default_purchasability_filter=true&visitor_id=lv${level.id}_pg_${i}&keyword=${q}&page=%2Fs%2F${q}&offset=${offset}`);
    }
    i += 1;
  }

  for (let p = 0; p < level.categoryPages; p += 1) {
    urls.push(`${categoryBase}&offset=${p * 24}`);
  }

  return { selectedTerms: selected, urls };
}

async function fetchChunk(urls, concurrency) {
  const out = new Array(urls.length);
  let idx = 0;
  const workers = Array.from({ length: Math.min(concurrency, urls.length) }, async () => {
    while (true) {
      const cur = idx++;
      if (cur >= urls.length) return;
      const url = urls[cur];
      out[cur] = await fetchWithRetry(url);
    }
  });
  await Promise.all(workers);
  return out;
}

function tuneConcurrency({ current, cap, floor, blockRate, failRate }) {
  if (!AUTO_THROTTLE) return current;
  const minConc = Math.min(Math.max(1, floor), Math.max(1, cap));
  if (blockRate >= 0.45 || failRate >= 0.55) {
    return Math.max(minConc, Math.floor(current * 0.55));
  }
  if (blockRate >= 0.30 || failRate >= 0.40) {
    return Math.max(minConc, Math.floor(current * 0.70));
  }
  if (blockRate >= 0.15 || failRate >= 0.25) {
    return Math.max(minConc, Math.floor(current * 0.85));
  }
  if (blockRate <= 0.04 && failRate <= 0.10 && current < cap) {
    return Math.min(cap, current + Math.max(5, Math.floor(cap * 0.05)));
  }
  return current;
}

async function runLevel(level, terms) {
  const levelDir = path.join(ROOT, `level_${level.id}`);
  fs.mkdirSync(levelDir, { recursive: true });

  const { selectedTerms, urls } = buildUrlsForLevel(level, terms);
  const tcinSet = new Set();
  const failedSamples = [];
  let ok = 0;
  let fail = 0;
  let blocked = 0;
  let rowsSeen = 0;
  let bytes = 0;
  let batchNum = 0;
  let attemptsTotal = 0;

  const configuredConcurrency = MAX_CONCURRENCY > 0
    ? Math.min(level.concurrency, MAX_CONCURRENCY)
    : level.concurrency;
  let dynamicConcurrency = configuredConcurrency;

  console.log(`Level ${level.id} ${level.name}: terms=${selectedTerms.length} queries=${urls.length} concurrency=${configuredConcurrency}`);
  for (let i = 0; i < urls.length; i += BATCH_SAVE_SIZE) {
    const chunk = urls.slice(i, i + BATCH_SAVE_SIZE);
    const responses = await fetchChunk(chunk, dynamicConcurrency);
    batchNum += 1;

    fs.writeFileSync(
      path.join(levelDir, `responses_batch_${batchNum}.json`),
      JSON.stringify(responses)
    );

    let batchOk = 0;
    let batchFail = 0;
    let batchBlocked = 0;
    for (const r of responses) {
      attemptsTotal += Number(r.attempts || 1);
      if (r.status === 200 && !r.blocked && looksLikeJson(r.body)) {
        batchOk += 1;
        ok += 1;
        bytes += Number(r.bytes || Buffer.byteLength(r.body || '', 'utf8'));
        const parsed = tryParseJson(r.body);
        if (parsed) {
          const products = extractProductsFromBody(parsed);
          rowsSeen += products.length;
          for (const p of products) {
            if (p?.tcin) tcinSet.add(String(p.tcin));
          }
        } else {
          batchFail += 1;
          fail += 1;
        }
      } else {
        batchFail += 1;
        fail += 1;
        if (r.blocked) {
          batchBlocked += 1;
          blocked += 1;
        }
        if (failedSamples.length < FAILURE_SAMPLE_LIMIT) {
          failedSamples.push({
            status: r.status,
            error: r.error || null,
            attempts: r.attempts || 1,
            blocked: Boolean(r.blocked),
            proxy: r.proxy || null,
            url: r.url,
            body_preview: String(r.body || '').slice(0, 320),
          });
        }
      }
    }

    const totalBatch = Math.max(1, responses.length);
    const batchBlockRate = batchBlocked / totalBatch;
    const batchFailRate = batchFail / totalBatch;
    const tuned = tuneConcurrency({
      current: dynamicConcurrency,
      cap: configuredConcurrency,
      floor: MIN_CONCURRENCY,
      blockRate: batchBlockRate,
      failRate: batchFailRate,
    });

    if (VERBOSE && tuned !== dynamicConcurrency) {
      console.log(`  throttle adjust: ${dynamicConcurrency} -> ${tuned} (blockRate=${batchBlockRate.toFixed(2)} failRate=${batchFailRate.toFixed(2)})`);
    }
    dynamicConcurrency = tuned;

    if (batchNum % 5 === 0 || batchNum === 1) {
      console.log(`  batch=${batchNum} ok=${ok} fail=${fail} blocked=${blocked} unique_tcins=${tcinSet.size} conc=${dynamicConcurrency}`);
    }

    const gap = BATCH_GAP_MS + (batchBlockRate >= 0.2 ? BLOCK_COOLDOWN_MS : 0);
    if (gap > 0) await sleep(gap);
  }

  const manifest = [...tcinSet];
  fs.writeFileSync(path.join(levelDir, 'tcin_manifest.json'), JSON.stringify(manifest));
  fs.writeFileSync(path.join(levelDir, 'failed_samples.json'), JSON.stringify(failedSamples, null, 2));

  const summary = {
    level: level.id,
    level_name: level.name,
    store_id: STORE,
    api: 'target_redsky_json_plp_search_v2',
    search_terms: selectedTerms.length,
    page_offsets: level.pageOffsets,
    category_pages: level.categoryPages,
    concurrency: configuredConcurrency,
    final_concurrency: dynamicConcurrency,
    total_queries: urls.length,
    ok,
    fail,
    blocked,
    avg_attempts_per_query: Number((attemptsTotal / Math.max(1, urls.length)).toFixed(3)),
    rows_seen: rowsSeen,
    unique_tcins: manifest.length,
    total_bytes: bytes,
    proxies_loaded: PROXY_POOL.length,
    meets_60k_goal: manifest.length >= 60000,
    scraped_at: new Date().toISOString(),
  };
  fs.writeFileSync(path.join(levelDir, 'level_summary.json'), JSON.stringify(summary, null, 2));

  return summary;
}

function proxyPoolSummary() {
  return PROXY_POOL.map((p) => ({
    proxy: p.proxy,
    ok: p.ok,
    fail: p.fail,
    blocked: p.blocked,
    cooldown_until: p.cooldown_until ? new Date(p.cooldown_until).toISOString() : null,
  }));
}

async function main() {
  fs.mkdirSync(ROOT, { recursive: true });
  const terms = buildTerms();
  console.log(`Term universe: ${terms.length}`);
  console.log(`Retry max=${RETRY_MAX} timeout=${REQUEST_TIMEOUT_MS}ms auto_throttle=${AUTO_THROTTLE} proxies=${PROXY_POOL.length}`);

  const selectedLevels = TARGET_LEVEL === 'all'
    ? LEVELS
    : LEVELS.filter((l) => String(l.id) === TARGET_LEVEL);

  if (selectedLevels.length === 0) {
    throw new Error(`Invalid TARGET_LEVEL=${TARGET_LEVEL}`);
  }

  const summaries = [];
  for (const level of selectedLevels) {
    const summary = await runLevel(level, terms);
    summaries.push(summary);
  }

  const final = {
    generated_at: new Date().toISOString(),
    root: ROOT,
    settings: {
      target_level: TARGET_LEVEL,
      store_id: STORE,
      retry_max: RETRY_MAX,
      timeout_ms: REQUEST_TIMEOUT_MS,
      batch_size: BATCH_SAVE_SIZE,
      batch_gap_ms: BATCH_GAP_MS,
      auto_throttle: AUTO_THROTTLE,
      max_concurrency_override: MAX_CONCURRENCY,
      min_concurrency: MIN_CONCURRENCY,
      proxy_count: PROXY_POOL.length,
    },
    levels: summaries,
    proxy_pool: proxyPoolSummary(),
  };

  fs.writeFileSync(path.join(ROOT, 'levels_summary.json'), JSON.stringify(final, null, 2));
  console.log('Done.');
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
