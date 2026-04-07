# HackTheCart Launch Plan

A 37-day launch sequence designed to maximize first-week traffic, press pickup, and signups. The launch is a moment, not a milestone — but a well-executed launch buys 6 months of organic momentum.

## T-30 Days: Pre-Launch Foundation

### Product readiness
- [ ] Production deploy on Cloudflare Pages + Workers verified
- [ ] Custom domain (hackthecart.app) with SSL + IPv6
- [ ] Status page live (status.hackthecart.app via Better Stack free tier)
- [ ] Privacy policy + ToS reviewed (use Termly free generator, then human edit)
- [ ] GDPR/CCPA cookie banner (Klaro free)
- [ ] Plausible Analytics installed (privacy-first, no cookies)
- [ ] PostHog self-hosted for product analytics
- [ ] Sentry free tier for error tracking
- [ ] Resend.com account for transactional email (3K/mo free)
- [ ] 50 baseline grocery SKUs imported with 30-day price history

### Content readiness
- [ ] 20 SEO landing pages live and indexed
- [ ] Blog with 5 launch articles drafted (publish over launch week)
- [ ] About page with founder story (Houston angle)
- [ ] Press kit at /press (logos, screenshots, founder photo, factsheet)
- [ ] 3 demo videos recorded (30s, 60s, 3min)

### Social presence
- [ ] @hackthecartapp handles claimed: Twitter/X, Bluesky, Mastodon, Threads, TikTok, Instagram, YouTube
- [ ] Twitter bio + pinned tweet announcing launch date
- [ ] LinkedIn company page
- [ ] GitHub org with public repo (if open-sourcing) or roadmap repo

### Community pre-seed
- [ ] Discord server live with 6 channels and 3 mods recruited
- [ ] 100 deals manually seeded
- [ ] 10 power users invited from Aamir's network
- [ ] Newsletter sign-up live with 5 subscribers (friends/family)

## T-14 Days: Buzz Building

### Product Hunt
- [ ] "Coming Soon" page live on Product Hunt
- [ ] Hunter identified (someone with 500+ followers — DM 5 hunters)
- [ ] 50 followers on PH coming-soon page
- [ ] Maker profile complete with bio, photo, links

### Hacker News
- [ ] HN account warm: 3 thoughtful comments per day on relevant threads (no links)
- [ ] Account karma >50 before launch
- [ ] No mention of HackTheCart until Show HN day

### Press warmup
- [ ] Personal Twitter follows on all 30 target journalists
- [ ] Reply meaningfully to 5 of their tweets (no pitching yet)
- [ ] Build press list spreadsheet (PRESS_LIST.md)

### Beta cohort
- [ ] 50 beta users invited via personal email
- [ ] 5 testimonials collected
- [ ] 1 case study written ("Houston family saved $87/mo")

## T-7 Days: Final Prep

### Press embargo
- [ ] Embargoed pitches sent to 5 tier-1 outlets (Atlantic, NYT, WaPo, TechCrunch, Verge)
- [ ] Embargo date: launch day 6:00am ET
- [ ] Each pitch personalized — no mass blast
- [ ] Include: 1-paragraph summary, founder bio, 3 data points, demo link with beta access

### Launch assets finalized
- [ ] Product Hunt gallery (5 images, 1 GIF, 1 video)
- [ ] Twitter thread written (12 tweets, 1 chart per tweet)
- [ ] Show HN post written and reviewed
- [ ] Reddit posts drafted for 5 subs
- [ ] Email blast drafted (Resend)
- [ ] Discord announcement template ready

### Day-of logistics
- [ ] Calendar blocked 12am-11pm PT on launch day
- [ ] Backup laptop charged
- [ ] Status page monitoring on 2nd device
- [ ] DDoS protection verified (Cloudflare Pro $20 only if needed)
- [ ] Database backup snapshotted

## T-0 Launch Day (Tuesday or Wednesday, 12:01am PT)

Tuesday/Wednesday give the best PH window — Mondays are crowded, Thursdays bleed into weekend.

### 12:01am PT — Product Hunt submission
- Submitted by hunter (not maker — better algorithmic boost)
- Tagline: "Track grocery prices across every store, in real time"
- First comment from maker within 5 minutes:
  > "Hi Product Hunt — I'm Aamir, the maker of HackTheCart. Built this after watching my own grocery bill jump 40% in 2 years with no easy way to know if I was overpaying. HackTheCart pulls live prices from 50+ retailers and shows you the cheapest basket for your zip. Built in Tallow, a privacy-first language I'm also building, so we literally cannot store personal data we don't need. AMA."
