fn main() {
  let base = "https://geocode.arcgis.com/arcgis/rest/services/World/GeocodeServer/findAddressCandidates"
  let loc = "-94.872070278447,29.762770836131"
  let urls = [
    base + "?f=pjson&maxLocations=50&SingleLine=business&category=POI&location=" + loc,
    base + "?f=pjson&maxLocations=50&SingleLine=store&category=POI&location=" + loc,
    base + "?f=pjson&maxLocations=50&SingleLine=gas%20station&category=POI&location=" + loc,
    base + "?f=pjson&maxLocations=50&SingleLine=restaurant&category=POI&location=" + loc
  ]
  let rs = http.batch(urls, 20, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_poi_nearby_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
