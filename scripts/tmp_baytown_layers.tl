fn main() {
  let url = "https://mapdata.baytown.org/arcgis/rest/services/ArcgisOnline/BaytownLayers/MapServer/layers?f=pjson"
  let r = http.batch([url], 1, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})[0]
  print("status=" + r.status.to_string() + " len=" + r.body.len().to_string())
  write_file("E:/Nixe/tmp_baytown_layers.json", r.body)
}
