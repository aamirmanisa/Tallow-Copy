@legal(basis: .public_data, purpose: "testing browser", personal_data: false)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let result = Browser.launch(false)
    print("Result: {result}")
}
