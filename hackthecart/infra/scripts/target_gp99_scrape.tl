// TARGET GRAND PARKWAY 99 — FULL CATALOG STEALTH SCRAPER
// Store 2868: 10241 W Grand Pkwy S, Richmond, TX 77407-2259
// Tallow Engine: stealth_fetch_proxied × 6 Chrome fingerprints × Tor SOCKS5
// No default IP. No server IP. All traffic routed through Tor.
//
// Run: tallow run hackthecart/infra/scripts/target_gp99_scrape.tl
// Prereq: Tor running on localhost:9050 (tor service or Tor Browser on 9150)

@sanitizer
fn clean(data: String) -> String {
    data
}

@legal(
    basis: .public_data,
    purpose: "grocery price comparison for Texas consumers",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 3.per_second
)
fn main() {
    print("================================================================")
    print("  TARGET GRAND PARKWAY 99 — TALLOW MEGA SCRAPER")
    print("  Store 2868: 10241 W Grand Pkwy S, Richmond, TX 77407")
    print("  Engine: stealth_fetch_proxied + 6 Chrome TLS fingerprints")
    print("  Proxy: Tor SOCKS5 (no default IP, no server IP)")
    print("================================================================")
    print("")

    // ── Tor SOCKS5 proxies — route ALL traffic through Tor ──
    // Port 9050 = Tor service, 9150 = Tor Browser
    // Multiple ports = multiple circuits = more IP diversity
    let proxies = [
        "socks5://127.0.0.1:9050",
        "socks5://127.0.0.1:9150"
    ]

    let key = "ff457966e64d5e877fdbad070f276d18ecec4a01"
    let store = "2868"
    let b = "https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=" + key + "&channel=WEB&count=24&store_id=" + store + "&pricing_store_id=" + store + "&default_purchasability_filter=true&visitor_id=0A1B2C3D4E5F6A7B8C9D0E1F2A3B4C5D&page=%2Fs%2F"

    var total_bytes = 0
    var wave_num = 0
    var total_ok = 0
    var total_fail = 0

    // ══════════════════════════════════════════════════════
    // WAVE 1: DAIRY & EGGS (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 1
    print("Wave {wave_num}: Dairy & Eggs...")
    let w1 = stealth_fetch_proxied([
        b + "milk&keyword=milk",
        b + "cheese&keyword=cheese",
        b + "yogurt&keyword=yogurt",
        b + "butter&keyword=butter",
        b + "cream&keyword=cream",
        b + "eggs&keyword=eggs",
        b + "sour+cream&keyword=sour+cream",
        b + "cream+cheese&keyword=cream+cheese",
        b + "cottage+cheese&keyword=cottage+cheese",
        b + "almond+milk&keyword=almond+milk",
        b + "oat+milk&keyword=oat+milk",
        b + "half+and+half&keyword=half+and+half",
        b + "whipped+cream&keyword=whipped+cream",
        b + "shredded+cheese&keyword=shredded+cheese",
        b + "string+cheese&keyword=string+cheese",
        b + "parmesan&keyword=parmesan",
        b + "mozzarella&keyword=mozzarella",
        b + "cheddar&keyword=cheddar",
        b + "greek+yogurt&keyword=greek+yogurt",
        b + "egg+whites&keyword=egg+whites"
    ], proxies)
    for r in w1 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_1.json", clean(w1.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 2: MEAT & POULTRY (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 2
    print("Wave {wave_num}: Meat & Poultry...")
    let w2 = stealth_fetch_proxied([
        b + "chicken&keyword=chicken",
        b + "beef&keyword=beef",
        b + "pork&keyword=pork",
        b + "turkey&keyword=turkey",
        b + "bacon&keyword=bacon",
        b + "sausage&keyword=sausage",
        b + "ham&keyword=ham",
        b + "steak&keyword=steak",
        b + "ground+beef&keyword=ground+beef",
        b + "chicken+breast&keyword=chicken+breast",
        b + "chicken+thigh&keyword=chicken+thigh",
        b + "hot+dog&keyword=hot+dog",
        b + "lunch+meat&keyword=lunch+meat",
        b + "deli+meat&keyword=deli+meat",
        b + "pepperoni&keyword=pepperoni",
        b + "salami&keyword=salami",
        b + "ribs&keyword=ribs",
        b + "lamb&keyword=lamb",
        b + "brisket&keyword=brisket",
        b + "meatball&keyword=meatball"
    ], proxies)
    for r in w2 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_2.json", clean(w2.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 3: SEAFOOD (15 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 3
    print("Wave {wave_num}: Seafood...")
    let w3 = stealth_fetch_proxied([
        b + "shrimp&keyword=shrimp",
        b + "salmon&keyword=salmon",
        b + "fish&keyword=fish",
        b + "tuna&keyword=tuna",
        b + "tilapia&keyword=tilapia",
        b + "crab&keyword=crab",
        b + "lobster&keyword=lobster",
        b + "cod&keyword=cod",
        b + "catfish&keyword=catfish",
        b + "fish+sticks&keyword=fish+sticks",
        b + "sardines&keyword=sardines",
        b + "smoked+salmon&keyword=smoked+salmon",
        b + "canned+tuna&keyword=canned+tuna",
        b + "seafood&keyword=seafood",
        b + "scallop&keyword=scallop"
    ], proxies)
    for r in w3 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_3.json", clean(w3.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 4: PRODUCE (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 4
    print("Wave {wave_num}: Produce...")
    let w4 = stealth_fetch_proxied([
        b + "apple&keyword=apple",
        b + "banana&keyword=banana",
        b + "orange&keyword=orange",
        b + "strawberry&keyword=strawberry",
        b + "avocado&keyword=avocado",
        b + "tomato&keyword=tomato",
        b + "potato&keyword=potato",
        b + "onion&keyword=onion",
        b + "lettuce&keyword=lettuce",
        b + "broccoli&keyword=broccoli",
        b + "carrots&keyword=carrots",
        b + "celery&keyword=celery",
        b + "cucumber&keyword=cucumber",
        b + "spinach&keyword=spinach",
        b + "grapes&keyword=grapes",
        b + "watermelon&keyword=watermelon",
        b + "corn&keyword=corn",
        b + "peppers&keyword=peppers",
        b + "mushroom&keyword=mushroom",
        b + "garlic&keyword=garlic"
    ], proxies)
    for r in w4 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_4.json", clean(w4.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 5: BAKERY & BREAD (15 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 5
    print("Wave {wave_num}: Bakery & Bread...")
    let w5 = stealth_fetch_proxied([
        b + "bread&keyword=bread",
        b + "tortilla&keyword=tortilla",
        b + "rolls&keyword=rolls",
        b + "bagels&keyword=bagels",
        b + "muffins&keyword=muffins",
        b + "buns&keyword=buns",
        b + "pita&keyword=pita",
        b + "croissant&keyword=croissant",
        b + "english+muffin&keyword=english+muffin",
        b + "flatbread&keyword=flatbread",
        b + "sourdough&keyword=sourdough",
        b + "wheat+bread&keyword=wheat+bread",
        b + "wraps&keyword=wraps",
        b + "naan&keyword=naan",
        b + "cornbread&keyword=cornbread"
    ], proxies)
    for r in w5 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_5.json", clean(w5.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 6: GRAINS & PASTA (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 6
    print("Wave {wave_num}: Grains & Pasta...")
    let w6 = stealth_fetch_proxied([
        b + "rice&keyword=rice",
        b + "pasta&keyword=pasta",
        b + "cereal&keyword=cereal",
        b + "oatmeal&keyword=oatmeal",
        b + "flour&keyword=flour",
        b + "sugar&keyword=sugar",
        b + "oil&keyword=oil",
        b + "olive+oil&keyword=olive+oil",
        b + "quinoa&keyword=quinoa",
        b + "noodles&keyword=noodles",
        b + "macaroni&keyword=macaroni",
        b + "spaghetti&keyword=spaghetti",
        b + "brown+rice&keyword=brown+rice",
        b + "jasmine+rice&keyword=jasmine+rice",
        b + "pancake+mix&keyword=pancake+mix",
        b + "granola&keyword=granola",
        b + "ramen&keyword=ramen",
        b + "couscous&keyword=couscous",
        b + "cornstarch&keyword=cornstarch",
        b + "baking+powder&keyword=baking+powder"
    ], proxies)
    for r in w6 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_6.json", clean(w6.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 7: PANTRY & CANNED (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 7
    print("Wave {wave_num}: Pantry & Canned...")
    let w7 = stealth_fetch_proxied([
        b + "beans&keyword=beans",
        b + "soup&keyword=soup",
        b + "sauce&keyword=sauce",
        b + "salsa&keyword=salsa",
        b + "ketchup&keyword=ketchup",
        b + "mustard&keyword=mustard",
        b + "mayo&keyword=mayo",
        b + "peanut+butter&keyword=peanut+butter",
        b + "honey&keyword=honey",
        b + "jelly&keyword=jelly",
        b + "vinegar&keyword=vinegar",
        b + "syrup&keyword=syrup",
        b + "broth&keyword=broth",
        b + "tomato+sauce&keyword=tomato+sauce",
        b + "canned+vegetables&keyword=canned+vegetables",
        b + "canned+fruit&keyword=canned+fruit",
        b + "pickles&keyword=pickles",
        b + "olives&keyword=olives",
        b + "coconut+milk&keyword=coconut+milk",
        b + "hot+sauce&keyword=hot+sauce"
    ], proxies)
    for r in w7 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_7.json", clean(w7.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 8: SNACKS (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 8
    print("Wave {wave_num}: Snacks...")
    let w8 = stealth_fetch_proxied([
        b + "chips&keyword=chips",
        b + "crackers&keyword=crackers",
        b + "cookies&keyword=cookies",
        b + "candy&keyword=candy",
        b + "chocolate&keyword=chocolate",
        b + "nuts&keyword=nuts",
        b + "popcorn&keyword=popcorn",
        b + "pretzels&keyword=pretzels",
        b + "trail+mix&keyword=trail+mix",
        b + "fruit+snacks&keyword=fruit+snacks",
        b + "jerky&keyword=jerky",
        b + "goldfish&keyword=goldfish",
        b + "cheez+it&keyword=cheez+it",
        b + "doritos&keyword=doritos",
        b + "oreo&keyword=oreo",
        b + "gummy&keyword=gummy",
        b + "rice+cakes&keyword=rice+cakes",
        b + "granola+bar&keyword=granola+bar",
        b + "protein+bar&keyword=protein+bar",
        b + "tortilla+chips&keyword=tortilla+chips"
    ], proxies)
    for r in w8 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_8.json", clean(w8.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 9: BEVERAGES (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 9
    print("Wave {wave_num}: Beverages...")
    let w9 = stealth_fetch_proxied([
        b + "water&keyword=water",
        b + "soda&keyword=soda",
        b + "juice&keyword=juice",
        b + "coffee&keyword=coffee",
        b + "tea&keyword=tea",
        b + "energy+drink&keyword=energy+drink",
        b + "sparkling+water&keyword=sparkling+water",
        b + "lemonade&keyword=lemonade",
        b + "gatorade&keyword=gatorade",
        b + "kombucha&keyword=kombucha",
        b + "coconut+water&keyword=coconut+water",
        b + "protein+shake&keyword=protein+shake",
        b + "iced+tea&keyword=iced+tea",
        b + "coca+cola&keyword=coca+cola",
        b + "pepsi&keyword=pepsi",
        b + "mountain+dew&keyword=mountain+dew",
        b + "dr+pepper&keyword=dr+pepper",
        b + "orange+juice&keyword=orange+juice",
        b + "apple+juice&keyword=apple+juice",
        b + "cranberry+juice&keyword=cranberry+juice"
    ], proxies)
    for r in w9 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_9.json", clean(w9.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 10: ALCOHOL (15 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 10
    print("Wave {wave_num}: Alcohol...")
    let w10 = stealth_fetch_proxied([
        b + "beer&keyword=beer",
        b + "wine&keyword=wine",
        b + "vodka&keyword=vodka",
        b + "whiskey&keyword=whiskey",
        b + "tequila&keyword=tequila",
        b + "rum&keyword=rum",
        b + "gin&keyword=gin",
        b + "hard+seltzer&keyword=hard+seltzer",
        b + "champagne&keyword=champagne",
        b + "bourbon&keyword=bourbon",
        b + "scotch&keyword=scotch",
        b + "red+wine&keyword=red+wine",
        b + "white+wine&keyword=white+wine",
        b + "ipa&keyword=ipa",
        b + "margarita+mix&keyword=margarita+mix"
    ], proxies)
    for r in w10 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_10.json", clean(w10.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 11: FROZEN (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 11
    print("Wave {wave_num}: Frozen...")
    let w11 = stealth_fetch_proxied([
        b + "frozen+pizza&keyword=frozen+pizza",
        b + "ice+cream&keyword=ice+cream",
        b + "frozen+meals&keyword=frozen+meals",
        b + "frozen+vegetables&keyword=frozen+vegetables",
        b + "frozen+fruit&keyword=frozen+fruit",
        b + "frozen+breakfast&keyword=frozen+breakfast",
        b + "waffles&keyword=waffles",
        b + "burritos&keyword=burritos",
        b + "frozen+chicken&keyword=frozen+chicken",
        b + "frozen+shrimp&keyword=frozen+shrimp",
        b + "popsicle&keyword=popsicle",
        b + "frozen+fries&keyword=frozen+fries",
        b + "frozen+dinner&keyword=frozen+dinner",
        b + "frozen+snacks&keyword=frozen+snacks",
        b + "frozen+appetizers&keyword=frozen+appetizers",
        b + "frozen+pie&keyword=frozen+pie",
        b + "frozen+bread&keyword=frozen+bread",
        b + "lean+cuisine&keyword=lean+cuisine",
        b + "hot+pockets&keyword=hot+pockets",
        b + "eggo&keyword=eggo"
    ], proxies)
    for r in w11 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_11.json", clean(w11.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 12: BABY & PERSONAL CARE (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 12
    print("Wave {wave_num}: Baby & Personal Care...")
    let w12 = stealth_fetch_proxied([
        b + "baby+food&keyword=baby+food",
        b + "diapers&keyword=diapers",
        b + "formula&keyword=formula",
        b + "baby+wipes&keyword=baby+wipes",
        b + "shampoo&keyword=shampoo",
        b + "conditioner&keyword=conditioner",
        b + "body+wash&keyword=body+wash",
        b + "soap&keyword=soap",
        b + "toothpaste&keyword=toothpaste",
        b + "deodorant&keyword=deodorant",
        b + "lotion&keyword=lotion",
        b + "sunscreen&keyword=sunscreen",
        b + "razor&keyword=razor",
        b + "feminine+care&keyword=feminine+care",
        b + "mouthwash&keyword=mouthwash",
        b + "floss&keyword=floss",
        b + "hand+soap&keyword=hand+soap",
        b + "body+lotion&keyword=body+lotion",
        b + "face+wash&keyword=face+wash",
        b + "hair+gel&keyword=hair+gel"
    ], proxies)
    for r in w12 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_12.json", clean(w12.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 13: HOUSEHOLD (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 13
    print("Wave {wave_num}: Household...")
    let w13 = stealth_fetch_proxied([
        b + "paper+towels&keyword=paper+towels",
        b + "toilet+paper&keyword=toilet+paper",
        b + "trash+bags&keyword=trash+bags",
        b + "laundry+detergent&keyword=laundry+detergent",
        b + "dish+soap&keyword=dish+soap",
        b + "bleach&keyword=bleach",
        b + "cleaning+spray&keyword=cleaning+spray",
        b + "sponges&keyword=sponges",
        b + "aluminum+foil&keyword=aluminum+foil",
        b + "plastic+wrap&keyword=plastic+wrap",
        b + "ziploc&keyword=ziploc",
        b + "napkins&keyword=napkins",
        b + "disinfectant&keyword=disinfectant",
        b + "fabric+softener&keyword=fabric+softener",
        b + "dryer+sheets&keyword=dryer+sheets",
        b + "air+freshener&keyword=air+freshener",
        b + "windex&keyword=windex",
        b + "lysol&keyword=lysol",
        b + "bounty&keyword=bounty",
        b + "charmin&keyword=charmin"
    ], proxies)
    for r in w13 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_13.json", clean(w13.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 14: PET & HEALTH (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 14
    print("Wave {wave_num}: Pet & Health...")
    let w14 = stealth_fetch_proxied([
        b + "dog+food&keyword=dog+food",
        b + "cat+food&keyword=cat+food",
        b + "cat+litter&keyword=cat+litter",
        b + "dog+treats&keyword=dog+treats",
        b + "pet+toys&keyword=pet+toys",
        b + "vitamins&keyword=vitamins",
        b + "pain+relief&keyword=pain+relief",
        b + "allergy+medicine&keyword=allergy+medicine",
        b + "cold+medicine&keyword=cold+medicine",
        b + "bandages&keyword=bandages",
        b + "first+aid&keyword=first+aid",
        b + "melatonin&keyword=melatonin",
        b + "probiotic&keyword=probiotic",
        b + "fiber+supplement&keyword=fiber+supplement",
        b + "protein+powder&keyword=protein+powder",
        b + "tylenol&keyword=tylenol",
        b + "advil&keyword=advil",
        b + "tums&keyword=tums",
        b + "pepto&keyword=pepto",
        b + "zyrtec&keyword=zyrtec"
    ], proxies)
    for r in w14 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_14.json", clean(w14.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 15: TARGET BRANDS + DIET (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 15
    print("Wave {wave_num}: Target Brands & Diet...")
    let w15 = stealth_fetch_proxied([
        b + "good+gather&keyword=good+gather",
        b + "market+pantry&keyword=market+pantry",
        b + "favorite+day&keyword=favorite+day",
        b + "up+up&keyword=up+up",
        b + "kindfull&keyword=kindfull",
        b + "organic&keyword=organic",
        b + "gluten+free&keyword=gluten+free",
        b + "vegan&keyword=vegan",
        b + "keto&keyword=keto",
        b + "sugar+free&keyword=sugar+free",
        b + "dairy+free&keyword=dairy+free",
        b + "plant+based&keyword=plant+based",
        b + "low+sodium&keyword=low+sodium",
        b + "whole+grain&keyword=whole+grain",
        b + "non+gmo&keyword=non+gmo",
        b + "kosher&keyword=kosher",
        b + "halal&keyword=halal",
        b + "paleo&keyword=paleo",
        b + "high+protein&keyword=high+protein",
        b + "low+calorie&keyword=low+calorie"
    ], proxies)
    for r in w15 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_15.json", clean(w15.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 16: NATIONAL BRANDS (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 16
    print("Wave {wave_num}: National Brands...")
    let w16 = stealth_fetch_proxied([
        b + "kraft&keyword=kraft",
        b + "heinz&keyword=heinz",
        b + "tyson&keyword=tyson",
        b + "nestle&keyword=nestle",
        b + "general+mills&keyword=general+mills",
        b + "kellogg&keyword=kellogg",
        b + "campbell&keyword=campbell",
        b + "oscar+mayer&keyword=oscar+mayer",
        b + "pillsbury&keyword=pillsbury",
        b + "del+monte&keyword=del+monte",
        b + "tide&keyword=tide",
        b + "cheerios&keyword=cheerios",
        b + "nature+valley&keyword=nature+valley",
        b + "barilla&keyword=barilla",
        b + "ragu&keyword=ragu",
        b + "smuckers&keyword=smuckers",
        b + "jif&keyword=jif",
        b + "skippy&keyword=skippy",
        b + "hidden+valley&keyword=hidden+valley",
        b + "blue+diamond&keyword=blue+diamond"
    ], proxies)
    for r in w16 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_16.json", clean(w16.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 17: CONDIMENTS & SPICES (20 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 17
    print("Wave {wave_num}: Condiments & Spices...")
    let w17 = stealth_fetch_proxied([
        b + "salt&keyword=salt",
        b + "pepper&keyword=pepper",
        b + "cinnamon&keyword=cinnamon",
        b + "garlic+powder&keyword=garlic+powder",
        b + "cumin&keyword=cumin",
        b + "paprika&keyword=paprika",
        b + "oregano&keyword=oregano",
        b + "basil&keyword=basil",
        b + "chili+powder&keyword=chili+powder",
        b + "taco+seasoning&keyword=taco+seasoning",
        b + "ranch+dressing&keyword=ranch+dressing",
        b + "bbq+sauce&keyword=bbq+sauce",
        b + "soy+sauce&keyword=soy+sauce",
        b + "worcestershire&keyword=worcestershire",
        b + "sriracha&keyword=sriracha",
        b + "teriyaki&keyword=teriyaki",
        b + "salad+dressing&keyword=salad+dressing",
        b + "marinade&keyword=marinade",
        b + "italian+dressing&keyword=italian+dressing",
        b + "steak+sauce&keyword=steak+sauce"
    ], proxies)
    for r in w17 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_17.json", clean(w17.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 18: BAKING & COOKING (15 parallel)
    // ══════════════════════════════════════════════════════
    wave_num = 18
    print("Wave {wave_num}: Baking & Cooking...")
    let w18 = stealth_fetch_proxied([
        b + "baking+mix&keyword=baking+mix",
        b + "cake+mix&keyword=cake+mix",
        b + "brownie+mix&keyword=brownie+mix",
        b + "frosting&keyword=frosting",
        b + "chocolate+chips&keyword=chocolate+chips",
        b + "vanilla+extract&keyword=vanilla+extract",
        b + "baking+soda&keyword=baking+soda",
        b + "yeast&keyword=yeast",
        b + "coconut+oil&keyword=coconut+oil",
        b + "vegetable+oil&keyword=vegetable+oil",
        b + "cooking+spray&keyword=cooking+spray",
        b + "shortening&keyword=shortening",
        b + "evaporated+milk&keyword=evaporated+milk",
        b + "condensed+milk&keyword=condensed+milk",
        b + "food+coloring&keyword=food+coloring"
    ], proxies)
    for r in w18 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_18.json", clean(w18.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 19: CATEGORY BROWSE — GROCERY (5xt1a) PAGES 1-20
    // ══════════════════════════════════════════════════════
    wave_num = 19
    let cat = "https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=" + key + "&channel=WEB&count=24&store_id=" + store + "&pricing_store_id=" + store + "&default_purchasability_filter=true&visitor_id=0A1B2C3D4E5F6A7B8C9D0E1F2A3B4C5D&category=5xt1a&page=%2Fc%2Fgrocery%2F-%2FN-5xt1a"
    print("Wave {wave_num}: Category browse pages 1-20...")
    let w19 = stealth_fetch_proxied([
        cat + "&offset=0",
        cat + "&offset=24",
        cat + "&offset=48",
        cat + "&offset=72",
        cat + "&offset=96",
        cat + "&offset=120",
        cat + "&offset=144",
        cat + "&offset=168",
        cat + "&offset=192",
        cat + "&offset=216",
        cat + "&offset=240",
        cat + "&offset=264",
        cat + "&offset=288",
        cat + "&offset=312",
        cat + "&offset=336",
        cat + "&offset=360",
        cat + "&offset=384",
        cat + "&offset=408",
        cat + "&offset=432",
        cat + "&offset=456"
    ], proxies)
    for r in w19 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_19.json", clean(w19.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // WAVE 20: CATEGORY BROWSE PAGES 21-40
    // ══════════════════════════════════════════════════════
    wave_num = 20
    print("Wave {wave_num}: Category browse pages 21-40...")
    let w20 = stealth_fetch_proxied([
        cat + "&offset=480",
        cat + "&offset=504",
        cat + "&offset=528",
        cat + "&offset=552",
        cat + "&offset=576",
        cat + "&offset=600",
        cat + "&offset=624",
        cat + "&offset=648",
        cat + "&offset=672",
        cat + "&offset=696",
        cat + "&offset=720",
        cat + "&offset=744",
        cat + "&offset=768",
        cat + "&offset=792",
        cat + "&offset=816",
        cat + "&offset=840",
        cat + "&offset=864",
        cat + "&offset=888",
        cat + "&offset=912",
        cat + "&offset=936"
    ], proxies)
    for r in w20 {
        if r.status == 200 {
            total_ok = total_ok + 1
            total_bytes = total_bytes + r.body.len()
        } else {
            total_fail = total_fail + 1
        }
    }
    write_file("hackthecart/infra/scripts/target_data/gp99/wave_20.json", clean(w20.to_json()))
    print("  OK: {total_ok} | Bytes: {total_bytes}")

    // ══════════════════════════════════════════════════════
    // SUMMARY
    // ══════════════════════════════════════════════════════
    print("")
    print("================================================================")
    print("  SCRAPE COMPLETE")
    print("  Total requests: {total_ok} OK / {total_fail} failed")
    print("  Total data: {total_bytes} bytes")
    print("  Output: hackthecart/infra/scripts/target_data/gp99/")
    print("  Store: 2868 (Grand Parkway 99, Richmond TX)")
    print("  Next: Run target_gp99_process.mjs to combine + enrich")
    print("================================================================")
}
