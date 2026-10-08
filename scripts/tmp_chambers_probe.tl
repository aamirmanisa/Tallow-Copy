fn main() {
  let urls = [
    "https://services1.arcgis.com/BSnEnFfEn54YLVeq/ArcGIS/rest/services/Chambers_2025/FeatureServer/0?f=pjson",
    "https://services1.arcgis.com/BSnEnFfEn54YLVeq/ArcGIS/rest/services/Chambers_2025/FeatureServer/0/query?where=1%3D1&outFields=*&returnGeometry=false&resultRecordCount=1&f=pjson"
  ]
  let rs = http.batch(urls, 10, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_chambers_probe_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
