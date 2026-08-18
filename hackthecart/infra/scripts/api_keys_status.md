# Free Financial/News API Status

Tested: 2026-04-16

## 1. FRED API (Federal Reserve Economic Data)

- **Status**: FAILED (HTTP 400)
- **Demo key works?**: No. `DEMO_KEY` is rejected; requires a real 32-char alphanumeric key.
- **Error**: `"Bad Request. The value for variable api_key is not a 32 character alpha-numeric lower-case string."`
- **Free tier**: Yes, free registration required.
- **Register**: https://fred.stlouisfed.org/docs/api/api_key.html
- **Rate limit**: 120 requests/minute
- **Data**: GDP, CPI, unemployment, interest rates, 800K+ economic time series

## 2. Finnhub

- **Status**: FAILED (HTTP 401)
- **Sandbox token works?**: No. `sandbox` token is rejected. No-token also returns 401.
- **Error**: `"Invalid API key."` / `"Please use an API key."`
- **Free tier**: Yes, free registration required.
- **Register**: https://finnhub.io/register
- **Rate limit**: 60 calls/minute (free tier)
- **Data**: Real-time stock quotes, company news, financials, SEC filings, crypto

## 3. SEC EDGAR

- **Status**: SUCCESS (HTTP 200)
- **Key required?**: No. Just needs a valid `User-Agent` header with contact info.
- **Data returned**: Full XBRL company facts for Apple Inc. (CIK 0000320193) -- financial statements, shares outstanding, etc.
- **Free tier**: Completely free, no registration.
- **Rate limit**: 10 requests/second
- **Data**: All public SEC filings, XBRL financials, company facts, insider trades
- **Usage**: `curl -H "User-Agent: YourApp you@email.com" https://data.sec.gov/api/xbrl/companyfacts/CIK{cik}.json`

## 4. NYT API (New York Times)

- **Status**: FAILED (HTTP 401)
- **Demo key works?**: No. `DEMO` is rejected as invalid API key.
- **Error**: `"Invalid ApiKey"` (oauth.v2.InvalidApiKey)
- **Free tier**: Yes, free registration required.
- **Register**: https://developer.nytimes.com/accounts/create
- **Rate limit**: 500 requests/day, 5 requests/minute
- **Data**: Top stories, article search, most popular, books, movie reviews

## 5. Guardian API

- **Status**: SUCCESS (HTTP 200)
- **Test key works?**: Yes! `api-key=test` returns real data immediately.
- **Data returned**: Full search results with article titles, URLs, dates, sections.
- **Free tier**: `test` key works for development; register for production key.
- **Register**: https://open-platform.theguardian.com/access/ (for higher limits)
- **Rate limit**: 1 call/second with `test` key; 12 calls/second with registered key
- **Data**: All Guardian articles, search, tags, sections, editions (US/UK/AU)

## 6. Alpha Vantage

- **Status**: PARTIAL (HTTP 200, but no data)
- **Demo key works?**: Sort of. Returns HTTP 200 but body says "demo API key is for demo purposes only" with no actual data.
- **Free tier**: Yes, free registration required.
- **Register**: https://www.alphavantage.co/support/#api-key
- **Rate limit**: 25 requests/day (free tier)
- **Data**: Stock quotes, time series, forex, crypto, technical indicators, fundamentals

---

## Summary

| API            | Works Now? | Key Needed?        | Cost  | Best For                        |
|----------------|------------|--------------------|-------|---------------------------------|
| SEC EDGAR      | YES        | No (User-Agent)    | Free  | Company financials, SEC filings |
| Guardian       | YES        | No (`test` works)  | Free  | News articles, search           |
| FRED           | NO         | Free registration  | Free  | Economic indicators (GDP, CPI)  |
| Finnhub        | NO         | Free registration  | Free  | Stock quotes, company news      |
| NYT            | NO         | Free registration  | Free  | News articles, top stories      |
| Alpha Vantage  | NO         | Free registration  | Free  | Stock data (low daily limit)    |

## Action Items

1. **Use immediately**: SEC EDGAR + Guardian API (no registration needed)
2. **Register for free keys** (all take < 2 minutes):
   - FRED: https://fred.stlouisfed.org/docs/api/api_key.html
   - Finnhub: https://finnhub.io/register
   - NYT: https://developer.nytimes.com/accounts/create
   - Alpha Vantage: https://www.alphavantage.co/support/#api-key
3. **Best bang for buck**: Finnhub (60 req/min) > FRED (120 req/min) > NYT (500/day) > Alpha Vantage (25/day)
