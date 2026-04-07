# HackTheCart Content Pipeline

Content does double duty at HackTheCart: it ranks in search and earns press. The pipeline mixes auto-generated data stories (cheap to produce, infinite supply) with human-written deep dives (expensive but trust-building).

## Auto-Generated Content (5 series)

### 1. Biggest Price Drops This Week
**Cadence:** Every Monday 6am CT (precedes the news cycle)
**Format:** Blog post + tweet thread + Discord drop + email digest section
**URL pattern:** /reports/price-drops/{year}/{week-number}
**Auto-pulled data:**
- Top 25 products with biggest week-over-week price drops nationally
- Top 10 by city for top 20 metros (auto-generates 200 city pages/week)
- Annotated with store name, percentage drop, dollar value
- Comparison chart vs same week last year

**Why it works:** Coupon and frugal communities crave fresh deal data. Reddit /r/Frugal, /r/Couponing, and Slickdeals all reward novel data drops every week.

### 2. Shrinkflation Watch
**Cadence:** Wednesday weekly
**Format:** Blog post with side-by-side product photos + tweet
**URL:** /shrinkflation/{year}/{week}

This is the press bait. Edgar Dworsky at ConsumerWorld.org built a national reputation on shrinkflation alone, and major outlets quote him weekly. HackTheCart's automation gives us 100x his throughput.

**Auto-detection logic:**
- Same brand, same SKU number, smaller package size, same/higher price
- Confidence threshold ≥ 90% (avoid false positives)
- Manual review queue for top 10 each week

**Distribution:** Email this list directly to Edgar Dworsky, Annie Lowrey, and Catherine Rampell every Wednesday. Make HackTheCart the source they cite.

### 3. Cheapest Basket by City
**Cadence:** Friday weekly
**Format:** Leaderboard page + tweet + local-news-friendly format
**URL:** /reports/cheapest-basket/{week}

Rank top 20 metros by "standard 50-item basket" cost. Houston, Phoenix, Dallas, Atlanta tend to be cheap; SF, Seattle, NYC, Boston tend expensive. Use absolute dollars + week-over-week change.

**Why it works:** Local TV stations love "your city ranked X cheapest in America" stories. Each week generates 20 potential local TV pitches.

### 4. Real-Time Inflation Tracker
**Cadence:** Daily
**Format:** Single landing page that updates daily with chart + headline number
**URL:** /inflation

Headline: "Real grocery inflation is X% — updated today, X hours ago"

This is the SEO and PR anchor. The official BLS CPI report comes monthly and is 6 weeks delayed. HackTheCart shows yesterday's data. That asymmetry is the entire pitch to economic journalists.

**Cross-promotion:** Embed widget that any blogger can paste. Free backlinks.

### 5. Store of the Week
**Cadence:** Sunday
**Format:** Blog post profiling cheapest large retailer that week
**URL:** /reports/store-of-the-week/{week}

Rotates attention across H-E-B, Aldi, Walmart, Costco, etc. Each post auto-generates praise + data, becomes social-shareable, and drives backlinks from store fan communities.

## Human-Written Content (1/week)

Aamir or a contracted writer publishes one 1500-2500 word article per week.

### Categories
- **Shopping Guides** (40%): "How to actually save money on groceries in 2026", "The Aldi vs Trader Joe's deep dive nobody asked for"
- **Supply Chain Deep Dives** (30%): tied to news cycles — egg shortage, beef tariffs, citrus disease
- **Founder/Build Logs** (20%): Tallow language progress, scraping engineering, why we chose privacy-first
- **Data Reports** (10%): Quarterly state-of-grocery report

### Cadence
- Monday: ideate from previous week's news + Reddit hot threads
- Tuesday-Wednesday: write
- Thursday: edit + add charts
- Friday: publish 9am ET, push to email + social
- Weekend: respond to comments

## YouTube Shorts Ideas

Shorts are higher-leverage than long-form for the launch phase. Format: 30-60 seconds, vertical, data viz heavy.

1. "Watch Tropicana shrink over 10 years" — animated package size
2. "Eggs cost this much in every state" — animated map
3. "$100 of groceries in 1990 vs 2026" — visual comparison
4. "The cheapest grocery store in your state" — map reveal
5. "Brand vs generic — does it really save money?" — receipt comparison
6. "I tracked 1 product for 365 days" — line chart animation
7. "Why is your grocery bill so high?" — explainer
8. "Houston vs San Francisco grocery costs" — head to head
9. "The 5 items with the worst shrinkflation in 2026" — ranking
10. "How Aldi keeps prices low" — explainer

