//! Network-context coherence validation for Tallow stealth profiles.
//!
//! Modern anti-bot systems (DataDome, Cloudflare, PerimeterX) cross-reference
//! the browser fingerprint with the network context: IP geolocation, timezone,
//! locale, ASN type, and TLS fingerprint. A Chrome profile claiming
//! "America/Chicago" but connecting from a Hetzner IP in Germany is an instant
//! flag. This module validates — and auto-fixes — coherence between the
//! `StealthProfile` fingerprint vectors and the actual `GeoContext` of the
//! connection.
//!
//! Checks performed:
//! - Timezone ↔ IP geolocation (country + region → valid IANA timezones)
//! - Locale / Accept-Language ↔ IP country
//! - Client Hints ↔ TLS fingerprint (JA4 browser vs Sec-CH-UA)
//! - Client Hints ↔ User-Agent platform consistency
//! - Screen dimensions ↔ device type (mobile vs desktop)
//! - Touch support ↔ device type
//! - GPU vendor ↔ platform plausibility
//! - ASN type ↔ browsing pattern (datacenter vs residential)
//! - Language ↔ timezone plausibility

use super::fingerprint_validator::{FingerprintWarning, Severity};
use super::stealth::StealthProfile;

// Local helper constructors since FingerprintWarning's methods are private.
fn warn_critical(vectors: Vec<&'static str>, message: impl Into<String>) -> FingerprintWarning {
    FingerprintWarning {
        severity: Severity::Critical,
        vectors,
        message: message.into(),
    }
}
fn warn_warning(vectors: Vec<&'static str>, message: impl Into<String>) -> FingerprintWarning {
    FingerprintWarning {
        severity: Severity::Warning,
        vectors,
        message: message.into(),
    }
}
fn warn_info(vectors: Vec<&'static str>, message: impl Into<String>) -> FingerprintWarning {
    FingerprintWarning {
        severity: Severity::Info,
        vectors,
        message: message.into(),
    }
}

// ---------------------------------------------------------------------------
// GeoContext — network-level identity of the connection
// ---------------------------------------------------------------------------

/// Geolocation and network metadata for the current connection.
///
/// Populated from GeoIP databases (MaxMind GeoLite2, ip-api.com, ipinfo.io)
/// or from proxy provider metadata.
#[derive(Debug, Clone)]
pub struct GeoContext {
    /// The IP address in use (IPv4 or IPv6).
    pub ip: String,
    /// ISO 3166-1 alpha-2 country code (e.g. "US", "DE", "JP").
    pub country_code: String,
    /// Region / state name (e.g. "Texas", "Bavaria").
    pub region: String,
    /// City name (e.g. "Houston", "Berlin").
    pub city: String,
    /// IANA timezone (e.g. "America/Chicago").
    pub timezone: String,
    /// Latitude of the IP geolocation.
    pub latitude: f64,
    /// Longitude of the IP geolocation.
    pub longitude: f64,
    /// Autonomous System Number.
    pub asn: u32,
    /// ASN organization name (e.g. "Comcast", "Hetzner Online GmbH").
    pub asn_org: String,
    /// Whether the IP belongs to a known datacenter / hosting provider.
    pub is_datacenter: bool,
    /// Whether the IP is classified as residential.
    pub is_residential: bool,
    /// Whether the IP is classified as mobile / cellular.
    pub is_mobile: bool,
}

impl GeoContext {
    /// Convenience constructor for a US residential IP.
    pub fn us_residential(city: &str, region: &str, timezone: &str) -> Self {
        Self {
            ip: "73.162.100.1".to_string(),
            country_code: "US".to_string(),
            region: region.to_string(),
            city: city.to_string(),
            timezone: timezone.to_string(),
            latitude: 29.7604,
            longitude: -95.3698,
            asn: 7922,
            asn_org: "Comcast Cable Communications".to_string(),
            is_datacenter: false,
            is_residential: true,
            is_mobile: false,
        }
    }
}

// ---------------------------------------------------------------------------
// CoherenceFix — describes a single auto-correction
// ---------------------------------------------------------------------------

/// A single field correction applied by the auto-fixer.
#[derive(Debug, Clone)]
pub struct CoherenceFix {
    /// Which field was changed.
    pub field: &'static str,
    /// Previous value.
    pub old_value: String,
    /// New value after fix.
    pub new_value: String,
    /// Why the fix was applied.
    pub reason: String,
}

// ---------------------------------------------------------------------------
// CoherenceReport — aggregated validation result
// ---------------------------------------------------------------------------

/// Full coherence report combining fingerprint warnings with network context.
#[derive(Debug, Clone)]
pub struct CoherenceReport {
    /// All detected issues, ordered by severity (Critical first).
    pub warnings: Vec<FingerprintWarning>,
    /// Number of critical issues (likely bot detection).
    pub critical_count: usize,
    /// Number of warnings (contributes to bot score).
    pub warning_count: usize,
    /// Number of informational notes.
    pub info_count: usize,
    /// Overall coherence score: 0.0 (completely incoherent) to 1.0 (perfect).
    pub score: f64,
}

impl CoherenceReport {
    /// Build a report from a list of warnings.
    pub fn from_warnings(mut warnings: Vec<FingerprintWarning>) -> Self {
        warnings.sort_by_key(|w| match w.severity {
            Severity::Critical => 0,
            Severity::Warning => 1,
            Severity::Info => 2,
        });
        let critical_count = warnings
            .iter()
            .filter(|w| w.severity == Severity::Critical)
            .count();
        let warning_count = warnings
            .iter()
            .filter(|w| w.severity == Severity::Warning)
            .count();
        let info_count = warnings
            .iter()
            .filter(|w| w.severity == Severity::Info)
            .count();

        // Score: start at 1.0, subtract 0.25 per critical, 0.10 per warning, 0.02 per info.
        let deductions =
            critical_count as f64 * 0.25 + warning_count as f64 * 0.10 + info_count as f64 * 0.02;
        let score = (1.0 - deductions).max(0.0);

        Self {
            warnings,
            critical_count,
            warning_count,
            info_count,
            score,
        }
    }

    /// Whether the profile is safe to use without fixes.
    pub fn is_safe(&self) -> bool {
        self.critical_count == 0
    }
}

// ---------------------------------------------------------------------------
// TLS browser hint (for Client Hints ↔ TLS check)
// ---------------------------------------------------------------------------

/// Browser family detected from TLS/JA4 fingerprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TlsBrowser {
    Chrome,
    Firefox,
    Safari,
    Edge,
    Unknown,
}

// ---------------------------------------------------------------------------
// Country → Timezone mapping (50+ countries)
// ---------------------------------------------------------------------------

