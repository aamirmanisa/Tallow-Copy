// ocr_nutrition_fallback.tl — last-resort nutrition extraction via screenshot OCR

@legal(
    basis:         .public_data,
    purpose:       "OCR nutrition labels for canonical product enrichment",
    personal_data: false,
    retain_for:    365.days,
    robots_txt:    .respect,
    rate_limit:    .per_second(1)
)
fn ocr_remaining_gaps(limit: u32) -> Result<u32> {
    let gaps = db_query_canonicals_missing_nutrition_with_url(limit)?
    let browser = StealthBrowser.new()?
    var done: u32 = 0

    for c in gaps {
        let page = browser.open(c.source_url)?
        page.wait_for_selector(".nutrition-panel img", timeout: 10.seconds)?
        let img_el = page.query(".nutrition-panel img")?
        let png_bytes = img_el.screenshot()?
        let tmp = "/tmp/htc-ocr-{c.canonical_id}.png"
        tallow.fs.write_bytes(tmp, png_bytes)?

        let nutrition = ocr.extract_nutrition_facts(tmp)?
        db_upsert_canonical_nutrition_by_id(c.canonical_id, nutrition, "ocr")?
        done = done + 1
        page.close()
    }
    browser.close()
    Ok(done)
}
