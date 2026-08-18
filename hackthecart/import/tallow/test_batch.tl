@legal(
    basis: .public_data,
    purpose: "batch http fetch test",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 3.per_second
)
fn main() {
    let urls = [
        "https://world.openfoodfacts.org/api/v2/product/0078800112100.json?fields=product_name,nutriscore_grade,nutriments",
        "https://world.openfoodfacts.org/api/v2/product/040000221876.json?fields=product_name,nutriscore_grade,nutriments",
        "https://world.openfoodfacts.org/api/v2/product/078742269535.json?fields=product_name,nutriscore_grade,nutriments"
    ]
    print("Testing http.batch with 3 URLs...")
    let responses = http.batch(urls, 3)
    print("Got {responses.len} responses")
    for r in responses {
        print("  status={r.status} body_len={r.body.len}")
    }
}
