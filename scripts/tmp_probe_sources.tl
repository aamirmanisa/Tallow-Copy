fn main() {
    let urls = [
        "https://public.hcad.org/records/quicksearch.asp",
        "https://api.opencorporates.com/v0.4/companies/search?q=Kroozin&jurisdiction_code=us_tx",
        "https://nominatim.openstreetmap.org/search?format=json&q=8944%20E%20Grand%20Parkway%20S%2C%20Baytown%2C%20TX%2077523"
    ]
    let headers = {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
        "Accept": "application/json, text/html, */*"
    }

    let rs = http.batch(urls, 20, headers)
    var i = 0
    while i < rs.len {
        let r = rs[i]
        print("idx=" + i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
        write_file("probe_" + i.to_string() + ".txt", r.body)
        i = i + 1
    }
}
