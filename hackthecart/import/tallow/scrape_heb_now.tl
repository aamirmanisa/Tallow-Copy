// scrape_heb_now.tl — H-E-B catalog scraper using StealthBrowser + fallbacks

@legal(
    basis:         .public_data,
    purpose:       "grocery price comparison — H-E-B catalog discovery",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    2.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn scrape_heb_search(query: String) -> String {
    Page.goto("https://www.heb.com/search?q={query}")
    Page.wait(5000)
    Page.evaluate('window.scrollTo(0, document.body.scrollHeight)')
    Page.wait(3000)

    let js = 'JSON.stringify(Array.from(document.querySelectorAll("a[href*=product-detail]")).reduce((acc, link) => { const href = link.getAttribute("href"); if (!href || acc.seen.has(href)) return acc; acc.seen.add(href); const card = link.closest("[class*=product]") || link.parentElement; const name = (card.querySelector("h3,h2,[class*=title]") || link).textContent.trim().replace(/SNAP.*/g,"").trim(); if (name.length < 4) return acc; const img = card.querySelector("img[src*=heb]"); const pe = card.querySelector("[class*=price]"); const price = pe ? (pe.textContent.match(/[0-9]+[.][0-9]+/) || [""])[0] : ""; acc.items.push(name + "|" + price + "|" + (img ? img.src.split("?")[0] : "") + "|https://www.heb.com" + href); return acc; }, {seen: new Set(), items: []}).items)'

    let result = Page.evaluate(js)
    result
}

fn main() {
    let categories = [
        "milk", "eggs", "bread", "chicken breast", "ground beef",
        "rice", "pasta", "cheese", "yogurt", "butter",
        "orange juice", "coffee", "chips", "cereal",
        "banana", "avocado", "broccoli", "carrots", "onion",
        "bacon", "salmon", "tortillas", "peanut butter",
        "ice cream", "frozen pizza", "ketchup", "olive oil",
        "shrimp", "sausage", "cream cheese", "sour cream",
        "honey", "flour", "sugar", "oatmeal", "granola",
        "mustard", "mayonnaise", "hot sauce", "ranch dressing",
        "black beans", "diced tomatoes", "chicken broth",
        "strawberries", "blueberries", "apples", "grapes",
        "potatoes", "spinach", "lettuce", "bell pepper",
        "garlic", "celery", "corn", "mushrooms",
        "turkey deli", "ham", "rotisserie chicken",
        "frozen vegetables", "chicken nuggets", "french fries",
        "bagels", "hamburger buns", "sourdough bread",
        "almond milk", "oat milk", "soy sauce", "maple syrup",
        "trail mix", "hummus", "crackers", "cookies"
    ]

    print("HEB_SCRAPE_START")
    for cat in categories {
        print("CAT:{cat}")
        let result = scrape_heb_search(cat)
        print(result)
        print("CAT_END")
    }
    print("HEB_SCRAPE_END")
}
