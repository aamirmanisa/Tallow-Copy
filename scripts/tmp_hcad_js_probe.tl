fn main() {
    let urls = [
        "https://search.hcad.org/js/interop.js",
        "https://search.hcad.org/js/buildingSummary.js",
        "https://search.hcad.org/js/dataTable.js",
        "https://search.hcad.org/js/storageHelper.js",
        "https://search.hcad.org/js/cookieHelper.js"
    ]
    let headers = {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
        "Accept": "application/javascript,text/javascript,*/*"
    }
    let rs = http.batch(urls, 10, headers)
    var i = 0
    while i < rs.len {
        let r = rs[i]
        print(i.to_string() + "|" + r.status.to_string() + "|" + r.url + "|len=" + r.body.len().to_string())
        write_file("E:/Nixe/tmp_hcad_js_" + i.to_string() + ".js", r.body)
        i = i + 1
    }
}
