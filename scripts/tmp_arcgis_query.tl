fn main() {
    let base = "https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query"
    let where1 = "site_str_num%20%3D%208944%20AND%20UPPER(site_str_name)%20LIKE%20'%25GRAND%25PARKWAY%25'%20AND%20UPPER(site_city)%20%3D%20'BAYTOWN'"
    let where2 = "site_str_num%20%3D%208944%20AND%20UPPER(site_city)%20%3D%20'BAYTOWN'"
    let where3 = "UPPER(site_str_name)%20LIKE%20'%25GRAND%25PARKWAY%25'%20AND%20UPPER(site_city)%20%3D%20'BAYTOWN'%20AND%20site_zip%20%3D%20'77523'"
    let urls = [
      base + "?where=" + where1 + "&outFields=HCAD_NUM,acct_num,owner_name_1,owner_name_2,owner_name_3,site_str_num,site_str_pfx,site_str_name,site_str_sfx,site_str_sfx_dir,site_city,site_zip,mail_addr_1,mail_city,mail_state,mail_zip,total_market_val,total_appraised_val,new_owner_date,land_use,tax_year&returnGeometry=false&f=pjson",
      base + "?where=" + where2 + "&outFields=HCAD_NUM,acct_num,owner_name_1,owner_name_2,owner_name_3,site_str_num,site_str_pfx,site_str_name,site_str_sfx,site_str_sfx_dir,site_city,site_zip,total_market_val,total_appraised_val,tax_year&returnGeometry=false&f=pjson",
      base + "?where=" + where3 + "&outFields=HCAD_NUM,acct_num,owner_name_1,owner_name_2,owner_name_3,site_str_num,site_str_pfx,site_str_name,site_str_sfx,site_str_sfx_dir,site_city,site_zip,total_market_val,total_appraised_val,tax_year&returnGeometry=false&f=pjson"
    ]
    let rs = http.batch(urls, 20, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
    var i = 0
    while i < rs.len {
      let r = rs[i]
      print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
      write_file("E:/Nixe/tmp_arcgis_query_" + i.to_string() + ".json", r.body)
      i = i + 1
    }
}
