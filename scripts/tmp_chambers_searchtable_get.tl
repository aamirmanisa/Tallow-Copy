fn main() {
  let urls = [
    "https://www.chamberscad.org/Home/SearchTableV2?keyword=8944%20E%20Grand%20Parkway%20S%2C%20Baytown%2C%20TX%2077523&page=0&rows=20&strSortBy=0,asc",
    "https://www.chamberscad.org/Home/SearchTableV2?keyword=GRAND%20PKWY%20S%20BAYTOWN%20TX%2077523&page=0&rows=20&strSortBy=0,asc"
  ]
  let rs = http.batch(urls, 4, {"User-Agent":"Mozilla/5.0","Accept":"application/json,text/plain,*/*","X-Requested-With":"XMLHttpRequest"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_chambers_searchtable_get_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
