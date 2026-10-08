fn main() {
  let url = "https://overpass-api.de/api/interpreter?data=[out:json][timeout:25];node(29.7625,-94.8725,29.7630,-94.8715);out;"
  let r = http.batch([url], 1, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})[0]
  print("status=" + r.status.to_string() + " len=" + r.body.len().to_string())
  write_file("E:/Nixe/tmp_overpass_test.json", r.body)
}
