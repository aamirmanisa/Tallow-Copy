fn main() {
  let loc = "-94.872070278447,29.762770836131"
  let extent = "-94.8900,29.7450,-94.8500,29.7850"
  let base = "https://geocode.arcgis.com/arcgis/rest/services/World/GeocodeServer/findAddressCandidates"
  let urls = [
    base + "?f=pjson&maxLocations=80&SingleLine=business&category=POI&location=" + loc + "&searchExtent=" + extent,
    base + "?f=pjson&maxLocations=80&SingleLine=store&category=POI&location=" + loc + "&searchExtent=" + extent,
    base + "?f=pjson&maxLocations=80&SingleLine=gas%20station&category=POI&location=" + loc + "&searchExtent=" + extent
  ]
  let rs = http.batch(urls, 20, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_poi_near_bound_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
