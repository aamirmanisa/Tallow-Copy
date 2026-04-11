# HackTheCart Search UX — Competitive Teardown

Date: 2026-04-06
Researcher: Claude (live observation + public docs)
Method: Playwright navigation of HEB, Walmart, Instacart, Kroger from a Houston ZIP (77386 / 77479) plus public docs and articles for the rest.

---

## 1. Side-by-side feature matrix

| Feature                          | Instacart | Walmart Grocery | Kroger          | HEB              | Amazon Fresh | Target           | Flipp           | Basket           | Google Shopping |
|----------------------------------|-----------|-----------------|-----------------|------------------|--------------|------------------|-----------------|------------------|-----------------|
| Search placeholder text          | "Search products, stores..." | (empty) | "Search Products" | (empty) | "Search Amazon Fresh" | "Search" | "Search items, stores, brands" | "Search products" | "Search products, brands..." |
| Results grouped by **store**     | YES (primary axis) | No (single store) | No | No | No | No | YES (by flyer) | YES (by retailer) | YES (by seller) |
| Left-rail facets                 | None on web (collapsed) | Yes, deep | Hidden behind chips | Yes | Yes | Yes | Categories only | None | Yes |
| Top pill chip filters            | No | YES (In-store, Get it fast, All deals, Price, Brand, Subscription) | YES (Sort & Filter, Price, Savings, Brands, Availability, Ways to Shop, Flavor, Departments, Dietary, SNAP EBT) | No | No | Some | Yes | No | No |
| Brand facet                      | No | Yes | Yes | Yes | Yes | Yes | No | No | Yes |
| Dietary facet (gluten/keto/vegan)| No (web) | "Special Diet Needs" | "Dietary Preferences" (Gluten Free, High Protein, Kosher, Low Fat, Live Naturally) | Keto friendly, Gluten free verified, Select Ingredients | Yes | Limited | No | No | No |
| SNAP EBT filter                  | Per-store badge | Implicit | Dedicated chip | Per-card badge | Yes | Yes | No | No | No |
| On-sale / coupon filter          | "% off" badges | All deals chip | Savings chip | Has coupon, Price cut | Yes | Yes | Core feature | Price drop alerts | Limited |
| Price-per-unit display           | $/oz, $/ct sometimes | Yes ($/oz) | Yes ($/each, $/oz) | Yes ($/ct, $/oz) | Yes | Yes | Often missing | Yes when scraped | No |
| Multi-buy / promo offers shown   | "Spend $14 save $4" | Limited | "Save $1 each when you buy 5 or more" | Yes (Coupon badge) | Yes (S&S) | Yes (Circle) | Core | No | No |
| Calorie / nutrition facet        | No | "Calories Per Serving" | No | No | Limited | No | No | No | No |
| Aisle locator                    | No | No | No | YES ("In Dairy on the Back Wall") | No | No | No | No | No |
| Typeahead suggestions            | After 3 chars, autosuggest + popular searches + thumbnails | Rich: category cards + 10 query suggestions + Recipes card | Yes | Yes (basic) | Yes | YES (Target AutoComplete, AI graph-NN, real-time, basket-aware) | Yes (search across flyers) | Yes | Yes |
| Suggested-search chips on SERP   | No | YES ("Eggs 12 count", "Eggs 60 count", "Organic", "Egg recipes", "Brunch", "Bacon") | No | No | Some | Some | No | No | Some |
| Recipe results inline            | Shoppable Recipes (TikTok/Tasty integrations) | YES (Recipes card in typeahead AND inline category card on SERP) | Meal Planning & Recipes link in nav, not in search | Recipes & meals nav | No | No | No | No | No |
| Voice search                     | App only (limited) | App only | App only | No | App (Alexa) | App | No | No | Yes |
| Barcode scanner                  | Mobile app (Scandit), Scan & Pay in-store | Mobile app | Mobile app | Mobile app | Mobile app | Mobile app | No | Mobile app | Lens |
| Image / visual search            | No | Limited | No | No | Limited | No | No | Try-on (clothes) | Lens (yes) |
| "Buy it again" personalization   | Yes (badge on results, dedicated page, Smart Shop GenAI) | Yes ("My Items" reorder) | Yes | Limited | Yes (S&S history) | Yes | No | Wishlist only | No |
| Sort options                     | Best match, price, etc. (limited) | Best Match + price, rating, new | Best match, price low/high, customer rating | Best match + price | Yes | Yes | Sale ends, distance | Price drop | Yes |
| Cross-store price compare        | Implicit (different stores stacked) | No | No | No | No | No | YES (the whole point) | YES (the whole point) | YES (the whole point) |
| AI/LLM search                    | Smart Shop (2025) | Sparky (gen AI) | Limited | No | Rufus | No | No | No | AI Overviews |

