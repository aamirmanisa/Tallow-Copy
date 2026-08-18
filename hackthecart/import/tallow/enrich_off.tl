// enrich_off.tl — Enrich Kroger products with Open Food Facts nutrition data
// Uses http.batch() for 20 concurrent requests
//
// Usage: tallow run hackthecart/import/tallow/enrich_off.tl

@legal(
    basis: .public_data,
    purpose: "nutrition enrichment from Open Food Facts",
    personal_data: false,
    robots_txt: .respect,
    rate_limit: 20.per_second
)
fn main() {
    var input_file = "hackthecart/import/data/kroger_upcs.csv"
    var output_file = "hackthecart/import/data/kroger_nutrition.csv"

    var file_content = ""
    var fr = read_file(input_file)
    file_content = fr match {
        Ok(v) -> v
        Err(e) -> { print("ERROR reading file: {e}"); "" }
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
    print("Loaded {upcs.len} UPCs")

    var base_url = "https://world.openfoodfacts.org/api/v2/product/"
    var qfields = "?fields=product_name,nutriscore_grade,nova_group,nutriments,allergens_tags,labels_tags,ingredients_text"
    var urls = []
    for upc in upcs {
        var u = base_url
        u = "{u}{upc}.json{qfields}"
        urls.push(u)
    }

    print("Fetching {urls.len} products from Open Food Facts (20 concurrent)...")
    var responses = http.batch(urls, 20)
    print("Got {responses.len} responses")

    var out = []
    out.push("id|upc|name|calories|protein|fat|carbs|sugar|sodium|fiber|nutriscore|nova|allergens|labels|ingredients")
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

                        out.push("{i}|{upc}|{pname}|{cal}|{pro}|{ft}|{cb}|{sg}|{sd}|{fb}|{ns}|{nv}|{alg}|{lbl}|{ing}")
                    }
                }
                Err(e) -> { missed = missed + 1 }
            }
        }

        if (i + 1) % 500 == 0 {
            print("  {i + 1}/{responses.len} — found={found} missed={missed}")
        }
    }

    var output_text = out.join("\n")
    write_file(output_file, output_text)
    print("Done! Nutrition for {found}/{responses.len} ({missed} not in OFF)")
    print("Output: {output_file}")
}
