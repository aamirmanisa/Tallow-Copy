fn main() {
  let urls = [
    "https://geocode.arcgis.com/arcgis/rest/services/World/GeocodeServer/reverseGeocode?f=pjson&location=-94.96425,29.753365",
    "https://geocode.arcgis.com/arcgis/rest/services/World/GeocodeServer/reverseGeocode?f=pjson&location=-95.289103,29.717135"
  ]
  let rs = http.batch(urls, 4, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_reverse_kroozin_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
