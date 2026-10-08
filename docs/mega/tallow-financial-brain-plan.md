# Tallow Financial Brain — Implementation Plan

## Research Foundation
- 12 AI agents researched: SEC EDGAR, Yahoo Finance, Alpaca, FRED, Bloomberg/B-PIPE, Heston/SABR/Hull-White/CIR/HJM/LMM, Avellaneda-Stoikov, VaR/CVaR/Basel III, FIX protocol, OMS/EMS, Loughran-McDonald NLP, Parquet/Arrow/QuestDB
- 12 research reports in `/tmp/tallow_finance/`
- **40+ Rust crates identified**, led by `stochastic-rs` (MIT, 48K SLoC, covers 80% of quant needs)

## Status: 79 stdlib modules (7 financial built)

---

## Phase 1: Foundation — Market Data Ingestion

Build the data pipeline that feeds all financial modules.

| Module | Functions | Source | Crate/API |
|---|---|---|---|
| `tallow.yahoo` | `quote(ticker)`, `history(ticker, period, interval)`, `financials(ticker)`, `options_chain(ticker)` | Yahoo Finance (unofficial) | Native `ureq` + JSON |
| `tallow.fred` | `series(series_id)`, `observations(series_id)`, `search(query)`, `category(cat_id)` | FRED API | Native `ureq` + JSON |
| `tallow.edgar` | ✅ Already built | SEC EDGAR API | Native `ureq` + JSON |
| `tallow.alpaca` | `stream(tickers, channels)` — WebSocket | Alpaca Markets | `tokio-tungstenite` (already in deps) |
| `tallow.market` | `aggregate()` — unified market data from all sources | Multi-source | Orchestrates above modules |

**Deliverable:** Fetch real-time quotes, historical OHLCV, SEC filings, and economic indicators from a single Tallow script.

---

## Phase 2: Financial Data Storage

Store and query financial data efficiently for backtesting and analysis.

| Module | Functions | Crate |
|---|---|---|
| `tallow.timeseries` | `TickDB.new(path)`, `insert(ts, symbol, price, volume)`, `range(symbol, from, to)`, `aggregate(symbol, period)` | `sled` or `rocksdb` |
| `tallow.parquet` | `read_parquet(path)`, `write_parquet(path, data)`, `scan_parquet(path, filters)` | `parquet` v59 |
| `tallow.arrow` | `from_parquet(path)`, `to_parquet(data, path)`, `filter(expr)` | `arrow` v59 |
| `tallow.ohlcv` | `resample(bars, period)`, `to_candles(ticks)`, `normalize(bars)` | Pure Rust |

**Deliverable:** Tick-to-OHLCV pipeline, Parquet storage for backtesting, SQLite integration via existing `tallow.db`.

---

## Phase 3: Quantitative Models — Wrapping stochastic-rs

The heavy math. `stochastic-rs` covers 80% of quant needs in one crate.

| Module | Functions | Wraps |
|---|---|---|
| `tallow.stochastic` | `heston_price(S, K, T, r, ...)`, `heston_calibrate(market_prices, ...)`, `sabr_price(...)`, `bates_price(...)`, `rough_bergomi_price(...)` | `stochastic-rs` |
| `tallow.rates` | `vasicek_rate(t, r0, ...)`, `cir_rate(...)`, `hull_white_price(...)`, `hjm_simulate(...)`, `lmm_caplet(...)` | `stochastic-rs` |
| `tallow.curves` | `yield_curve.bootstrap(instruments)`, `nelson_siegel(params, t)`, `svensson(params, t)`, `vol_surface.build(options_chain)` | `regit-curves` + `stochastic-rs` |
| `tallow.montecarlo` | `mc_european(S, K, T, r, sigma, paths)`, `mc_american(S, K, T, r, sigma, paths)`, `mc_basket(spots, weights, K, ...)`, `mc_value_at_risk(portfolio, paths)` | `oxis` + Pure Rust |
| `tallow.greeks_ext` | Extends existing `tallow.options.greeks()` with pathwise and likelihood ratio methods | Pure Rust |

**Dependency decision:** Add `stochastic-rs` to Cargo.toml. MIT licensed, 48K SLoC, Python bindings included.

---

## Phase 4: Portfolio Optimization & Risk

Portfolio construction and risk management from the `rust-portfolio-opt` and `quant-metrics` crates.

| Module | Functions | Crate |
|---|---|---|
| `tallow.portfolio` | `markowitz(returns, constraints)`, `black_litterman(prior, views, confidence)`, `hrp(returns)`, `cla(returns)`, `min_cvar(returns)` | `rust-portfolio-opt` |
| `tallow.risk` | `var_historical(returns, confidence)`, `var_parametric(returns, confidence)`, `cvar(returns, confidence)`, `stress_test(portfolio, scenarios)`, `basel_iii_metrics(positions)` | Pure Rust + `quant-metrics` |
| `tallow.performance` | `sharpe(returns, rf)`, `sortino(returns, rf)`, `max_drawdown(prices)`, `calmar(returns)`, `alpha_beta(returns, benchmark)`, `information_ratio(returns, benchmark)` | Pure Rust |
| `tallow.allocation` | `equal_weight(n)`, `market_cap_weight(caps)`, `risk_parity(cov)`, `kelly_criterion(win_prob, win_loss_ratio)` | Pure Rust |

