fn main() {
    let urls = [
        "https://public.hcad.org/records/QuickSearch.asp",
        "https://public.hcad.org/Records/QuickSearch.asp",
        "https://public.hcad.org/records/results.asp",
        "https://public.hcad.org/records/real.asp",
        "https://public.hcad.org/records/Real.asp",
        "https://public.hcad.org/records/query.asp",
        "https://public.hcad.org/records/default.asp",
        "https://public.hcad.org/"
    ]
    let headers = {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
        "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"
    }
    let rs = http.batch(urls, 30, headers)
    var i = 0
    while i < rs.len {
        let r = rs[i]
        let preview = if r.body.len() > 120 {
            r.body.slice(0, 120)
        } else {
            r.body
        }
        print(i.to_string() + "|" + r.status.to_string() + "|" + r.url + "|" + preview.replace("\n", " "))
        i = i + 1
    }
}
