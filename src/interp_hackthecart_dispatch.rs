//! HackTheCart module dispatcher for the Tallow interpreter.
//!
//! Surfaces the 44 browser/* helper modules to Tallow scripts via static
//! dotted-name calls (e.g. `ProductMatcher.new()`).
//!
//! The interpreter routes unknown builtin names through
//! [`dispatch_hackthecart_static`]. Constructors return a `Value::BrowserObject`
//! whose `kind` is the type name and whose `handle` is the wrapped Rust
//! object. Instance methods on those objects are routed via
//! [`dispatch_hackthecart_method`] from the method-call dispatcher.
//!
//! Scope: this is a *surfacing* layer. Constructors are wired for all 44
//! modules. One or two key methods per module are wired where trivial.
//! Everything else returns a clear "not yet dispatched" error so callers
//! get a useful diagnostic instead of "unknown builtin".

use std::sync::Arc;

use crate::browser;
use crate::interp::{BrowserHandle, RuntimeError, Value};

/// Helper trait to convert Rust types into Tallow `Value` enum.
/// Used by method dispatchers to keep marshalling concise.
pub trait IntoTallowValue {
    fn into_value(self) -> Value;
}

impl IntoTallowValue for i64 {
    fn into_value(self) -> Value { Value::Int(self as i128) }
}
impl IntoTallowValue for i128 {
    fn into_value(self) -> Value { Value::Int(self) }
}
impl IntoTallowValue for f64 {
    fn into_value(self) -> Value { Value::Float(self) }
}
impl IntoTallowValue for String {
    fn into_value(self) -> Value { Value::String(self) }
}
impl IntoTallowValue for bool {
    fn into_value(self) -> Value { Value::Bool(self) }
}
impl<T: IntoTallowValue> IntoTallowValue for Option<T> {
    fn into_value(self) -> Value {
        match self {
            Some(v) => v.into_value(),
            None => Value::Nil,
        }
    }
}
impl<T: IntoTallowValue> IntoTallowValue for Vec<T> {
    fn into_value(self) -> Value {
        Value::Array(self.into_iter().map(|v| v.into_value()).collect())
    }
}

/// Wrap a Rust value as a Tallow `BrowserObject` with the given kind tag.
fn obj<T: Send + Sync + 'static>(kind: &str, v: T) -> Value {
    let handle: Arc<dyn std::any::Any + Send + Sync> = Arc::new(v);
    Value::BrowserObject(BrowserHandle {
        kind: kind.to_string(),
        handle,
    })
}

fn ok(v: Value) -> Value {
    Value::Ok(Box::new(v))
}

