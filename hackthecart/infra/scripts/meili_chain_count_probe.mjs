#!/usr/bin/env node

function parsePositiveInt(rawValue, fallback) {
  const parsed = Number.parseInt(rawValue ?? '', 10);
  if (!Number.isFinite(parsed) || parsed < 0) {
    return fallback;
  }
  return parsed;
}

function hasValue(value) {
  if (value === null || value === undefined) {
    return false;
  }
  if (typeof value === 'string') {
    return value.trim().length > 0;
  }
  return true;
}

function normalizeValue(value) {
  return String(value).trim();
}

function incrementCount(map, key) {
  if (!Object.prototype.hasOwnProperty.call(map, key)) {
    map[key] = 0;
  }
  map[key] += 1;
}

const MEILI_URL = (process.env.MEILI_URL || process.env.MEILISEARCH_URL || '').replace(/\/+$/, '');
const MEILI_KEY = process.env.MEILI_KEY || process.env.MEILISEARCH_API_KEY || '';
const MEILI_INDEX = process.env.MEILI_INDEX || 'products';
const PAGE_SIZE = parsePositiveInt(process.env.MEILI_PAGE_SIZE, 1000);
const MAX_PAGES = parsePositiveInt(process.env.MEILI_MAX_PAGES, 0);
const REQUEST_TIMEOUT_MS = parsePositiveInt(process.env.MEILI_TIMEOUT_MS, 30000);

if (!MEILI_URL) {
  console.error('Missing required env var: MEILI_URL (or MEILISEARCH_URL)');
  process.exit(1);
}

if (!MEILI_KEY) {
  console.error('Missing required env var: MEILI_KEY (or MEILISEARCH_API_KEY)');
  process.exit(1);
}

if (typeof fetch !== 'function') {
  console.error('Global fetch is not available. Use Node.js 18+ to run this script.');
  process.exit(1);
}

async function fetchDocumentsPage(offset, limit) {
  const endpoint = `${MEILI_URL}/indexes/${encodeURIComponent(MEILI_INDEX)}/documents?limit=${limit}&offset=${offset}&fields=id,store_breakdown`;

  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);

  try {
    const response = await fetch(endpoint, {
      method: 'GET',
      headers: {
        Authorization: `Bearer ${MEILI_KEY}`,
      },
      signal: controller.signal,
    });

    if (!response.ok) {
      const body = await response.text().catch(() => '');
      throw new Error(`Meilisearch responded ${response.status} ${response.statusText}${body ? `: ${body.slice(0, 300)}` : ''}`);
    }

    const payload = await response.json();

    if (Array.isArray(payload)) {
      return payload;
    }

    if (payload && Array.isArray(payload.results)) {
      return payload.results;
    }

    return [];
  } finally {
    clearTimeout(timeout);
  }
}

async function main() {
  const summary = {
    generated_at: new Date().toISOString(),
    source: {
      meili_url: MEILI_URL,
      index: MEILI_INDEX,
      page_size: PAGE_SIZE,
      max_pages: MAX_PAGES > 0 ? MAX_PAGES : null,
    },
    pages_fetched: 0,
    documents_scanned: 0,
    docs_with_store_breakdown_array: 0,
    docs_without_store_breakdown_array: 0,
    docs_with_empty_store_breakdown: 0,
    store_breakdown_entries_total: 0,
    field_presence: {
      chain: { present: 0, missing: 0 },
      store_name: { present: 0, missing: 0 },
      store_id: { present: 0, missing: 0 },
    },
    value_counts: {
      chain: {},
      store_name: {},
      store_id: {},
    },
  };

  let offset = 0;

  while (true) {
    if (MAX_PAGES > 0 && summary.pages_fetched >= MAX_PAGES) {
      break;
    }

    const docs = await fetchDocumentsPage(offset, PAGE_SIZE);

    if (!Array.isArray(docs) || docs.length === 0) {
      break;
    }

    summary.pages_fetched += 1;
    summary.documents_scanned += docs.length;

    for (const doc of docs) {
      const breakdown = doc?.store_breakdown;

      if (!Array.isArray(breakdown)) {
        summary.docs_without_store_breakdown_array += 1;
        continue;
      }

      summary.docs_with_store_breakdown_array += 1;

      if (breakdown.length === 0) {
        summary.docs_with_empty_store_breakdown += 1;
        continue;
      }

      for (const entry of breakdown) {
        summary.store_breakdown_entries_total += 1;

        for (const field of ['chain', 'store_name', 'store_id']) {
          const value = entry?.[field];
          if (hasValue(value)) {
            summary.field_presence[field].present += 1;
            incrementCount(summary.value_counts[field], normalizeValue(value));
          } else {
            summary.field_presence[field].missing += 1;
          }
        }
      }
    }

    offset += PAGE_SIZE;

    if (docs.length < PAGE_SIZE) {
      break;
    }
  }

  console.log(JSON.stringify(summary, null, 2));
}

main().catch((error) => {
  console.error(`Probe failed: ${error.message}`);
  process.exit(1);
});