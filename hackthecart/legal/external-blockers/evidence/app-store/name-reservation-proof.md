# HackTheCart App Store Name Collision Check Evidence

Check date: 2026-04-28
Check timestamp (UTC): 2026-04-28T22:29:48.324Z
Check timestamp (America/Chicago): 04/28/2026, 17:29:48 CDT

## Scope

Name checked: `HackTheCart`
Storefront scope: United States (`country=us` for Apple, `gl=US` and `hl=en_US` for Google Play)

## Apple App Store Check

Query URL:
`https://itunes.apple.com/search?term=HackTheCart&entity=software&country=us&limit=200`

Observed results at check time:
1. HTTP status: `200`
2. Returned software results: `163`
3. Exact app title matches for `HackTheCart`: `0`
4. Returned titles containing `HackTheCart` or `Hack The Cart` pattern: `0`

First 10 returned titles (evidence sample):
1. `Instacart: Groceries & Food`
2. `Instacart Shopper Rewards`
3. `Instacart Shopper: Earn money`
4. `Hacking Game HackBot`
5. `CardStar`
6. `desertcart`
7. `iSecretShop - Mystery Shopping`
8. `Shop: All your favorite brands`
9. `HACK for Hacker News YC Reader`
10. `Shopping Quest`

Apple collision finding:
No exact `HackTheCart` app title was returned in the US software search results at this timestamp.

## Google Play Store Check

Query URL:
`https://play.google.com/store/search?q=HackTheCart&c=apps&hl=en_US&gl=US`

Observed results at check time:
1. HTTP status: `200`
2. Search page contains explicit phrase: `No results for <b>HackTheCart</b>`
3. Search page also contains: `Here are some apps you might like`
4. Count of `/store/apps/details?id=` links in returned page HTML: `0`

Google Play collision finding:
Google Play search reported no app results for `HackTheCart` at this timestamp.

## Conclusion

As of 2026-04-28 (17:29:48 CDT), no direct collision was found for the app name `HackTheCart` in the checked US Apple App Store and US Google Play search results.
