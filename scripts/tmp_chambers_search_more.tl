fn main() {
  let urls = [
    "https://www.chamberscad.org/Home/Search?SearchOption=basic&Keyword=GRAND%20PKWY%20S%20BAYTOWN%20TX%2077523",
    "https://www.chamberscad.org/Home/Search?SearchOption=basic&Keyword=2350%20GRAND%20PKWY%20S%20E%20BAYTOWN%20TX%2077523",
    "https://www.chamberscad.org/Home/Search?SearchOption=basic&Keyword=2822%20GRAND%20PKWY%20S%20E%20BAYTOWN%20TX%2077523",
    "https://www.chamberscad.org/Home/Search?SearchOption=basic&Keyword=8944%20E%20GRAND%20PARKWAY%20S%20BAYTOWN%20TX%2077523"
  ]
  let rs = http.batch(urls, 10, {"User-Agent":"Mozilla/5.0","Accept":"text/html,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_chambers_search_more_" + i.to_string() + ".html", r.body)
    i = i + 1
  }
}
