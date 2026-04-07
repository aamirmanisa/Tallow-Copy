# HackTheCart Community Playbook

HackTheCart's long-term moat is community. SEO can be replicated. Press cycles end. But a community of 50K active deal-sharers compounds for decades — Slickdeals proved that with a 25-year run.

## Why Discord (Not Forum or Subreddit)

- Lower friction than a forum (chat-first)
- Real-time activity = stickier engagement
- Bots automate moderation and reputation
- Easy to seed ($0 cost to spin up)
- Existing user base (most target users already have Discord)
- Voice channels for events
- Mirrorable to public web for SEO bonus

Risk: Discord content isn't crawlable by Google. Mitigation: mirror approved content to hackthecart.app/community/* via bot.

## Server Structure

### Information channels (read-only)
- **#welcome** — Server rules, intro, how to use bots
- **#announcements** — Product updates, only mods post
- **#rules** — Pinned long-form rules
- **#changelog** — Auto-posted when HackTheCart deploys

### Deal channels
- **#deals-today** — Auto-rotating top 10 deals daily, posted by bot at 6am CT
- **#deals-submit** — Users post deals here, mods/bot promote winners
- **#deals-grocery** — Categorized
- **#deals-household** — Categorized
- **#deals-baby-pets** — Categorized
- **#deals-archive** — Past deals, expired, for reference

### Discussion channels
- **#general** — Off-topic chat
- **#price-watch** — Users discuss specific products they're tracking
- **#meal-planning** — Recipes optimized for cheap baskets
- **#store-talk** — Store-specific channels (#heb, #aldi, #walmart, #costco subchannels)
- **#shrinkflation-watch** — User-submitted shrinkflation reports

### Power user channels
- **#power-users-only** — Locked behind reputation level
- **#beta-testing** — Early access to new features
- **#mod-applications** — Apply to moderate

### Voice channels
- **Weekly Deal Hunt** — Friday 7pm CT live event
- **Coffee Chat** — Casual hangout
- **AMA Stage** — For founder Q&A or guest experts

## Roles & Reputation

### Roles (from lowest to highest)
1. **Newbie** — < 7 days, no permissions beyond reading
2. **Member** — Default after 7 days + 10 messages
3. **Deal Hunter** — Submitted 5+ approved deals
4. **Trusted Hunter** — 25+ approved deals, can post links
5. **Power User** — 100+ approved deals OR 30+ days active
6. **Veteran** — 6+ months active, top 5% by karma
7. **Mod** — Selected by team
8. **Founder** — Aamir + core team

### Karma System (Carl-bot — free tier)

Karma actions:
- +1 per approved deal
- +1 per ⭐ reaction on a deal (max 10/post)
- +5 per "deal of the day" win
- +10 per featured submission in newsletter
- -5 per removed deal (quality violation)
- -50 per ban-worthy infraction

Carl-bot also handles:
- Auto-role assignment based on karma
- Leaderboard command (`!top`)
- Profile cards (`!profile`)
- Reaction roles for opt-in channels (e.g. price alert pings)

Alternative if Carl-bot rate limits: MEE6 free tier covers same features.

## Pre-Launch Seed Content

The empty server problem kills 90% of Discord launches. Solution: **never appear empty.**

### 100 Deals Pre-Loaded
- 50 grocery deals from launch week (Aamir researches)
- 25 household deals
- 15 baby/pet deals
- 10 evergreen deals
- All posted across previous 14 days with realistic timestamps
- Emoji reactions added by mods to look "discovered"

### 10 Power Users Recruited
Reach out personally to:
- 3 friends/family who actually shop
- 3 frugal-living blog writers (offer mod status)
- 2 Reddit r/Frugal regulars (DM after earning rapport)
- 2 Houston home-economics teachers

Each commits to: 5 deal submissions in week 1, daily check-in for 2 weeks.

### 50 First Members
Pre-invite via email, stagger joining over launch week so the member counter visibly grows.

## Daily Deal Rotation Bot

