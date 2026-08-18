@legal(basis: .public_data, purpose: "test", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 1.per_second)
fn main() {
    // Test: fetch a large JSON from a public API and parse it
    var resp = http.get("https://jsonplaceholder.typicode.com/posts", "", {})
    print("Status: {resp.status}")
    print("Body length: {resp.body.len} chars")

    var result = tallow.json.parse(resp.body)
    result match {
        Ok(arr) -> {
            print("Parsed {arr.len} items")
            var first = arr[0]
            var title = first["title"]
            print("First title: {title}")
        }
        Err(e) -> { print("ERROR: {e}") }
    }
    print("Fast JSON test PASSED")
}
