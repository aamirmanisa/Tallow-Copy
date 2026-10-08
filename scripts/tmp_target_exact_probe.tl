fn main() {
  let urls = [
    "https://geocode.arcgis.com/arcgis/rest/services/World/GeocodeServer/findAddressCandidates?f=pjson&maxLocations=20&SingleLine=8944%20E%20Grand%20Pkwy%20S%2C%20Baytown%2C%20TX%2077523&category=POI",
    "https://geocode.arcgis.com/arcgis/rest/services/World/GeocodeServer/findAddressCandidates?f=pjson&maxLocations=20&SingleLine=8944%20E%20Grand%20Pkwy%20S%2C%20Baytown%2C%20TX%2077523"
  ]
  let rs = http.batch(urls, 4, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_target_exact_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
