//! Browser automation module for Tallow.
//!
//! Provides CDP-based browser control with process lifecycle management,
//! page navigation with lifecycle events, element querying with auto-waiting,
//! robots.txt compliance, rate limiting, retry logic, and typed error handling.

pub mod accessibility;
pub mod adaptive_crawler;
pub mod affiliate;
pub mod ai_extract;
pub mod antibot;
pub mod auth;
pub mod basket_optimizer;
pub mod behavior;
pub mod compliance;
pub mod recipe_parser;
pub mod unit_normalizer;
pub mod captcha;
pub mod canary;
pub mod cdp;
pub mod circuit_breaker;
pub mod config;
pub mod cookie_farm;
pub mod crawl_pipeline;
pub mod crawl_queue;
pub mod dlq;
pub mod snapshot_sampler;
pub mod devices;
pub mod distributed;
pub mod download;
pub mod element;
pub mod emulation;
pub mod error;
pub mod fallback;
pub mod fingerprint_validator;
pub mod fingerprint_coherence;
pub mod free_proxies;
pub mod frame;
pub mod household;
pub mod html_parser;
pub mod http2_fingerprint;
pub mod interaction;
pub mod ippool;
pub mod job_queue;
pub mod juggler;
pub mod llm_extract;
pub mod markdown;
pub mod ml;
pub mod network;
pub mod page;
pub mod plugins;
pub mod pool;
pub mod price_bounds;
pub mod price_history;
pub mod privacy;
pub mod process;
pub mod product_matcher;
pub mod provenance;
pub mod proxy;
pub mod search_index;
pub mod quality_validator;
pub mod ratelimit;
pub mod recording;
pub mod retry;
pub mod robots;
pub mod route_model;
pub mod scheduler;
pub mod scrub;
pub mod search_engine;
pub mod selector_chain;
pub mod session;
pub mod slider_captcha;
pub mod sitemap;
pub mod storage;
pub mod schema_drift;
pub mod observability;
pub mod auth_strategy;
pub mod self_heal;
pub mod smart_extract;
pub mod stealth;
pub mod stealth_v2;
pub mod stealth_v3;
pub mod residential;
pub mod shrinkflation;
pub mod structured_data;
pub mod substitution;
pub mod tor_stealth;
pub mod typesense;
pub mod trace;
pub mod triangulation;
pub mod visual;
pub mod warmup;
pub mod resource_blocker;
pub mod ab_detector;
pub mod zip_rotation;
pub mod wordfence_bypass;
pub mod wordpress_auth;
pub mod advanced_stealth;
pub mod autonomous;
pub mod dpi_bypass;
pub mod dual_mode;
pub mod intelligence;
pub mod ipv6_pool;
pub mod network_stealth;
pub mod perf_engine;
pub mod presets;
pub mod reality;
pub mod retry_intelligence;
pub mod router;
pub mod traffic_morph;
pub mod vendor_detect;

