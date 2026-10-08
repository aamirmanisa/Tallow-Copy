fn main() {
  let base = "https://services1.arcgis.com/BSnEnFfEn54YLVeq/ArcGIS/rest/services/Chambers_2025/FeatureServer/0/query"
  let where1 = "SITUS%20LIKE%20'%258944%25'"
  let where2 = "SITUS%20LIKE%20'%25GRAND%25PKWY%25'"
  let where3 = "SITUS%20LIKE%20'%25GRAND%25PARKWAY%25'"
  let where4 = "SITUS%20LIKE%20'%25BAYTOWN%25TX%2077523%25'"
  let urls = [
    base + "?where=" + where1 + "&outFields=PARCELID,LEGALDESC,SITUS&returnGeometry=false&f=pjson",
    base + "?where=" + where2 + "&outFields=PARCELID,LEGALDESC,SITUS&returnGeometry=false&f=pjson",
    base + "?where=" + where3 + "&outFields=PARCELID,LEGALDESC,SITUS&returnGeometry=false&f=pjson",
    base + "?where=" + where4 + "&outFields=PARCELID,LEGALDESC,SITUS&returnGeometry=false&resultRecordCount=2000&f=pjson"
  ]
  let rs = http.batch(urls, 20, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_chambers_query_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