Built on top of HackTheCart's API. Auto-posts every morning at 6am CT to #deals-today:

```
HACKTHECART DEAL OF THE DAY — [date]
Top 10 biggest price drops in our database (last 24h):
1. [product] at [store] — was $X, now $Y (-Z%)
2. ...
React with ⭐ if this saved you money!
```

Cross-posts to:
- Twitter (auto)
- Newsletter (digested weekly)
- Public web at /community/deals/{date} (SEO bonus)

## User-Submitted Deal Voting

Workflow:
1. User posts in #deals-submit with template (product, price, store, photo)
2. Bot validates format, adds ✅ ❌ reactions
3. Members vote
4. After 24h, deals with 10+ ✅ promoted to #deals-today
5. Submitter earns karma
6. Top weekly deal featured in newsletter + on web

Anti-spam: rate limit 3 submissions per user per day, requires Member role.

## Public Web Mirror (SEO Multiplier)

Approved deals from Discord auto-publish to:
- hackthecart.app/community/deals/{slug}
- hackthecart.app/community/users/{username} (opt-in profile pages)
- hackthecart.app/community/threads/{id} (mirrored discussions)

Each mirror page includes attribution + Discord join CTA. Goal: every active community member generates indexable pages, every page drives Discord signups, flywheel.

Privacy: opt-in only. Default off. Tallow's privacy types make this enforceable at compile time.

## Moderation Policy

### Posted prominently in #rules

1. **Be kind.** No personal attacks, slurs, or harassment.
2. **No spam.** Self-promotion is limited to #power-users-only with karma 100+.
3. **No referral links.** Use the HackTheCart native referral system instead.
4. **Real deals only.** Don't post deals you can't verify.
5. **Stay on topic per channel.**
6. **No politics outside #off-topic.**
7. **One warning, then mute, then ban.**

### Mod team
- 3 mods at launch (Aamir + 2 trusted users)
- Add 1 mod per 1000 members
- Mods get a private #mod-chat channel
- Mods rotate weekly "on duty" status
- Quarterly mod retro

### AutoMod
- Discord native AutoMod handles slurs, common spam patterns
- Carl-bot handles raid protection
- Captcha required for new joiners (Wick or similar)

## Engagement Hooks

### Daily
- 6am: Bot posts deals of the day
- 12pm: Daily question in #general ("What's in your basket today?")
- 6pm: Mod highlights top community member from yesterday

### Weekly
- Monday: "Cheapest basket challenge" — build a $50 basket, vote winner Friday
- Wednesday: AMA with a shopper, retailer, or expert
- Friday: Voice event "Deal Hunt Hour" — live deal sharing for 1 hour
- Sunday: "Win of the week" thread

### Monthly
- "Power User of the Month" — featured in newsletter, swag prize
- Server stats post
- Roadmap update from Aamir

## Slickdeals Lessons (How to Build a 25-Year Moat)

Slickdeals went from forum to $1B exit because:
1. **First-mover** in a niche (deals before Amazon owned everything)
2. **User identity** — usernames carry karma across years, switching cost is real
3. **Trust signals** — visible reputation creates posting incentive
4. **Mod culture** — community polices itself, doesn't depend on staff
5. **Content compound** — 25M historical deal posts = SEO juggernaut
6. **Email digest** — kept dormant users coming back
7. **Resisted feature bloat** — stayed deals-first

HackTheCart's edge over Slickdeals:
- Auto-pulled deal data (don't depend on humans)
- Privacy-first stance (Slickdeals is ad-network heavy)
- Modern UX (Slickdeals UI hasn't aged well)
- Built-in price history (Slickdeals doesn't have it)

## Metrics

- DAU/WAU/MAU on Discord
- Messages per day
- Approved deals per day
- Karma distribution
- Mirror pages indexed
- Community → app signup conversion
- Power user retention (90 day)

Target by month 6: 5,000 members, 500 DAU, 50 deals/day, 10,000 mirror pages indexed.
