// tests/equivalence_clusterer_test.tl
import hackthecart.import.equivalence_clusterer

fn main() {
    let groups = cluster_all_categories()?
    if groups.len == 0 { print("FAIL: no groups"); exit(1) }
    print("PASS: created {groups.len} equivalence groups")
}
