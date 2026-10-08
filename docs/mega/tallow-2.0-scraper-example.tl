// ═══════════════════════════════════════════════════════════════
// Tallow 2.0 — Scraper Example
// Scrapes SEC filings, market data, and runs financial analysis
// ═══════════════════════════════════════════════════════════════

// ── Types: structural + ownership + units of measure ──

type Filing struct {
    cik: String,                    // non-nullable by default
    form_type: "10-K" | "10-Q" | "8-K",  // string literal union
    filed: Date<Nanosecond>,
    sections: Map<String, String>,
    metrics: ?FilingMetrics,        // explicit optional
}

type FilingMetrics struct {
    revenue: Float<USD>,
    net_income: Float<USD>,
    eps: Float<USD_per_share>,
    total_assets: Float<USD>,
}

type Quote struct {
    symbol: Ticker,                 // domain type, not raw string
    price: Float<USD>,
    change_pct: Float<bps>,         // 0.05 = 5 bps
    volume: Int<shares>,
    timestamp: Timestamp<Nanosecond>,
}

type ScrapedData struct {
    filings: Vec<Filing>,
    quotes: Map<Ticker, Quote>,
    risks: Vec<String>,
}

// ── Actor model: scraper workers ──

actor ScraperPool {
    max_concurrency: Int,
    proxy_chain: ProxyChain,
    results: Channel<ScrapedData>,  // CSP channel

    // Structured concurrency: all tasks scoped to this actor
    fn scrape(tickers: Vec<Ticker>) -> ScrapedData {
        let tasks = tickers
            |> map(|t| self.scrape_ticker(t))    // pipeline operator
            |> collect;

        // Structured concurrency — all tasks cancel when scope exits
        structured {
            let results = await_all(tasks);

            // As-of join: match filings to market data by timestamp
            results.filings aj results.quotes   // ← KDB+ as-of join
        }
    }

    fn scrape_ticker(ticker: Ticker) -> ScrapedData {
        // ── Progressive escalation (built into stdlib) ──
        let html = scrape(ticker) {
            // Tries each level, falls through on failure
            level Http => fetch("https://sec.gov/cgi-bin/browse-edgar?CIK=..."),
            level Https => fetch("https://sec.gov/..."),
            level Proxy => fetch("https://sec.gov/...") via self.proxy_chain.rotate(),
            level BrowserCdp => self.browser.navigate("https://sec.gov/..."),
            level BrowserStealth => self.browser.stealth().navigate("https://sec.gov/..."),
        };

        ── Pattern matching with exhaustiveness ──
        let filing = match parse_filing(html) {
            Ok(f) => f,                              // happy path
            Err(RateLimited(retry_after)) => {        // exhaustive: compiler enforces all cases
                sleep(retry_after);
                return self.scrape_ticker(ticker);    // tail recursion, no stack overflow
            },
            Err(BotDetected) => {
                self.proxy_chain.escalate();          // move to next proxy tier
                return self.scrape_ticker(ticker);
            },
            Err(ParseError(msg)) => panic("Filing parse failed: {msg}"),
        };

        ── Extract metrics with type refinement ──
        let metrics: FilingMetrics = extract {
            revenue: r"(?i)total\s+revenue.*?\$?([\d,.]+)" from filing.sections["Financial Statements"],
            net_income: r"(?i)net\s+income.*?\$?([\d,.]+)" from filing.sections["Financial Statements"],
            eps: r"(?i)diluted.*?EPS.*?\$?([\d.]+)" from filing.sections["Financial Statements"],
            total_assets: r"(?i)total\s+assets.*?\$?([\d,.]+)" from filing.sections["Balance Sheet"],
        } else {
            // Compiler error if any field can't be extracted
            // Forces you to handle missing data explicitly
        };

        ── Sentiment analysis (built-in LM dictionary) ──
        let sentiment = filing.sections["Risk Factors"]?.sentiment();
        // Returns: SentimentResult { score: Float, sentiment: "bearish"|"negative"|"neutral"|"positive"|"bullish" }

        ── Market data: Yahoo Finance (built-in) ──
        let quote = Quote {
            symbol: ticker,
            ..Yahoo.quote(ticker),   // structural spread, fills matching fields
        };

        ── Comptime: generate type-safe JSON schema at compile time ──
        comptime {
            let schema = json_schema!{
                cik: String,
                ticker: Ticker,
                revenue: Float<USD>,
                eps: Float<USD_per_share>,
                sentiment_score: Float,
            };
            // Schema verified at COMPILE TIME against ScrapedData type
            // No runtime validation needed — types prove correctness
        }

        ScrapedData {
            filings: vec![filing],
            quotes: { ticker: quote },
            risks: filing.sections["Risk Factors"].split("\n").filter(|s| !s.is_empty()),
        }
    }
}

