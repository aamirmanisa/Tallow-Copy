// Test: @legal annotation audit log emission (Gap 10)

@legal(basis: .public_data, purpose: "price monitoring")
fn scrape_prices() -> i64 {
    print("scraping...")
    42
}

fn main() {
    let price = scrape_prices()
    print(price)
}
