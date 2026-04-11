@legal(
    basis: .public_data,
    purpose: "check domain name availability via public lookup",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 2.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let browser = Browser.launch(true)
    let page = browser.new_page()
    page.apply_stealth("chrome_windows")

    print("=== DOMAIN AVAILABILITY CHECK ===")

    // Use instantdomainsearch to batch check
    page.goto("https://instantdomainsearch.com/search/domains?q=pricedrop")
    page.wait_for_timeout(4000)
    let r = page.evaluate("document.body.innerText.slice(0, 800)")
    print("1 pricedrop:")
    print(r)

    page.goto("https://instantdomainsearch.com/search/domains?q=cartcrush")
    page.wait_for_timeout(2500)
    let r2 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("2 cartcrush:")
    print(r2)

    page.goto("https://instantdomainsearch.com/search/domains?q=shelfscore")
    page.wait_for_timeout(2500)
    let r3 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("3 shelfscore:")
    print(r3)

    page.goto("https://instantdomainsearch.com/search/domains?q=groceryglitch")
    page.wait_for_timeout(2500)
    let r4 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("4 groceryglitch:")
    print(r4)

    page.goto("https://instantdomainsearch.com/search/domains?q=cartsnag")
    page.wait_for_timeout(2500)
    let r5 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("5 cartsnag:")
    print(r5)

    page.goto("https://instantdomainsearch.com/search/domains?q=dealdrift")
    page.wait_for_timeout(2500)
    let r6 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("6 dealdrift:")
    print(r6)

    page.goto("https://instantdomainsearch.com/search/domains?q=pricefault")
    page.wait_for_timeout(2500)
    let r7 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("7 pricefault:")
    print(r7)

    page.goto("https://instantdomainsearch.com/search/domains?q=shelfdrop")
    page.wait_for_timeout(2500)
    let r8 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("8 shelfdrop:")
    print(r8)

    page.goto("https://instantdomainsearch.com/search/domains?q=priceghost")
    page.wait_for_timeout(2500)
    let r9 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("9 priceghost:")
    print(r9)

    page.goto("https://instantdomainsearch.com/search/domains?q=cartglitch")
    page.wait_for_timeout(2500)
    let r10 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("10 cartglitch:")
    print(r10)

    page.goto("https://instantdomainsearch.com/search/domains?q=dealforge")
    page.wait_for_timeout(2500)
    let r11 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("11 dealforge:")
    print(r11)

    page.goto("https://instantdomainsearch.com/search/domains?q=pricewolf")
    page.wait_for_timeout(2500)
    let r12 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("12 pricewolf:")
    print(r12)

    page.goto("https://instantdomainsearch.com/search/domains?q=groceryscore")
    page.wait_for_timeout(2500)
    let r13 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("13 groceryscore:")
    print(r13)

    page.goto("https://instantdomainsearch.com/search/domains?q=dealstash")
    page.wait_for_timeout(2500)
    let r14 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("14 dealstash:")
    print(r14)

    page.goto("https://instantdomainsearch.com/search/domains?q=pricesnipe")
    page.wait_for_timeout(2500)
    let r15 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("15 pricesnipe:")
    print(r15)

    page.goto("https://instantdomainsearch.com/search/domains?q=aisledrop")
    page.wait_for_timeout(2500)
    let r16 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("16 aisledrop:")
    print(r16)

    page.goto("https://instantdomainsearch.com/search/domains?q=basketbug")
    page.wait_for_timeout(2500)
    let r17 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("17 basketbug:")
    print(r17)

    page.goto("https://instantdomainsearch.com/search/domains?q=shelfhunt")
    page.wait_for_timeout(2500)
    let r18 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("18 shelfhunt:")
    print(r18)

    page.goto("https://instantdomainsearch.com/search/domains?q=cartninja")
    page.wait_for_timeout(2500)
    let r19 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("19 cartninja:")
    print(r19)

    page.goto("https://instantdomainsearch.com/search/domains?q=aislehack")
    page.wait_for_timeout(2500)
    let r20 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("20 aislehack:")
    print(r20)

    page.goto("https://instantdomainsearch.com/search/domains?q=bargainbug")
    page.wait_for_timeout(2500)
    let r21 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("21 bargainbug:")
    print(r21)

    page.goto("https://instantdomainsearch.com/search/domains?q=dealsweep")
    page.wait_for_timeout(2500)
    let r22 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("22 dealsweep:")
    print(r22)

    page.goto("https://instantdomainsearch.com/search/domains?q=priceprowl")
    page.wait_for_timeout(2500)
    let r23 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("23 priceprowl:")
    print(r23)

    page.goto("https://instantdomainsearch.com/search/domains?q=cartcatch")
    page.wait_for_timeout(2500)
    let r24 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("24 cartcatch:")
    print(r24)

    page.goto("https://instantdomainsearch.com/search/domains?q=savvyshelf")
    page.wait_for_timeout(2500)
    let r25 = page.evaluate("document.body.innerText.slice(0, 800)")
    print("25 savvyshelf:")
    print(r25)

    browser.close()
    print("=== DONE (batch 1 of 2) ===")
}
