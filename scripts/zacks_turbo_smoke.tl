@legal(basis: .public_data, purpose: "zacks turbo smoke")
fn main() {
    let u1 = "https://quote-feed.zacks.com/index.php?t=AAPL"
    let u2 = "https://quote-feed.zacks.com/index.php?t=MSFT"
    let urls = [u1, u2]
    let rs = http.batch(urls, 20)
    print("responses=" + rs.len.to_string())
    for r in rs {
        print("status=" + r.status.to_string() + " len=" + r.body.len().to_string())
        let j = r.body.parse_json()
        if j.is_err() { print("json_err") } else { print("json_ok") }
    }
}