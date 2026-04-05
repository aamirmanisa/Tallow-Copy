//! Browser automation module for Tallow.
//!
//! Provides CDP-based browser control with process lifecycle management,
//! page navigation with lifecycle events, element querying with auto-waiting,
//! robots.txt compliance, rate limiting, retry logic, and typed error handling.

pub mod accessibility;
pub mod auth;
pub mod captcha;
pub mod cdp;
pub mod devices;
pub mod distributed;
pub mod download;
pub mod element;
pub mod emulation;
pub mod error;
pub mod frame;
pub mod html_parser;
pub mod interaction;
pub mod network;
pub mod page;
pub mod plugins;
pub mod pool;
pub mod privacy;
pub mod process;
pub mod recording;
pub mod retry;
pub mod robots;
pub mod scheduler;
pub mod search_engine;
pub mod session;
pub mod stealth;
pub mod stealth_v2;
pub mod tor_stealth;
pub mod trace;
pub mod visual;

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
pub use page::{CookieConsentStrategy, NavigationResult, Page, PaginationInfo, WaitUntil};
pub use process::{BrowserConfig, BrowserProcess};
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
pub use pool::{BrowserPool, PoolConfig, PoolHandle, PoolSnapshot, PoolStats};
pub use robots::{RateLimiter, RobotsCache};
pub use session::{
    capture_session, clear_cookies, get_cookies, get_local_storage, get_session_storage,
    load_session, save_session, BrowserSession, CdpCookie,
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
