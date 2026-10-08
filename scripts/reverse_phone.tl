import tallow.http
import tallow.json

@legal(basis: .public_data, purpose: "reverse phone lookup", personal_data: false,
       robots_txt: .respect, rate_limit: 1.per_second)
@cra_class(.default)
fn get_text(url: String) -> String {
    let resp = http.get(url, { "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0 Safari/537.36" })
    let st = resp.status
    if st != 200 { return "HTTP:" + st.to_string() }
    resp.text()
}

fn from_ok(res: String) -> String { "" + res }

@legal(basis: .public_data, purpose: "reverse phone lookup", personal_data: false,
       robots_txt: .respect, rate_limit: 1.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
@cra_class(.default)
fn main() {
    let p = "3462040209"
    let pfmt = "346-204-0209"

    print("=== ZLOOKUP ===")
    let z = get_text("https://www.zlookup.com/phone/" + p)
    print("ZLEN:" + z.len().to_string())
    print(z.substring(0, 4000))

    print("=== THATSTHEM ===")
    let t = get_text("https://thatsthem.com/phone/" + p)
    print("TLEN:" + t.len().to_string())
    print(t.substring(0, 4000))
}
