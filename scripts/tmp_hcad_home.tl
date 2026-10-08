fn main() {
    let r = http.batch(["https://public.hcad.org/"], 1)[0]
    print("status=" + r.status.to_string() + " len=" + r.body.len().to_string())
    write_file("E:/Nixe/tmp_hcad_home.html", r.body)
}