/// Returns valid IANA timezones for a given ISO 3166-1 alpha-2 country code.
pub fn timezones_for_country(country: &str) -> &'static [&'static str] {
    match country {
        // North America
        "US" => &[
            "America/New_York",
            "America/Chicago",
            "America/Denver",
            "America/Los_Angeles",
            "America/Phoenix",
            "America/Anchorage",
            "Pacific/Honolulu",
            "America/Detroit",
            "America/Indiana/Indianapolis",
            "America/Kentucky/Louisville",
            "America/Boise",
            "America/Juneau",
            "America/Adak",
            "America/Nome",
        ],
        "CA" => &[
            "America/Toronto",
            "America/Vancouver",
            "America/Edmonton",
            "America/Winnipeg",
            "America/Halifax",
            "America/St_Johns",
            "America/Regina",
            "America/Yellowknife",
            "America/Iqaluit",
        ],
        "MX" => &[
            "America/Mexico_City",
            "America/Cancun",
            "America/Monterrey",
            "America/Tijuana",
            "America/Chihuahua",
            "America/Hermosillo",
        ],

        // South America
        "BR" => &[
            "America/Sao_Paulo",
            "America/Manaus",
            "America/Fortaleza",
            "America/Recife",
            "America/Belem",
            "America/Cuiaba",
            "America/Porto_Velho",
            "America/Rio_Branco",
        ],
        "AR" => &[
            "America/Argentina/Buenos_Aires",
            "America/Argentina/Cordoba",
        ],
        "CL" => &["America/Santiago", "Pacific/Easter"],
        "CO" => &["America/Bogota"],
        "PE" => &["America/Lima"],
        "VE" => &["America/Caracas"],
        "EC" => &["America/Guayaquil", "Pacific/Galapagos"],
        "UY" => &["America/Montevideo"],
        "PY" => &["America/Asuncion"],
        "BO" => &["America/La_Paz"],

        // Europe
        "GB" | "UK" => &["Europe/London"],
        "DE" => &["Europe/Berlin"],
        "FR" => &["Europe/Paris"],
        "ES" => &["Europe/Madrid", "Atlantic/Canary"],
        "IT" => &["Europe/Rome"],
        "NL" => &["Europe/Amsterdam"],
        "BE" => &["Europe/Brussels"],
        "PT" => &["Europe/Lisbon", "Atlantic/Azores"],
        "CH" => &["Europe/Zurich"],
        "AT" => &["Europe/Vienna"],
        "SE" => &["Europe/Stockholm"],
        "NO" => &["Europe/Oslo"],
        "DK" => &["Europe/Copenhagen"],
        "FI" => &["Europe/Helsinki"],
        "PL" => &["Europe/Warsaw"],
        "CZ" => &["Europe/Prague"],
        "IE" => &["Europe/Dublin"],
        "RO" => &["Europe/Bucharest"],
        "HU" => &["Europe/Budapest"],
        "GR" => &["Europe/Athens"],
        "BG" => &["Europe/Sofia"],
        "HR" => &["Europe/Zagreb"],
        "SK" => &["Europe/Bratislava"],
        "UA" => &["Europe/Kiev"],
        "BY" => &["Europe/Minsk"],
        "RS" => &["Europe/Belgrade"],
        "LT" => &["Europe/Vilnius"],
        "LV" => &["Europe/Riga"],
        "EE" => &["Europe/Tallinn"],
        "IS" => &["Atlantic/Reykjavik"],
        "LU" => &["Europe/Luxembourg"],

        // Russia spans many zones
        "RU" => &[
            "Europe/Moscow",
            "Europe/Kaliningrad",
            "Europe/Samara",
            "Asia/Yekaterinburg",
            "Asia/Novosibirsk",
            "Asia/Krasnoyarsk",
            "Asia/Irkutsk",
            "Asia/Yakutsk",
            "Asia/Vladivostok",
            "Asia/Kamchatka",
        ],

        // Middle East
        "TR" => &["Europe/Istanbul"],
        "IL" => &["Asia/Jerusalem"],
        "AE" => &["Asia/Dubai"],
        "SA" => &["Asia/Riyadh"],
        "QA" => &["Asia/Qatar"],
        "KW" => &["Asia/Kuwait"],
        "BH" => &["Asia/Bahrain"],
        "OM" => &["Asia/Muscat"],
        "JO" => &["Asia/Amman"],
        "LB" => &["Asia/Beirut"],
        "IQ" => &["Asia/Baghdad"],
        "IR" => &["Asia/Tehran"],
        "EG" => &["Africa/Cairo"],

        // Asia-Pacific
        "JP" => &["Asia/Tokyo"],
        "KR" => &["Asia/Seoul"],
        "CN" => &["Asia/Shanghai"],
        "TW" => &["Asia/Taipei"],
        "HK" => &["Asia/Hong_Kong"],
        "SG" => &["Asia/Singapore"],
        "IN" => &["Asia/Kolkata"],
        "PK" => &["Asia/Karachi"],
        "BD" => &["Asia/Dhaka"],
        "TH" => &["Asia/Bangkok"],
        "VN" => &["Asia/Ho_Chi_Minh"],
        "MY" => &["Asia/Kuala_Lumpur"],
        "PH" => &["Asia/Manila"],
        "ID" => &["Asia/Jakarta", "Asia/Makassar", "Asia/Jayapura"],
        "NP" => &["Asia/Kathmandu"],
        "LK" => &["Asia/Colombo"],
        "MM" => &["Asia/Yangon"],
        "KH" => &["Asia/Phnom_Penh"],
        "LA" => &["Asia/Vientiane"],
        "KZ" => &["Asia/Almaty", "Asia/Aqtobe"],

        // Oceania
        "AU" => &[
            "Australia/Sydney",
            "Australia/Melbourne",
            "Australia/Brisbane",
            "Australia/Perth",
            "Australia/Adelaide",
            "Australia/Hobart",
            "Australia/Darwin",
        ],
        "NZ" => &["Pacific/Auckland", "Pacific/Chatham"],

        // Africa
        "ZA" => &["Africa/Johannesburg"],
        "NG" => &["Africa/Lagos"],
        "KE" => &["Africa/Nairobi"],
        "GH" => &["Africa/Accra"],
        "MA" => &["Africa/Casablanca"],
        "TN" => &["Africa/Tunis"],
        "ET" => &["Africa/Addis_Ababa"],
        "TZ" => &["Africa/Dar_es_Salaam"],
        "SN" => &["Africa/Dakar"],
        "CI" => &["Africa/Abidjan"],

        _ => &[],
    }
}

// ---------------------------------------------------------------------------
// Country → Primary languages mapping
// ---------------------------------------------------------------------------

