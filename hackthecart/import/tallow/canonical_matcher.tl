// canonical_matcher.tl — 3-stage matching pipeline
// HackTheCart W2-T3: UPC exact → attribute tuple → embedding (fastembed sidecar)

import hackthecart.import.catalog_discovery.{RawSKU}

struct CanonicalProduct {
    canonical_id:    String,
    upc:             String?,
    canonical_name:  String,
    brand:           String?,
    size:            String?,
    category:        String?,
    embedding:       []f32?
}

struct MatchResult {
    canonical:  CanonicalProduct,
    raw_skus:   []RawSKU,
    confidence: f32,
    stage:      String
}

struct EmbedResponse { vector: []f32 }

@legal(
    basis:         .public_data,
    purpose:       "grocery sku canonicalization for price comparison",
    personal_data: false,
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    10.per_second
)
fn match_to_canonical(raw: []RawSKU) -> Result<[]MatchResult> {
    // Stage 1: UPC exact match
    let (upc_matched, upc_unmatched) = stage1_upc(raw)

    // Stage 2: attribute tuple match (brand|name|size|category)
    let (attr_matched, attr_unmatched) = stage2_attributes(upc_unmatched)

    // Stage 3: embedding match via local fastembed sidecar
    let embed_matched = stage3_embeddings(attr_unmatched)?

    let all = upc_matched + attr_matched + embed_matched

    for m in all {
        db_upsert_canonical(m.canonical)?
        for r in m.raw_skus {
            db_link_raw_to_canonical(r, m.canonical.canonical_id, m.confidence, m.stage)?
        }
        if m.confidence < 0.95 {
            db_insert_review_queue(m.canonical.canonical_id, m.confidence)?
        }
    }

    Ok(all)
}

fn stage1_upc(raw: []RawSKU) -> ([]MatchResult, []RawSKU) {
    var by_upc: Map<String, []RawSKU> = Map.new()
    var no_upc: []RawSKU = []
    for s in raw {
        match s.upc {
            Some(u) -> by_upc.entry(u).or_insert([]).push(s)
            None    -> no_upc.push(s)
        }
    }
    let results = by_upc.entries().map { (upc, skus) ->
        let first = skus[0]
        MatchResult {
            canonical: CanonicalProduct {
                canonical_id:   "upc-{upc}",
                upc:            Some(upc),
                canonical_name: normalize_name(first.raw_name),
                brand:          first.raw_brand,
                size:           first.raw_size,
                category:       first.raw_category,
                embedding:      None
            },
            raw_skus:   skus,
            confidence: 1.0,
            stage:      "upc"
        }
    }
    (results, no_upc)
}

fn stage2_attributes(raw: []RawSKU) -> ([]MatchResult, []RawSKU) {
    var by_key: Map<String, []RawSKU> = Map.new()
    for s in raw {
        let key = "{s.raw_brand.unwrap_or(\"\")}|{normalize_name(s.raw_name)}|{s.raw_size.unwrap_or(\"\")}|{s.raw_category.unwrap_or(\"\")}"
        by_key.entry(key).or_insert([]).push(s)
    }
    var matched: []MatchResult = []
    var unmatched: []RawSKU = []
    for (key, skus) in by_key.entries() {
        if skus.len >= 2 {
            let first = skus[0]
            matched.push(MatchResult {
                canonical: CanonicalProduct {
                    canonical_id:   "attr-{key.hash()}",
                    upc:            None,
                    canonical_name: normalize_name(first.raw_name),
                    brand:          first.raw_brand,
                    size:           first.raw_size,
                    category:       first.raw_category,
                    embedding:      None
                },
                raw_skus:   skus,
                confidence: 0.97,
                stage:      "attribute"
            })
        } else {
            unmatched.push(skus[0])
        }
    }
    (matched, unmatched)
}

fn stage3_embeddings(raw: []RawSKU) -> Result<[]MatchResult> {
    let pool = IPPool { size: 8, rotation: .none }
    let embedded = pool.map(raw) { sku ->
        let resp = fetch("http://127.0.0.1:8090/embed",
            method: .POST,
            body:   "{\"text\":\"{normalize_name(sku.raw_name)}\"}",
            headers: {"Content-Type": "application/json"}
        )?
        let parsed = resp.json::<EmbedResponse>()?
        (sku, parsed.vector)
    }

    var results: []MatchResult = []
    for (sku, vec) in embedded.collect_ok()? {
        let nearest = ProductMatcher.find_nearest(vec, threshold: 0.92)
        match nearest {
            Some(existing) -> {
                results.push(MatchResult {
                    canonical:  existing,
                    raw_skus:   [sku],
                    confidence: 0.93,
                    stage:      "embedding"
                })
            }
            None -> {
                results.push(MatchResult {
                    canonical: CanonicalProduct {
                        canonical_id:   "emb-{Random.uuid()}",
                        upc:            None,
                        canonical_name: normalize_name(sku.raw_name),
                        brand:          sku.raw_brand,
                        size:           sku.raw_size,
                        category:       sku.raw_category,
                        embedding:      Some(vec)
                    },
                    raw_skus:   [sku],
                    confidence: 0.50,
                    stage:      "new"
                })
            }
        }
    }
    Ok(results)
}

fn normalize_name(name: String) -> String {
    name.lower().trim()
        .replace("  ", " ")
        .replace("-", " ")
}
