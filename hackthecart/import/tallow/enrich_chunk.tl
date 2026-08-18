// enrich_chunk.tl — Enrich a chunk of UPCs from Open Food Facts
// Reads CHUNK_ID from env, falls back to "00"

@legal(basis: .public_data, purpose: "nutrition enrichment", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 5.per_second)
fn main() {
    var chunk_id = "00"
    var env_result = env("CHUNK_ID")
    env_result match {
        Ok(v) -> { chunk_id = v }
        Err(e) -> { chunk_id = "00" }
    }

    var input_file = "hackthecart/import/data/chunk_{chunk_id}.csv"
    var output_file = "hackthecart/import/data/result_{chunk_id}.csv"

    var file_content = ""
    var fr = read_file(input_file)
    fr match {
        Ok(v) -> { file_content = v }
        Err(e) -> { print("[{chunk_id}] ERROR reading: {e}") }
    }

    var lines = file_content.split("\n")
    var upcs = []
    var names = []
    for line in lines {
        var parts = line.split("|")
        if parts.len >= 2 {
            var upc = parts[0].trim()
            var nm = parts[1].trim()
            if upc != "" {
                upcs.push(upc)
                names.push(nm)
            }
        }
    }
    print("[{chunk_id}] {upcs.len} UPCs loaded")

    var base_url = "https://world.openfoodfacts.org/api/v2/product/"
    var qf = "?fields=product_name,nutriscore_grade,nova_group,nutriments,allergens_tags,labels_tags,ingredients_text"
    var urls = []
    for upc in upcs {
        urls.push("{base_url}{upc}.json{qf}")
    }

    print("[{chunk_id}] Firing {urls.len} requests (50 concurrent)...")
    var responses = http.batch(urls, 50)
    print("[{chunk_id}] {responses.len} responses, parsing...")

    var out = []
    var found = 0
    var missed = 0

    for i in 0..responses.len {
        var resp = responses[i]
        var upc = upcs[i]
        var pname = names[i]

        if resp.status != 200 {
            missed = missed + 1
        } else {
            var pr = tallow.json.parse(resp.body)
            pr match {
                Ok(json) -> {
                    var product = json["product"]
                    if product == nil {
                        missed = missed + 1
                    } else {
                        var n = product["nutriments"]
                        var cal = ""
                        var pro = ""
                        var ft = ""
                        var cb = ""
                        var sg = ""
                        var sd = ""
                        var fb = ""
                        if n != nil {
                            var v1 = n["energy-kcal_100g"]
                            if v1 != nil { cal = "{v1}" }
                            var v2 = n["proteins_100g"]
                            if v2 != nil { pro = "{v2}" }
                            var v3 = n["fat_100g"]
                            if v3 != nil { ft = "{v3}" }
                            var v4 = n["carbohydrates_100g"]
                            if v4 != nil { cb = "{v4}" }
                            var v5 = n["sugars_100g"]
                            if v5 != nil { sg = "{v5}" }
                            var v6 = n["sodium_100g"]
                            if v6 != nil { sd = "{v6}" }
                            var v7 = n["fiber_100g"]
                            if v7 != nil { fb = "{v7}" }
                        }
                        var ns = product["nutriscore_grade"]
                        if ns == nil { ns = "" }
                        var nv = product["nova_group"]
                        if nv == nil { nv = "" }
                        var alg = ""
                        var al = product["allergens_tags"]
                        if al != nil {
                            for a in al {
                                var ap = a.split(":")
                                var at = a
                                if ap.len >= 2 { at = ap[1] }
                                if alg == "" { alg = at }
                                else { alg = "{alg},{at}" }
                            }
                        }
                        var lbl = ""
                        var ll = product["labels_tags"]
                        if ll != nil {
                            for l in ll {
                                var lp = l.split(":")
                                var lt = l
                                if lp.len >= 2 { lt = lp[1] }
                                if lbl == "" { lbl = lt }
                                else { lbl = "{lbl},{lt}" }
                            }
                        }
                        var ing = product["ingredients_text"]
                        if ing == nil { ing = "" }
                        ing = ing.replace("|", " ")

                        if cal != "" { found = found + 1 }
                        else { missed = missed + 1 }
                        out.push("{upc}|{pname}|{cal}|{pro}|{ft}|{cb}|{sg}|{sd}|{fb}|{ns}|{nv}|{alg}|{lbl}|{ing}")
                    }
                }
                Err(e) -> { missed = missed + 1 }
            }
        }
    }

    var output_text = out.join("\n")
    write_file(output_file, output_text)
    print("[{chunk_id}] DONE found={found} missed={missed}")
}
