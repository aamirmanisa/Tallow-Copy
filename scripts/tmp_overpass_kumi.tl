fn main() {
  let url = "https://overpass.kumi.systems/api/interpreter?data=%5Bout%3Ajson%5D%5Btimeout%3A25%5D%3Bnode%2829.7625%2C-94.8725%2C29.7630%2C-94.8715%29%3Bout%3B"
  let r = http.batch([url], 1, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})[0]
  print("status=" + r.status.to_string() + " len=" + r.body.len().to_string())
  write_file("E:/Nixe/tmp_overpass_kumi.json", r.body)
}
