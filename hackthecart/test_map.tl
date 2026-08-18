// Test: map literals with string values
fn main() {
    var items = [{ n: "amazon", u: "https://a.co" }, { n: "target", u: "https://t.co" }]
    
    for item in items {
        let name = item.n
        let url = item.u
        print(name + " -> " + url)
    }
    print("Works!")
}
