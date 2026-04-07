# HackTheCart Email Sequences

Email is the highest-ROI retention channel. Average return: $36 per $1 spent. HackTheCart uses Resend (3K free/mo, then $20/mo) for transactional + Buttondown ($9/mo) for newsletter.

## Welcome Flow (5 emails over 14 days)

Triggered by signup. Goal: get user to activate (build first basket) and form a weekly habit.

### Email 1: Welcome (Send: instant)
**Subject:** Welcome to HackTheCart — let's find your savings
**From:** Aamir from HackTheCart
**Plain text style** (better deliverability + feels personal)

> Hey [name],
>
> Aamir here, founder of HackTheCart. Real quick — HackTheCart exists because my own grocery bill jumped 40% in two years and I had no way to know if I was overpaying.
>
> Here's the fastest way to use it:
> 1. Add 5 items you buy regularly: [link to /basket/new]
> 2. HackTheCart shows the cheapest store near you
> 3. We email you when prices drop
>
> If you have 60 seconds, build your first basket now. The hardest day to come back is the second day — let's beat that.
>
> — Aamir
>
> P.S. Reply to this email if anything is broken or confusing. I read every reply.

### Email 2: Activation Nudge (Send: +24h IF basket not created)
**Subject:** Your HackTheCart basket is empty
> Hey [name],
>
> Quick check — did you build your first basket yet? It takes 60 seconds and you'll see your typical grocery cost compared to the cheapest store nearby.
>
> [Build basket button]
>
> If something's blocking you, reply and tell me what.
>
> — Aamir

### Email 3: First Insight (Send: +3 days, IF basket created)
**Subject:** You're [overpaying / saving] $X/mo
> Based on your basket, you're [overpaying $X / saving $Y compared to average] each month.
>
> The biggest opportunity: switching [item] from [store] to [cheaper store] saves $Z/mo.
>
> [See full breakdown]
>
> — Aamir

### Email 4: Feature Discovery (Send: +7 days)
**Subject:** Three features most users miss
> Quick tour of features people love but don't always find:
>
> 1. **Price alerts** — get notified when any item drops 10%+
> 2. **Store comparison** — side-by-side basket cost across stores
> 3. **History charts** — see if today's price is actually a good deal
>
> [Try them]
>
> — Aamir

### Email 5: Habit Anchor (Send: +14 days)
**Subject:** Your weekly HackTheCart digest is starting
> You've been on HackTheCart two weeks. Starting Friday, you'll get a weekly digest with:
> - Biggest price drops in your basket
> - Real grocery inflation this week
> - One tip from another user
>
> If that's too much, [adjust frequency here].
>
> — Aamir

## Weekly Digest Template

**Cadence:** Every Friday 9am local time (geo-targeted)
**Subject formula:** "[Headline number] [emotion] [item]"
Examples:
- "$0.89 eggs at H-E-B (and 4 other deals this week)"
- "Real inflation hit 5.8% — but milk dropped"
- "Your basket is up $7 — here's why"

**Sections:**
1. **Personalized:** "Your basket changed by $X this week"
2. **Top 3 deals in your area** (from your basket items)
3. **One shrinkflation alert** if relevant to your basket
4. **National data:** real inflation number this week
5. **Community pick:** top voted deal from Discord
6. **Founder note:** 2-3 sentences

**Footer:**
- Link to manage frequency
- Forward to a friend (referral CTA)
- Unsubscribe (one click)

## Price Alert Email

**Trigger:** Item in user's basket drops more than threshold (default 10%)
**Subject:** [item] just dropped to $[price] at [store]
**Single CTA design**

> [PRODUCT IMAGE]
>
> **[Item name]**
> Was $[old price] → Now $[new price]
> Save **$[X]** ([Y]%)
>
> [Store name] — [distance] from you
>
> [SEE DEAL button]
>
> ---
> Alert level: [emoji bar]
> Stop alerts for this item: [link]

**Send rules:**
- Max 3 alert emails per user per day (batch if more)
- Quiet hours: 9pm-7am local
- Digest mode option: bundle all alerts into a single morning email

## Win-Back Campaign

### 30 days inactive
**Subject:** We saved you $[X] last month — but you missed it
> [Name], here's what changed in your basket while you were gone:
> - [item] dropped $[X] at [store]
> - [item] hit a 6-month low
> - 3 new deals matched your tracking
>
> [Come back]

### 60 days inactive
**Subject:** Quick question
> Hey [name] — are we missing the mark? Mind telling me what would make HackTheCart actually useful for you?
>
> Reply with one sentence — I read everything.
>
> — Aamir

### 90 days inactive
**Subject:** Should we let you go?
> Haven't seen you in 90 days. Want me to pause your account? [yes] / [keep going]
>
> If you'd rather just unsubscribe entirely, [one-click here].
>
> No hard feelings either way.
>
> — Aamir

## Unsubscribe Flow

Required by law and good etiquette. One-click unsubscribe per CAN-SPAM and GDPR. Confirmation page should:
- Confirm unsubscribe in plain language
- Offer "less frequent" option (monthly instead of weekly)
- Offer per-category opt-out (digest vs alerts vs product news)
- Ask one optional question: "Why are you leaving?" with 4 multiple-choice options
- Thank them politely

Never:
- Ask for password to unsubscribe
- Hide unsubscribe link
- Make user log in
- Send a confirmation email asking to confirm unsubscribe

## Resend Setup Instructions

1. Sign up at resend.com (free tier 3K emails/mo)
2. Add domain: hackthecart.app
3. Add DNS records: SPF, DKIM, DMARC (Cloudflare DNS)
4. Verify domain
5. Create API key, store in Tallow secret type (compiler enforced)
6. Set up React Email templates (or Maizzle for HTML)
7. Configure webhook for bounces/complaints
8. Set sender: aamir@hackthecart.app (real human address, not noreply)
9. Implement Tallow integration with @legal annotation
10. Test deliverability with mail-tester.com (target 10/10)

## Deliverability Best Practices

- Always use real reply-to address
- SPF + DKIM + DMARC strict
- Warm up sending volume (don't blast 10K on day 1)
- Plain text version of every HTML email
- Image-to-text ratio under 40%
- Avoid spam trigger words (FREE!!!, CLICK NOW)
- Honor unsubscribes within 24h
- Monitor bounce rate (keep under 2%)
- Monitor complaint rate (keep under 0.1%)

## Tone & Voice

- First person, founder voice
- Plain text > heavy HTML
- 100-200 words per email max
- Specific numbers always
- One CTA per email (rarely two)
- Reply-friendly
- Honest, never manipulative urgency

## Compliance

- Tallow's @legal annotation enforces GDPR/CAN-SPAM at compile time
- All recipient emails are `private` types (cannot be logged raw)
- Unsubscribe state stored, retention period declared
- Audit log auto-generated by `tallow audit`

## Metrics

- Open rate target: 35%+ (industry avg 21%)
- Click rate target: 5%+ (industry avg 2.6%)
- Unsubscribe rate target: <0.5%
- Reply rate target: 1%+ (good signal of engagement)
- Win-back conversion: 5%+ at 30 days
