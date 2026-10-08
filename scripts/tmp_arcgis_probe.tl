fn main() {
    let urls = [
        "https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1?f=pjson",
        "https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query?where=1%3D1&outFields=*&returnGeometry=false&resultRecordCount=1&f=pjson",
        "https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query?where=UPPER(situs_addr)%20LIKE%20'%258944%20E%20GRAND%20PARKWAY%20S%25'&outFields=*&returnGeometry=false&f=pjson"
    ]
    let rs = http.batch(urls, 20, {"User-Agent":"Mozilla/5.0","Accept":"application/json,*/*"})
    var i = 0
    while i < rs.len {
        let r = rs[i]
        print(i.to_string() + " status=" + r.status.to_string() + " len=" + r.body.len().to_string())
        write_file("E:/Nixe/tmp_arcgis_probe_" + i.to_string() + ".json", r.body)
        i = i + 1
    }
}
