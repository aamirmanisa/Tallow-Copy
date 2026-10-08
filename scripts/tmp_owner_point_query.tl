fn main() {
  let pt = "-94.872070278447,29.762770836131"
  let q = "geometry=" + pt + "&geometryType=esriGeometryPoint&inSR=4326&spatialRel=esriSpatialRelIntersects&outFields=ParcelID,CurrentOwner,PropertyAddress,PropertyCity,PropertyState,PropertyZip,MailTo,MailingAddress,MailingAddress2,MailingCity,MailingState,MailingZip,County,LegalDescription,LandArea,TotalLivingArea,ExemptionType&returnGeometry=false&f=pjson"
  let urls = [
    "https://mapdata.baytown.org/arcgis/rest/services/ArcgisOnline/BaytownLayers/MapServer/132/query?" + q,
    "https://mapdata.baytown.org/arcgis/rest/services/ArcgisOnline/BaytownLayers/MapServer/131/query?" + q,
    "https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query?geometry=" + pt + "&geometryType=esriGeometryPoint&inSR=4326&spatialRel=esriSpatialRelIntersects&outFields=HCAD_NUM,acct_num,owner_name_1,owner_name_2,owner_name_3,site_str_num,site_str_pfx,site_str_name,site_str_sfx,site_str_sfx_dir,site_city,site_zip,mail_addr_1,mail_city,mail_state,mail_zip,total_market_val,total_appraised_val,new_owner_date,land_use,tax_year&returnGeometry=false&f=pjson"
  ]
  let rs = http.batch(urls, 20, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
  var i = 0
  while i < rs.len {
    let r = rs[i]
    print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_owner_point_" + i.to_string() + ".json", r.body)
    i = i + 1
  }
}
