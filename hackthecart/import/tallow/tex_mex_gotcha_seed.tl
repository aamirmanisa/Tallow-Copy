// tex_mex_gotcha_seed.tl — Houston-specific Spanish/English grocery vocab
// Wave 2 Task T9 — 30 Tex-Mex gotcha synonyms seeded into `synonym` table

struct GotchaSyn {
    canonical: String,
    en:        String,
    es:        String,
    region:    String,
    note:      String
}

const SEEDS: []GotchaSyn = [
    GotchaSyn { canonical: "cilantro",       en: "cilantro",            es: "cilantro",       region: "mx", note: "soft annual" },
    GotchaSyn { canonical: "culantro",       en: "culantro",            es: "recao",          region: "pr", note: "different plant from cilantro" },
    GotchaSyn { canonical: "ejotes",         en: "green beans",         es: "ejotes",         region: "mx", note: "" },
    GotchaSyn { canonical: "chayote",        en: "chayote",             es: "chayote",        region: "mx", note: "aka mirliton in LA" },
    GotchaSyn { canonical: "chayote",        en: "mirliton",            es: "mirliton",       region: "us", note: "Louisiana name" },
    GotchaSyn { canonical: "jamaica",        en: "hibiscus",            es: "jamaica",        region: "mx", note: "dried flower for agua fresca" },
    GotchaSyn { canonical: "masa_harina",    en: "corn flour for tortillas", es: "masa harina", region: "mx", note: "nixtamalized" },
    GotchaSyn { canonical: "manteca",        en: "lard",                es: "manteca",        region: "mx", note: "" },
    GotchaSyn { canonical: "cabrito",        en: "young goat",          es: "cabrito",        region: "mx", note: "milk-fed kid" },
    GotchaSyn { canonical: "chivo",          en: "goat (mature)",       es: "chivo",          region: "mx", note: "older than cabrito" },
    GotchaSyn { canonical: "queso_fresco",   en: "fresh cheese",        es: "queso fresco",   region: "mx", note: "" },
    GotchaSyn { canonical: "queso_oaxaca",   en: "string cheese mexican", es: "queso oaxaca", region: "mx", note: "" },
    GotchaSyn { canonical: "crema",          en: "mexican sour cream",  es: "crema",          region: "mx", note: "thinner than US sour cream" },
    GotchaSyn { canonical: "nopales",        en: "cactus paddles",      es: "nopales",        region: "mx", note: "" },
    GotchaSyn { canonical: "tomatillo",      en: "tomatillo",           es: "tomate verde",   region: "mx", note: "" },
    GotchaSyn { canonical: "epazote",        en: "epazote",             es: "epazote",        region: "mx", note: "bean herb" },
    GotchaSyn { canonical: "piloncillo",     en: "unrefined cane sugar", es: "piloncillo",    region: "mx", note: "cone shaped" },
    GotchaSyn { canonical: "achiote",        en: "annatto",             es: "achiote",        region: "mx", note: "red coloring" },
    GotchaSyn { canonical: "guajillo",       en: "guajillo chili",      es: "chile guajillo", region: "mx", note: "dried" },
    GotchaSyn { canonical: "ancho",          en: "ancho chili",         es: "chile ancho",    region: "mx", note: "dried poblano" },
    GotchaSyn { canonical: "pasilla",        en: "pasilla chili",       es: "chile pasilla",  region: "mx", note: "" },
    GotchaSyn { canonical: "platano_macho",  en: "plantain",            es: "plátano macho",  region: "mx", note: "" },
    GotchaSyn { canonical: "yuca",           en: "cassava",             es: "yuca",           region: "co", note: "aka manioc" },
    GotchaSyn { canonical: "malanga",        en: "malanga",             es: "malanga",        region: "cu", note: "tuber" },
    GotchaSyn { canonical: "aji_dulce",      en: "sweet pepper",        es: "ají dulce",      region: "ve", note: "non-spicy" },
    GotchaSyn { canonical: "loroco",         en: "loroco flower",       es: "loroco",         region: "sv", note: "edible flower bud" },
    GotchaSyn { canonical: "longaniza",      en: "longaniza sausage",   es: "longaniza",      region: "mx", note: "" },
    GotchaSyn { canonical: "chorizo_mex",    en: "mexican chorizo",     es: "chorizo mexicano", region: "mx", note: "raw, crumbly" },
    GotchaSyn { canonical: "horchata_base",  en: "rice horchata mix",   es: "horchata",       region: "mx", note: "" },
    GotchaSyn { canonical: "tamarindo",      en: "tamarind",            es: "tamarindo",      region: "mx", note: "pulp/pod" }
]

fn seed_tex_mex_synonyms() -> Result<u32> {
    var n: u32 = 0
    for g in SEEDS {
        db_insert_synonym(g.canonical, g.en, "en", "tex-mex-gotcha", Some(g.region))?
        db_insert_synonym(g.canonical, g.es, "es", "tex-mex-gotcha", Some(g.region))?
        n = n + 1
    }
    Ok(n)
}
