fn main() {
    let urls = [
        "https://hcad.org/",
        "https://hcad.org/property-search/",
        "https://hcad.org/search-results/?st=8944+E+Grand+Parkway+S",
        "https://hcad.org/records/"
    ]
    let headers = {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
        "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"
    }
    let rs = http.batch(urls, 10, headers)
    var i = 0
    while i < rs.len {
        let r = rs[i]
        let preview = if r.body.len() > 160 { r.body.slice(0, 160) } else { r.body }
        print(i.to_string() + "|" + r.status.to_string() + "|" + r.url + "|" + preview.replace("\n", " "))
        write_file("E:/Nixe/tmp_hcad_org_" + i.to_string() + ".html", r.body)
        i = i + 1
    }
}
