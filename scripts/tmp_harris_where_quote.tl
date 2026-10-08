fn main() {
  let url = "https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query?where=site_str_num%3D8944%20AND%20site_city%3D%27BAYTOWN%27&outFields=*&returnGeometry=false&f=pjson"
  let r = http.batch([url], 1, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})[0]
  print("status=" + r.status.to_string() + " len=" + r.body.len().to_string())
  write_file("E:/Nixe/tmp_harris_where_quote.json", r.body)
}
