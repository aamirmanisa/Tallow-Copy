fn main() {
  let url = "https://www.chamberscad.org/js/adminJs/DataTableConstants.js"
  let r = http.batch([url], 1, {"User-Agent":"Mozilla/5.0","Accept":"application/javascript,*/*"})[0]
  print("status=" + r.status.to_string() + " len=" + r.body.len().to_string())
  write_file("E:/Nixe/tmp_chambers_DataTableConstants.js", r.body)
}