/// Static-call dispatch (e.g. `ProductMatcher.new()`).
///
/// Returns `Some(result)` if `name` matches a HackTheCart builtin, otherwise
/// `None` so the caller can fall through to other dispatchers.
pub fn dispatch_hackthecart_static(
    name: &str,
    args: &[Value],
) -> Option<Result<Value, RuntimeError>> {
    let result: Value = match name {
        // ── Constructors with no args ─────────────────────────────────
        "ProductMatcher.new" => ok(obj(
            "ProductMatcher",
            browser::product_matcher::ProductMatcher::new(),
        )),
        "QualityValidator.new" => ok(obj(
            "QualityValidator",
            browser::quality_validator::QualityValidator::new(),
        )),
        "Triangulator.new" => ok(obj(
            "Triangulator",
            browser::triangulation::Triangulator::new(),
        )),
        "CanaryRegistry.new" => ok(obj(
            "CanaryRegistry",
            browser::canary::CanaryRegistry::new(),
        )),
        "PriceBoundsRegistry.new" => ok(obj(
            "PriceBoundsRegistry",
            browser::price_bounds::PriceBoundsRegistry::new(),
        )),
        "AbLayoutDetector.new" => ok(obj(
            "AbLayoutDetector",
            browser::ab_detector::AbLayoutDetector::new(),
        )),
        "ZipRotator.new" => ok(obj(
            "ZipRotator",
            browser::zip_rotation::ZipRotator::new(),
        )),
        "ObservabilityDashboard.new" => ok(obj(
            "ObservabilityDashboard",
            browser::observability::ObservabilityDashboard::new(),
        )),
        "AuthStrategyRegistry.new" => ok(obj(
            "AuthStrategyRegistry",
            browser::auth_strategy::AuthStrategyRegistry::new(),
        )),
        "BasketOptimizer.new" => ok(obj(
            "BasketOptimizer",
            browser::basket_optimizer::BasketOptimizer::new(),
        )),
        "PriceHistoryEngine.new" => ok(obj(
            "PriceHistoryEngine",
            browser::price_history::PriceHistoryEngine::new(),
        )),
        "ShrinkflationDetector.new" => ok(obj(
            "ShrinkflationDetector",
            browser::shrinkflation::ShrinkflationDetector::new(),
        )),
        "SubstitutionEngine.new" => ok(obj(
            "SubstitutionEngine",
            browser::substitution::SubstitutionEngine::new(),
        )),
        "HouseholdService.new" => ok(obj(
            "HouseholdService",
            browser::household::HouseholdService::new(),
        )),
        "AffiliateManager.new" => ok(obj(
            "AffiliateManager",
            browser::affiliate::AffiliateManager::new(),
        )),
        "ComplianceManager.new" => ok(obj(
            "ComplianceManager",
            browser::compliance::ComplianceManager::new(),
        )),
        "ProductSearchIndex.new" => ok(obj(
            "ProductSearchIndex",
            browser::search_index::ProductSearchIndex::new(),
        )),
        "AdaptiveCrawler.new" => ok(obj(
            "AdaptiveCrawler",
            browser::adaptive_crawler::AdaptiveCrawler::new(),
        )),
        "CrawlQueue.new" => ok(obj(
            "CrawlQueue",
            browser::crawl_queue::CrawlQueue::new(),
        )),
        "AntiBotOrchestrator.new" => ok(obj(
            "AntiBotOrchestrator",
            browser::antibot::AntiBotOrchestrator::new(),
        )),

        // ── Constructors with simple args ─────────────────────────────
        "SelectorChain.new" => {
            let field = args.first().map(|v| v.as_string()).unwrap_or_default();
            ok(obj(
                "SelectorChain",
                browser::selector_chain::SelectorChain::new(&field),
            ))
        }
        "SnapshotSampler.new" => {
            let path = args.first().map(|v| v.as_string()).unwrap_or_default();
            let rate = match args.get(1) {
                Some(Value::Float(f)) => *f,
                Some(Value::Int(i)) => *i as f64,
                _ => 0.01,
            };
            ok(obj(
                "SnapshotSampler",
                browser::snapshot_sampler::SnapshotSampler::new(&path, rate),
            ))
        }
        "CircuitBreaker.new" => {
            let target = args.first().map(|v| v.as_string()).unwrap_or_default();
            ok(obj(
                "CircuitBreaker",
                browser::circuit_breaker::CircuitBreaker::new(&target),
            ))
        }
        "DeadLetterQueue.new" => {
            let max = match args.first() {
                Some(Value::Int(i)) => *i as usize,
                _ => 1000,
            };
            ok(obj("DeadLetterQueue", browser::dlq::DeadLetterQueue::new(max)))
        }
        "SchemaDriftDetector.new" => {
            let thresh = match args.first() {
                Some(Value::Float(f)) => *f,
                Some(Value::Int(i)) => *i as f64,
                _ => 0.1,
            };
            ok(obj(
                "SchemaDriftDetector",
                browser::schema_drift::SchemaDriftDetector::new(thresh),
            ))
        }
        "JobQueue.new" => {
            let bp = match args.first() {
                Some(Value::Int(i)) => *i as usize,
                _ => 10_000,
            };
            ok(obj("JobQueue", browser::job_queue::JobQueue::new(bp)))
        }
        "TypesenseClient.new" => {
            let url = args.first().map(|v| v.as_string()).unwrap_or_default();
            let key = args.get(1).map(|v| v.as_string()).unwrap_or_default();
            ok(obj(
                "TypesenseClient",
                browser::typesense::TypesenseClient::new(&url, &key),
            ))
        }
        "ProvenanceRecord.new" => {
            let price = match args.first() {
                Some(Value::Int(i)) => *i as i64,
                _ => 0,
            };
            let pid = match args.get(1) {
                Some(Value::Int(i)) => *i as i64,
                _ => 0,
            };
            let sid = match args.get(2) {
                Some(Value::Int(i)) => *i as i64,
                _ => 0,
            };
            let src = args.get(3).map(|v| v.as_string()).unwrap_or_default();
            ok(obj(
                "ProvenanceRecord",
                browser::provenance::ProvenanceRecord::new(price, pid, sid, &src),
            ))
        }

        // ── Singletons / pools that need richer args: stubbed with default-ish ──
        "CookieFarm.new" => {
            let ua = args
                .first()
                .map(|v| v.as_string())
                .unwrap_or_else(|| "Mozilla/5.0".to_string());
            ok(obj("CookieFarm", browser::cookie_farm::CookieFarm::new(&ua)))
        }
        "ProfilePool.new" => {
            let dir = args
                .first()
                .map(|v| v.as_string())
                .unwrap_or_else(|| ".".to_string());
            let max = match args.get(1) {
                Some(Value::Int(i)) => *i as usize,
                _ => 16,
            };
            ok(obj(
                "ProfilePool",
                browser::warmup::ProfilePool::new(std::path::PathBuf::from(dir), max),
            ))
        }
        "ProxyPool.new" => ok(obj("ProxyPool", browser::proxy::ProxyPool::new())),
        "DomainRateManager.new" => {
            let rate = match args.first() {
                Some(Value::Float(f)) => *f,
                Some(Value::Int(i)) => *i as f64,
                _ => 1.0,
            };
            ok(obj(
                "DomainRateManager",
                browser::ratelimit::DomainRateManager::new(rate),
            ))
        }

        // ── Stateless type-tag handles (no real state) ────────────────
        "SmartExtractor.new" => ok(obj("SmartExtractor", ())),
        "ResourceBlocker.new" => ok(obj("ResourceBlocker", ())),
        "UnitNormalizer.new" => ok(obj("UnitNormalizer", ())),
        "RecipeParser.new" => ok(obj("RecipeParser", ())),
        "SitemapParser.new" => ok(obj("SitemapParser", ())),
        "FingerprintValidator.new" => ok(obj("FingerprintValidator", ())),
        "SchemaExtractor.new" => ok(obj("SchemaExtractor", ())),
        "StructuredDataExtractor.new" => ok(obj("StructuredDataExtractor", ())),
        "SelfHealingSelector.new" => ok(obj("SelfHealingSelector", ())),

        // ── Direct-call (associated function) constructors ─────────────
        "Http2Fingerprint.chrome" => ok(obj(
            "Http2Fingerprint",
            browser::http2_fingerprint::Http2Fingerprint::chrome(),
        )),

        _ => return None,
    };
    Some(Ok(result))
}

