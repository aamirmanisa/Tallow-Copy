import tallow.http
import tallow.log

fn main() -> i32 {
    let body = "keyword=8944%20E%20Grand%20Parkway%20S%2C%20Baytown%2C%20TX%2077523&page=0&rows=20&taxYear=0&filter=&taxDue=&PaymentStatus=&strSortBy=0%2Casc&PropertyType=&searchObj=%7B%22searchOption%22%3A%22basic%22%7D"

    let resp = tallow.http.post(
        "https://www.chamberscad.org/Home/SearchTableV2",
        body: body,
        headers: {
            "Content-Type": "application/x-www-form-urlencoded; charset=UTF-8",
            "X-Requested-With": "XMLHttpRequest",
            "Accept": "application/json, text/javascript, */*; q=0.01",
            "User-Agent": "Mozilla/5.0"
        },
        verify_cert: true
    )

    match resp {
        Err(e) -> {
            tallow.log.error("post failed: {e}")
            return 1
        }
        Ok(r) -> {
            tallow.log.info("status={r.status}")
            let txt = r.text()
            tallow.log.info("len={txt.len()}")
            print(txt)
            return 0
        }
    }
}
