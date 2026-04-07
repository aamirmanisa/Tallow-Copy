// equivalence_clusterer.tl — group canonicals into equivalence groups
// W2-T4 HackTheCart search engine

struct ClusterRule {
    category:       String,
    defining_attrs: []String,
    tolerance:      Map<String, f64>
}

struct CanonicalProduct {
    canonical_id: String,
    category:     String,
    attributes:   Map<String, String>
}

impl CanonicalProduct {
    fn attribute(self, name: String) -> Option<String> {
        self.attributes.get(name)
    }
}

struct EquivalenceGroup {
    group_id:      String,
    category:      String,
    key:           String,
    canonical_ids: []String
}

fn load_rules() -> Result<[]ClusterRule> {
    let dir = "hackthecart/core/data/clustering_rules"
    let files = tallow.fs.list_dir(dir)?
        .filter { f -> f.ends_with(".json") }
    files.map { f ->
        let raw = tallow.fs.read_file("{dir}/{f}")?
        raw.parse::<ClusterRule>()
    }.collect_ok()
}

fn db_query_canonicals_by_category(category: String) -> Result<[]CanonicalProduct> {
    let conn = tallow.db.connect(env("DATABASE_URL"))?
    let rows = conn.query(
        "SELECT canonical_id, category, attributes FROM canonical_product WHERE category = $1",
        [category]
    )?
    let out = rows.map { r ->
        CanonicalProduct {
            canonical_id: r.get("canonical_id"),
            category:     r.get("category"),
            attributes:   r.get_json("attributes")
        }
    }
    Ok(out)
}

fn db_insert_equivalence_group(g: EquivalenceGroup) -> Result<()> {
    let conn = tallow.db.connect(env("DATABASE_URL"))?
    conn.exec(
        "INSERT INTO equivalence_group (group_id, category, key, canonical_ids)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (group_id) DO UPDATE SET canonical_ids = EXCLUDED.canonical_ids",
        [g.group_id, g.category, g.key, g.canonical_ids]
    )?
    Ok(())
}

fn compute_key(c: CanonicalProduct, rule: ClusterRule) -> String {
    let parts = rule.defining_attrs.map { attr ->
        c.attribute(attr).unwrap_or("?")
    }
    parts.join("|")
}

@legal(
    basis:         .public_data,
    purpose:       "equivalence clustering for grocery comparison",
    personal_data: false,
    retain_for:    365.days
)
fn cluster_all_categories() -> Result<[]EquivalenceGroup> {
    let rules = load_rules()?
    var all_groups: []EquivalenceGroup = []
    for rule in rules {
        let canonicals = db_query_canonicals_by_category(rule.category)?
        var by_key: Map<String, []String> = Map.new()
        for c in canonicals {
            let key = compute_key(c, rule)
            by_key.entry(key).or_insert([]).push(c.canonical_id)
        }
        for (key, ids) in by_key.entries() {
            let g = EquivalenceGroup {
                group_id:      "eq-{rule.category}-{key.hash()}",
                category:      rule.category,
                key:           key,
                canonical_ids: ids
            }
            db_insert_equivalence_group(g)?
            all_groups.push(g)
        }
    }
    Ok(all_groups)
}