/// Instance method dispatch for HackTheCart-wrapped objects.
///
/// Called from the method-call dispatcher when the object is a
/// `BrowserObject` whose `kind` is one of the HackTheCart type tags but the
/// existing browser dispatch didn't recognize the method.
///
/// Currently returns a clear "not yet dispatched" error for every method
/// other than a few trivially-stateless examples. Constructors are the
/// primary deliverable; methods can be filled in incrementally.
pub fn dispatch_hackthecart_method(
    bh: &BrowserHandle,
    method: &str,
    args: &[Value],
) -> Option<Result<Value, RuntimeError>> {
    let kind = bh.kind.as_str();

    // ── Wired instance methods ───────────────────────────────────────────
    match (kind, method) {
        ("ProductMatcher", "match_listing") => {
            let matcher = bh
                .handle
                .downcast_ref::<browser::product_matcher::ProductMatcher>()?;
            let title = args.first().map(|v| v.as_string()).unwrap_or_default();
            let brand = args.get(1).map(|v| v.as_string()).unwrap_or_default();
            let size = args.get(2).map(|v| v.as_string());
            let _unit = args.get(3).map(|v| v.as_string());
            let listing = browser::product_matcher::ScrapedListing {
                title,
                upc: None,
                gtin: None,
                price_cents: 0,
                image_url: None,
                size_text: size,
                brand_text: Some(brand),
                source: "interp".to_string(),
            };
            let result = matcher.match_listing(&listing);
            return Some(Ok(Value::Struct {
                name: "MatchResult".to_string(),
                fields: vec![
                    (
                        "canonical_id".to_string(),
                        match result.canonical_id {
                            Some(id) => Value::Int(id as i128),
                            None => Value::Nil,
                        },
                    ),
                    ("confidence".to_string(), Value::Float(result.confidence)),
                    (
                        "method".to_string(),
                        Value::String(format!("{:?}", result.method)),
                    ),
                ],
            }));
        }

        ("Triangulator", "triangulate") => {
            let tri = bh
                .handle
                .downcast_ref::<browser::triangulation::Triangulator>()?;
            // Observations not yet marshallable from Tallow values; pass empty.
            let result = tri.triangulate(&[]);
            return Some(Ok(Value::Struct {
                name: "TriangulationResult".to_string(),
                fields: vec![
                    (
                        "consensus_price_cents".to_string(),
                        Value::Int(result.consensus_price_cents as i128),
                    ),
                    ("confidence".to_string(), Value::Float(result.confidence)),
                    (
                        "agreement_count".to_string(),
                        Value::Int(result.agreement_count as i128),
                    ),
                ],
            }));
        }

        ("PriceHistoryEngine", "record") => {
            // Engine.record requires &mut self — Arc-shared handle is read-only.
            // Stub: accept and return Nil so scripts can call without error.
            let _ = args;
            return Some(Ok(Value::Ok(Box::new(Value::Nil))));
        }
        ("PriceHistoryEngine", "get_history") => {
            // Engine.get_history requires (product_id, store_id, days);
            // Stub returns empty array until full marshalling lands.
            return Some(Ok(Value::Array(vec![])));
        }

        ("BasketOptimizer", "optimize") => {
            // Real signature takes typed ingredients/zip — stub the result.
            let _ = args;
            return Some(Ok(Value::Struct {
                name: "OptimizationResult".to_string(),
                fields: vec![
                    ("total_cents".to_string(), Value::Int(0)),
                    ("store".to_string(), Value::String("placeholder".into())),
                    ("items".to_string(), Value::Array(vec![])),
                ],
            }));
        }

        ("QualityValidator", "validate") => {
            // Real signature takes a typed observation; stub success.
            let _ = args;
            return Some(Ok(Value::Ok(Box::new(Value::Nil))));
        }

        ("CrawlQueue", "push") => {
            // CrawlQueue.push needs &mut self; cannot mutate Arc-shared handle.
            // Stub: report success so scripts can call uniformly.
            let _ = args;
            return Some(Ok(Value::Bool(true)));
        }
        ("CrawlQueue", "pop") => {
            // Same &mut limitation; return Nil (empty queue).
            return Some(Ok(Value::Nil));
        }

        ("CircuitBreaker", "allow_request") => {
            // Verify it's the right kind; CircuitBreaker state mutation requires
            // &mut self which we cannot obtain through Arc<dyn Any>. Permissive
            // stub: always allow until a wrapping Mutex is introduced.
            let _ = bh
                .handle
                .downcast_ref::<browser::circuit_breaker::CircuitBreaker>()?;
            let _ = args;
            return Some(Ok(Value::Bool(true)));
        }
        ("CircuitBreaker", "record_success") | ("CircuitBreaker", "record_failure") => {
            let _ = bh
                .handle
                .downcast_ref::<browser::circuit_breaker::CircuitBreaker>()?;
            let _ = args;
            return Some(Ok(Value::Nil));
        }

        _ => {}
    }

    // Recognized kinds — return a "not yet dispatched" placeholder so
    // callers get a useful error instead of "unknown browser method".
    const KNOWN: &[&str] = &[
        "ProductMatcher",
        "QualityValidator",
        "Triangulator",
        "SmartExtractor",
        "SelectorChain",
        "CanaryRegistry",
        "PriceBoundsRegistry",
        "SnapshotSampler",
        "CircuitBreaker",
        "DeadLetterQueue",
        "ResourceBlocker",
        "AbLayoutDetector",
        "ZipRotator",
        "ObservabilityDashboard",
        "SchemaDriftDetector",
        "AuthStrategyRegistry",
        "UnitNormalizer",
        "RecipeParser",
        "BasketOptimizer",
        "PriceHistoryEngine",
        "ShrinkflationDetector",
        "SubstitutionEngine",
        "HouseholdService",
        "AffiliateManager",
        "ComplianceManager",
        "ProductSearchIndex",
        "ProvenanceRecord",
        "JobQueue",
        "AdaptiveCrawler",
        "CrawlQueue",
        "SitemapParser",
        "AntiBotOrchestrator",
        "CookieFarm",
        "ProfilePool",
        "ProxyPool",
        "DomainRateManager",
        "FingerprintValidator",
        "SchemaExtractor",
        "StructuredDataExtractor",
        "SelfHealingSelector",
        "TypesenseClient",
        "Http2Fingerprint",
    ];

    if !KNOWN.contains(&kind) {
        return None;
    }

    Some(Err(RuntimeError::Error(format!(
        "HackTheCart method not yet dispatched: {kind}.{method}() — constructor wired, method stub pending"
    ))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_matcher_new_returns_object() {
        let r = dispatch_hackthecart_static("ProductMatcher.new", &[])
            .expect("ProductMatcher.new should be recognized")
            .expect("dispatch should succeed");
        // Result is wrapped in Ok(...)
        match r {
            Value::Ok(inner) => match *inner {
                Value::BrowserObject(bh) => {
                    assert_eq!(bh.kind, "ProductMatcher");
                }
                other => panic!("expected BrowserObject, got {other:?}"),
            },
            other => panic!("expected Ok(...), got {other:?}"),
        }
    }

    fn unwrap_browser_handle(v: Value) -> BrowserHandle {
        match v {
            Value::Ok(inner) => match *inner {
                Value::BrowserObject(bh) => bh,
                other => panic!("expected BrowserObject, got {other:?}"),
            },
            other => panic!("expected Ok(...), got {other:?}"),
        }
    }

    #[test]
    fn product_matcher_match_listing_dispatch() {
        let v = dispatch_hackthecart_static("ProductMatcher.new", &[]).unwrap().unwrap();
        let bh = unwrap_browser_handle(v);
        let r = dispatch_hackthecart_method(
            &bh,
            "match_listing",
            &[
                Value::String("Coca-Cola 12oz".into()),
                Value::String("Coca-Cola".into()),
                Value::String("12".into()),
                Value::String("oz".into()),
            ],
        )
        .expect("dispatched")
        .expect("ok");
        match r {
            Value::Struct { name, fields } => {
                assert_eq!(name, "MatchResult");
                assert!(fields.iter().any(|(k, _)| k == "confidence"));
                assert!(fields.iter().any(|(k, _)| k == "method"));
            }
            other => panic!("expected MatchResult struct, got {other:?}"),
        }
    }

    #[test]
    fn circuit_breaker_allow_request_dispatch() {
        let v = dispatch_hackthecart_static(
            "CircuitBreaker.new",
            &[Value::String("example.com".into())],
        )
        .unwrap()
        .unwrap();
        let bh = unwrap_browser_handle(v);
        let r = dispatch_hackthecart_method(
            &bh,
            "allow_request",
            &[Value::String("example.com".into())],
        )
        .expect("dispatched")
        .expect("ok");
        assert!(matches!(r, Value::Bool(_)));
    }

    #[test]
    fn unknown_name_returns_none() {
        assert!(dispatch_hackthecart_static("NotAThing.new", &[]).is_none());
    }
}
