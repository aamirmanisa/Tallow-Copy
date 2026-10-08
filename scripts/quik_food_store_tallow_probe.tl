import tallow.http

@cra_class(.class_i)
@legal(basis: .public_data, purpose: "public-source probe for Quik Food Store listing, co-located services, and parcel context", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
fn main() {
    let ua = "Mozilla/5.0 (Tallow public-source Quik Food Store probe)"
    let json_headers = {"Accept": "application/json", "User-Agent": ua}
    let html_headers = {"Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8", "User-Agent": ua}

    let urls = [
        "https://nominatim.openstreetmap.org/search?q=Quik%20Food%20Store%201102%20Lathrop%20Street%20Houston%20TX%2077020&format=jsonv2&addressdetails=1&extratags=1&limit=5",
        "https://overpass-api.de/api/interpreter?data=%5Bout%3Ajson%5D%5Btimeout%3A30%5D%3B%28nwr%28around%3A300%2C29.7690025%2C-95.3012967%29%5Bname~%22Quik%7CQuick%22%2Ci%5D%3Bnwr%28around%3A300%2C29.7690025%2C-95.3012967%29%5Bshop%3Dconvenience%5D%3B%29%3Bout%20tags%20center%3B",
        "https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query?where=site_str_num%3D1103%20AND%20site_city%3D%27HOUSTON%27%20AND%20site_str_name%20LIKE%20%27%25LATHROP%25%27&outFields=HCAD_NUM%2Cacct_num%2Cowner_name_1%2Csite_str_num%2Csite_str_name%2Csite_str_sfx%2Csite_city%2Csite_zip%2Cmail_addr_1%2Cmail_city%2Cmail_state%2Cmail_zip%2Ctotal_market_val%2Ctotal_appraised_val%2Cnew_owner_date%2Cland_use%2Cstate_class%2Clegal_dscr_1%2Clegal_dscr_2%2Cland_sqft%2Cacreage_1%2Ctax_year&returnGeometry=false&f=pjson",
        "https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query?where=site_str_num%3D1102%20AND%20site_city%3D%27HOUSTON%27%20AND%20site_str_name%20LIKE%20%27%25LATHROP%25%27&outFields=HCAD_NUM%2Cacct_num%2Cowner_name_1%2Csite_str_num%2Csite_str_name%2Csite_str_sfx%2Csite_city%2Csite_zip%2Cmail_addr_1%2Cmail_city%2Cmail_state%2Cmail_zip%2Ctotal_market_val%2Ctotal_appraised_val%2Cnew_owner_date%2Cland_use%2Cstate_class%2Clegal_dscr_1%2Clegal_dscr_2%2Cland_sqft%2Cacreage_1%2Ctax_year&returnGeometry=false&f=pjson"
    ]
    let responses = http.batch(urls, 2, json_headers)
    print("=== TALLOW_HTTP_BATCH_RESULTS ===")
    print("planned=" + urls.len.to_string())
    print("responses=" + responses.len.to_string())
    var i = 0
    for resp in responses {
        print("--- response " + i.to_string() + " ---")
        print(resp.status)
        let body = resp.text()
        print("body_len=" + body.len.to_string())
        if body.len > 1200 {
            print(body.substring(0, 1200))
        } else {
            print(body)
        }
        i = i + 1
    }

    print("=== ORLANDI_LOCATION_PAGE ===")
    let ov = http.get("https://locations.orlandivaluta.com/tx/houston/1103-lathrop-st-ste-a", html_headers)
    print(ov.status)
    let ov_body = ov.text()
    print("body_len=" + ov_body.len.to_string())
    if ov_body.len > 2000 { print(ov_body.substring(0, 2000)) } else { print(ov_body) }

    print("=== TABC_PUBLIC_INQUIRY ===")
    let tabc = http.get("https://apps.tabc.texas.gov/publicinquiry/", html_headers)
    print(tabc.status)
    let tabc_body = tabc.text()
    print("body_len=" + tabc_body.len.to_string())
    if tabc_body.len > 1500 { print(tabc_body.substring(0, 1500)) } else { print(tabc_body) }
}