pub use cdp::{CdpClient, TransportMode};
pub use download::{
    ensure_browser_available, find_installed_chrome, install_browser, list_installed,
    remove_version,
};
pub use element::{ElementChain, ElementHandle, ShadowRoot};
pub use error::{BrowserError, NavigationError};
pub use frame::FrameInfo;
pub use interaction::{
    bezier_mouse_path, gaussian_keystroke_delay, ClickOptions, MouseButton, SelectBy,
    MODIFIER_ALT, MODIFIER_CTRL, MODIFIER_META, MODIFIER_SHIFT,
};
pub use page::{CookieConsentStrategy, DialogHandler, NavigationResult, Page, PaginationInfo, WaitUntil};
pub use process::{BrowserBackend, BrowserConfig, BrowserProcess};
pub use retry::{retry_with_backoff, BackoffStrategy, RetryConfig};
pub use network::{
    HeaderEntry, InterceptAction, InterceptRule, MockResponse, NetworkInterceptor, RequestStage,
    ResourceType, WebSocketConnection, WebSocketFrame, WebSocketFrameDirection,
    WebSocketInterceptConfig, WebSocketInterceptor, WebSocketMonitor,
};
pub use emulation::{
    apply_stealth_profile, clear_device_metrics, clear_geolocation, set_geolocation, set_locale,
    set_timezone, set_touch_emulation, set_user_agent, set_viewport, DeviceProfile,
};
pub use pool::{BrowserPool, PoolConfig, PoolHandle, PoolSnapshot, PoolStats, ScalingPolicy, LoadSignal, system_headroom};
pub use storage::{
    StorageBackend, StorageError, StoredItem, UpsertOutcome, InMemoryBackend, SqliteBackend,
    ParquetBackend, S3Backend, StorageKind, canonical_key, open_backend,
};
pub use robots::{RateLimiter, RobotsCache};
pub use session::{
    capture_session, clear_cookies, get_cookies, get_local_storage, get_session_storage,
    load_session, save_session, BrowserSession, CdpCookie,
};
pub use scrub::{
    scrub, scrub_files, scrub_on_exit, scrub_on_exit_default, set_scrub_on_exit_default,
    FileScrubReport, ScrubGuard, ScrubPolicy, ScrubReport, ScrubSession,
};
pub use auth::{
    capture_oauth_redirect, decode_totp_secret, generate_totp, generate_totp_default,
    is_logged_in, restore_login_session, save_login_session, OAuthTokenResult,
};
pub use captcha::{
    detect_captcha, inject_captcha_solution, solve_captcha, wait_for_manual_solve,
    CaptchaInfo, CaptchaSolverConfig, CaptchaType,
};
pub use stealth::StealthProfile;
pub use devices::{DeviceDescriptor, get_device, list_devices, list_devices_by_category, device_count};
pub use accessibility::{
    AXNode, AXProperty, AXValue, WcagAuditResult, WcagLevel, WcagViolation, ConsentBannerInfo,
    get_accessibility_tree, query_accessibility_node, run_wcag_audit,
    detect_consent_banner, accept_consent, reject_tracking_cookies, impact_weight,
};
pub use privacy::{
    scan_and_redact, ContentFingerprint, PiiScanResult, PiiType,
    RetentionEntry, RetentionRegistry,
};
pub use html_parser::{HtmlParser, strip_html_tags};
pub use http2_fingerprint::{
    Http2Fingerprint, Http2ConnConfig, akamai_fingerprint_string,
    chrome_header_order, firefox_header_order, safari_header_order, header_order_for,
};
pub use trace::{TraceRecorder, TraceAction, TraceNetworkEvent, open_trace_viewer};
pub use visual::{
    capture_screenshot, capture_viewport_screenshot, capture_element_screenshot,
    print_to_pdf, PdfOptions, compare_screenshots, DiffResult,
    save_baseline, load_baseline, compare_with_baseline, BaselineManifest,
};
pub use scheduler::{
    ScheduledJob, ScheduleStore, SchedulerDaemon, Frequency, MissedPolicy,
    parse_interval, print_schedule_table, CronExpr, validate_daily_time,
    epoch_secs, format_epoch,
};
pub use recording::{
    RecordingConfig, RecordingResult, encode_frames, encode_as_avi_mjpeg,
    encode_with_ffmpeg, save_as_frames, ffmpeg_available, parse_resolution,
};
pub use search_engine::urlencoded as search_engine_urlencoded;
pub use config::BrowserFullConfig;
pub use proxy::{ProxyPool, ProxyTier, ProxyEntry, ProxyHealth};
pub use ratelimit::{AdaptiveRateLimiter, DomainRateManager, ResponseClass};
pub use cookie_farm::{CookieFarm, CookieType, DomainCookieJar, AntiBotCookie, RetailerAntiBot};
pub use warmup::{WarmupSequence, ManagedProfile, ProfilePool, RetailerWarmup};
pub use behavior::BehaviorSimulator;
pub use slider_captcha::{
    generic_slider, jd_slider, tencent_slider, alibaba_slider, generate_slider_trajectory,
    trajectory_to_cdp_events, validate_trajectory, SliderConfig, SliderSpeed, SliderTrajectory,
    TrajectoryPoint, TrajectoryValidation, CdpMouseEvent,
};
pub use antibot::{AntiBotOrchestrator, AntiBotSettings, RetailerConfig, FreeProxySources};
pub use fingerprint_validator::{
    FingerprintValidator, FingerprintWarning, Severity, ConsistentFingerprint,
    validate_fingerprint, validate_fonts_for_ua, detect_os_from_fonts,
    WINDOWS_CHROME_INTEL, WINDOWS_CHROME_NVIDIA, MAC_CHROME_APPLE, LINUX_CHROME_MESA,
    ALL_CONSISTENT_FINGERPRINTS,
};
pub use adaptive_crawler::{AdaptiveCrawler, CrawlResult, CrawlSource};
pub use crawl_queue::{CrawlQueue, CrawlJob, DeltaPlan, delta_crawl_enabled};
pub use sitemap::{SitemapParser, SitemapEntry};
pub use structured_data::{StructuredDataExtractor, ProductData, MicrodataItem};
pub use markdown::html_to_markdown;
pub use ai_extract::{
    html_to_clean_text, SchemaExtractor,
    ProductData as AiProductData, ArticleData, RecipeData,
};
pub use llm_extract::{
    LlmExtractor, ExtractedData, ExtractionSchema, ExtractorContractVersion, FieldExtractor,
    TransformFn, ValidationResult, ExtractError,
};
pub use self_heal::{SelfHealingSelector, SelectorCandidate};
pub use product_matcher::{
    CanonicalProduct, MatchMethod, MatchResult, ProductMatcher, ScrapedListing,
};
pub use resource_blocker::{BlockProfile, ResourceBlocker};
pub use ab_detector::{AbLayoutDetector, DetectionResult, LayoutFingerprint, StructuralFeatures};
pub use zip_rotation::{Region, ZipEntry, ZipPool, ZipRotator};
