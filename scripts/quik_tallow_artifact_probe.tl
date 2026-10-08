import tallow.http
import tallow.fs

@sanitizer
fn clean(data: String) -> String {
    data
}

@cra_class(.class_i)
@legal(basis: .public_data, purpose: "save public-source scrape artifacts for Quik Food Store and co-located Orlandi Valuta", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
fn main() {
    fs.mkdir("artifacts/quik_tallow_probe")
    let ua = "Mozilla/5.0 (Tallow public-source Quik Food Store artifact probe)"
    let json_headers = {"Accept": "application/json", "User-Agent": ua}
    let html_headers = {"Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8", "User-Agent": ua}

    let nom = http.get("https://nominatim.openstreetmap.org/search?q=Quik%20Food%20Store%201102%20Lathrop%20Street%20Houston%20TX%2077020&format=jsonv2&addressdetails=1&extratags=1&limit=5", json_headers)
    write_file("artifacts/quik_tallow_probe/nominatim_quik.json", clean(nom.text()))
    print("nominatim_status=" + nom.status.to_string())
    print("nominatim_len=" + nom.text().len.to_string())

    let overpass_body = "data=%5Bout%3Ajson%5D%5Btimeout%3A30%5D%3B%28nwr%28around%3A300%2C29.7690025%2C-95.3012967%29%5Bname~%22Quik%7CQuick%22%2Ci%5D%3Bnwr%28around%3A300%2C29.7690025%2C-95.3012967%29%5Bshop%3Dconvenience%5D%3B%29%3Bout%20tags%20center%3B"
    let over = http.post("https://overpass-api.de/api/interpreter", overpass_body, {"Accept": "application/json", "Content-Type": "application/x-www-form-urlencoded", "User-Agent": ua})
    write_file("artifacts/quik_tallow_probe/overpass_quik.json", clean(over.text()))
    print("overpass_status=" + over.status.to_string())
    print("overpass_len=" + over.text().len.to_string())

    let parcel1103 = http.get("https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query?where=site_str_num%3D1103%20AND%20site_city%3D%27HOUSTON%27%20AND%20site_str_name%20LIKE%20%27%25LATHROP%25%27&outFields=HCAD_NUM%2Cacct_num%2Cowner_name_1%2Csite_str_num%2Csite_str_name%2Csite_str_sfx%2Csite_city%2Csite_zip%2Cmail_addr_1%2Cmail_city%2Cmail_state%2Cmail_zip%2Ctotal_market_val%2Ctotal_appraised_val%2Cnew_owner_date%2Cland_use%2Cstate_class%2Clegal_dscr_1%2Clegal_dscr_2%2Cland_sqft%2Cacreage_1%2Ctax_year&returnGeometry=false&f=pjson", json_headers)
    write_file("artifacts/quik_tallow_probe/harris_parcel_1103.json", clean(parcel1103.text()))
    print("parcel1103_status=" + parcel1103.status.to_string())
    print("parcel1103_len=" + parcel1103.text().len.to_string())

    let ov = http.get("https://locations.orlandivaluta.com/tx/houston/1103-lathrop-st-ste-a", html_headers)
    write_file("artifacts/quik_tallow_probe/orlandi_1103_lathrop.html", clean(ov.text()))
    print("orlandi_status=" + ov.status.to_string())
    print("orlandi_len=" + ov.text().len.to_string())

    let tabc = http.get("https://apps.tabc.texas.gov/publicinquiry/", html_headers)
    write_file("artifacts/quik_tallow_probe/tabc_public_inquiry.html", clean(tabc.text()))
    print("tabc_status=" + tabc.status.to_string())
    print("tabc_len=" + tabc.text().len.to_string())
}