/// Returns primary Accept-Language tags for a given country code.
///
/// The first element is the dominant language. A real browser from that
/// country would typically send these (possibly with quality weights).
pub fn languages_for_country(country: &str) -> &'static [&'static str] {
    match country {
        // English-speaking
        "US" => &["en-US", "en"],
        "GB" | "UK" => &["en-GB", "en"],
        "CA" => &["en-CA", "en", "fr-CA", "fr"],
        "AU" => &["en-AU", "en"],
        "NZ" => &["en-NZ", "en"],
        "IE" => &["en-IE", "en", "ga"],
        "SG" => &["en-SG", "en", "zh", "ms", "ta"],
        "ZA" => &["en-ZA", "en", "af", "zu"],
        "IN" => &["en-IN", "en", "hi"],
        "PH" => &["en-PH", "en", "fil"],
        "NG" => &["en-NG", "en"],
        "GH" => &["en-GH", "en"],
        "KE" => &["en", "sw"],

        // Spanish-speaking
        "MX" => &["es-MX", "es", "en"],
        "ES" => &["es-ES", "es", "ca", "gl"],
        "AR" => &["es-AR", "es"],
        "CO" => &["es-CO", "es"],
        "CL" => &["es-CL", "es"],
        "PE" => &["es-PE", "es"],
        "VE" => &["es-VE", "es"],
        "EC" => &["es-EC", "es"],
        "UY" => &["es-UY", "es"],
        "PY" => &["es-PY", "es"],
        "BO" => &["es-BO", "es"],

        // Portuguese-speaking
        "BR" => &["pt-BR", "pt", "en"],
        "PT" => &["pt-PT", "pt", "en"],

        // French-speaking
        "FR" => &["fr-FR", "fr", "en"],
        "BE" => &["fr-BE", "fr", "nl-BE", "nl", "de"],
        "CH" => &["de-CH", "de", "fr-CH", "fr", "it-CH", "it"],
        "SN" => &["fr", "wo"],
        "CI" => &["fr"],
        "LU" => &["fr-LU", "fr", "de-LU", "de", "lb"],

        // German-speaking
        "DE" => &["de-DE", "de", "en"],
        "AT" => &["de-AT", "de", "en"],

        // Nordic
        "SE" => &["sv-SE", "sv", "en"],
        "NO" => &["nb-NO", "no", "nn", "en"],
        "DK" => &["da-DK", "da", "en"],
        "FI" => &["fi-FI", "fi", "sv", "en"],
        "IS" => &["is-IS", "is", "en"],

        // Eastern Europe
        "PL" => &["pl-PL", "pl", "en"],
        "CZ" => &["cs-CZ", "cs", "en"],
        "SK" => &["sk-SK", "sk", "en"],
        "HU" => &["hu-HU", "hu", "en"],
        "RO" => &["ro-RO", "ro", "en"],
        "BG" => &["bg-BG", "bg", "en"],
        "HR" => &["hr-HR", "hr", "en"],
        "RS" => &["sr-RS", "sr", "en"],
        "UA" => &["uk-UA", "uk", "ru", "en"],
        "BY" => &["be-BY", "be", "ru"],
        "LT" => &["lt-LT", "lt", "en"],
        "LV" => &["lv-LV", "lv", "en"],
        "EE" => &["et-EE", "et", "en"],

        // Southern Europe
        "IT" => &["it-IT", "it", "en"],
        "GR" => &["el-GR", "el", "en"],

        // Netherlands
        "NL" => &["nl-NL", "nl", "en"],

        // Russia
        "RU" => &["ru-RU", "ru", "en"],

        // Middle East
        "TR" => &["tr-TR", "tr", "en"],
        "IL" => &["he-IL", "he", "ar", "en"],
        "AE" | "SA" | "QA" | "KW" | "BH" | "OM" | "JO" | "IQ" => &["ar", "en"],
        "LB" => &["ar", "fr", "en"],
        "IR" => &["fa-IR", "fa", "en"],
        "EG" => &["ar-EG", "ar", "en"],
        "MA" => &["ar-MA", "ar", "fr", "en"],
        "TN" => &["ar-TN", "ar", "fr", "en"],

        // East Asia
        "JP" => &["ja-JP", "ja", "en"],
        "KR" => &["ko-KR", "ko", "en"],
        "CN" => &["zh-CN", "zh", "en"],
        "TW" => &["zh-TW", "zh", "en"],
        "HK" => &["zh-HK", "zh", "en"],

        // Southeast Asia
        "TH" => &["th-TH", "th", "en"],
        "VN" => &["vi-VN", "vi", "en"],
        "MY" => &["ms-MY", "ms", "en", "zh"],
        "ID" => &["id-ID", "id", "en"],
        "KH" => &["km-KH", "km", "en"],
        "LA" => &["lo-LA", "lo", "en"],
        "MM" => &["my", "en"],

        // South Asia
        "PK" => &["ur-PK", "ur", "en"],
        "BD" => &["bn-BD", "bn", "en"],
        "NP" => &["ne-NP", "ne", "en"],
        "LK" => &["si-LK", "si", "ta", "en"],
        "KZ" => &["kk-KZ", "kk", "ru", "en"],

        // Africa
        "ET" => &["am-ET", "am", "en"],
        "TZ" => &["sw-TZ", "sw", "en"],

        _ => &["en"],
    }
}

// ---------------------------------------------------------------------------
// Timezone → plausible language tags
// ---------------------------------------------------------------------------

/// Given an IANA timezone, returns language tags that are plausible.
/// Used for the Language ↔ Timezone cross-check.
fn plausible_languages_for_timezone(tz: &str) -> Vec<&'static str> {
    // English is plausible almost everywhere (browser default / expat)
    let mut langs: Vec<&'static str> = vec!["en", "en-US", "en-GB"];

    if tz.starts_with("America/") {
        // Americas: English + Spanish + Portuguese + French (CA)
        langs.extend_from_slice(&["es", "pt", "fr"]);
        if tz.contains("Sao_Paulo")
            || tz.contains("Fortaleza")
            || tz.contains("Manaus")
            || tz.contains("Recife")
            || tz.contains("Belem")
            || tz.contains("Rio_Branco")
        {
            langs.extend_from_slice(&["pt-BR"]);
        }
        if tz.contains("Mexico")
            || tz.contains("Cancun")
            || tz.contains("Monterrey")
            || tz.contains("Buenos_Aires")
            || tz.contains("Bogota")
            || tz.contains("Santiago")
            || tz.contains("Lima")
            || tz.contains("Caracas")
        {
            langs.extend_from_slice(&["es-MX", "es-AR", "es-CO"]);
        }
    } else if tz.starts_with("Europe/") {
        langs.extend_from_slice(&[
            "de", "fr", "es", "it", "nl", "pl", "pt", "ru", "sv", "da", "no", "fi", "cs", "hu",
            "ro", "bg", "hr", "sk", "uk", "el", "tr", "sr", "lt", "lv", "et",
        ]);
    } else if tz.starts_with("Asia/Tokyo") {
        langs.extend_from_slice(&["ja", "ja-JP"]);
    } else if tz.starts_with("Asia/Seoul") {
        langs.extend_from_slice(&["ko", "ko-KR"]);
    } else if tz.starts_with("Asia/Shanghai")
        || tz.starts_with("Asia/Hong_Kong")
        || tz.starts_with("Asia/Taipei")
    {
        langs.extend_from_slice(&["zh", "zh-CN", "zh-TW", "zh-HK"]);
    } else if tz.starts_with("Asia/") {
        // Generic Asia: many languages plausible
        langs.extend_from_slice(&[
            "zh", "ja", "ko", "th", "vi", "id", "ms", "hi", "ar", "fa", "tr", "he", "ru", "ur",
            "bn",
        ]);
    } else if tz.starts_with("Australia/") || tz.starts_with("Pacific/Auckland") {
        // English-dominant, all good
    } else if tz.starts_with("Africa/") {
        langs.extend_from_slice(&["fr", "ar", "sw", "pt", "am", "zu", "af"]);
    }

    langs
}

// ---------------------------------------------------------------------------
// English-speaking countries (Accept-Language "en-*" is fine from these)
// ---------------------------------------------------------------------------

const ENGLISH_SPEAKING_COUNTRIES: &[&str] = &[
    "US", "GB", "UK", "CA", "AU", "NZ", "IE", "SG", "ZA", "IN", "PH", "NG", "GH", "KE", "HK", "MY",
    "PK", "BD", "TZ",
];

// ---------------------------------------------------------------------------
// Known datacenter ASN organizations
// ---------------------------------------------------------------------------

const DATACENTER_ASN_KEYWORDS: &[&str] = &[
    "hetzner",
    "ovh",
    "digitalocean",
    "amazon",
    "aws",
    "google cloud",
    "microsoft azure",
    "linode",
    "akamai",
    "vultr",
    "oracle cloud",
    "cloudflare",
    "scaleway",
    "contabo",
    "ionos",
    "rackspace",
    "softlayer",
    "ibm cloud",
    "alibaba cloud",
    "tencent cloud",
    "leaseweb",
    "choopa",
    "m247",
    "psychz",
    "cogent",
    "quadranet",
    "datacamp",
    "hostwinds",
    "kamatera",
];

// ---------------------------------------------------------------------------
// CoherenceValidator
// ---------------------------------------------------------------------------

/// Validates coherence between a `StealthProfile` and the network `GeoContext`.
///
/// While `FingerprintValidator` checks internal consistency of browser vectors
/// (UA vs platform, WebGL vendor vs renderer), this validator checks that the
/// profile is plausible *for the actual network connection*. Anti-bot systems
/// cross-reference these signals to detect proxy/VPN usage with mismatched
/// browser profiles.
pub struct CoherenceValidator;

impl CoherenceValidator {
    /// Run all coherence checks between a profile and its network context.
    pub fn validate(
        profile: &StealthProfile,
        geo: &GeoContext,
        tls_browser: Option<TlsBrowser>,
    ) -> CoherenceReport {
        let mut warnings = Vec::new();

        Self::check_timezone_ip(profile, geo, &mut warnings);
        Self::check_locale_ip(profile, geo, &mut warnings);
        Self::check_language_timezone(profile, geo, &mut warnings);
        Self::check_screen_device(profile, &mut warnings);
        Self::check_touch_device(profile, &mut warnings);
        Self::check_gpu_platform(profile, &mut warnings);
        Self::check_asn_behavior(profile, geo, &mut warnings);

        if let Some(browser) = tls_browser {
            Self::check_client_hints_tls(profile, browser, &mut warnings);
        }
        Self::check_client_hints_ua(profile, &mut warnings);

        CoherenceReport::from_warnings(warnings)
    }

