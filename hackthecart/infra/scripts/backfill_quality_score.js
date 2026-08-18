#!/usr/bin/env node
/**
 * Backfill data_quality_score + has_image on existing Meilisearch documents.
 * Run once after deploying new settings.json.
 *
 * Usage:
 *   MEILI_URL=http://127.0.0.1:7700 MEILI_KEY=xxx node backfill_quality_score.js
 *
 * Or via SSH to production:
 *   ssh -i key server 'MEILI_KEY=xxx node /tmp/backfill_quality_score.js'
 */

const MEILI_URL = process.env.MEILI_URL || "http://127.0.0.1:7700";
const MEILI_KEY = process.env.MEILI_KEY || process.env.HACKTHECART_MEILI_KEY || "";

async function meili(method, path, body) {
  const headers = { "Content-Type": "application/json" };
  if (MEILI_KEY) headers["Authorization"] = `Bearer ${MEILI_KEY}`;
  const opts = { method, headers };
  if (body) opts.body = JSON.stringify(body);
  const resp = await fetch(`${MEILI_URL}${path}`, opts);
  return resp.json();
}

function computeScore(doc) {
  let score = 0;
  if (doc.name && doc.name !== "stub") score += 20;
  if (doc.image_url) score += 25;
  if (doc.category_path && doc.category_path !== "stub") score += 10;
  if (doc.brand || (doc.brand_tags && doc.brand_tags.length > 0)) score += 10;
  if (doc.dietary_tags && doc.dietary_tags.length > 0) score += 10;
  if ((doc.min_price_cents || 0) > 0) score += 10;
  if (doc.store_breakdown && doc.store_breakdown.length > 0) score += 10;
  if (doc.description) score += 5;
  return score;
}

async function main() {
  let offset = 0;
  let total = 0;
  let updated = 0;

  console.log("Backfilling data_quality_score + has_image...");

  while (true) {
    const resp = await meili(
      "GET",
      `/indexes/products/documents?limit=1000&offset=${offset}&fields=id,equivalence_group_id,name,image_url,category_path,brand,brand_tags,dietary_tags,min_price_cents,store_breakdown,description,data_quality_score`
    );
    if (!resp.results || resp.results.length === 0) break;

    const updates = [];
    for (const doc of resp.results) {
      const newScore = computeScore(doc);
      const hasImage = !!doc.image_url;
      const docId = doc.id || doc.equivalence_group_id;

      // Only update if score changed or fields missing
      if (doc.data_quality_score !== newScore) {
        updates.push({
          id: docId,
          equivalence_group_id: doc.equivalence_group_id || docId,
          data_quality_score: newScore,
          has_image: hasImage,
        });
      }
    }

    if (updates.length > 0) {
      await meili("PUT", "/indexes/products/documents", updates);
      updated += updates.length;
    }

    total += resp.results.length;
    offset += resp.results.length;
    process.stdout.write(`\r  Processed ${total} docs, updated ${updated}`);
  }

  console.log(`\nDone. ${total} docs processed, ${updated} updated.`);
}

main().catch((e) => { console.error(e); process.exit(1); });
