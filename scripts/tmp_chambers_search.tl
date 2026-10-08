fn main() {
  let urls = [
    "https://www.chamberscad.org/Home/Search?SearchOption=basic&Keyword=8944%20E%20Grand%20Parkway%20S%2C%20Baytown%2C%20TX%2077523",
    "https://www.chamberscad.org/Home/Search?SearchOption=basic&Keyword=8944%20E%20Grand%20Parkway%20S",
    "https://www.chamberscad.org/Home/Search?SearchOption=basic&Keyword=Grand%20Pkwy%20Baytown%2077523",
    "https://www.chamberscad.org/Home/Search?SearchOption=basic&Keyword=Kroozin"
  ]
  let rs = http.batch(urls, 10, {"User-Agent":"Mozilla/5.0","Accept":"text/html,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_chambers_search_" + i.to_string() + ".html", r.body)
    i = i + 1
  }
}
