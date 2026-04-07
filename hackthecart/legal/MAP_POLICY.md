# Minimum Advertised Price (MAP) Policy

**Effective Date:** TBD
**Version:** 0.1 (draft)

This document describes how HackTheCart handles Minimum Advertised Price ("MAP") restrictions imposed by manufacturers and retailers.

## What is MAP?

A MAP policy is a unilateral pricing restriction set by a manufacturer that limits the lowest price at which a product may be **advertised** (not sold). MAP policies are generally lawful in the United States under the *Leegin* decision (2007), provided they are unilateral and not part of a horizontal agreement.

MAP applies to **advertised** prices. In-cart and in-store prices may legally be lower. HackTheCart, as a price aggregator, is considered an "advertiser" by many manufacturers.

## HackTheCart's Position

HackTheCart aggregates publicly displayed prices from retailer websites. We do **not** invent or negotiate prices. When a retailer publicly displays a price, we treat it as fair public information consistent with *hiQ Labs v. LinkedIn*.

However, we recognize that manufacturers may legitimately request the suppression of advertised prices that violate their MAP. We comply with reasonable requests in good faith.

## Categories Commonly MAP-Protected

- Consumer electronics (TVs, audio, cameras)
- Power tools
- Premium kitchenware (KitchenAid, Vitamix)
- Sporting goods (Brooks, Yeti)
- Some baby gear
- Some toys (LEGO)

## Retailers Known to Enforce MAP Restrictions Upstream

| Retailer | Notes |
|----------|-------|
| Best Buy | Honors MAP on advertising; in-cart "see price in cart" is common |
| Amazon | "Add to cart to see price" widespread for MAP items |
| Target | Enforces some MAP via redsky pricing |
| Walmart | Generally publishes prices; some MAP suppression |
| Costco/Sam's | Often shows in-warehouse only for MAP items |

When a retailer hides a price (e.g., "see price in cart"), HackTheCart shows "Price hidden by retailer" rather than guessing.

## Takedown Procedure for MAP Violations

If you are a manufacturer (or authorized representative) and believe HackTheCart is displaying an advertised price that violates your MAP policy:

1. Email **map@hackthecart.app** with the subject "MAP Takedown: [Brand]".
2. Include:
   - Brand name and contact authority
   - Affected SKU(s) or product URLs on HackTheCart
   - The MAP price for each
   - The retailer source we are aggregating from
   - A copy or summary of your MAP policy
3. We will respond within **5 business days**.

### Our Response Options

- **Suppress** the violating price display (show "Price hidden")
- **Forward** the complaint to the source retailer
- **Decline** if the source price is publicly visible on the retailer's own website and we believe the complaint should be addressed to the retailer directly

We do not unilaterally raise displayed prices.

## Legal Notes

- MAP policies are not law; they are private agreements between manufacturers and resellers.
- HackTheCart is not party to those agreements.
- Our compliance is voluntary and good-faith.
- Persistent abuse of the MAP takedown process to suppress lawful price information may be declined.

---

*Draft — pending legal review.*
