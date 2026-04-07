# HackTheCart Referral Mechanics

Referral programs work when sharing is intrinsically rewarding (Dropbox storage, Robinhood stocks). HackTheCart's hook: people love showing off when they find a good deal. Build the share moment into the product itself.

## Loop 1: Shareable Price Find with OG Images

**The flow:**
1. User finds a deal (e.g., milk $1.99 at H-E-B)
2. Tap "Share this find"
3. HackTheCart generates a beautiful OG image on the fly via Cloudflare Workers + Satori
4. Image includes: product name, price, store, savings vs average, hackthecart.app branding
5. User shares to iMessage / WhatsApp / Twitter
6. Recipient sees a rich preview, taps it
7. Lands on hackthecart.app/find/{id} — sees the deal + a CTA "See cheapest [product] near you"

**Why it works:**
- Sharing is the natural emotional moment (deal joy)
- OG image makes the link visually irresistible
- Recipient gets immediate value without signup
- Soft CTA, not a hard wall

**Tech:**
- Cloudflare Workers ($0 free tier covers 100K req/day)
- Satori (free) renders SVG → PNG
- 1KB JSON config per find = infinite shareable URLs
- Cached at CDN edge

**Target:** 1.5 viral coefficient by month 6 (every share generates 1.5 visits).

## Loop 2: Family Tier Viral Loop

**Mechanic:** Premium tier ($4/mo) allows adding 5 family members for free. Each family member gets full premium access.

**Why this is viral:**
- Buyer brings 5 free users into the ecosystem
- Family members convert to paid when they leave the household
- Email collection × 5 per paying customer
- Real-world conversation: "I'm using this grocery app, want me to add you?"

**Setup:**
- Family members invited via SMS or email (no signup wall)
- Shared basket option (everyone sees the family list)
- Per-member private baskets remain private
- 90-day price history visible to all family members

**Pricing leverage:** Single tier feels expensive for 1 person ($4/mo), absurdly cheap when split 6 ways ($0.67/person/mo).

## Loop 3: "1 Month Free Per Invitee" Mechanism

Classic Dropbox-style referral. Every successful invite (signup + first basket created) earns the referrer 1 month of free premium.

**Caps:**
- Max 12 free months earned per year (prevent gaming)
- Invitee must remain active 7 days for credit to count
- Self-referrals blocked via device fingerprinting

**Display:**
- "You've earned X free months" prominent in settings
- Progress bar to next month
- Top referrer leaderboard (opt-in)

**Email triggers:**
- "Your friend [name] just signed up — you earned 1 month free"
- "You're 1 invite away from 6 months free"

## Loop 4: "You're Overpaying $X/mo" Calculator (No Signup)

A free public tool with viral mechanics built in.

**The flow:**
1. User lands on hackthecart.app/calculator
2. Selects 10 grocery items they buy regularly (no signup)
3. HackTheCart compares their typical store to the cheapest in their zip
4. Shows: "You're overpaying $X/month on groceries"
5. Big share button: "Tweet your savings number"
6. Soft CTA: "Get a personalized basket — 30s signup"

**Why it works:**
- Concrete dollar amount creates emotional moment
- No signup wall = high completion rate
- Sharing the number is bragging in disguise ("Look how much I'm saving")
- Each share is a free ad with personalized social proof

**Promotion:**
- Standalone landing page indexed by SEO
- Featured in Reddit posts as a "free tool"
- Embedded in newsletter

## Loop 5: WhatsApp / iMessage Share Integration

**The unlock:** Most viral sharing happens in private messaging apps, not social media. Make HackTheCart shares first-class in those channels.

**Implementation:**
- "Share to WhatsApp" / "Share to iMessage" buttons (deep links)
- Pre-populated message template: "Found this on HackTheCart — [product] is $X at [store], that's $Y less than [other store]. [link]"
- iOS share sheet integration (PWA)
- Android intent integration
- Shortened glnt.co domain for SMS character limits

**Tracking:**
- UTM params per channel
- Attribution model: last-touch + first-touch
- Per-share-channel conversion rate

## Loop 6: Discord Server Invites as Secondary Loop

Discord community drives a secondary referral loop:
- Discord invite link in user profile settings
- "Join 5,000+ deal hunters" CTA on every page
- Monthly community featured deals appear in app
- Power users get badge displayed publicly

Every Discord member is a high-LTV evangelist; making the Discord visible converts product users into community members.

## Anti-Gaming Measures

- Device fingerprinting (free FingerprintJS open source version)
- Email domain throttling (max 5 invites from same domain)
- IP rate limits
- Manual review for users earning >6 free months in 30 days
- Phone verification required for premium tier

## Sharing UX Principles

1. **Share is one tap away from value moment** (right after finding a deal)
2. **Pre-populated message text** (don't make users write copy)
3. **OG image previews everywhere**
4. **No "share to unlock" walls** (felt scammy, kills trust)
5. **Public share pages don't require signup to view**

## Metrics

- K-factor (viral coefficient): target 1.2 by month 3, 1.5 by month 6
- Shares per active user per week
- Share → click rate
- Click → signup rate
- Signup → activated rate (first basket within 5 min)
- Cost per acquired user: target $0 from referrals

## Experiments to Run

- A/B test OG image styles (data-heavy vs minimalist)
- Test message templates (savings amount vs deal photo vs product name)
- Test referral reward (1 month free vs $5 credit vs swag)
- Test family tier price ($4 vs $6 vs $8)
- Test calculator gates (after 5 items vs 10 vs 20)
