fn main() {
    let urls = [
        "https://search.hcad.org/",
        "https://search.hcad.org/?q=8944%20E%20Grand%20Parkway%20S",
        "https://search.hcad.org/search?q=8944%20E%20Grand%20Parkway%20S"
    ]
    let headers = {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
        "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"
    }
    let rs = http.batch(urls, 10, headers)
    var i = 0
    while i < rs.len {
        let r = rs[i]
        print(i.to_string() + "|" + r.status.to_string() + "|len=" + r.body.len().to_string())
        write_file("E:/Nixe/tmp_hcad_search_" + i.to_string() + ".html", r.body)
        i = i + 1
    }
}
