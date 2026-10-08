fn main() {
  let urls = [
    "https://feature.geographic.texas.gov/arcgis/rest/services/Parcels/stratmap24_land_parcels_48/MapServer?f=pjson",
    "https://feature.geographic.texas.gov/arcgis/rest/services/Parcels/stratmap24_land_parcels_48/MapServer/0?f=pjson",
    "https://feature.geographic.texas.gov/arcgis/rest/services/Parcels/stratmap19_land_parcels_48/MapServer/0?f=pjson",
    "https://feature.tnris.org/arcgis/rest/services/Parcels/stratmap25_land_parcels_48/MapServer?f=pjson",
    "https://feature.tnris.org/arcgis/rest/services/Parcels/stratmap25_land_parcels_48/MapServer/0?f=pjson",
    "https://feature.tnris.org/arcgis/rest/services/Parcels/stratmap25_land_parcels_48/FeatureServer/0?f=pjson"
  ]
  let rs = http.batch(urls, 20, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_stratmap_url_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
