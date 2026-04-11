// wikidata_synonyms.tl — Wikidata SPARQL multilingual food labels
// HackTheCart W2-T8: harvest English + Spanish food synonyms from Wikidata
// and insert into the `synonym` table (see migration 21_synonyms.sql).

const WIKIDATA_SPARQL = "https://query.wikidata.org/sparql"

const SPARQL_QUERY = "
SELECT ?item ?itemLabel ?itemLabel_es WHERE \{
  ?item wdt:P31/wdt:P279* wd:Q2095 .
  SERVICE wikibase:label \{
    bd:serviceParam wikibase:language \"en\" .
    ?item rdfs:label ?itemLabel .
  \}
  OPTIONAL \{
    ?item rdfs:label ?itemLabel_es .
    FILTER(LANG(?itemLabel_es) = \"es\")
  \}
\}
LIMIT 5000
"

struct SparqlBinding {
    item:         Map<String, String>,
    itemLabel:    Map<String, String>,
    itemLabel_es: Map<String, String>?
}

struct SparqlResults { bindings: []SparqlBinding }
struct SparqlResp { results: SparqlResults }

@legal(
    basis:         .public_data,
    purpose:       "multilingual food synonym harvest from Wikidata",
    personal_data: false,
    jurisdiction:  [.global],
    retain_for:    .forever_public_reference,
    robots_txt:    .respect,
    rate_limit:    .per_second(1)
)
fn harvest_food_synonyms() -> Result<u32> {
    let url = "{WIKIDATA_SPARQL}?query={url_encode(SPARQL_QUERY)}&format=json"
    let resp = fetch(url,
        timeout: 60.seconds,
        headers: {
            "Accept":     "application/sparql-results+json",
            "User-Agent": "hackthecart-tallow/0.1 (htc.local)"
        }
    )?
    if resp.status != 200 { bail "sparql {resp.status}" }

    let parsed = resp.json::<SparqlResp>()?
    var inserted: u32 = 0
    for b in parsed.results.bindings {
        let qid = b.item.get("value").unwrap_or("").split("/").last()
        let en  = b.itemLabel.get("value").unwrap_or("")
        if en.len == 0 { continue }
        db_insert_synonym(qid, en, "en", "wikidata", None)?
        inserted = inserted + 1
        if let Some(es_map) = b.itemLabel_es {
            let es = es_map.get("value").unwrap_or("")
            if es.len > 0 {
                db_insert_synonym(qid, es, "es", "wikidata", None)?
                inserted = inserted + 1
            }
        }
    }
    Ok(inserted)
}
