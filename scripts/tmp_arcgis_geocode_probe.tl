fn main() {
  let url = "https://geocode.arcgis.com/arcgis/rest/services/World/GeocodeServer/findAddressCandidates?f=pjson&maxLocations=5&SingleLine=8944%20E%20Grand%20Parkway%20S%2C%20Baytown%2C%20TX%2077523"
  let r = http.batch([url], 1, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})[0]
  print("status=" + r.status.to_string() + " len=" + r.body.len().to_string())
  write_file("E:/Nixe/tmp_arcgis_geocode_8944.json", r.body)
}