- Maker discount code: HACKTHECART-PH-50 (50% off first year)

### 12:05am PT — Show HN
Title: `Show HN: HackTheCart – Grocery price tracker built in Tallow (privacy-first language)`

Submit, then DO NOT upvote your own post. First comment from author:
> "Author here. HackTheCart exists because tracking grocery inflation is currently impossible without scraping 50 sites yourself. The interesting technical bit: it's the first production app written in Tallow, a language I've been building where GDPR compliance and PQC crypto are compile-time enforced. Happy to dig into either the grocery side or the Tallow side."

### 6:00am ET — Press embargo lifts
- DM each embargoed journalist with "we're live" + direct link
- Send press release via personal email (NOT PR Newswire — too spammy)
- Update press kit with launch-day metrics placeholder

### 7:00am PT — Reddit blast (staggered, NOT simultaneous)
- 7am PT: r/SideProject — "I built a grocery price tracker after my bill jumped 40%"
- 9am PT: r/InternetIsBeautiful — focus on the visualization angle
- 11am PT: r/apps — feature angle
- 1pm PT: r/Frugal — value angle
- 3pm PT: r/dataisbeautiful — chart of "real grocery inflation 2020-2026"

Each post must be unique, not crossposted. NO HackTheCart link in title — link in first comment or post body. Follow each sub's self-promo rules religiously.

### 8:00am PT — Email blast
- Send to all beta users + waitlist
- Subject: "HackTheCart is live — your grocery bill is about to make sense"
- Single CTA: "Build your first basket"

### 9:00am PT — Discord announcement
- @everyone ping in #announcements
- Pin the post
- Launch a "launch day deals" temporary channel
- Mods on standby for new joiners

### 10:00am PT — Twitter thread
12-tweet thread:
1. Hook: "I tracked grocery prices for 90 days across 12 Houston stores. Here's what I found." [chart]
2. Real inflation: 23% over 2 years
3. Shrinkflation example: Tropicana 89oz → 52oz, same price
4. The cheapest store changes weekly
5. Same product, $4.99 vs $9.49 across town
6. So I built HackTheCart…
7. [demo GIF]
8. How it works (3 sentences)
9. Privacy story (Tallow)
10. It's free
11. [link]
12. RT if your grocery bill is too damn high

### Throughout the day
- Reply to every PH comment within 10 minutes
- Reply to every HN comment thoughtfully
- Reply to every Twitter quote-tweet
- Track signup spikes vs comment activity
- Update launch dashboard hourly

## T+1: Local News Push

### Houston angle pitches
- [ ] ABC13 consumer reporter: "Local founder builds tool to fight grocery inflation"
- [ ] KHOU consumer reporter: same angle, different exclusivity
- [ ] Fox 26 Houston: "Houston tech founder vs $1000 grocery bills"
- [ ] KPRC Click2Save: live demo offer

Each pitch includes:
- Local hook (Houston founder, Houston data)
- Visual hook (offer to do live basket comparison on-camera)
- Time peg (current inflation news cycle)
- Founder available for interview today

### National follow-ups
- [ ] If any tier-1 covered: thank-you note + offer follow-up data
- [ ] If they didn't: send launch metrics + "here's what we saw" pitch in 3 days

## T+7: Press Follow-up Wave

### Metrics packet
Compile a 1-pager:
- Signups (target: 5,000)
- Baskets created (target: 3,000)
- Cities with active users (target: 50)
- Most-tracked product
- Biggest weekly price change observed
- Average basket savings ($/week)

### Second pitch wave
- Send packet to all journalists who didn't bite first time
- Hook: "We launched 7 days ago, here's what we learned about real grocery inflation"
- Offer exclusive data slice to one outlet per region

### Long-tail content
- [ ] Publish "What 5,000 baskets taught us about US grocery prices" blog post
- [ ] Cross-post to dev.to, Medium, LinkedIn
- [ ] Submit to Hacker Newsletter, TLDR newsletter

### Retention check
- [ ] D7 retention measured (target: 40%)
- [ ] Power users identified (top 5% by basket activity)
- [ ] First newsletter sent
- [ ] Discord engagement audit

## Failure modes to avoid
- Launching on Monday or Friday
- Posting same text to multiple subreddits
- Replying defensively to HN criticism (always grateful, always curious)
- Over-promising on stores covered
- Hidden pricing or surprise paywalls
- Forgetting to thank early supporters publicly