    // -----------------------------------------------------------------------
    // Individual checks
    // -----------------------------------------------------------------------

    /// Timezone claimed by profile must be valid for the IP's country.
    fn check_timezone_ip(
        profile: &StealthProfile,
        geo: &GeoContext,
        warnings: &mut Vec<FingerprintWarning>,
    ) {
        if geo.country_code.is_empty() || profile.timezone.is_empty() {
            return;
        }

        let valid_tzs = timezones_for_country(&geo.country_code);

        // If we have no mapping for this country, skip (don't false-positive).
        if valid_tzs.is_empty() {
            return;
        }

        if !valid_tzs.contains(&profile.timezone.as_str()) {
            warnings.push(warn_critical(
                vec!["timezone", "ip_geolocation"],
                format!(
                    "Profile timezone '{}' is not valid for IP country '{}' ({}). \
                     Valid timezones: {}",
                    profile.timezone,
                    geo.country_code,
                    geo.city,
                    valid_tzs
                        .iter()
                        .take(5)
                        .copied()
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
            ));
        }
    }

    /// Accept-Language should be plausible for the IP's country.
    fn check_locale_ip(
        profile: &StealthProfile,
        geo: &GeoContext,
        warnings: &mut Vec<FingerprintWarning>,
    ) {
        if profile.languages.is_empty() || geo.country_code.is_empty() {
            return;
        }

        let primary_lang = &profile.languages[0];
        let country_langs = languages_for_country(&geo.country_code);

        // If the primary language tag's base matches any of the country's languages, it's fine.
        let base_lang = primary_lang.split('-').next().unwrap_or(primary_lang);

        // English is acceptable from English-speaking countries regardless of tag variant.
        if base_lang == "en" && ENGLISH_SPEAKING_COUNTRIES.contains(&geo.country_code.as_str()) {
            return;
        }

        // Check if the base language matches any country language base.
        let matches = country_langs.iter().any(|cl| {
            let cl_base = cl.split('-').next().unwrap_or(cl);
            cl_base == base_lang
        });

        // Also accept English from any country (expats, English-literate users).
        // But flag it if it's a language that makes no sense (e.g. "ja-JP" from Brazil).
        if !matches && base_lang != "en" {
            warnings.push(warn_warning(
                vec!["accept_language", "ip_geolocation"],
                format!(
                    "Primary language '{}' is unusual for IP country '{}'. \
                     Expected one of: {}",
                    primary_lang,
                    geo.country_code,
                    country_langs
                        .iter()
                        .take(4)
                        .copied()
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
            ));
        }
    }

    /// Language tags should be plausible for the claimed timezone.
    fn check_language_timezone(
        profile: &StealthProfile,
        _geo: &GeoContext,
        warnings: &mut Vec<FingerprintWarning>,
    ) {
        if profile.languages.is_empty() || profile.timezone.is_empty() {
            return;
        }

        let plausible = plausible_languages_for_timezone(&profile.timezone);
        if plausible.is_empty() {
            return;
        }

        let primary_lang = &profile.languages[0];
        let base_lang = primary_lang.split('-').next().unwrap_or(primary_lang);

        let lang_ok = plausible.iter().any(|pl| {
            let pl_base = pl.split('-').next().unwrap_or(pl);
            pl_base == base_lang
        });

        if !lang_ok {
            warnings.push(warn_warning(
                vec!["accept_language", "timezone"],
                format!(
                    "Language '{}' is unusual for timezone '{}' — \
                     anti-bot systems cross-reference these signals",
                    primary_lang, profile.timezone,
                ),
            ));
        }
    }

    /// Sec-CH-UA must match the TLS fingerprint's browser family.
    fn check_client_hints_tls(
        profile: &StealthProfile,
        tls_browser: TlsBrowser,
        warnings: &mut Vec<FingerprintWarning>,
    ) {
        let ua = &profile.user_agent;

        let ua_browser = if ua.contains("Chrome/") && !ua.contains("Edg/") {
            TlsBrowser::Chrome
        } else if ua.contains("Firefox/") {
            TlsBrowser::Firefox
        } else if ua.contains("Safari/") && !ua.contains("Chrome/") {
            TlsBrowser::Safari
        } else if ua.contains("Edg/") {
            TlsBrowser::Edge
        } else {
            TlsBrowser::Unknown
        };

        if tls_browser != TlsBrowser::Unknown
            && ua_browser != TlsBrowser::Unknown
            && tls_browser != ua_browser
        {
            // Edge and Chrome share similar TLS fingerprints, allow that.
            let compatible = matches!(
                (tls_browser, ua_browser),
                (TlsBrowser::Chrome, TlsBrowser::Edge) | (TlsBrowser::Edge, TlsBrowser::Chrome)
            );

            if !compatible {
                warnings.push(warn_critical(
                    vec!["tls_fingerprint", "user_agent", "client_hints"],
                    format!(
                        "TLS fingerprint indicates {:?} but UA claims {:?} — \
                         Sec-CH-UA and JA4 hash will be inconsistent",
                        tls_browser, ua_browser,
                    ),
                ));
            }
        }
    }

    /// Sec-CH-UA-Platform must match User-Agent platform.
    fn check_client_hints_ua(profile: &StealthProfile, warnings: &mut Vec<FingerprintWarning>) {
        let ua = &profile.user_agent;

        // Derive expected CH-Platform from UA.
        let ch_platform = if ua.contains("iPhone") || ua.contains("iPad") {
            "iOS"
        } else if ua.contains("Android") {
            "Android"
        } else if ua.contains("Windows") {
            "Windows"
        } else if ua.contains("Macintosh") || ua.contains("Mac OS") {
            "macOS"
        } else if ua.contains("Linux") {
            "Linux"
        } else {
            return; // Can't determine, skip.
        };

        let platform_ok = match ch_platform {
            "Windows" => profile.platform == "Win32",
            "macOS" => profile.platform == "MacIntel",
            "Linux" => profile.platform.starts_with("Linux"),
            "Android" => profile.platform.starts_with("Linux"),
            "iOS" => profile.platform == "iPhone" || profile.platform == "iPad",
            _ => true,
        };

        if !platform_ok {
            warnings.push(warn_critical(
                vec!["user_agent", "navigator.platform", "client_hints"],
                format!(
                    "UA implies Sec-CH-UA-Platform '{}' but navigator.platform is '{}' — \
                     cross-API mismatch detected by DataDome/Cloudflare",
                    ch_platform, profile.platform,
                ),
            ));
        }
    }

    /// Mobile UA should have mobile screen dimensions; desktop should have desktop.
    fn check_screen_device(profile: &StealthProfile, warnings: &mut Vec<FingerprintWarning>) {
        let is_mobile = ua_is_mobile(&profile.user_agent);
        let (w, _h) = profile.viewport;

        if is_mobile && w > 500 {
            // Allow tablets up to ~1024px wide.
            let is_tablet = profile.user_agent.contains("iPad") || (w >= 768 && w <= 1024);
            if !is_tablet {
                warnings.push(warn_warning(
                    vec!["viewport", "user_agent"],
                    format!(
                        "Mobile UA but viewport width is {}px — \
                         most phones are under 500px CSS width",
                        w,
                    ),
                ));
            }
        }

        if !is_mobile && w < 800 {
            warnings.push(warn_warning(
                vec!["viewport", "user_agent"],
                format!(
                    "Desktop UA but viewport width is only {}px — \
                     desktop browsers are typically 800px+ wide",
                    w,
                ),
            ));
        }
    }

    /// maxTouchPoints > 0 only for mobile/tablet.
    fn check_touch_device(profile: &StealthProfile, warnings: &mut Vec<FingerprintWarning>) {
        let is_mobile = ua_is_mobile(&profile.user_agent);

        if !is_mobile && profile.max_touch_points > 0 {
            warnings.push(warn_warning(
                vec!["max_touch_points", "user_agent"],
                format!(
                    "Desktop UA but maxTouchPoints={} — most desktop Chrome reports 0",
                    profile.max_touch_points,
                ),
            ));
        }

        if is_mobile && profile.max_touch_points == 0 {
            warnings.push(warn_critical(
                vec!["max_touch_points", "user_agent"],
                "Mobile UA but maxTouchPoints=0 — all mobile devices support touch".to_string(),
            ));
        }
    }

    /// GPU vendor must be plausible for the claimed platform.
    fn check_gpu_platform(profile: &StealthProfile, warnings: &mut Vec<FingerprintWarning>) {
        let ua = &profile.user_agent;
        let renderer_upper = profile.webgl_renderer.to_uppercase();

        // macOS (Apple Silicon era): NVIDIA/AMD GPUs are suspicious.
        if ua.contains("Macintosh") || ua.contains("Mac OS") {
            if renderer_upper.contains("NVIDIA")
                || renderer_upper.contains("GEFORCE")
                || renderer_upper.contains("RTX")
                || renderer_upper.contains("GTX")
            {
                warnings.push(warn_critical(
                    vec!["webgl_renderer", "user_agent"],
                    format!(
                        "macOS UA but WebGL renderer claims NVIDIA GPU — \
                         Apple Silicon Macs (2020+) use Apple GPU only; \
                         renderer: '{}'",
                        profile.webgl_renderer,
                    ),
                ));
            }
            if renderer_upper.contains("AMD RADEON") || renderer_upper.contains("ATI RADEON") {
                warnings.push(warn_warning(
                    vec!["webgl_renderer", "user_agent"],
                    format!(
                        "macOS UA with AMD GPU — last AMD-equipped Mac was 2019; \
                         modern macOS traffic is predominantly Apple Silicon. \
                         Renderer: '{}'",
                        profile.webgl_renderer,
                    ),
                ));
            }
        }

        // Intel iGPU with very high resolution is suspicious (gaming monitors).
        if renderer_upper.contains("INTEL") && renderer_upper.contains("UHD") {
            let (w, h) = profile.viewport;
            if w >= 3440 || h >= 2160 {
                warnings.push(warn_info(
                    vec!["webgl_renderer", "viewport"],
                    format!(
                        "Intel iGPU with {}x{} resolution — unusual for integrated graphics; \
                         gaming-class displays typically paired with discrete GPUs",
                        w, h,
                    ),
                ));
            }
        }

        // Windows or Linux claiming Apple GPU is impossible.
        if (ua.contains("Windows") || ua.contains("Linux"))
            && !ua.contains("Android")
            && (renderer_upper.contains("APPLE") && renderer_upper.contains("M1")
                || renderer_upper.contains("M2")
                || renderer_upper.contains("M3")
                || renderer_upper.contains("M4"))
        {
            warnings.push(warn_critical(
                vec!["webgl_renderer", "user_agent"],
                format!(
                    "Non-macOS UA but WebGL renderer claims Apple Silicon GPU — \
                     Apple GPUs only exist on macOS/iOS devices. Renderer: '{}'",
                    profile.webgl_renderer,
                ),
            ));
        }

        // Mobile UA with desktop-class discrete GPU is suspicious.
        let is_mobile = ua_is_mobile(ua);
        if is_mobile {
            if renderer_upper.contains("GEFORCE")
                || renderer_upper.contains("RTX")
                || renderer_upper.contains("GTX")
                || renderer_upper.contains("RADEON RX")
            {
                warnings.push(warn_critical(
                    vec!["webgl_renderer", "user_agent"],
                    format!(
                        "Mobile UA but WebGL renderer claims desktop discrete GPU — \
                         mobile devices use mobile GPUs (Adreno, Mali, Apple GPU). \
                         Renderer: '{}'",
                        profile.webgl_renderer,
                    ),
                ));
            }
        }
    }

    /// Datacenter ASN with residential browsing pattern is suspicious.
    fn check_asn_behavior(
        profile: &StealthProfile,
        geo: &GeoContext,
        warnings: &mut Vec<FingerprintWarning>,
    ) {
        // Explicit datacenter flag takes priority.
        if geo.is_datacenter {
            warnings.push(warn_warning(
                vec!["ip_asn", "browsing_pattern"],
                format!(
                    "IP {} (ASN {} / {}) is classified as datacenter — \
                     residential browsing profile from datacenter IP is a strong bot signal",
                    geo.ip, geo.asn, geo.asn_org,
                ),
            ));
            return;
        }

        // Also check ASN org name against known datacenter providers.
        let org_lower = geo.asn_org.to_lowercase();
        for &keyword in DATACENTER_ASN_KEYWORDS {
            if org_lower.contains(keyword) {
                warnings.push(warn_warning(
                    vec!["ip_asn", "browsing_pattern"],
                    format!(
                        "ASN org '{}' matches known datacenter provider '{}' — \
                         but is_datacenter=false. Verify IP classification.",
                        geo.asn_org, keyword,
                    ),
                ));
                break;
            }
        }

        // Mobile IP with desktop UA (or vice versa) is suspicious.
        let is_mobile_ua = ua_is_mobile(&profile.user_agent);
        if geo.is_mobile && !is_mobile_ua {
            warnings.push(warn_info(
                vec!["ip_asn", "user_agent"],
                format!(
                    "Mobile/cellular IP (ASN {} / {}) but desktop User-Agent — \
                     mobile tethering exists but anti-bot systems weight this signal",
                    geo.asn, geo.asn_org,
                ),
            ));
        }
        if !geo.is_mobile && !geo.is_datacenter && geo.is_residential && is_mobile_ua {
            warnings.push(warn_info(
                vec!["ip_asn", "user_agent"],
                format!(
                    "Residential non-mobile IP (ASN {} / {}) with mobile User-Agent — \
                     WiFi browsing is common, but some systems flag this combination",
                    geo.asn, geo.asn_org,
                ),
            ));
        }
    }

    // -----------------------------------------------------------------------
    // Auto-fix: adjust profile to match GeoContext
    // -----------------------------------------------------------------------

    /// Automatically fix coherence violations by adjusting the profile to match
    /// the network context. Returns a list of all corrections applied.
    pub fn auto_fix_profile(profile: &mut StealthProfile, geo: &GeoContext) -> Vec<CoherenceFix> {
        let mut fixes = Vec::new();

        // Fix timezone to match IP country.
        Self::fix_timezone(profile, geo, &mut fixes);

        // Fix locale to match IP country.
        Self::fix_locale(profile, geo, &mut fixes);

        // Fix languages to match IP country.
        Self::fix_languages(profile, geo, &mut fixes);

        // Fix touch for mobile/desktop consistency.
        Self::fix_touch(profile, &mut fixes);

        // Fix screen dimensions for device type.
        Self::fix_screen(profile, &mut fixes);

        // Fix GPU to match platform.
        Self::fix_gpu(profile, &mut fixes);

        fixes
    }

    fn fix_timezone(profile: &mut StealthProfile, geo: &GeoContext, fixes: &mut Vec<CoherenceFix>) {
        let valid_tzs = timezones_for_country(&geo.country_code);
        if valid_tzs.is_empty() {
            return;
        }

        if !valid_tzs.contains(&profile.timezone.as_str()) {
            let old = profile.timezone.clone();
            // Pick the timezone that matches the geo's reported timezone if valid,
            // otherwise use the first (most populous) timezone for the country.
            let new_tz = if valid_tzs.contains(&geo.timezone.as_str()) {
                geo.timezone.clone()
            } else {
                valid_tzs[0].to_string()
            };
            profile.timezone = new_tz.clone();
            fixes.push(CoherenceFix {
                field: "timezone",
                old_value: old,
                new_value: new_tz,
                reason: format!("Timezone not valid for IP country '{}'", geo.country_code),
            });
        }
    }

    fn fix_locale(profile: &mut StealthProfile, geo: &GeoContext, fixes: &mut Vec<CoherenceFix>) {
        let country_langs = languages_for_country(&geo.country_code);
        if country_langs.is_empty() {
            return;
        }

        let locale_base = profile.locale.split('-').next().unwrap_or(&profile.locale);
        let locale_ok = country_langs.iter().any(|cl| {
            let cl_base = cl.split('-').next().unwrap_or(cl);
            cl_base == locale_base
        }) || locale_base == "en"; // English is always acceptable.

        if !locale_ok {
            let old = profile.locale.clone();
            // Use the first country language that has a region subtag.
            let new_locale = country_langs
                .iter()
                .find(|l| l.contains('-'))
                .or(country_langs.first())
                .unwrap_or(&"en-US");
            profile.locale = new_locale.to_string();
            fixes.push(CoherenceFix {
                field: "locale",
                old_value: old,
                new_value: new_locale.to_string(),
                reason: format!("Locale not plausible for IP country '{}'", geo.country_code),
            });
        }
    }

    fn fix_languages(
        profile: &mut StealthProfile,
        geo: &GeoContext,
        fixes: &mut Vec<CoherenceFix>,
    ) {
        if profile.languages.is_empty() {
            return;
        }

        let country_langs = languages_for_country(&geo.country_code);
        if country_langs.is_empty() {
            return;
        }

        let primary = &profile.languages[0];
        let base = primary.split('-').next().unwrap_or(primary);

        let ok = country_langs.iter().any(|cl| {
            let cl_base = cl.split('-').next().unwrap_or(cl);
            cl_base == base
        }) || base == "en";

        if !ok {
            let old = profile.languages.join(", ");
            // Build a natural Accept-Language list for the country.
            let mut new_langs: Vec<String> = country_langs
                .iter()
                .take(3)
                .map(|s| s.to_string())
                .collect();
            // Ensure "en" is present (common in many browsers).
            if !new_langs.iter().any(|l| l.starts_with("en")) {
                new_langs.push("en".to_string());
            }
            let new_str = new_langs.join(", ");
            profile.languages = new_langs;
            fixes.push(CoherenceFix {
                field: "languages",
                old_value: old,
                new_value: new_str,
                reason: format!(
                    "Accept-Language not plausible for IP country '{}'",
                    geo.country_code
                ),
            });
        }
    }

    fn fix_touch(profile: &mut StealthProfile, fixes: &mut Vec<CoherenceFix>) {
        let is_mobile = ua_is_mobile(&profile.user_agent);

        if !is_mobile && profile.max_touch_points > 0 {
            let old = profile.max_touch_points.to_string();
            profile.max_touch_points = 0;
            fixes.push(CoherenceFix {
                field: "max_touch_points",
                old_value: old,
                new_value: "0".to_string(),
                reason: "Desktop UA should not report touch support".to_string(),
            });
        }

        if is_mobile && profile.max_touch_points == 0 {
            let old = "0".to_string();
            profile.max_touch_points = 5;
            fixes.push(CoherenceFix {
                field: "max_touch_points",
                old_value: old,
                new_value: "5".to_string(),
                reason: "Mobile UA must report touch support".to_string(),
            });
        }
    }

    fn fix_screen(profile: &mut StealthProfile, fixes: &mut Vec<CoherenceFix>) {
        let is_mobile = ua_is_mobile(&profile.user_agent);
        let (w, _h) = profile.viewport;

        if !is_mobile && w < 800 {
            let old = format!("{}x{}", profile.viewport.0, profile.viewport.1);
            profile.viewport = (1920, 1080);
            fixes.push(CoherenceFix {
                field: "viewport",
                old_value: old,
                new_value: "1920x1080".to_string(),
                reason: "Desktop UA had mobile-sized viewport".to_string(),
            });
        }

        if is_mobile && w > 500 {
            let is_tablet = profile.user_agent.contains("iPad") || (w >= 768 && w <= 1024);
            if !is_tablet {
                let old = format!("{}x{}", profile.viewport.0, profile.viewport.1);
                profile.viewport = (393, 852);
                fixes.push(CoherenceFix {
                    field: "viewport",
                    old_value: old,
                    new_value: "393x852".to_string(),
                    reason: "Mobile UA had desktop-sized viewport".to_string(),
                });
            }
        }
    }

    fn fix_gpu(profile: &mut StealthProfile, fixes: &mut Vec<CoherenceFix>) {
        let ua = &profile.user_agent;
        let renderer_upper = profile.webgl_renderer.to_uppercase();
        let is_mobile = ua_is_mobile(ua);

        // macOS with NVIDIA/AMD discrete GPU → replace with Apple GPU.
        if (ua.contains("Macintosh") || ua.contains("Mac OS"))
            && (renderer_upper.contains("NVIDIA")
                || renderer_upper.contains("GEFORCE")
                || renderer_upper.contains("RTX")
                || renderer_upper.contains("GTX")
                || renderer_upper.contains("AMD RADEON")
                || renderer_upper.contains("ATI RADEON"))
        {
            let old_vendor = profile.webgl_vendor.clone();
            let old_renderer = profile.webgl_renderer.clone();
            profile.webgl_vendor = "Google Inc. (Apple)".to_string();
            profile.webgl_renderer = "ANGLE (Apple, Apple M2, OpenGL 4.1)".to_string();
            fixes.push(CoherenceFix {
                field: "webgl_vendor",
                old_value: old_vendor,
                new_value: profile.webgl_vendor.clone(),
                reason: "macOS UA requires Apple GPU (no NVIDIA/AMD since Apple Silicon)"
                    .to_string(),
            });
            fixes.push(CoherenceFix {
                field: "webgl_renderer",
                old_value: old_renderer,
                new_value: profile.webgl_renderer.clone(),
                reason: "macOS UA requires Apple GPU renderer".to_string(),
            });
        }

        // Mobile UA with desktop discrete GPU → replace with mobile GPU.
        if is_mobile
            && (renderer_upper.contains("GEFORCE")
                || renderer_upper.contains("RTX")
                || renderer_upper.contains("GTX")
                || renderer_upper.contains("RADEON RX"))
        {
            let old_vendor = profile.webgl_vendor.clone();
            let old_renderer = profile.webgl_renderer.clone();
            if ua.contains("iPhone") || ua.contains("iPad") {
                profile.webgl_vendor = "Apple Inc.".to_string();
                profile.webgl_renderer = "Apple GPU".to_string();
            } else {
                profile.webgl_vendor = "Qualcomm".to_string();
                profile.webgl_renderer = "Adreno (TM) 740".to_string();
            }
            fixes.push(CoherenceFix {
                field: "webgl_vendor",
                old_value: old_vendor,
                new_value: profile.webgl_vendor.clone(),
                reason: "Mobile UA requires mobile GPU vendor".to_string(),
            });
            fixes.push(CoherenceFix {
                field: "webgl_renderer",
                old_value: old_renderer,
                new_value: profile.webgl_renderer.clone(),
                reason: "Mobile UA requires mobile GPU renderer".to_string(),
            });
        }
    }

    // -----------------------------------------------------------------------
    // Generate a fully coherent profile from GeoContext
    // -----------------------------------------------------------------------

    /// Generate a complete `StealthProfile` that is guaranteed to be internally
    /// consistent with the given network context.
    ///
    /// The generated profile is a Chrome desktop profile by default, matching
    /// the IP's country, timezone, and language expectations.
    pub fn generate_coherent_profile(geo: &GeoContext) -> StealthProfile {
        // Select timezone: prefer the geo-reported timezone if it's valid for
        // the country; otherwise pick the first mapped timezone.
        let valid_tzs = timezones_for_country(&geo.country_code);
        let timezone = if !geo.timezone.is_empty() && valid_tzs.contains(&geo.timezone.as_str()) {
            geo.timezone.clone()
        } else if !valid_tzs.is_empty() {
            valid_tzs[0].to_string()
        } else {
            // Fallback: use the geo-reported timezone or UTC.
            if geo.timezone.is_empty() {
                "Etc/UTC".to_string()
            } else {
                geo.timezone.clone()
            }
        };

        // Select languages.
        let country_langs = languages_for_country(&geo.country_code);
        let languages: Vec<String> = if country_langs.is_empty() {
            vec!["en-US".to_string(), "en".to_string()]
        } else {
            let mut langs: Vec<String> = country_langs
                .iter()
                .take(3)
                .map(|s| s.to_string())
                .collect();
            if !langs.iter().any(|l| l.starts_with("en")) {
                langs.push("en".to_string());
            }
            langs
        };

        // Select locale (first language with region subtag, or "en-US").
        let locale = languages
            .iter()
            .find(|l| l.contains('-'))
            .cloned()
            .unwrap_or_else(|| "en-US".to_string());

        // For mobile IPs, generate a mobile profile.
        if geo.is_mobile {
            return StealthProfile {
                user_agent: "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 \
                             (KHTML, like Gecko) Chrome/136.0.0.0 Mobile Safari/537.36"
                    .to_string(),
                platform: "Linux armv81".to_string(),
                vendor: "Google Inc.".to_string(),
                languages,
                hardware_concurrency: 8,
                device_memory: 8.0,
                max_touch_points: 5,
                viewport: (412, 915),
                device_scale_factor: 2.625,
                webgl_vendor: "Qualcomm".to_string(),
                webgl_renderer: "Adreno (TM) 740".to_string(),
                timezone,
                locale,
                canvas_noise_seed: hash_seed(&geo.ip),
                is_firefox_profile: false,
            };
        }

        // Desktop Chrome on Windows (most common desktop fingerprint globally).
        StealthProfile {
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                         (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36"
                .to_string(),
            platform: "Win32".to_string(),
            vendor: "Google Inc.".to_string(),
            languages,
            hardware_concurrency: 8,
            device_memory: 8.0,
            max_touch_points: 0,
            viewport: (1920, 1080),
            device_scale_factor: 1.0,
            webgl_vendor: "Google Inc. (NVIDIA)".to_string(),
            webgl_renderer: "ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Direct3D11 vs_5_0 \
                             ps_5_0, D3D11)"
                .to_string(),
            timezone,
            locale,
            canvas_noise_seed: hash_seed(&geo.ip),
            is_firefox_profile: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Whether the UA indicates a mobile device.
fn ua_is_mobile(ua: &str) -> bool {
    ua.contains("Mobile") || ua.contains("Android") || ua.contains("iPhone") || ua.contains("iPad")
}

/// Simple hash of a string into a u64 seed (for canvas noise uniqueness per IP).
fn hash_seed(s: &str) -> u64 {
    // FNV-1a 64-bit
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn us_houston_geo() -> GeoContext {
        GeoContext::us_residential("Houston", "Texas", "America/Chicago")
    }

    fn de_berlin_geo() -> GeoContext {
        GeoContext {
            ip: "94.130.100.1".to_string(),
            country_code: "DE".to_string(),
            region: "Berlin".to_string(),
            city: "Berlin".to_string(),
            timezone: "Europe/Berlin".to_string(),
            latitude: 52.52,
            longitude: 13.405,
            asn: 24940,
            asn_org: "Hetzner Online GmbH".to_string(),
            is_datacenter: true,
            is_residential: false,
            is_mobile: false,
        }
    }

    fn jp_tokyo_geo() -> GeoContext {
        GeoContext {
            ip: "126.100.50.1".to_string(),
            country_code: "JP".to_string(),
            region: "Tokyo".to_string(),
            city: "Tokyo".to_string(),
            timezone: "Asia/Tokyo".to_string(),
            latitude: 35.6762,
            longitude: 139.6503,
            asn: 4713,
            asn_org: "NTT Communications".to_string(),
            is_datacenter: false,
            is_residential: true,
            is_mobile: false,
        }
    }

    // -- Timezone checks --

    #[test]
    fn valid_us_timezone_passes() {
        let profile = StealthProfile::chrome_windows();
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            !report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"timezone") && w.severity == Severity::Critical),
            "America/New_York should be valid for US: {:?}",
            report.warnings,
        );
    }

    #[test]
    fn german_timezone_from_us_ip_flagged() {
        let mut profile = StealthProfile::chrome_windows();
        profile.timezone = "Europe/Berlin".to_string();
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"timezone") && w.severity == Severity::Critical),
            "Europe/Berlin from US IP should be critical"
        );
    }