Sources: live captures (HEB, Walmart, Instacart, Kroger) + [Instacart Docs - Search bar](https://docs.instacart.com/storefront/learn_about_your_storefront/shopping/search/search_bar/) + [Instacart Buy it Again Docs](https://docs.instacart.com/storefront/learn_about_your_storefront/shopping/buy_it_again/) + [Target Tech Blog - Autocomplete](https://tech.target.com/blog/target-autocomplete) + [Instacart Smart Shop announcement](https://www.instacart.com/company/updates/introducing-smart-shop-personalization) + [Instacart Shoppable Recipes](https://www.instacart.com/company/updates/shoppable-recipes) + [Flipp App Store listing](https://apps.apple.com/us/app/flipp-shop-grocery-deals/id725097967) + [Basket Savings](https://www.trybasket.com/) + [Scandit Instacart case study](https://www.scandit.com/resources/case-studies/instacart/) + [Baymard - faceted sorting](https://baymard.com/blog/faceted-sorting).

---

## 2. Table stakes — what everyone does (HackTheCart must match)

These are now the **floor**. Shipping without any of them feels broken to a 2026 grocery shopper.

1. **Typeahead with thumbnails** after 2-3 characters, including past popular searches.
2. **Brand facet** (Kroger has 11 brands for "eggs"; HEB shows All H-E-B brands, H-E-B, Central Market, Hill Country Fare, etc.).
3. **Price-per-unit on every card** ($/oz, $/ct, $/lb). HEB, Kroger, Walmart all do this; Instacart partially.
4. **SNAP EBT eligibility** at the card level. Required for ~12-15% of Houston households.
5. **Sale / coupon / "Price cut" badges** with the original strikethrough price. HEB and Kroger do this beautifully.
6. **"Buy it again"** weighting once a user has any history. Instacart has the strongest implementation (badge on every search result the user has bought before).
7. **Mobile barcode scanner** (every grocer has it; even small apps like GroceryPal do).
8. **Sort by price** at minimum.
9. **Dietary preferences** facet — gluten-free, keto, organic, high-protein, vegan. HEB and Kroger expose 5-15 dietary tags.
10. **Pickup vs. delivery toggle in the header**, persisted across the session.

---

## 3. Where the whole field is weak — gaps HackTheCart can exploit

Every player has the same blind spots. Each is a wedge for HackTheCart.

**A. Nobody groups SKUs into equivalence classes.** Walmart shows the Vital Farms 12-ct organic brown egg as four separate SKUs (different pack sizes, different sponsored placements). Kroger shows "Kroger Grade A Large White Eggs" as 18ct AND 12ct AND 36ct as three cards. The shopper has to mentally normalize "$0.15/each" to compare. **HackTheCart should cluster by `(brand, type, size_class)` and show one card with a size selector — like Instacart's "5 sizes" pill, but cross-store**.

**B. Nobody does true cross-store price comparison inside grocery search.** Instacart shows results per-store but never says "HEB Grade AA cage-free 12ct is $3.49 here, $2.46 at the actual HEB store, and $1.87 at the Hill Country Fare equivalent". Flipp and Basket do cross-store but only against weekly flyers, not real-time shelf prices. **This is HackTheCart's entire reason to exist.**

**C. Nobody surfaces "cheapest per gram of protein / per calorie / per fluid oz of identical product".** Walmart has a "Calories Per Serving" facet (rare!) but doesn't expose `$/g protein`. Search "chicken breast" and the buyer cannot sort by `$/lb`. **HackTheCart can lead with "cheapest protein", "best $/oz", "cheapest organic" smart sorts.**

**D. Nobody integrates the weekly flyer into product search.** Flipp has the flyers; Kroger has the products. They never meet. Search "eggs" on Kroger and the digital weekly ad eggs deal sits behind a separate "Weekly Ad" link. **HackTheCart should fold the printed/digital ad price right into the SERP card with a tag like `Flyer deal — ends Tue`.**

**E. Recipe → cart is universally bad.** Instacart's Shoppable Recipes is the best (TikTok/Tasty integrations) but it's a separate flow, not a search affordance. You can't type "lasagna" in Walmart or HEB and get a "Shop this recipe" button. Walmart at least surfaces a "Recipes" tile in typeahead (the only one we found doing this); nobody does it on the SERP. **HackTheCart's killer feature should be: type `lasagna` → recipe card with one-tap "add 9 ingredients to basket → optimized across stores".**

**F. Aisle/shelf physical location is rare.** Only HEB shows "In Dairy on the Back Wall". This is high-trust UX for in-store shoppers. **HackTheCart should partner with stores or crowdsource aisle data and show it on every card — converts curbside users into in-store shoppers and vice-versa.**

**G. Voice and image search are mobile-only afterthoughts.** Web has zero voice. Image search exists nowhere except Google Lens. **HackTheCart's Astro PWA can ship Web Speech API voice + camera image search on day 1, free.**

**H. Personalization is opaque and increasingly distrusted.** Recent reporting (CR + Groundwork March 2026) found Instacart's AI pricing inflates carts up to 23%. Kroger's facial-recognition pricing is under state legislative review per [Stateline 2026-03-27](https://stateline.org/2026/03/27/your-personal-data-might-set-your-grocery-prices-states-aim-to-crack-down/). **HackTheCart can win trust by showing the price-history graph next to every result and a "we never personalize prices" promise — directly resonant with Tallow's privacy-by-default thesis.**

---

## 4. Specific features worth stealing (with attribution)

| Feature | Steal from | Why |
|---|---|---|
| **Suggested-search chips on the SERP** ("Eggs 12 count", "Egg recipes", "Brunch", "Bacon") | Walmart | Free query expansion, drives users to higher-intent searches. Easy to ship — pre-computed per category. |
| **Category cards inline in typeahead** with thumbnails (Fresh chicken / Frozen / Ground / Recipes) | Walmart | Cuts the "products vs. categories" decision in half. Way better than 10 plain query suggestions. |
| **Cumulative-context AI suggestions** (TAC: "you have milk + eggs + sugar → suggest baking powder, frosting, flour") | Target Engineering | Graph-NN on session embeddings; per Target's blog this drove +4.4% conversion. HackTheCart can ship a smaller version with a cobought matrix. |
| **Per-store result rows with delivery time, distance, "No markups" badge** | Instacart | This is the closest UX to what HackTheCart needs. The horizontal scroll per store works well. We just have to layer a global price-min comparator on top. |
| **Buy-it-again badge inline on every search result** (not just a separate tab) | Instacart Docs | Highest-value reorder UX — keeps SERP general-purpose AND personalized. |
| **Aisle locator on every card** ("In Dairy on the Back Wall") | HEB | Unique to HEB, high-trust signal. Cheap to crowdsource for top 1000 SKUs per store. |
| **"Save $1 each when you buy 5 or more" multi-buy offer surfaced on the card** | Kroger | HackTheCart should surface multi-buy logic AND tell the user "you'd save $4 if you buy 5". Algorithmic, not just display. |
| **Watchlist + price-drop notifications** | Flipp + Basket | Free sticky engagement loop. Push notifs from a free Web Push setup, no APNs cost. |
| **Price history graph on hover/tap** | Basket | Builds the trust narrative ("we don't dynamic-price you") and gives the buyer a "wait or buy now" decision. |
| **Special Diet Needs / Calories Per Serving facet** | Walmart | Walmart is the only major player with calories as a facet. Pulls in nutrition-first shoppers — a major Houston demographic. |
| **Shoppable Recipes** (recipe → cart in one tap) | Instacart Tasty integration | This becomes HackTheCart's killer feature. Instacart's version is partner-walled; HackTheCart can scrape any public recipe URL and resolve ingredients to baskets across HEB/Kroger/Walmart. |
| **Faceted-sort hybrid** (sort by `$/lb of protein`) | Baymard research | No competitor does it; Baymard's research says it's the next frontier in faceted UX. |

---

## 5. Screenshots saved

All under `e:\Nixe\docs\research\search-teardown\`:

- `e:\Nixe\docs\research\search-teardown\heb-eggs.png` — full page, 81 results, modal blocking
- `e:\Nixe\docs\research\search-teardown\heb-eggs-after-modal.png` — visible filters: Category, Savings (All savings, Has coupon, Price cut), Brand, with cards showing $/ct, SNAP EBT, "In Dairy on the Back Wall"
- `e:\Nixe\docs\research\search-teardown\heb-eggs-filters-scrolled.png` — dietary filters (Select Ingredients, Keto friendly, Gluten free verified) + Price + promoted coupon row
- `e:\Nixe\docs\research\search-teardown\heb-eggs-snapshot.md` — DOM snapshot
- `e:\Nixe\docs\research\search-teardown\walmart-eggs.png` — pill chips (In-store, Get it fast, All deals, Price, Brand, Subscription) + suggested-search chips (Eggs 12 count, 18, 36, 60, Organic, Great Value, Egg recipes, Brunch, Bacon) + Special Diet Needs / Calories Per Serving / Egg Form facets
- `e:\Nixe\docs\research\search-teardown\walmart-eggs-full.png` — full page
- `e:\Nixe\docs\research\search-teardown\walmart-typeahead-chick.png` — Walmart typeahead "Chicken Selections" category cards (Shop all chicken, Fresh chicken, Frozen, Ground, Recipes, Rice, Produce) + 10 query suggestions
- `e:\Nixe\docs\research\search-teardown\walmart-chicken-breast.png` — chicken breast SERP showing inline category cards including "Recipes" tile
- `e:\Nixe\docs\research\search-teardown\instacart-eggs.png` — store-grouped results (HEB row, Fiesta Mart row) with delivery ETA, distance, "$15 off on $80+", "No markups", "EBT" badges, "Spend $14 save $4" promo
- `e:\Nixe\docs\research\search-teardown\instacart-eggs-scrolled.png` — El Rancho Supermercado, Costco rows; % off badges; "5 sizes" / "2 sizes" SKU clustering
- `e:\Nixe\docs\research\search-teardown\kroger-eggs.png` — top filter chips (Sort & Filter, Price Range, Savings, Brands, Availability, Ways to Shop, Flavor, Departments, Dietary Preferences, SNAP EBT Eligible) + cards with $/each, SNAP EBT, "Save $1 each when you buy 5 or more", "Everyday Low Price"

---

## Word count: ~1,420
