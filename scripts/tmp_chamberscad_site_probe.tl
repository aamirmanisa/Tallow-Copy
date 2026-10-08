fn main() {
  let urls = [
    "https://www.chamberscad.org/",
    "https://www.chamberscad.org/search-property",
    "https://www.chamberscad.org/property-search",
    "https://www.chamberscad.org/?s=8944+E+Grand+Parkway+S"
  ]
  let rs = http.batch(urls, 10, {"User-Agent":"Mozilla/5.0","Accept":"text/html,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_chamberscad_site_" + i.to_string() + ".html", r.body)
    i = i + 1
  }
}
