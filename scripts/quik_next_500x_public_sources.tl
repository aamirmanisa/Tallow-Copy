import tallow.http
import tallow.fs

@sanitizer
fn clean(data: String) -> String {
    data
}

@cra_class(.class_i)
@legal(basis: .public_data, purpose: "reproducible public-source scrape for Quik Food Store / AMSAL BUSINESS LLC deeper records", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
fn main() {
    fs.mkdir("artifacts/quik_next_500x/tallow")
    let ua = "Mozilla/5.0 (Tallow public-records research for Quik Food Store AMSAL BUSINESS LLC)"
    let json_headers = {"Accept": "application/json", "User-Agent": ua}
    let html_headers = {"Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8", "User-Agent": ua}

    let comptroller = http.get("https://comptroller.texas.gov/data-search/franchise-tax/32072821633", json_headers)
    write_file("artifacts/quik_next_500x/tallow/comptroller_amsal_32072821633.json", clean(comptroller.text()))
    print("comptroller_status=" + comptroller.status.to_string())
    print("comptroller_len=" + comptroller.text().len.to_string())

    let parcel1103 = http.get("https://services.arcgis.com/su8ic9KbA7PYVxPS/ArcGIS/rest/services/Harris_County_Parcels/FeatureServer/1/query?where=site_str_num%3D1103%20AND%20site_city%3D%27HOUSTON%27%20AND%20site_str_name%20LIKE%20%27%25LATHROP%25%27&outFields=*&returnGeometry=false&f=pjson", json_headers)
    write_file("artifacts/quik_next_500x/tallow/harris_parcel_1103_lathrop.json", clean(parcel1103.text()))
    print("parcel1103_status=" + parcel1103.status.to_string())
    print("parcel1103_len=" + parcel1103.text().len.to_string())

    let nom = http.get("https://nominatim.openstreetmap.org/search?q=Quik%20Food%20Store%201103%20Lathrop%20St%20Ste%20A%20Houston%20TX%2077020&format=jsonv2&addressdetails=1&extratags=1&limit=5", json_headers)
    write_file("artifacts/quik_next_500x/tallow/nominatim_quik_1103_search.json", clean(nom.text()))
    print("nominatim_status=" + nom.status.to_string())
    print("nominatim_len=" + nom.text().len.to_string())

    let overpass_body = "data=%5Bout%3Ajson%5D%5Btimeout%3A30%5D%3B%28nwr%28around%3A500%2C29.7690025%2C-95.3012967%29%5Bname~%22Quik%7CQuick%7CWestern%7COrlandi%7CLaundry%7CLavadita%22%2Ci%5D%3Bnwr%28around%3A500%2C29.7690025%2C-95.3012967%29%5Bshop%5D%3Bnwr%28around%3A500%2C29.7690025%2C-95.3012967%29%5Bamenity%5D%3B%29%3Bout%20tags%20center%3B"
    let over = http.post("https://overpass-api.de/api/interpreter", overpass_body, {"Accept": "application/json", "Content-Type": "application/x-www-form-urlencoded", "User-Agent": ua})
    write_file("artifacts/quik_next_500x/tallow/overpass_500m_quik_services.json", clean(over.text()))
    print("overpass_status=" + over.status.to_string())
    print("overpass_len=" + over.text().len.to_string())

    let orlandi = http.get("https://locations.orlandivaluta.com/tx/houston/1103-lathrop-st-ste-a", html_headers)
    write_file("artifacts/quik_next_500x/tallow/orlandi_1103_lathrop.html", clean(orlandi.text()))
    print("orlandi_status=" + orlandi.status.to_string())
    print("orlandi_len=" + orlandi.text().len.to_string())

    let tabc = http.get("https://apps.tabc.texas.gov/publicinquiry/", html_headers)
    write_file("artifacts/quik_next_500x/tallow/tabc_public_inquiry_landing.html", clean(tabc.text()))
    print("tabc_status=" + tabc.status.to_string())
    print("tabc_len=" + tabc.text().len.to_string())

    let hhealth = http.get("https://houston-tx.healthinspections.us/media/search.cfm", html_headers)
    write_file("artifacts/quik_next_500x/tallow/houston_health_search_form.html", clean(hhealth.text()))
    print("hhealth_status=" + hhealth.status.to_string())
    print("hhealth_len=" + hhealth.text().len.to_string())

    let hpc = http.get("https://www.houstonpermittingcenter.org/sold-permits-search", html_headers)
    write_file("artifacts/quik_next_500x/tallow/houston_permitting_sold_permits.html", clean(hpc.text()))
    print("hpc_status=" + hpc.status.to_string())
    print("hpc_len=" + hpc.text().len.to_string())
}