**Schedule:** 1 Short per day for first 30 days. Cross-post to TikTok, Instagram Reels, YouTube Shorts simultaneously.

## Newsletter Strategy (Buttondown)

**Why Buttondown:** $9/mo to start (vs $50+ for ConvertKit), markdown-native, privacy-friendly, no tracking pixels by default.

**Cadence:** Weekly Friday 9am CT

**Sections:**
1. Headline number (real grocery inflation this week)
2. Biggest price drop
3. Worst shrinkflation example
4. Cheapest store of the week
5. One reader question
6. Founder note (3 sentences)

**Subject line formula:** "[Number] [emotion] [item]" e.g. "$0.89 eggs at H-E-B (and 4 other deals this week)"

**Growth tactics:**
- Pop-up at 30s on blog posts (one-time per visitor)
- Inline form at end of every blog post
- Lead magnet: "The 50-item Cheapest Basket Calculator" — email-gated PDF
- Twitter bio link
- Cross-promote with similar newsletters (Frugalwoods, Dollar Scholar)

**Target:** 1,000 subscribers month 1, 10,000 month 6, 50,000 month 12.

## Pitch Templates for Journalists

### Template A: Inflation angle (economic press)
> Subject: Live grocery inflation data — 6 weeks ahead of BLS
>
> Hi [name],
>
> Saw your piece on [recent CPI article]. The frustrating thing about CPI is the lag — by the time it lands, the news has moved on.
>
> I built HackTheCart, a grocery price tracker that pulls live data from 50+ retailers daily. Right now we're showing real grocery inflation at [X]% this week — that's [+/-Y] percentage points from BLS's last reading.
>
> Three things you might find useful:
> 1. [specific data point relevant to their last article]
> 2. [shrinkflation example with photos]
> 3. [city-level variance — your city ranked X]
>
> Happy to send a custom slice of the data, or just answer questions. No pitch beyond that — I think the data deserves to be in more reporting.
>
> — Aamir

### Template B: Shrinkflation angle
> Subject: 12 new shrinkflation cases this week
>
> Hi [name],
>
> HackTheCart auto-detects shrinkflation across 50,000 SKUs every week. Here are 12 new cases from the last 7 days, with photos:
>
> [list]
>
> The Tropicana one is wild — they've now shrunk it 4 times in 6 years.
>
> Full data: [link]
>
> — Aamir

### Template C: Tech press (Tallow angle)
> Subject: First production app in a privacy-first compiler language
>
> Hi [name],
>
> I built a grocery price tracker. The interesting part: it's the first production app written in Tallow, a language where GDPR compliance and post-quantum crypto are compile-time enforced.
>
> Why grocery: a real app forces real privacy decisions. We literally cannot store personal data we don't need — the compiler rejects it.
>
> Demo: [link]. Tallow: [link]. Happy to dig into either side.
>
> — Aamir

### Template D: Local TV (Houston)
> Subject: Houston founder builds free tool to fight grocery inflation
>
> Hi [name],
>
> I'm Aamir, a Houston-based developer. I built HackTheCart after my own grocery bill jumped 40% in 2 years.
>
> Houston angle:
> - Houston is currently the [X]th cheapest metro for groceries
> - H-E-B beats Kroger on [Y]% of items
> - Local family case study: [name] saved $87/mo
>
> I can do a live on-camera demo — pull up any product and show the cheapest store within 5 miles in real time.
>
> Available [days]. Phone [number].
>
> — Aamir

## Editorial Calendar (Month 1)

| Week | Auto Content | Human Article | Press Push |
|------|--------------|---------------|------------|
| 1 | Launch reports x5 | "Why I built HackTheCart" | Tier-1 embargo wave |
| 2 | First weekly cycle | "How grocery scraping actually works" | Tech press follow-up |
| 3 | Inflation tracker data viz | "The Aldi playbook" | Local TV pitch |
| 4 | First shrinkflation report | "Shrinkflation: a 10-year retrospective" | Edgar Dworsky exclusive |

## Quality Bar
- No clickbait headlines that overstate findings
- Every claim cites the underlying data
- Charts must be legible on mobile
- Reading level: 9th grade
- No AI-written articles published as-is — humans always edit
