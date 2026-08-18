// Process Target 5-level Tallow scrape batches
// Input:  hackthecart/infra/scripts/target_data/5levels/level_*/responses_batch_*.json
// Output: hackthecart/infra/scripts/target_data/5levels/level_*/products.json + products.csv
//         hackthecart/infra/scripts/target_data/5levels/levels_processed_summary.json

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(SCRIPT_DIR, '..', '..');
const DEFAULT_ROOT = path.join(REPO_ROOT, 'infra', 'scripts', 'target_data', '5levels');
const ROOT = path.resolve(process.env.TARGET_5LEVEL_DIR || DEFAULT_ROOT);
const LEVELS = [1, 2, 3, 4, 5];

function escCsv(v) {
  const s = String(v ?? '');
  return `"${s.replace(/"/g, '""').replace(/\r?\n/g, ' ').slice(0, 1200)}"`;
}

function decodeEntities(s) {
  return String(s || '')
    .replace(/&#(\d+);/g, (_, c) => String.fromCharCode(Number(c)))
    .replace(/&amp;/g, '&')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'");
}

function parseResponses(raw) {
  let block;
  try {
    block = JSON.parse(raw);
  } catch {
    return [];
  }
  if (Array.isArray(block)) return block;
  return [block];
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

function toCents(value) {
  if (value == null) return 0;
  if (typeof value === 'number' && Number.isFinite(value)) return Math.round(value * 100);
  const cleaned = String(value).replace(/[^0-9.-]/g, '');
  const n = Number(cleaned);
  if (!Number.isFinite(n)) return 0;
  return Math.round(n * 100);
}

function toCatalogRow(p) {
  const tcin = String(p?.tcin || '');
  const item = p?.item || {};
  const price = p?.price || {};
  const rawImage = item?.enrichment?.images?.primary_image_url
    || item?.enrichment?.images?.alternate_image_urls?.[0]
    || item?.images?.primary_image_url
    || '';
  const image = String(rawImage || '');
  const buyUrl = item?.enrichment?.buy_url || item?.enrichment?.buy_url_path || '';
  const normalizedUrl = String(buyUrl || '').startsWith('/')
    ? `https://www.target.com${buyUrl}`
    : buyUrl;

  const currentPrice = price?.current_retail ?? price?.current_price ?? price?.formatted_current_price ?? 0;
  const regPrice = price?.reg_retail ?? price?.regular_retail ?? price?.formatted_reg_retail ?? 0;

  return {
    tcin,
    dpci: item?.dpci || '',
    name: decodeEntities(item?.product_description?.title || ''),
    brand: item?.product_brand?.brand || item?.primary_brand?.name || p?.brand || '',
    category: item?.product_classification?.product_type_name || p?.category || '',
    price_cents: toCents(currentPrice || regPrice),
    reg_price_cents: toCents(regPrice),
    on_sale: Number(toCents(currentPrice)) > 0 && Number(toCents(regPrice)) > 0
      ? Number(toCents(currentPrice)) < Number(toCents(regPrice))
      : false,
    snap_eligible: Boolean(
      item?.compliance?.is_snap_eligible
      || item?.eligibility_rules?.snap?.is_snap_eligible
      || item?.eligibility_rules?.snap?.is_active
      || false
    ),
    rating: Number(p?.ratings_and_reviews?.statistics?.rating?.average || 0),
    review_count: Number(p?.ratings_and_reviews?.statistics?.rating?.count || 0),
    image,
    url: normalizedUrl || (tcin ? `https://www.target.com/p/-/A-${tcin}` : ''),
  };
}

function countCsvRows(filePath) {
  if (!fs.existsSync(filePath)) return 0;
  const raw = fs.readFileSync(filePath, 'utf8');
  if (!raw) return 0;
  const lines = raw.split(/\r?\n/).filter(Boolean);
  if (lines.length <= 1) return 0;
  return lines.length - 1;
}

function countJsonArray(filePath) {
  if (!fs.existsSync(filePath)) return 0;
  try {
    const arr = JSON.parse(fs.readFileSync(filePath, 'utf8'));
    return Array.isArray(arr) ? arr.length : 0;
  } catch {
    return 0;
  }
}

function run() {
  if (!fs.existsSync(ROOT)) {
    fs.mkdirSync(ROOT, { recursive: true });
  }

  const all = [];

  for (const level of LEVELS) {
    const levelDir = path.join(ROOT, `level_${level}`);
    if (!fs.existsSync(levelDir)) {
      all.push({
        level,
        status: 'missing',
      });
      continue;
    }

    const batchFiles = fs.readdirSync(levelDir)
      .filter((f) => f.startsWith('responses_batch_') && f.endsWith('.json'))
      .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));

    const map = new Map();
    let responsesTotal = 0;
    let responsesOk = 0;
    let responsesFail = 0;
    let bodiesParsed = 0;
    let bodyErrors = 0;
    let rowsSeen = 0;

    for (const file of batchFiles) {
      const fullPath = path.join(levelDir, file);
      const responses = parseResponses(fs.readFileSync(fullPath, 'utf8'));
      responsesTotal += responses.length;

      for (const r of responses) {
        const status = Number(r?.status || 0);
        if (status === 200) responsesOk += 1;
        else responsesFail += 1;

        if (!r?.body || typeof r.body !== 'string') continue;
        let body;
        try {
          body = JSON.parse(r.body);
          bodiesParsed += 1;
        } catch {
          bodyErrors += 1;
          continue;
        }

        const products = extractProductsFromBody(body);
        rowsSeen += products.length;
        for (const p of products) {
          const tcin = String(p?.tcin || '').trim();
          if (!tcin) continue;
          if (!map.has(tcin)) map.set(tcin, toCatalogRow(p));
        }
      }
    }

    const products = [...map.values()];
    const uniqueTcins = products.length;
    const meets60k = uniqueTcins >= 60000;

    fs.writeFileSync(
      path.join(levelDir, 'products.json'),
      JSON.stringify(products, null, 2)
    );

    let csv = 'tcin,dpci,name,brand,category,price_cents,reg_price_cents,on_sale,snap_eligible,rating,review_count,image,url\n';
    for (const p of products) {
      csv += [
        p.tcin,
        p.dpci,
        escCsv(p.name),
        escCsv(p.brand),
        escCsv(p.category),
        p.price_cents,
        p.reg_price_cents,
        p.on_sale,
        p.snap_eligible,
        p.rating,
        p.review_count,
        p.image,
        p.url,
      ].join(',') + '\n';
    }
    fs.writeFileSync(path.join(levelDir, 'products.csv'), csv);

    const summary = {
      level,
      status: 'processed',
      batch_files: batchFiles.length,
      responses_total: responsesTotal,
      responses_ok: responsesOk,
      responses_fail: responsesFail,
      bodies_parsed: bodiesParsed,
      body_errors: bodyErrors,
      rows_seen: rowsSeen,
      unique_tcins: uniqueTcins,
      meets_60k_goal: meets60k,
      processed_at: new Date().toISOString(),
      outputs: {
        json: path.join(levelDir, 'products.json'),
        csv: path.join(levelDir, 'products.csv'),
      },
    };

    fs.writeFileSync(
      path.join(levelDir, 'level_summary_processed.json'),
      JSON.stringify(summary, null, 2)
    );

    all.push(summary);
    console.log(
      `Level ${level}: unique_tcins=${uniqueTcins} rows_seen=${rowsSeen} files=${batchFiles.length} meets_60k=${meets60k}`
    );
  }

  // Existing known full output baseline
  const gp99Csv = path.join(REPO_ROOT, 'infra', 'scripts', 'target_data', 'gp99', 'target_gp99_ALL.csv');
  const gp99Json = path.join(REPO_ROOT, 'infra', 'scripts', 'target_data', 'gp99', 'target_gp99_ALL.json');
  const baseline = {
    gp99_all_csv_rows: countCsvRows(gp99Csv),
    gp99_all_json_rows: countJsonArray(gp99Json),
    meets_60k_goal: countCsvRows(gp99Csv) >= 60000 || countJsonArray(gp99Json) >= 60000,
    checked_at: new Date().toISOString(),
  };

  const finalSummary = {
    root: ROOT,
    levels: all,
    baseline,
  };

  fs.writeFileSync(
    path.join(ROOT, 'levels_processed_summary.json'),
    JSON.stringify(finalSummary, null, 2)
  );

  console.log('');
  console.log(`Wrote: ${path.join(ROOT, 'levels_processed_summary.json')}`);
  console.log(`Baseline gp99 CSV rows: ${baseline.gp99_all_csv_rows}`);
  console.log(`Baseline gp99 JSON rows: ${baseline.gp99_all_json_rows}`);
}

run();
