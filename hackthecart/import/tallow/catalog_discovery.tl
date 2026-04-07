// catalog_discovery.tl — sitemap + category enumeration

struct StoreSpec {
    store_id:          String,
    name:              String,
    sitemap_url:       String,
    category_prefixes: []String,
    sku_card_selector: String,
    zip_default:       String,
    rate_per_sec:      u32
}

struct RawSKU {
    store_id:        String,
    store_sku_id:    String,
    upc:             String?,
    raw_name:        String,
    raw_brand:       String?,
    raw_size:        String?,
    raw_category:    String?,
    raw_price_cents: u32?,
    source_url:      String,
    fetched_at:      Timestamp
}

@legal(
    basis:         .public_data,
    purpose:       "grocery price comparison catalog discovery",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    1.per_second
)
fn discover_store_catalog(store: StoreSpec) -> Result<[]RawSKU> {
    let sitemap_resp = fetch(store.sitemap_url, timeout: 30.seconds)?
    if sitemap_resp.status != 200 {
        bail "sitemap fetch failed: {sitemap_resp.status}"
    }

    let urls = parse_sitemap_xml(sitemap_resp.text())?
        .filter { u ->
            store.category_prefixes.any { p -> u.contains(p) }
        }

    log.info("{store.name}: {urls.len} candidate product urls")

    let pool = IPPool {
        size:     500,
        rotation: .per_request
    }

    let pages = pool.map_ratelimited(urls,
        rate: store.rate_per_sec.per_second
    ) { url ->
        fetch(url, timeout: 10.seconds)
    }

    let skus = pages
        .filter_ok()
        .filter { r -> r.status == 200 }
        .map { r -> parse_sku_card(r, store)? }
        .filter_ok()
        .flatten

    let deduped = dedupe_by_upc(skus)

    for sku in deduped {
        db_insert_raw_sku(sku)?
    }

    Ok(deduped)
}

fn parse_sitemap_xml(xml: String) -> Result<[]String> {
    let doc = tallow.html.parse(xml.as_bytes())
    let locs = doc.select("loc").map { el -> el.text().trim() }
    Ok(locs)
}

fn parse_sku_card(resp: Response, store: StoreSpec) -> Result<[]RawSKU> {
    let doc = tallow.html.parse(resp.body)
    let cards = doc.select(store.sku_card_selector)
    let out = cards.map { card ->
        RawSKU {
            store_id:        store.store_id,
            store_sku_id:    card.attr("data-sku").unwrap_or(""),
            upc:             card.attr("data-upc"),
            raw_name:        card.select(".name").first().map { e -> e.text() }.unwrap_or(""),
            raw_brand:       card.select(".brand").first().map { e -> e.text() },
            raw_size:        card.select(".size").first().map { e -> e.text() },
            raw_category:    card.attr("data-category"),
            raw_price_cents: card.select(".price").first().map { e -> parse_price_cents(e.text()) },
            source_url:      resp.url,
            fetched_at:      now()
        }
    }
    Ok(out)
}

fn dedupe_by_upc(skus: []RawSKU) -> []RawSKU {
    var seen: Set<String> = Set.new()
    var out:  []RawSKU = []
    for s in skus {
        if let Some(upc) = s.upc {
            if seen.contains(upc) { continue }
            seen.add(upc)
        }
        out.push(s)
    }
    out
}

fn parse_price_cents(text: String) -> u32 {
    let cleaned = text.replace("$", "").replace(",", "").trim()
    let f = cleaned.parse::<f64>().unwrap_or(0.0)
    (f * 100.0) as u32
}
