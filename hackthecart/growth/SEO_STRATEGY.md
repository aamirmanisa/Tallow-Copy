# HackTheCart Programmatic SEO Strategy

Programmatic SEO is HackTheCart's primary acquisition channel because it has $0 marginal cost per page and benefits from compound search traffic over time. The model: structured data + templates = millions of indexable pages.

## The Math

```
50,000 SKUs (grocery items)
× 100 cities (top US metros + suburbs)
× 5 page templates
= 25,000,000 theoretical URLs
```

This is the theoretical ceiling. In practice, Google will index only 2-8% of programmatic pages because of:
- Duplicate content filtering
- Low query demand (no one searches for it)
- Thin content
- Crawl budget limits
- Quality signals (E-E-A-T)

**Realistic indexable count: 500K to 2M URLs over 18 months.**

That's still enough to drive 1M+ monthly organic visits at a 10% CTR on rank 1-3 queries.

## Ramp Strategy (6 Months)

| Month | Indexed URLs | New URLs | Rationale |
|-------|--------------|----------|-----------|
| 1 | 10,000 | 10K | Foundation, validate template quality |
| 2 | 50,000 | 40K | Expand cities once month-1 pages are ranking |
| 3 | 200,000 | 150K | Add /history/ and /compare/ templates |
| 4 | 500,000 | 300K | Add long-tail SKUs |
| 5 | 1,200,000 | 700K | Add /store/ template |
| 6 | 2,000,000 | 800K | Full SKU × city × template matrix |

Why ramp instead of dumping all 25M URLs day 1: Google penalizes sudden indexation spikes as spam. Slow ramp signals organic site growth.

## 5 Page Templates (Priority Order)

### 1. /price/{product}/{city}
Example: `/price/eggs/houston-tx`

This is the highest-intent template. People search "egg prices houston" daily. Must include:
- Current price (largest element)
- Price chart (last 90 days)
- Cheapest 3 stores in this city today
- Average price across all stores
- Year-over-year change
- "Last updated" timestamp (freshness signal)
- 200+ words of unique content (auto-generated from data: "Eggs in Houston cost an average of $3.42 today, down 8% from last week. The cheapest eggs in Houston are at H-E-B Buffalo Speedway at $2.89 for a dozen large grade A...")

Target query: `[product] price [city]`, `cheap [product] [city]`, `[product] cost [city]`

### 2. /history/{product}
Example: `/history/eggs`

National-level historical view. Less competitive than local but high journalism value.
- 5-year price chart
- Inflation percentage
- Notable events annotated (avian flu, fuel spikes)
- Embed code (free backlinks from blog embeds)
- 300+ words of analysis

Target query: `[product] price history`, `egg prices over time`, `historical [product] cost`

### 3. /compare/{a}-vs-{b}
Example: `/compare/heb-vs-kroger`

Store-vs-store comparisons. High commercial intent.
- Side-by-side basket comparison (50 common items)
- Winner per category (produce, dairy, meat, etc.)
- Distance to nearest of each
- Loyalty program comparison
- 400+ words of differentiation

Target query: `[store a] vs [store b] prices`, `is [store a] cheaper than [store b]`

### 4. /cheapest/{category}/{city}
Example: `/cheapest/produce/houston-tx`

Category leaderboards by city.
- Top 10 cheapest stores for this category in this city
- Updated daily
- Map view
- 250+ words

Target query: `cheapest [category] in [city]`, `where to buy cheap [category] [city]`

### 5. /store/{retailer}/{city}
Example: `/store/heb/houston-tx`

Store profile pages.
- Address, hours, phone
- Average basket price index
- Top 20 cheapest items at this store
- User reviews (eventually)
- 300+ words

Target query: `[store] [city] prices`, `[store] near me deals`

## Sitemap Strategy

- 50,000 URLs per sitemap file (Google's recommended max)
- Sitemap index file at /sitemap.xml referencing all child sitemaps
- Priority tags:
  - 1.0: Homepage
  - 0.9: City landing pages, top 100 SKU/price pages
  - 0.7: All other /price/ pages
  - 0.5: /history/, /compare/
  - 0.3: /store/ pages
- changefreq: daily for /price/, weekly for /compare/, monthly for /store/
- IndexNow API submission for new pages (Bing + Yandex instant indexing, free)
- Google Search Console manual submission for top 1,000 URLs

## Schema.org Markup

Required JSON-LD on every template:

**/price/ pages:**
- Product schema (name, image, brand, gtin)
- Offer schema (price, priceCurrency, availability, seller, validFrom)
- AggregateOffer (lowPrice, highPrice, offerCount)
- BreadcrumbList

**/store/ pages:**
- LocalBusiness schema (name, address, geo, openingHours, telephone)
- AggregateRating (eventually)

**/history/ pages:**
- Dataset schema (name, description, temporalCoverage, distribution)
- Article schema with author + datePublished

Schema unlocks rich results: price snippets, knowledge panel, "people also ask" eligibility.

## Avoiding Duplicate Content Penalties

The biggest risk: 25M near-identical pages get classified as doorway pages.

Mitigations:
1. **Real data per page** — every page must have unique numbers, not template fillers
2. **City-specific content** — local store names, local price variance, local context
3. **Minimum 200 unique words** — auto-generated narrative paragraph using template variables
4. **Vary the template structure** — don't make every page identical layout
5. **No "this page may be empty" states** — if no data, return 404 or noindex
6. **Robots meta noindex on thin pages** — programmatic gate: <50 data points = noindex
7. **Internal linking** — every page links to 5-10 related pages (city, category, history)

## Canonical URL Strategy

- Lowercase URLs always
- Hyphens not underscores
- City format: `houston-tx` (city-state)
- Product format: kebab-case singular: `whole-milk-1-gallon`
- Trailing slash consistent (omit)
- 301 redirect all variants to canonical
- Self-referencing canonical tag on every page
- Cross-template canonicals when content overlaps (e.g., /cheapest/eggs/houston redirects to /price/eggs/houston if data is identical)

## Moat Mechanics (Stealing from Zillow / Yelp / Tripadvisor)

Each of these built a 7-figure traffic moat using the same playbook:

1. **First-mover indexation** — Get 100K pages indexed before competitors notice the niche. HackTheCart's window: 12 months.
2. **Freshness signals** — Daily updates beat monthly updates. Google rewards freshness for commercial queries.
3. **Internal link graph** — Strong cluster topology. Every city links to every other city via category pages.
4. **User-generated content** — Reviews and basket shares add unique content per page. This is the hardest to replicate.
5. **Backlink magnets** — Shrinkflation report, inflation tracker, and price history charts attract editorial backlinks.
6. **Brand search demand** — Once "hackthecart grocery prices" gets 1K searches/mo, Google trusts the domain.

## Content Uniqueness Requirements

Every published page must clear these gates:
- ≥ 200 unique words of generated narrative
- ≥ 5 unique data points not on any other page
- ≥ 3 internal links to related pages
- ≥ 1 schema.org structured data block
- Page-specific title tag (no template duplicates)
- Page-specific meta description (auto-generated from data)
- ≥ 1 image with descriptive alt text
- Mobile Lighthouse score ≥ 90
- Largest Contentful Paint < 2.5s

Pages failing 2+ gates are noindexed automatically by the publishing pipeline.

## Measurement

- Google Search Console: indexed count, impressions, clicks, average position
- Daily report: new URLs indexed, deindexed, ranking changes for top 100 keywords
- Monthly report: top 1000 landing pages by organic clicks, opportunities to upgrade content
- Quarterly content audit: deindex any page with 0 impressions in 90 days
