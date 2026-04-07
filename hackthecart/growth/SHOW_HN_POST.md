# Show HN Post Template

A great Show HN can drive 20K-100K visits and define your project's reputation in tech circles for years. A bad one sinks fast and never recovers. HackTheCart has two angles that can both land on HN: the grocery app, and the Tallow language. Lead with the unusual one.

## Title

```
Show HN: HackTheCart – Grocery price tracker built in Tallow (privacy-first language)
```

**Why this title:**
- "Show HN:" prefix is mandatory for the category
- "Grocery price tracker" — clear utility (HN audience appreciates real apps over toys)
- "built in Tallow" — technical hook (HN's actual interest)
- "(privacy-first language)" — clarifies the unfamiliar word
- Under 80 characters
- No emoji, no hype words ("revolutionary", "AI-powered")

### Title alternatives tested
- ❌ "Show HN: I built a grocery price tracker" — too generic
- ❌ "Show HN: HackTheCart – the privacy-first grocery app" — buzzword soup
- ❌ "Show HN: HackTheCart, built in a brand new compiler language I made" — too founder-y
- ✅ Winner above — leads with utility, hooks with technical novelty

## Opening Paragraph (Technical Hook)

Posted as the first comment by the author immediately after submission:

> Author here. HackTheCart is a grocery price tracker — pulls live prices from 50+ US retailers daily, shows you the cheapest store for your basket, alerts you when items drop in price. The interesting part for HN: it's the first production app written in Tallow, a language I've been building for the last year where GDPR compliance and post-quantum crypto are compile-time enforced. The type system literally won't let me log a user's email address.

## Why I Built It (Honest, Personal)

> I started HackTheCart because my own grocery bill jumped 40% over two years and I had no way to know if I was overpaying. Manually checking 12 store sites every week is insane. CPI data is 6 weeks delayed and aggregated to the point of uselessness for individual decisions.
>
> The Tallow angle came from a parallel frustration: every time I built something with personal data in the past, privacy compliance was an afterthought bolted on after the fact. I wanted a language where GDPR violations don't compile, where secrets are zero-wiped from memory automatically, and where post-quantum crypto is the default — not a future migration.
>
> HackTheCart forced both ideas to meet reality. A real consumer app makes you confront real privacy tradeoffs. The compiler refused to let me store things I didn't need. That ended up being a feature, not a constraint.

## Technical Details

> **Stack:**
> - Backend: Tallow (compiled to native binary, no GC, io_uring on Linux)
> - Frontend: vanilla TypeScript + Cloudflare Pages
> - Database: PostgreSQL + Cloudflare D1 for edge cache
> - Scraping: Tallow's stealth browser automation (CDP + custom fingerprint randomization)
> - Hosting: Cloudflare (free tier covers most of it)
>
> **Tallow's relevant features for this app:**
> - `private` and `secret` type qualifiers — compiler tracks personal data flow. Logging an `Email` type without calling `.redact()` is a compile error.
> - `@legal` annotations — every network-touching function declares its legal basis (public_data, consent, legitimate_interest, etc.) and retention period. The compiler validates these.
> - PQC-by-default — TLS uses ML-KEM-768 + X25519 hybrid. Password hashing is Argon2id. There's no path to accidentally use weak crypto.
> - `IPPool` as a first-class primitive — scaling scrapers from 10K to 1M concurrent connections is a one-line config change.
>
> **What surprised me building it:**
> - The "compiler refuses to let me do this" feedback loop is faster than runtime debugging. I caught two GDPR-relevant bugs at compile time that I'd have shipped to production in any other language.
> - Programmatic SEO templates went from idea to 50K live pages in 3 days because Tallow's stdlib has audit-logged HTTP and templating built in.
> - The privacy story is a real product differentiator with users, not just engineers.

## Live Demo Link

> Try it: https://hackthecart.app
>
> No signup required to browse — pick any product and city. Building a basket takes 60 seconds.

## Source / Future Plans

> Tallow language: [link to repo]
> HackTheCart source: [link if open, or "considering open-sourcing"]
>
> Roadmap:
> - More retailers (currently 50+, target 200 by EOY)
> - International expansion (UK + Canada Q3)
> - API for researchers and journalists (free tier)
> - Tallow 0.2 with self-hosted compiler
>
> Happy to dig into the grocery side, the Tallow side, the SEO architecture, the scraping infra, or anything else. AMA.

## Responding to Comments Strategy

### First 4 hours (highest activity)
- Reply within 5 minutes to every comment
- Be specific, never generic
- Show technical depth when asked
- Admit limitations honestly
- Thank critics, then engage thoughtfully

### Standard comment archetypes and responses

**Archetype 1: "Why a new language? Why not Rust?"**
> Fair question. Rust has memory safety but treats privacy as a library problem — same as every other language. Tallow's bet is that privacy compliance and post-quantum crypto need to be language-level features, not stdlib functions you may or may not use correctly. I'd love to be wrong. Tallow may end up being a Rust dialect or DSL eventually if it turns out the type system is the only valuable bit. For now, building it as a separate language lets me iterate on syntax without compromise.

**Archetype 2: "How is this different from [Basket / Flipp / Grocery TV]?"**
> Three things: (1) Real-time data — most competitors update weekly, we update daily. (2) Cross-store comparison in a single basket view, not per-store circulars. (3) Privacy stance: we don't sell data, don't use third-party trackers, and the compiler enforces it. Honest answer: the grocery app space is crowded, but most competitors monetize via ads/data and the UX shows it.

**Archetype 3: "Show me the privacy claims, don't just tell me"**
> Fair. The audit log is auto-generated by `tallow audit`. I'll add a transparency page at hackthecart.app/privacy showing: every data type we touch, the legal basis, retention period, and the compiler-validated proof. The Tallow source for the data layer will be public.

**Archetype 4: "Scraping legality?"**
> HackTheCart relies on the hiQ v. LinkedIn precedent for publicly available data and respects robots.txt by default. Each scraping function declares its legal basis via `@legal(basis: .public_data, ...)` and the compiler refuses to ship without it. We don't scrape behind logins, don't bypass paywalls, and rate-limit per source.

**Archetype 5: "Cool, but the UI looks generic"**
> Yeah, the design is functional-first. I'm a one-person team and prioritized data accuracy over polish. Open to specific feedback — what would you change first?

**Archetype 6: Skeptical critic**
> Thanks for the pushback. You're right that [specific point]. Here's how I'm thinking about it: [honest answer]. What would change your mind?

### Don't
- Argue
- Get defensive
- Use marketing language
- Claim things you can't show
- Disappear after the first hour
- Promise features that don't exist

### Do
- Engage every commenter, not just the top
- Share screenshots/links when answering
- Edit posts to add clarifications based on feedback
- Thank thoughtful critics publicly
- Take notes on every legitimate complaint
- Follow up by DM with anyone who offers detailed help

## Timing

- **Best:** Tuesday or Wednesday, 8-10am PT (11am-1pm ET)
- **Why:** EU lunchtime + US morning + Asia evening overlap
- **Avoid:** Mondays (post-weekend backlog), Fridays (deadzone), weekends

## Common Mistakes to Avoid

1. ❌ Posting from a new HN account — gets auto-flagged
2. ❌ Asking friends to upvote — HN detects vote rings
3. ❌ Title with hype words — "revolutionary", "first ever", "AI-powered"
4. ❌ No live demo link — HN demands you can try it
5. ❌ Buried lede — technical hook in second paragraph
6. ❌ Defensive replies — HN is unforgiving about thin skin
7. ❌ Disappearing after launch — comments require sustained presence
8. ❌ Too long opening comment — keep under 200 words
9. ❌ Cross-posting from other launches — HN values originality

## Success Metrics

- Front page (top 30) within 1 hour: critical
- Top 10 within 4 hours: stretch
- 100+ points: solid
- 500+ points: hit
- 1000+ points: home run
- Comments-to-points ratio > 0.5: high engagement quality

## Aftermath

- Day +1: Blog post recapping HN feedback themes
- Week +1: Implement top 3 user-requested fixes, post update
- Month +1: "What we learned from HN" reflective post
- Long-term: HN backlinks compound — keep referencing the original thread
