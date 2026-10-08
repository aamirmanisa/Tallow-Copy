fn main() {
  let url = "https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query?where=site_str_num%3D8944%20AND%20site_str_name%20LIKE%20%27%25GRAND%25%27&outFields=HCAD_NUM,owner_name_1,site_str_num,site_str_name,site_city,site_zip,mail_addr_1,mail_city,mail_state,mail_zip,total_market_val,total_appraised_val,tax_year&returnGeometry=false&f=pjson"
  let r = http.batch([url], 1, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})[0]
  print("status=" + r.status.to_string() + " len=" + r.body.len().to_string())
  write_file("E:/Nixe/tmp_harris_8944_grand.json", r.body)
}