    #[test]
    fn us_timezone_from_german_ip_flagged() {
        let profile = StealthProfile::chrome_windows(); // America/New_York
        let geo = de_berlin_geo();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"timezone") && w.severity == Severity::Critical),
            "America/New_York from DE IP should be critical"
        );
    }

    // -- Locale / Language checks --

    #[test]
    fn english_from_us_ip_is_fine() {
        let profile = StealthProfile::chrome_windows();
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            !report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"accept_language")),
            "en-US from US IP should be fine"
        );
    }

    #[test]
    fn japanese_from_us_ip_flagged() {
        let mut profile = StealthProfile::chrome_windows();
        profile.languages = vec!["ja-JP".to_string(), "ja".to_string()];
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"accept_language")),
            "ja-JP from US IP should trigger a warning"
        );
    }

    #[test]
    fn english_from_japan_ip_is_fine() {
        // English is acceptable from any country (expats).
        let profile = StealthProfile::chrome_windows();
        let geo = jp_tokyo_geo();
        // Timezone will be flagged but language should be fine.
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            !report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"accept_language")
                    && w.vectors.contains(&"ip_geolocation")),
            "English from JP IP is acceptable"
        );
    }

    // -- TLS fingerprint checks --

    #[test]
    fn chrome_ua_with_firefox_tls_flagged() {
        let profile = StealthProfile::chrome_windows();
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, Some(TlsBrowser::Firefox));
        assert!(
            report.warnings.iter().any(|w|
                w.vectors.contains(&"tls_fingerprint") && w.severity == Severity::Critical
            ),
            "Chrome UA with Firefox TLS fingerprint should be critical"
        );
    }

    #[test]
    fn chrome_ua_with_chrome_tls_passes() {
        let profile = StealthProfile::chrome_windows();
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, Some(TlsBrowser::Chrome));
        assert!(
            !report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"tls_fingerprint")),
            "Chrome UA with Chrome TLS should pass"
        );
    }

    // -- GPU + platform checks --

    #[test]
    fn nvidia_on_macos_flagged() {
        let mut profile = StealthProfile::chrome_macos();
        profile.webgl_vendor = "Google Inc. (NVIDIA)".to_string();
        profile.webgl_renderer = "ANGLE (NVIDIA, NVIDIA GeForce RTX 3060, OpenGL 4.1)".to_string();
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"webgl_renderer") && w.severity == Severity::Critical),
            "NVIDIA GPU on macOS should be critical"
        );
    }

    // -- ASN checks --

    #[test]
    fn datacenter_ip_flagged() {
        let profile = StealthProfile::chrome_windows();
        let geo = de_berlin_geo(); // Hetzner, is_datacenter: true
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"ip_asn")),
            "Datacenter IP should trigger ASN warning"
        );
    }

    #[test]
    fn residential_ip_no_asn_warning() {
        let mut profile = StealthProfile::chrome_windows();
        profile.timezone = "America/Chicago".to_string();
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            !report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"ip_asn")),
            "Residential IP should not trigger ASN warning"
        );
    }

    // -- Touch + Screen checks --

    #[test]
    fn touch_on_desktop_flagged() {
        let mut profile = StealthProfile::chrome_windows();
        profile.max_touch_points = 5;
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.vectors.contains(&"max_touch_points")),
        );
    }

    #[test]
    fn no_touch_on_mobile_critical() {
        let mut profile = StealthProfile::mobile_android();
        profile.max_touch_points = 0;
        let geo = us_houston_geo();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report.warnings.iter().any(
                |w| w.vectors.contains(&"max_touch_points") && w.severity == Severity::Critical
            ),
        );
    }

    // -- Auto-fix tests --

    #[test]
    fn auto_fix_timezone_for_country() {
        let mut profile = StealthProfile::chrome_windows();
        profile.timezone = "Asia/Tokyo".to_string();
        let geo = us_houston_geo();
        let fixes = CoherenceValidator::auto_fix_profile(&mut profile, &geo);
        assert!(fixes.iter().any(|f| f.field == "timezone"));
        assert!(timezones_for_country("US").contains(&profile.timezone.as_str()));
    }

    #[test]
    fn auto_fix_languages_for_country() {
        let mut profile = StealthProfile::chrome_windows();
        profile.languages = vec!["pt-BR".to_string(), "pt".to_string()];
        let geo = jp_tokyo_geo();
        let fixes = CoherenceValidator::auto_fix_profile(&mut profile, &geo);
        assert!(fixes.iter().any(|f| f.field == "languages"));
        let base = profile.languages[0].split('-').next().unwrap_or("");
        let jp_langs = languages_for_country("JP");
        let ok = jp_langs
            .iter()
            .any(|l| l.split('-').next().unwrap_or("") == base)
            || base == "en";
        assert!(
            ok,
            "Languages should match JP after fix: {:?}",
            profile.languages
        );
    }

    #[test]
    fn auto_fix_touch_on_desktop() {
        let mut profile = StealthProfile::chrome_windows();
        profile.max_touch_points = 5;
        let geo = us_houston_geo();
        let fixes = CoherenceValidator::auto_fix_profile(&mut profile, &geo);
        assert!(fixes.iter().any(|f| f.field == "max_touch_points"));
        assert_eq!(profile.max_touch_points, 0);
    }

    // -- Generate coherent profile tests --

    #[test]
    fn generated_profile_is_coherent_us() {
        let geo = us_houston_geo();
        let profile = CoherenceValidator::generate_coherent_profile(&geo);
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report.is_safe(),
            "Generated US profile should have no critical issues: {:?}",
            report.warnings,
        );
    }

    #[test]
    fn generated_profile_is_coherent_jp() {
        let geo = jp_tokyo_geo();
        let profile = CoherenceValidator::generate_coherent_profile(&geo);
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report.is_safe(),
            "Generated JP profile should have no critical issues: {:?}",
            report.warnings,
        );
    }

    #[test]
    fn generated_profile_is_coherent_de() {
        let geo = de_berlin_geo();
        let profile = CoherenceValidator::generate_coherent_profile(&geo);
        // ASN warning is expected (datacenter), but no critical issues from profile itself.
        let report = CoherenceValidator::validate(&profile, &geo, None);
        let non_asn_critical: Vec<_> = report
            .warnings
            .iter()
            .filter(|w| w.severity == Severity::Critical && !w.vectors.contains(&"ip_asn"))
            .collect();
        assert!(
            non_asn_critical.is_empty(),
            "Generated DE profile should have no non-ASN critical issues: {:?}",
            non_asn_critical,
        );
    }

    #[test]
    fn generated_mobile_profile_for_mobile_ip() {
        let geo = GeoContext {
            ip: "100.200.50.1".to_string(),
            country_code: "US".to_string(),
            region: "Texas".to_string(),
            city: "Houston".to_string(),
            timezone: "America/Chicago".to_string(),
            latitude: 29.76,
            longitude: -95.37,
            asn: 21928,
            asn_org: "T-Mobile USA".to_string(),
            is_datacenter: false,
            is_residential: false,
            is_mobile: true,
        };
        let profile = CoherenceValidator::generate_coherent_profile(&geo);
        assert!(
            profile.user_agent.contains("Mobile"),
            "Mobile IP should generate mobile profile"
        );
        assert!(
            profile.max_touch_points > 0,
            "Mobile profile must have touch"
        );
    }

    // -- CoherenceReport tests --

    #[test]
    fn score_is_1_for_clean_profile() {
        let geo = us_houston_geo();
        let mut profile = CoherenceValidator::generate_coherent_profile(&geo);
        profile.timezone = "America/Chicago".to_string();
        let report = CoherenceValidator::validate(&profile, &geo, None);
        assert!(
            report.score >= 0.9,
            "Clean profile should score high, got {}",
            report.score
        );
    }

    #[test]
    fn score_drops_for_violations() {
        let mut profile = StealthProfile::chrome_windows();
        profile.timezone = "Asia/Tokyo".to_string();
        profile.languages = vec!["pt-BR".to_string()];
        profile.max_touch_points = 5;
        let geo = de_berlin_geo();
        let report = CoherenceValidator::validate(&profile, &geo, Some(TlsBrowser::Firefox));
        assert!(
            report.score < 0.5,
            "Many violations should reduce score, got {}",
            report.score
        );
        assert!(report.critical_count > 0);
    }

    // -- Mapping coverage tests --

    #[test]
    fn all_major_countries_have_timezones() {
        let major = [
            "US", "CA", "MX", "BR", "AR", "GB", "DE", "FR", "ES", "IT", "NL", "SE", "NO", "DK",
            "FI", "PL", "RU", "JP", "KR", "CN", "IN", "AU", "NZ", "ZA", "NG", "EG", "TR", "IL",
            "AE", "SA", "TH", "VN", "ID", "PH", "MY", "SG", "TW", "HK", "PK", "BD", "CH", "AT",
            "BE", "PT", "IE", "CZ", "HU", "RO", "BG", "HR",
        ];
        for code in &major {
            let tzs = timezones_for_country(code);
            assert!(
                !tzs.is_empty(),
                "Country '{}' should have timezone mapping",
                code
            );
        }
    }

    #[test]
    fn all_major_countries_have_languages() {
        let major = [
            "US", "CA", "MX", "BR", "GB", "DE", "FR", "ES", "IT", "JP", "KR", "CN", "IN", "AU",
            "RU", "TR", "NL", "SE", "PL",
        ];
        for code in &major {
            let langs = languages_for_country(code);
            assert!(
                !langs.is_empty(),
                "Country '{}' should have language mapping",
                code
            );
        }
    }

    /// Tracking baseline: the Panopticlick/BrowserScan-style coherence score is
    /// always a stable 0..1 value — 1.0 for a coherent profile, strictly lower
    /// (but still in-bounds) for an incoherent one.
    #[test]
    fn coherence_score_is_a_stable_unit_baseline() {
        let geo = us_houston_geo();

        // Coherent generated profile pins to exactly 1.0.
        let profile = CoherenceValidator::generate_coherent_profile(&geo);
        let clean = CoherenceValidator::validate(&profile, &geo, Some(TlsBrowser::Chrome));
        assert_eq!(clean.score, 1.0, "clean profile must score exactly 1.0");
        assert!((0.0..=1.0).contains(&clean.score));

        // Deterministic: same inputs, same score.
        let again = CoherenceValidator::validate(&profile, &geo, Some(TlsBrowser::Chrome));
        assert_eq!(clean.score, again.score, "score must be stable");

        // Incoherent profile stays within [0,1] but drops below the baseline.
        let mut broken = StealthProfile::chrome_windows();
        broken.timezone = "Asia/Tokyo".to_string();
        broken.languages = vec!["pt-BR".to_string()];
        broken.max_touch_points = 5;
        let bad = CoherenceValidator::validate(&broken, &geo, Some(TlsBrowser::Firefox));
        assert!((0.0..=1.0).contains(&bad.score));
        assert!(bad.score < clean.score, "violations must lower the score");
        assert!(bad.score >= 0.0);
    }
}