**Deliverable:** Full portfolio construction — from raw returns to optimized weights with risk constraints.

---

## Phase 5: Algorithmic Trading Strategies

Implement proven trading strategies as composable modules.

| Module | Functions | Source |
|---|---|---|
| `tallow.market_making` | `avellaneda_stoikov(S, sigma, gamma, k, T)`, `optimal_spread(vol, risk_aversion)`, `inventory_risk(position, vol)` | Pure Rust |
| `tallow.statarb` | `cointegration_test(prices_a, prices_b)`, `pair_signal(spread, entry_z, exit_z)`, `pca_factors(returns, n_components)` | Pure Rust + `nalgebra` |
| `tallow.momentum` | `time_series_momentum(prices, lookback)`, `cross_sectional_momentum(returns, n)` | Pure Rust |
| `tallow.backtest` | `Backtest.new(data, strategy)`, `run()`, `metrics()`, `plot_trades()` | Pure Rust |
| `tallow.execution` | `twap_schedule(quantity, duration, slices)`, `vwap_profile(volume_curve)`, `almgren_chriss(urgency, vol, spread)` | Pure Rust |

**Deliverable:** Strategy library — load data → run strategy → compute metrics → optimize execution.

---

## Phase 6: NLP & Financial Intelligence

Extract alpha from text: SEC filings, earnings calls, news, Fed minutes.

| Module | Functions | Crate |
|---|---|---|
| `tallow.sentiment` | ✅ Already built — LM dictionary | Built |
| `tallow.finbert` | `sentiment(text)`, `ner(text)`, `forward_looking(text)` | `rust-bert` (ONNX) |
| `tallow.extract_fin` | `key_metrics(text)`, `extract_entities(text)`, `extract_events(text)`, `mdna_summary(filing_html)` | Regex + LM |
| `tallow.filings` | `parse_10k(html)`, `parse_10q(html)`, `section(text, name)`, `risk_factors(html)` | Pure Rust |
| `tallow.fed` | `fomc_minutes(date)`, `beige_book(date)`, `speeches(speaker)` | Fed API |

**Deliverable:** Read a 10-K, extract risk factors, score sentiment, identify key metrics — all in Tallow.

---

## Phase 7: Exchange Connectivity & Order Management

Connect to markets and manage orders.

| Module | Functions | Crate |
|---|---|---|
| `tallow.fix` | `session.new(config)`, `send(order)`, `on_execution(callback)` | `rustyfix` v0.7.4 |
| `tallow.orders` | `limit_order(side, qty, price)`, `market_order(side, qty)`, `stop_order(...)`, `oco(...)` | Native |
| `tallow.positions` | `add(ticker, qty, price)`, `pnl()`, `exposure()`, `margin()` | Native |
| `tallow.oms` | `route(order, venue)`, `smart_order_router(quote_a, quote_b)`, `fill_report(executions)` | Native |

**Deliverable:** FIX 4.4 session → send orders → track positions → receive executions.

---

## Dependency Map

| Crate | Phase | License | Size |
|---|---|---|---|
| `stochastic-rs` | 3-5 | MIT | 48K SLoC |
| `rust-portfolio-opt` | 4 | MIT/Apache | 4K SLoC |
| `quant-metrics` | 4 | MIT | 2K SLoC |
| `regit-curves` | 3 | MIT | 6K SLoC |
| `oxis` | 3 | MIT | 8K SLoC |
| `nalgebra` | 5 | Apache 2.0 | 120K SLoC (std dep) |
| `parquet` | 2 | Apache 2.0 | Std |
| `rustyfix` | 7 | MIT | 3K SLoC |
| `rust-bert` | 6 | Apache 2.0 | 30K SLoC |
| `sled` | 2 | Apache 2.0 | 15K SLoC |

**Total new Cargo deps: 6 lightweight crates + 2 heavy (stochastic-rs, rust-bert).** Mitigation: `stochastic-rs` covers Phases 3-5 in one dep. `rust-bert` is optional (pure-Rust sentiment already built).

---

## Delivery Timeline

| Phase | Modules | Effort |
|---|---|---|
| 1 — Market Data | yahoo, fred, alpaca, market | 1 session |
| 2 — Storage | timeseries, parquet, arrow, ohlcv | 1 session |
| 3 — Quant Models | stochastic, rates, curves, montecarlo, greeks_ext | 1 session |
| 4 — Portfolio & Risk | portfolio, risk, performance, allocation | 1 session |
| 5 — Trading Strategies | market_making, statarb, momentum, backtest, execution | 1 session |
| 6 — NLP & Intelligence | finbert, extract_fin, filings, fed | 1 session |
| 7 — Exchange | fix, orders, positions, oms | 1 session |

**Target: 79 → 105 modules. ~7 sessions.** All pure Rust. All MIT/BSD licensed.