// ── Main: financial analysis pipeline ──

fn main() {
    let pool = ScraperPool {
        max_concurrency: 10,
        proxy_chain: ProxyChain.load("proxies.toml"),  // TOML config, type-safe
    };

    let tickers: Vec<Ticker> = ["AAPL", "MSFT", "GOOGL", "AMZN", "META", "NVDA", "TSLA"]
        |> map(|s| Ticker(s));

    ── Scrape all tickers concurrently ──
    let data = pool.scrape(tickers);

    ── Portfolio optimization (built-in) ──
    let returns = data.quotes.values()
        |> map(|q| q.change_pct)
        |> to_matrix;

    let cov = Portfolio.covariance(returns);
    let weights = Portfolio.markowitz(cov, returns, target_return: 0.15);

    ── Heston pricing for each ticker (built-in) ──
    let options = data.quotes
        |> map(|(ticker, quote)| {
            let price = Heston.price(
                call_put: "call",
                S: quote.price,
                K: quote.price * 1.1,  // 10% OTM
                T: 0.25,                // 3 months
                r: 0.05,
                kappa: 2.0,
                theta: 0.04,
                sigma: 0.3,
                v0: 0.04,
                rho: -0.7,
            );
            (ticker, price)
        });

    ── Yield curve construction (built-in) ──
    let curve = Curve.bootstrap([
        (0.25, 0.0525),   // 3-month
        (0.5, 0.0510),    // 6-month
        (1.0, 0.0480),    // 1-year
        (2.0, 0.0440),    // 2-year
        (5.0, 0.0410),    // 5-year
        (10.0, 0.0425),   // 10-year
        (30.0, 0.0440),   // 30-year
    ]);

    let fwd_1y_5y = curve.forward_rate(1.0, 5.0);
    let df_10y = curve.discount_factor(10.0);

    ── Sentiment aggregation across all filings ──
    let sentiment_scores = data.filings
        |> map(|f| f.sentiment())
        |> filter(|s| s.score.abs() > 0.5);

    // ── Output: structural typing + Excel export (built-in) ──
    export {
        filings: data.filings |> to_parquet("filings.parquet"),    // columnar storage
        quotes: data.quotes |> to_csv("quotes.csv"),
        portfolio: weights |> to_json("weights.json"),
        sentiment: sentiment_scores |> to_excel("sentiment.xlsx", sheet: "Risk Analysis"),
        summary: {
            ticker_count: data.quotes.len(),
            total_market_cap: data.quotes.values().map(|q| q.market_cap).sum(),
            avg_sentiment: sentiment_scores.map(|s| s.score).mean(),
            portfolio_sharpe: weights.sharpe(returns, rf: curve.rate(0.25)),
        } |> to_json("summary.json"),
    };
}

// ═══════════════════════════════════════════════════════════════
// What this demonstrates vs existing languages:
//
// vs Python: no GIL (true parallelism), type-safe (no runtime TypeError),
//            100-500x faster (JIT + AOT), ownership prevents data races
//
// vs Rust: structural typing (no trait impls for JSON shapes),
//          async without .await? everywhere, units of measure ($ ≠ shares),
//          built-in financial math (no crate hunting)
//
// vs Go: generics + pattern matching (no interface{} casting),
//        exhaustive errors (compiler enforced), optional types
//
// vs KDB+/q: readable syntax (not right-to-left APL),
//             web scraping built-in (not bolted on), type safety
//
// vs all: SEC EDGAR, Yahoo Finance, Heston, Markowitz, sentiment —
//          all in stdlib. No pip install, no cargo add, no go get.
// ═══════════════════════════════════════════════════════════════
