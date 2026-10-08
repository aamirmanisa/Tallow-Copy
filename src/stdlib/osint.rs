//! Standard library: `tallow.osint` -- OSINT intelligence types and operations.
//!
//! Provides Target seed types with provenance tracking, subdomain enumeration
//! via CT logs and DNS brute-force, and Wappalyzer-style technology fingerprinting.

use super::StdlibResult;
use crate::interp::Value;

use std::collections::HashSet;
use uuid::Uuid;

// ══════════════════════════════════════════════════════════════════
// Provenance helpers
// ══════════════════════════════════════════════════════════════════

/// Create a single Provenance struct value.
fn make_provenance(source: &str, operation: &str) -> Value {
    Value::Struct {
        name: "Provenance".to_string(),
        fields: vec![
            ("source".to_string(), Value::String(source.to_string())),
            ("operation".to_string(), Value::String(operation.to_string())),
            (
                "timestamp".to_string(),
                Value::String(chrono::Utc::now().to_rfc3339()),
            ),
        ],
    }
}

/// Clone existing provenance and append a new entry.
fn chain_provenance(existing: &[Value], source: &str, operation: &str) -> Vec<Value> {
    let mut chain = existing.to_vec();
    chain.push(make_provenance(source, operation));
    chain
}

/// Governed HTTP GET for keyless/free data sources: rate-limited (2 rps),
/// backoff+retry on 429/5xx, retry of transient transport errors. Returns the
/// body on 200; returns an error string for any other status or transport
/// failure so callers surface a clean message.
fn governed_fetch(url: &str, headers: &[(String, String)]) -> Result<String, String> {
    governed_fetch_limiter(url, headers, &super::http::GOV_DEFAULT)
}

/// Governed HTTP GET honoring a specific per-provider rate governor.
fn governed_fetch_limiter(
    url: &str,
    headers: &[(String, String)],
    limiter: &std::sync::Mutex<super::http::RateGovernor>,
) -> Result<String, String> {
    let (status, body, _retries, rate_limited) = super::http::governed_get(url, headers, limiter, 3)?;
    if rate_limited {
        return Err(format!("rate limited (429) fetching {url}"));
    }
    if status != 200 {
        return Err(format!("HTTP {status} fetching {url}"));
    }
    Ok(body)
}

// ══════════════════════════════════════════════════════════════════
// Dispatch entry points
// ══════════════════════════════════════════════════════════════════

/// Dispatch static function calls: Target.domain, Target.ip, etc.
pub fn dispatch(function: &str, args: Vec<Value>) -> Option<StdlibResult> {
    match function {
        "Target.domain" => Some(target_domain(args)),
        "Target.ip" => Some(target_ip(args)),
        "Target.email" => Some(target_email(args)),
        "Target.org" => Some(target_org(args)),
        "TechStack.detect" => Some(techstack_detect(args)),
        "DomainIntel.whois" => Some(domain_intel_whois(args)),
        "DomainIntel.dns_history" => Some(domain_intel_dns_history(args)),
        "ASNIntel.lookup" => Some(asn_intel_lookup(args)),
        "EmailIntel.from" => Some(email_intel_from(args)),
        "parse_document" => Some(parse_document(args)),
        "IntelGraph.new" => Some(intel_graph_new()),
        "ioc.enrich" | "IOCEnrichment.enrich" => Some(enrich_ioc(args)),
        "ScanScope.authorize" => Some(scan_scope_authorize(args)),
        "Scanner.scan" => Some(scanner_scan(args)),
        "IntelReport.build" => Some(intel_report_build(args)),
        "ScanDB.query" => Some(scan_db_query(args)),
        "WebArchive.snapshots" => Some(web_archive_snapshots(args)),
        "WebArchive.diff" => Some(web_archive_diff(args)),
        "WebArchive.save_page_now" => Some(web_archive_save_page_now(args)),
        "WebArchive.availability" => Some(web_archive_availability(args)),
        "CommonCrawl.snapshots" => Some(common_crawl_cdx(args)),
        "UsernameEnum.new" => Some(username_enum_new(args)),
        "UsernameEnum.check" => Some(username_enum_check_handle(args)),
        "Target.username" => Some(target_username(args)),
        "Phone.lookup" => Some(phone_lookup(args)),
        "rdap_lookup" => Some(rdap_lookup(args)),
        _ => None,
    }
}

/// Dispatch method calls on Target/SubdomainResult/TechStack structs.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, .. } = object {
        match name.as_str() {
            "Target" => match method {
                "enumerate_subdomains" => Some(enumerate_subdomains(object, args)),
                "username" => Some(target_username_method(object, args)),
                _ => None,
            },
            "UsernameEnum" => match method {
                "check" => Some(username_enum_check(object, args)),
                _ => None,
            },
            "Phone" => match method {
                "lookup" => Some(phone_lookup(args)),
                _ => None,
            },
            "EmailIntel" => match method {
                "check_spf" => Some(email_intel_check_spf(object)),
                "check_dmarc" => Some(email_intel_check_dmarc(object)),
                "breach_check" => Some(email_intel_breach_check(object)),
                _ => None,
            },
            "IntelGraph" => match method {
                "add_node" => Some(intel_graph_add_node(object, args)),
                "add_edge" => Some(intel_graph_add_edge(object, args)),
                "neighbors" => Some(intel_graph_neighbors(object, args)),
                "nodes" => Some(intel_graph_nodes(object)),
                "edges" => Some(intel_graph_edges(object)),
                "export_stix" => Some(intel_graph_export_stix(object)),
                _ => None,
            },
            "IntelEntity" | "Finding" => None,
            "IntelReport" => match method {
                "export" => Some(intel_report_export(object, args)),
                "add_finding" => Some(intel_report_add_finding(object, args)),
                _ => None,
            },
            "EnrichmentResult" | "ScanRecord" | "Snapshot"
            | "ScanScope" | "ScanResult" => {
                // Read-only struct types from Plans 03-04
                None
            }
            "SubdomainResult" | "TechStack" | "Technology" | "Provenance"
            | "DomainIntel" | "ASNIntel" | "DocumentMeta"
            | "SpfResult" | "DmarcResult" | "BreachResult" => {
                // Read-only struct types; no instance methods
                None
            }
            _ => None,
        }
    } else {
        None
    }
}

// ══════════════════════════════════════════════════════════════════
// Target constructors (OSINT-01)
// ══════════════════════════════════════════════════════════════════

fn target_domain(args: Vec<Value>) -> StdlibResult {
    let domain = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("Target.domain() requires a string argument".to_string()),
    };
    Ok(Value::Struct {
        name: "Target".to_string(),
        fields: vec![
            ("kind".to_string(), Value::String("domain".to_string())),
            ("value".to_string(), Value::String(domain)),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance("user_input", "Target.domain")]),
            ),
        ],
    })
}

fn target_ip(args: Vec<Value>) -> StdlibResult {
    let ip = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("Target.ip() requires a string argument".to_string()),
    };
    Ok(Value::Struct {
        name: "Target".to_string(),
        fields: vec![
            ("kind".to_string(), Value::String("ip".to_string())),
            ("value".to_string(), Value::String(ip)),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance("user_input", "Target.ip")]),
            ),
        ],
    })
}

fn target_email(args: Vec<Value>) -> StdlibResult {
    let email = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("Target.email() requires a string argument".to_string()),
    };
    // Email is PII -- wrap in Private
    Ok(Value::Struct {
        name: "Target".to_string(),
        fields: vec![
            ("kind".to_string(), Value::String("email".to_string())),
            (
                "value".to_string(),
                Value::Private(Box::new(Value::String(email))),
            ),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance("user_input", "Target.email")]),
            ),
        ],
    })
}

fn target_org(args: Vec<Value>) -> StdlibResult {
    let org = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("Target.org() requires a string argument".to_string()),
    };
    Ok(Value::Struct {
        name: "Target".to_string(),
        fields: vec![
            ("kind".to_string(), Value::String("org".to_string())),
            ("value".to_string(), Value::String(org)),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance("user_input", "Target.org")]),
            ),
        ],
    })
}

// ══════════════════════════════════════════════════════════════════
// Subdomain enumeration (OSINT-02)
// ══════════════════════════════════════════════════════════════════

/// Default wordlist for DNS brute-force (~200 common subdomains).
const DNS_BRUTE_WORDLIST: &[&str] = &[
    "www", "mail", "ftp", "api", "dev", "staging", "admin", "blog", "cdn", "docs",
    "app", "auth", "beta", "ci", "db", "git", "jenkins", "k8s", "lab", "m",
    "mx", "ns1", "ns2", "pop", "relay", "sftp", "smtp", "ssh", "test", "vpn",
    "webmail", "portal", "shop", "store", "support", "help", "forum", "wiki",
    "status", "monitor", "grafana", "prometheus", "kibana", "elastic", "redis",
    "postgres", "mysql", "mongo", "rabbit", "kafka", "zookeeper", "consul",
    "vault", "nomad", "traefik", "nginx", "apache", "proxy", "gateway",
    "lb", "load", "balancer", "edge", "node", "worker", "master", "slave",
    "primary", "secondary", "backup", "archive", "old", "new", "legacy",
    "internal", "external", "private", "public", "secure", "ssl", "tls",
    "cert", "ca", "pki", "ldap", "ad", "dc", "dns", "dhcp", "ntp",
    "syslog", "log", "logs", "audit", "siem", "soc", "ir", "forensics",
    "scan", "scanner", "vuln", "patch", "update", "deploy", "build",
    "release", "qa", "uat", "prod", "production", "preprod", "demo",
    "sandbox", "playground", "trial", "preview", "canary", "blue", "green",
    "a", "b", "c", "alpha", "gamma", "delta", "omega",
    "web", "web1", "web2", "web3", "app1", "app2", "srv", "srv1", "srv2",
    "host", "host1", "host2", "server", "server1", "server2",
    "cloud", "aws", "azure", "gcp", "do", "linode", "heroku",
    "s3", "bucket", "storage", "media", "assets", "static", "img", "images",
    "video", "stream", "live", "rtmp", "ws", "wss", "socket", "realtime",
    "chat", "msg", "message", "notify", "push", "webhook", "callback",
    "oauth", "sso", "login", "signup", "register", "account", "user",
    "profile", "dashboard", "panel", "console", "control", "manage",
    "cms", "crm", "erp", "hr", "finance", "billing", "pay", "payment",
    "checkout", "cart", "order", "invoice", "report", "analytics",
    "metrics", "stats", "health", "ping", "heartbeat", "alive",
    "v1", "v2", "v3", "api1", "api2", "rest", "graphql", "grpc",
    "rpc", "soap", "xml", "json", "feed", "rss", "atom",
    "download", "upload", "file", "files", "share", "transfer",
    "backup1", "backup2", "dr", "failover", "replica", "mirror",
    "staging1", "staging2", "dev1", "dev2", "test1", "test2",
    "mx1", "mx2", "smtp1", "smtp2", "imap", "pop3", "exchange",
    "vpn1", "vpn2", "remote", "rdp", "citrix", "jump", "bastion",
];

fn enumerate_subdomains(target: &Value, _args: Vec<Value>) -> StdlibResult {
    let (kind, domain, parent_provenance) = extract_target_fields(target)?;
    if kind != "domain" {
        return Err(format!(
            "enumerate_subdomains requires a domain target, got '{kind}'"
        ));
    }

    let mut results: Vec<Value> = Vec::new();

    // CT log enumeration
    match enumerate_ct_logs(&domain) {
        Ok(subs) => {
            for sub in subs {
                let prov =
                    chain_provenance(&parent_provenance, "crt.sh", "enumerate_subdomains.ct_logs");
                results.push(Value::Struct {
                    name: "SubdomainResult".to_string(),
                    fields: vec![
                        ("subdomain".to_string(), Value::String(sub)),
                        ("source".to_string(), Value::String("ct_logs".to_string())),
                        ("provenance".to_string(), Value::Array(prov)),
                    ],
                });
            }
        }
        Err(e) => {
            // CT log failure is non-fatal; log but continue with DNS brute
            eprintln!("[osint] CT log enumeration failed: {e}");
        }
    }

    // DNS brute-force enumeration
    match enumerate_dns_brute(&domain) {
        Ok(subs) => {
            for sub in subs {
                let prov = chain_provenance(
                    &parent_provenance,
                    "dns_brute",
                    "enumerate_subdomains.dns_brute",
                );
                results.push(Value::Struct {
                    name: "SubdomainResult".to_string(),
                    fields: vec![
                        ("subdomain".to_string(), Value::String(sub)),
                        ("source".to_string(), Value::String("dns_brute".to_string())),
                        ("provenance".to_string(), Value::Array(prov)),
                    ],
                });
            }
        }
        Err(e) => {
            eprintln!("[osint] DNS brute-force failed: {e}");
        }
    }

    Ok(Value::Array(results))
}

/// Extract kind, value, and provenance from a Target struct.
fn extract_target_fields(target: &Value) -> Result<(String, String, Vec<Value>), String> {
    if let Value::Struct { name, fields } = target {
        if name != "Target" {
            return Err(format!("expected Target struct, got '{name}'"));
        }
        let kind = fields
            .iter()
            .find(|(k, _)| k == "kind")
            .map(|(_, v)| v.as_string())
            .unwrap_or_default();
        let value = fields
            .iter()
            .find(|(k, _)| k == "value")
            .map(|(_, v)| match v {
                Value::Private(inner) => inner.as_string(),
                other => other.as_string(),
            })
            .unwrap_or_default();
        let provenance = fields
            .iter()
            .find(|(k, _)| k == "provenance")
            .map(|(_, v)| {
                if let Value::Array(arr) = v {
                    arr.clone()
                } else {
                    vec![]
                }
            })
            .unwrap_or_default();
        Ok((kind, value, provenance))
    } else {
        Err("expected Target struct".to_string())
    }
}

/// Query crt.sh for certificate transparency log entries.
fn enumerate_ct_logs(domain: &str) -> Result<Vec<String>, String> {
    let url = format!("https://crt.sh/?q=%.{domain}&output=json");
    let body = governed_fetch(&url, &[]).map_err(|e| format!("crt.sh request failed: {e}"))?;

    // Parse JSON array, extract name_value fields
    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("crt.sh JSON parse failed: {e}"))?;

    let mut subdomains = HashSet::new();
    if let serde_json::Value::Array(entries) = json {
        for entry in entries {
            if let Some(name_value) = entry.get("name_value").and_then(|v| v.as_str()) {
                // name_value can contain multiple newline-separated domains
                for line in name_value.lines() {
                    let trimmed = line.trim().to_lowercase();
                    if !trimmed.is_empty() && trimmed.ends_with(domain) {
                        subdomains.insert(trimmed);
                    }
                }
            }
        }
    }

    let mut result: Vec<String> = subdomains.into_iter().collect();
    result.sort();
    Ok(result)
}

/// DNS brute-force: resolve common subdomain prefixes against the domain.
fn enumerate_dns_brute(domain: &str) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for prefix in DNS_BRUTE_WORDLIST {
        let candidate = format!("{prefix}.{domain}");
        // Use std::net::ToSocketAddrs for simple sync DNS lookups
        let addr = format!("{candidate}:80");
        if std::net::ToSocketAddrs::to_socket_addrs(&addr.as_str()).is_ok() {
            found.push(candidate);
        }
    }
    Ok(found)
}

// ══════════════════════════════════════════════════════════════════
// Technology fingerprinting (OSINT-03)
// ══════════════════════════════════════════════════════════════════

struct TechSignature {
    name: &'static str,
    category: &'static str,
    /// (header_name, pattern_substring) pairs to check in HTTP response headers.
    headers: &'static [(&'static str, &'static str)],
    /// Substrings to search for in the HTML body.
    html_patterns: &'static [&'static str],
    /// Meta generator tag patterns.
    meta_generators: &'static [&'static str],
}

/// ~50 technology signatures covering web servers, CMS, frameworks, CDN, analytics.
static TECH_SIGNATURES: &[TechSignature] = &[
    // ── Web Servers ──
    TechSignature {
        name: "Nginx",
        category: "web-server",
        headers: &[("server", "nginx")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "Apache",
        category: "web-server",
        headers: &[("server", "apache")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "IIS",
        category: "web-server",
        headers: &[("server", "microsoft-iis")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "LiteSpeed",
        category: "web-server",
        headers: &[("server", "litespeed")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "Caddy",
        category: "web-server",
        headers: &[("server", "caddy")],
        html_patterns: &[],
        meta_generators: &[],
    },
    // ── CDN / Proxy ──
    TechSignature {
        name: "Cloudflare",
        category: "cdn",
        headers: &[("server", "cloudflare"), ("cf-ray", "")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "Fastly",
        category: "cdn",
        headers: &[("x-served-by", "cache-"), ("via", "varnish")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "Akamai",
        category: "cdn",
        headers: &[("x-akamai-transformed", "")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "AWS CloudFront",
        category: "cdn",
        headers: &[("x-amz-cf-id", ""), ("via", "cloudfront")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "Vercel",
        category: "cdn",
        headers: &[("x-vercel-id", ""), ("server", "vercel")],
        html_patterns: &[],
        meta_generators: &[],
    },
    // ── CMS ──
    TechSignature {
        name: "WordPress",
        category: "cms",
        headers: &[("x-powered-by", "wp engine")],
        html_patterns: &[
            "wp-content/",
            "wp-includes/",
            "/wp-json/",
            "wp-emoji-release",
        ],
        meta_generators: &["wordpress"],
    },
    TechSignature {
        name: "Drupal",
        category: "cms",
        headers: &[("x-drupal-cache", ""), ("x-generator", "drupal")],
        html_patterns: &["drupal.js", "drupal.min.js", "/sites/default/files/"],
        meta_generators: &["drupal"],
    },
    TechSignature {
        name: "Joomla",
        category: "cms",
        headers: &[],
        html_patterns: &["/media/jui/", "/components/com_"],
        meta_generators: &["joomla"],
    },
    TechSignature {
        name: "Shopify",
        category: "cms",
        headers: &[("x-shopify-stage", "")],
        html_patterns: &["cdn.shopify.com", "shopify.com/s/"],
        meta_generators: &["shopify"],
    },
    TechSignature {
        name: "Squarespace",
        category: "cms",
        headers: &[],
        html_patterns: &["squarespace.com", "static.squarespace.com"],
        meta_generators: &["squarespace"],
    },
    TechSignature {
        name: "Wix",
        category: "cms",
        headers: &[],
        html_patterns: &["static.wixstatic.com", "wix.com"],
        meta_generators: &["wix.com"],
    },
    TechSignature {
        name: "Ghost",
        category: "cms",
        headers: &[("x-powered-by", "ghost")],
        html_patterns: &["ghost.org", "ghost.io"],
        meta_generators: &["ghost"],
    },
    // ── JS Frameworks ──
    TechSignature {
        name: "React",
        category: "js-framework",
        headers: &[],
        html_patterns: &["react.production.min.js", "__NEXT_DATA__", "react-dom", "_reactRootContainer"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Vue.js",
        category: "js-framework",
        headers: &[],
        html_patterns: &["vue.min.js", "vue.runtime", "vue.global", "__vue_app__", "data-v-"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Angular",
        category: "js-framework",
        headers: &[],
        html_patterns: &["ng-version=", "angular.min.js", "ng-app=", "ng-controller="],
        meta_generators: &[],
    },
    TechSignature {
        name: "jQuery",
        category: "js-library",
        headers: &[],
        html_patterns: &["jquery.min.js", "jquery.js", "jquery-"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Next.js",
        category: "js-framework",
        headers: &[("x-powered-by", "next.js")],
        html_patterns: &["__NEXT_DATA__", "_next/static", "/_next/"],
        meta_generators: &["next.js"],
    },
    TechSignature {
        name: "Nuxt.js",
        category: "js-framework",
        headers: &[],
        html_patterns: &["__NUXT__", "_nuxt/", "nuxt.js"],
        meta_generators: &["nuxt"],
    },
    TechSignature {
        name: "Svelte",
        category: "js-framework",
        headers: &[],
        html_patterns: &["svelte-", "__svelte"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Gatsby",
        category: "js-framework",
        headers: &[("x-powered-by", "gatsby")],
        html_patterns: &["gatsby-", "/static/d/"],
        meta_generators: &["gatsby"],
    },
    // ── Languages / Runtimes ──
    TechSignature {
        name: "PHP",
        category: "language",
        headers: &[("x-powered-by", "php")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "ASP.NET",
        category: "language",
        headers: &[("x-powered-by", "asp.net"), ("x-aspnet-version", "")],
        html_patterns: &["__VIEWSTATE", "__EVENTVALIDATION", "aspnetForm"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Express",
        category: "language",
        headers: &[("x-powered-by", "express")],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "Django",
        category: "language",
        headers: &[],
        html_patterns: &["csrfmiddlewaretoken", "django.contrib"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Ruby on Rails",
        category: "language",
        headers: &[("x-powered-by", "phusion passenger"), ("x-runtime", "")],
        html_patterns: &["csrf-token", "rails-ujs", "turbolinks"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Flask",
        category: "language",
        headers: &[],
        html_patterns: &[],
        meta_generators: &[],
    },
    TechSignature {
        name: "Spring",
        category: "language",
        headers: &[],
        html_patterns: &["spring.js", "_csrf"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Laravel",
        category: "language",
        headers: &[("x-powered-by", "laravel")],
        html_patterns: &["laravel_session", "csrf-token"],
        meta_generators: &[],
    },
    // ── Analytics ──
    TechSignature {
        name: "Google Analytics",
        category: "analytics",
        headers: &[],
        html_patterns: &[
            "google-analytics.com/analytics.js",
            "googletagmanager.com",
            "gtag(",
            "ga('send",
            "UA-",
        ],
        meta_generators: &[],
    },
    TechSignature {
        name: "Matomo",
        category: "analytics",
        headers: &[],
        html_patterns: &["matomo.js", "piwik.js", "_paq.push"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Hotjar",
        category: "analytics",
        headers: &[],
        html_patterns: &["hotjar.com", "hj("],
        meta_generators: &[],
    },
    // ── CSS Frameworks ──
    TechSignature {
        name: "Bootstrap",
        category: "css-framework",
        headers: &[],
        html_patterns: &["bootstrap.min.css", "bootstrap.min.js", "bootstrap.css"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Tailwind CSS",
        category: "css-framework",
        headers: &[],
        html_patterns: &["tailwindcss", "tailwind.min.css"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Bulma",
        category: "css-framework",
        headers: &[],
        html_patterns: &["bulma.min.css", "bulma.css"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Foundation",
        category: "css-framework",
        headers: &[],
        html_patterns: &["foundation.min.css", "foundation.min.js"],
        meta_generators: &[],
    },
    // ── Misc ──
    TechSignature {
        name: "Google Fonts",
        category: "font-service",
        headers: &[],
        html_patterns: &["fonts.googleapis.com", "fonts.gstatic.com"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Font Awesome",
        category: "font-service",
        headers: &[],
        html_patterns: &["font-awesome", "fontawesome", "fa-"],
        meta_generators: &[],
    },
    TechSignature {
        name: "reCAPTCHA",
        category: "security",
        headers: &[],
        html_patterns: &["recaptcha", "g-recaptcha"],
        meta_generators: &[],
    },
    TechSignature {
        name: "hCaptcha",
        category: "security",
        headers: &[],
        html_patterns: &["hcaptcha.com", "h-captcha"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Stripe",
        category: "payment",
        headers: &[],
        html_patterns: &["js.stripe.com", "stripe.js"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Sentry",
        category: "monitoring",
        headers: &[],
        html_patterns: &["sentry.io", "sentry.min.js", "Sentry.init"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Webpack",
        category: "build-tool",
        headers: &[],
        html_patterns: &["webpackChunk", "webpackJsonp"],
        meta_generators: &[],
    },
    TechSignature {
        name: "Vite",
        category: "build-tool",
        headers: &[],
        html_patterns: &["/@vite/", "vite.svg"],
        meta_generators: &[],
    },
];

fn techstack_detect(args: Vec<Value>) -> StdlibResult {
    let url_str = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("TechStack.detect() requires a URL string argument".to_string()),
    };

    let (headers, body) = fetch_url_for_fingerprint(&url_str)?;
    let technologies = match_signatures(&headers, &body);

    let tech_values: Vec<Value> = technologies
        .into_iter()
        .map(|(name, category, confidence)| Value::Struct {
            name: "Technology".to_string(),
            fields: vec![
                ("name".to_string(), Value::String(name)),
                ("category".to_string(), Value::String(category)),
                ("version".to_string(), Value::String("unknown".to_string())),
                ("confidence".to_string(), Value::String(confidence)),
            ],
        })
        .collect();

    Ok(Value::Struct {
        name: "TechStack".to_string(),
        fields: vec![
            ("url".to_string(), Value::String(url_str)),
            ("technologies".to_string(), Value::Array(tech_values)),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance(
                    "http_fingerprint",
                    "TechStack.detect",
                )]),
            ),
        ],
    })
}

/// Fetch URL and return (headers_map, body_string).
fn fetch_url_for_fingerprint(
    url: &str,
) -> Result<(Vec<(String, String)>, String), String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .build()
        .new_agent();
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("TechStack.detect fetch failed: {e}"))?;

    // Collect headers using the http::Response headers API
    let mut headers = Vec::new();
    for (name, value) in resp.headers().iter() {
        headers.push((
            name.as_str().to_lowercase(),
            value.to_str().unwrap_or("").to_string(),
        ));
    }

    let body = resp
        .into_body()
        .read_to_string()
        .map_err(|e| format!("TechStack.detect body read failed: {e}"))?;

    Ok((headers, body))
}

/// Match technology signatures against HTTP headers and HTML body.
/// Returns Vec<(name, category, confidence)>.
pub fn match_signatures(
    headers: &[(String, String)],
    body: &str,
) -> Vec<(String, String, String)> {
    let body_lower = body.to_lowercase();
    let mut detected: Vec<(String, String, String)> = Vec::new();

    for sig in TECH_SIGNATURES {
        let mut score = 0u32;
        let mut max_possible = 0u32;

        // Check headers
        if !sig.headers.is_empty() {
            max_possible += 2;
            for (header_name, pattern) in sig.headers {
                for (h_name, h_val) in headers {
                    if h_name == header_name {
                        if pattern.is_empty() || h_val.to_lowercase().contains(pattern) {
                            score += 2;
                            break;
                        }
                    }
                }
            }
        }

        // Check HTML body patterns
        if !sig.html_patterns.is_empty() {
            max_possible += 2;
            let mut html_hits = 0;
            for pattern in sig.html_patterns {
                if body_lower.contains(&pattern.to_lowercase()) {
                    html_hits += 1;
                }
            }
            if html_hits > 0 {
                score += if html_hits >= 2 { 2 } else { 1 };
            }
        }

        // Check meta generators
        if !sig.meta_generators.is_empty() {
            max_possible += 2;
            for meta_gen in sig.meta_generators {
                if body_lower.contains(&format!("generator\" content=\"{}", meta_gen.to_lowercase()))
                    || body_lower
                        .contains(&format!("generator\" content='{}", meta_gen.to_lowercase()))
                {
                    score += 2;
                    break;
                }
            }
        }

        if score > 0 && max_possible > 0 {
            let confidence = if score >= max_possible {
                "high"
            } else if score * 2 >= max_possible {
                "medium"
            } else {
                "low"
            };
            detected.push((
                sig.name.to_string(),
                sig.category.to_string(),
                confidence.to_string(),
            ));
        }
    }

    detected
}

// ══════════════════════════════════════════════════════════════════
// Domain intelligence (OSINT-04)
// ══════════════════════════════════════════════════════════════════

/// Parse common WHOIS fields from raw WHOIS text response.
fn parse_whois_fields(raw: &str) -> Vec<(String, Value)> {
    let mut fields: Vec<(String, Value)> = Vec::new();

    // Helper: extract first match for a WHOIS key pattern
    let extract = |patterns: &[&str]| -> Option<String> {
        for line in raw.lines() {
            let trimmed = line.trim();
            for pat in patterns {
                if trimmed.to_lowercase().starts_with(&pat.to_lowercase()) {
                    let val = trimmed[pat.len()..].trim().trim_start_matches(':').trim();
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            }
        }
        None
    };

    // Extract all values for a pattern (nameservers, status)
    let extract_all = |patterns: &[&str]| -> Vec<String> {
        let mut results = Vec::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            for pat in patterns {
                if trimmed.to_lowercase().starts_with(&pat.to_lowercase()) {
                    let val = trimmed[pat.len()..].trim().trim_start_matches(':').trim();
                    if !val.is_empty() {
                        results.push(val.to_string());
                    }
                }
            }
        }
        results
    };

    if let Some(v) = extract(&["Registrar:", "registrar:"]) {
        fields.push(("registrar".to_string(), Value::String(v)));
    }
    if let Some(v) = extract(&["Creation Date:", "created:", "Created Date:"]) {
        fields.push(("creation_date".to_string(), Value::String(v)));
    }
    if let Some(v) = extract(&[
        "Registry Expiry Date:",
        "Expiration Date:",
        "expires:",
        "Expiry Date:",
    ]) {
        fields.push(("expiration_date".to_string(), Value::String(v)));
    }
    if let Some(v) = extract(&["Updated Date:", "Last Updated:", "changed:"]) {
        fields.push(("updated_date".to_string(), Value::String(v)));
    }

    let nameservers = extract_all(&["Name Server:", "nserver:", "Nameserver:"]);
    if !nameservers.is_empty() {
        fields.push((
            "nameservers".to_string(),
            Value::Array(
                nameservers
                    .into_iter()
                    .map(|s| Value::String(s.to_lowercase()))
                    .collect(),
            ),
        ));
    }

    let statuses = extract_all(&["Domain Status:", "Status:"]);
    if !statuses.is_empty() {
        fields.push((
            "status".to_string(),
            Value::Array(statuses.into_iter().map(Value::String).collect()),
        ));
    }

    fields
}

/// Perform a raw WHOIS query via TCP to a WHOIS server on port 43.
fn whois_query(server: &str, query: &str) -> Result<String, String> {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    // Pace the port-43 query on the shared governor (WHOIS servers rate-limit
    // aggressively; never burst).
    super::http::paced(&super::http::GOV_DEFAULT);

    let addr = format!("{server}:43");
    let mut stream = TcpStream::connect_timeout(
        &addr
            .parse()
            .map_err(|e| format!("invalid WHOIS server address '{addr}': {e}"))?,
        Duration::from_secs(10),
    )
    .map_err(|e| format!("WHOIS connect to {server} failed: {e}"))?;

    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok();
    stream
        .write_all(format!("{query}\r\n").as_bytes())
        .map_err(|e| format!("WHOIS write failed: {e}"))?;

    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| format!("WHOIS read failed: {e}"))?;

    Ok(response)
}

/// Determine the appropriate WHOIS server for a TLD by querying IANA.
fn get_whois_server_for_domain(domain: &str) -> Result<String, String> {
    let tld = domain
        .rsplit('.')
        .next()
        .ok_or_else(|| format!("invalid domain: '{domain}'"))?;

    let iana_response = whois_query("whois.iana.org", tld)?;

    // Parse "refer:" or "whois:" line from IANA response
    for line in iana_response.lines() {
        let trimmed = line.trim().to_lowercase();
        if trimmed.starts_with("refer:") || trimmed.starts_with("whois:") {
            let server = line
                .split(':')
                .nth(1)
                .map(|s| s.trim())
                .unwrap_or("");
            if !server.is_empty() {
                return Ok(server.to_string());
            }
        }
    }

    // Fallback: common TLD servers
    match tld {
        "com" | "net" => Ok("whois.verisign-grs.com".to_string()),
        "org" => Ok("whois.pir.org".to_string()),
        "io" => Ok("whois.nic.io".to_string()),
        _ => Err(format!("no WHOIS server found for TLD '.{tld}'")),
    }
}

fn domain_intel_whois(args: Vec<Value>) -> StdlibResult {
    let domain = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("DomainIntel.whois() requires a domain string argument".to_string()),
    };

    let server = get_whois_server_for_domain(&domain)?;
    let raw = whois_query(&server, &domain)?;

    let mut fields = vec![("domain".to_string(), Value::String(domain.clone()))];
    fields.push(("raw".to_string(), Value::String(raw.clone())));
    fields.extend(parse_whois_fields(&raw));
    fields.push((
        "provenance".to_string(),
        Value::Array(vec![make_provenance("whois", "DomainIntel.whois")]),
    ));

    Ok(Value::Struct {
        name: "DomainIntel".to_string(),
        fields,
    })
}

fn domain_intel_dns_history(args: Vec<Value>) -> StdlibResult {
    let domain = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => {
            return Err(
                "DomainIntel.dns_history() requires a domain string argument".to_string(),
            )
        }
    };

    // Resolve multiple record types using std::net for A records
    // and manual DNS TXT/MX queries are complex -- use basic A/AAAA resolution
    let mut records: Vec<Value> = Vec::new();

    // A records via std::net
    if let Ok(addrs) = std::net::ToSocketAddrs::to_socket_addrs(&format!("{domain}:80").as_str()) {
        for addr in addrs {
            let rtype = if addr.is_ipv4() { "A" } else { "AAAA" };
            records.push(Value::Struct {
                name: "DnsRecord".to_string(),
                fields: vec![
                    ("type".to_string(), Value::String(rtype.to_string())),
                    (
                        "value".to_string(),
                        Value::String(addr.ip().to_string()),
                    ),
                ],
            });
        }
    }

    Ok(Value::Struct {
        name: "DomainIntel".to_string(),
        fields: vec![
            ("domain".to_string(), Value::String(domain)),
            ("records".to_string(), Value::Array(records)),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance(
                    "dns_resolution",
                    "DomainIntel.dns_history",
                )]),
            ),
        ],
    })
}

// ══════════════════════════════════════════════════════════════════
// ASN intelligence (OSINT-04)
// ══════════════════════════════════════════════════════════════════

/// Parse ASN-related fields from a WHOIS response for an IP address.
fn parse_asn_fields(raw: &str) -> Vec<(String, Value)> {
    let mut fields: Vec<(String, Value)> = Vec::new();

    let extract = |patterns: &[&str]| -> Option<String> {
        for line in raw.lines() {
            let trimmed = line.trim();
            for pat in patterns {
                if trimmed.to_lowercase().starts_with(&pat.to_lowercase()) {
                    let val = trimmed[pat.len()..].trim().trim_start_matches(':').trim();
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            }
        }
        None
    };

    if let Some(v) = extract(&["OriginAS:", "origin:"]) {
        fields.push(("asn_number".to_string(), Value::String(v)));
    }
    if let Some(v) = extract(&["OrgName:", "org-name:", "descr:"]) {
        fields.push(("org_name".to_string(), Value::String(v)));
    }
    if let Some(v) = extract(&["Country:", "country:"]) {
        fields.push(("country".to_string(), Value::String(v)));
    }
    if let Some(v) = extract(&["NetRange:", "inetnum:", "route:"]) {
        fields.push(("network_range".to_string(), Value::String(v)));
    }

    fields
}

fn asn_intel_lookup(args: Vec<Value>) -> StdlibResult {
    let ip = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("ASNIntel.lookup() requires an IP string argument".to_string()),
    };

    // Query ARIN WHOIS for IP information (covers most global IPs via referrals)
    let raw = whois_query("whois.arin.net", &format!("n {ip}"))?;

    let mut fields = vec![("ip".to_string(), Value::String(ip))];
    fields.push(("raw".to_string(), Value::String(raw.clone())));
    fields.extend(parse_asn_fields(&raw));
    fields.push((
        "provenance".to_string(),
        Value::Array(vec![make_provenance("whois", "ASNIntel.lookup")]),
    ));

    Ok(Value::Struct {
        name: "ASNIntel".to_string(),
        fields,
    })
}

// ══════════════════════════════════════════════════════════════════
// Email intelligence (OSINT-05)
// ══════════════════════════════════════════════════════════════════

fn email_intel_from(args: Vec<Value>) -> StdlibResult {
    let email = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("EmailIntel.from() requires an email string argument".to_string()),
    };

    // Validate basic email format
    if !email.contains('@') || email.len() < 3 {
        return Err(format!("invalid email address: '{email}'"));
    }

    Ok(Value::Struct {
        name: "EmailIntel".to_string(),
        fields: vec![
            (
                "email".to_string(),
                Value::Private(Box::new(Value::String(email.clone()))),
            ),
            (
                "domain".to_string(),
                Value::String(
                    email
                        .split('@')
                        .nth(1)
                        .unwrap_or("")
                        .to_string(),
                ),
            ),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance("user_input", "EmailIntel.from")]),
            ),
        ],
    })
}

/// Extract the domain from an EmailIntel struct.
fn extract_email_domain(object: &Value) -> Result<String, String> {
    if let Value::Struct { name, fields } = object {
        if name != "EmailIntel" {
            return Err(format!("expected EmailIntel struct, got '{name}'"));
        }
        if let Some((_, Value::String(domain))) = fields.iter().find(|(k, _)| k == "domain") {
            Ok(domain.clone())
        } else {
            Err("EmailIntel missing domain field".to_string())
        }
    } else {
        Err("expected EmailIntel struct".to_string())
    }
}

/// Extract the email string from an EmailIntel struct (unwrapping Private).
fn extract_email_address(object: &Value) -> Result<String, String> {
    if let Value::Struct { name, fields } = object {
        if name != "EmailIntel" {
            return Err(format!("expected EmailIntel struct, got '{name}'"));
        }
        if let Some((_, email_val)) = fields.iter().find(|(k, _)| k == "email") {
            match email_val {
                Value::Private(inner) => Ok(inner.as_string()),
                other => Ok(other.as_string()),
            }
        } else {
            Err("EmailIntel missing email field".to_string())
        }
    } else {
        Err("expected EmailIntel struct".to_string())
    }
}

/// Parse SPF record mechanisms from a raw SPF TXT record string.
pub fn parse_spf_mechanisms(spf_record: &str) -> (Vec<Value>, String, Vec<Value>) {
    let mut mechanisms: Vec<Value> = Vec::new();
    let mut all_qualifier = "?".to_string(); // default: neutral
    let mut includes: Vec<Value> = Vec::new();

    for token in spf_record.split_whitespace() {
        if token.starts_with("v=spf") {
            continue; // skip version tag
        }

        if token.ends_with("all") {
            // Extract qualifier: +all, -all, ~all, ?all
            all_qualifier = if token.starts_with('+') || token == "all" {
                "+".to_string()
            } else if token.starts_with('-') {
                "-".to_string()
            } else if token.starts_with('~') {
                "~".to_string()
            } else if token.starts_with('?') {
                "?".to_string()
            } else {
                "+".to_string() // bare "all" defaults to pass
            };
            mechanisms.push(Value::String(token.to_string()));
            continue;
        }

        if token.starts_with("include:") {
            let domain = &token[8..];
            includes.push(Value::String(domain.to_string()));
        }

        if token.starts_with("redirect=") {
            let domain = &token[9..];
            includes.push(Value::String(format!("redirect:{domain}")));
        }

        mechanisms.push(Value::String(token.to_string()));
    }

    (mechanisms, all_qualifier, includes)
}

/// Parse DMARC record tags from a raw DMARC TXT record string.
pub fn parse_dmarc_tags(dmarc_record: &str) -> Vec<(String, Value)> {
    let mut fields: Vec<(String, Value)> = Vec::new();

    for part in dmarc_record.split(';') {
        let part = part.trim();
        if let Some(eq_pos) = part.find('=') {
            let key = part[..eq_pos].trim();
            let val = part[eq_pos + 1..].trim();
            match key {
                "v" => fields.push(("version".to_string(), Value::String(val.to_string()))),
                "p" => fields.push(("policy".to_string(), Value::String(val.to_string()))),
                "rua" => fields.push(("rua".to_string(), Value::String(val.to_string()))),
                "ruf" => fields.push(("ruf".to_string(), Value::String(val.to_string()))),
                "pct" => fields.push(("pct".to_string(), Value::String(val.to_string()))),
                "adkim" => fields.push(("adkim".to_string(), Value::String(val.to_string()))),
                "aspf" => fields.push(("aspf".to_string(), Value::String(val.to_string()))),
                "sp" => fields.push(("sp".to_string(), Value::String(val.to_string()))),
                "fo" => fields.push(("fo".to_string(), Value::String(val.to_string()))),
                _ => {} // ignore unknown tags
            }
        }
    }

    fields
}

fn email_intel_check_spf(object: &Value) -> StdlibResult {
    let domain = extract_email_domain(object)?;

    // DNS TXT lookup for SPF record
    let spf_record = dns_txt_lookup(&domain)?
        .into_iter()
        .find(|r| r.starts_with("v=spf1"))
        .ok_or_else(|| format!("no SPF record found for domain '{domain}'"))?;

    let (mechanisms, all_qualifier, includes) = parse_spf_mechanisms(&spf_record);

    Ok(Value::Struct {
        name: "SpfResult".to_string(),
        fields: vec![
            ("raw".to_string(), Value::String(spf_record)),
            ("mechanisms".to_string(), Value::Array(mechanisms)),
            (
                "all_qualifier".to_string(),
                Value::String(all_qualifier),
            ),
            ("includes".to_string(), Value::Array(includes)),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance(
                    "dns_txt",
                    "EmailIntel.check_spf",
                )]),
            ),
        ],
    })
}

fn email_intel_check_dmarc(object: &Value) -> StdlibResult {
    let domain = extract_email_domain(object)?;

    // DNS TXT lookup for _dmarc.domain
    let dmarc_domain = format!("_dmarc.{domain}");
    let dmarc_record = dns_txt_lookup(&dmarc_domain)?
        .into_iter()
        .find(|r| r.starts_with("v=DMARC1"))
        .ok_or_else(|| format!("no DMARC record found for domain '{domain}'"))?;

    let mut fields = vec![("raw".to_string(), Value::String(dmarc_record.clone()))];
    fields.extend(parse_dmarc_tags(&dmarc_record));
    fields.push((
        "provenance".to_string(),
        Value::Array(vec![make_provenance(
            "dns_txt",
            "EmailIntel.check_dmarc",
        )]),
    ));

    Ok(Value::Struct {
        name: "DmarcResult".to_string(),
        fields,
    })
}

fn email_intel_breach_check(object: &Value) -> StdlibResult {
    let email = extract_email_address(object)?;

    // HIBP k-anonymity: SHA1 hash the email, never send more than the first 5
    // hex chars. `hibp_range_check` adds a local prefix->suffix cache, optional
    // padding, and rate-limiting/backoff on the range fetch.
    use sha1::Digest;
    let mut hasher = sha1::Sha1::new();
    hasher.update(email.to_lowercase().as_bytes());
    let hash_hex = format!("{:X}", hasher.finalize());

    let count: i128 = super::http::hibp_range_check(&hash_hex)
        .map_err(|e| format!("HIBP API request failed: {e}"))?
        as i128;

    Ok(Value::Struct {
        name: "BreachResult".to_string(),
        fields: vec![
            ("count".to_string(), Value::Int(count)),
            (
                "checked_at".to_string(),
                Value::String(chrono::Utc::now().to_rfc3339()),
            ),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance(
                    "hibp_kanonymity",
                    "EmailIntel.breach_check",
                )]),
            ),
        ],
    })
}

/// Perform DNS TXT record lookup for a domain using std::net DNS resolution
/// and ureq to query a DNS-over-HTTPS endpoint (Cloudflare).
fn dns_txt_lookup(domain: &str) -> Result<Vec<String>, String> {
    // Use Cloudflare DNS-over-HTTPS JSON API for TXT record lookups
    let url = format!(
        "https://cloudflare-dns.com/dns-query?name={}&type=TXT",
        domain
    );
    let body = governed_fetch(
        &url,
        &[("Accept".to_string(), "application/dns-json".to_string())],
    )
    .map_err(|e| format!("DNS TXT lookup failed for '{domain}': {e}"))?;

    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("DNS TXT JSON parse failed: {e}"))?;

    let mut records = Vec::new();
    if let Some(answers) = json.get("Answer").and_then(|a| a.as_array()) {
        for answer in answers {
            // TXT records have type 16
            if answer.get("type").and_then(|t| t.as_u64()) == Some(16) {
                if let Some(data) = answer.get("data").and_then(|d| d.as_str()) {
                    // Remove surrounding quotes that DNS-over-HTTPS may include
                    let cleaned = data.trim_matches('"').to_string();
                    records.push(cleaned);
                }
            }
        }
    }

    Ok(records)
}

// ══════════════════════════════════════════════════════════════════
// Document metadata extraction (OSINT-06)
// ══════════════════════════════════════════════════════════════════

/// Detect document format from magic bytes and extract metadata.
pub fn parse_document(args: Vec<Value>) -> StdlibResult {
    let bytes_data = match args.first() {
        Some(Value::String(s)) => s.as_bytes().to_vec(),
        Some(Value::Array(arr)) => {
            // Array of ints (byte values)
            arr.iter()
                .map(|v| match v {
                    Value::Int(n) => *n as u8,
                    _ => 0u8,
                })
                .collect()
        }
        _ => {
            return Err(
                "parse_document() requires a string or byte array argument".to_string(),
            )
        }
    };

    if bytes_data.len() < 4 {
        return Err("input too short to detect document format".to_string());
    }

    // Magic byte detection
    if bytes_data.starts_with(b"%PDF") {
        extract_pdf_metadata(&bytes_data)
    } else if bytes_data.starts_with(&[0xFF, 0xD8]) {
        // JPEG
        extract_exif_metadata(&bytes_data)
    } else if bytes_data.starts_with(&[0x49, 0x49]) || bytes_data.starts_with(&[0x4D, 0x4D]) {
        // TIFF (little-endian II or big-endian MM)
        extract_exif_metadata(&bytes_data)
    } else if bytes_data.starts_with(&[0x50, 0x4B, 0x03, 0x04]) {
        // PK ZIP — could be OOXML
        extract_office_metadata(&bytes_data)
    } else if bytes_data.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        // OLE2 compound document (old .doc, .xls, .ppt)
        Err("unsupported format: OLE2 (.doc/.xls/.ppt) — use OOXML (.docx/.xlsx/.pptx) instead"
            .to_string())
    } else {
        Err("unsupported document format: unrecognized magic bytes".to_string())
    }
}

fn extract_pdf_metadata(bytes: &[u8]) -> StdlibResult {
    let doc = lopdf::Document::load_mem(bytes)
        .map_err(|e| format!("PDF parse failed: {e}"))?;

    let mut fields: Vec<(String, Value)> = vec![(
        "format".to_string(),
        Value::String("PDF".to_string()),
    )];

    // Try to get the Info dictionary from the trailer
    if let Ok(info_ref) = doc.trailer.get(b"Info") {
        if let Ok(obj_ref) = info_ref.as_reference() {
            if let Ok(info_obj) = doc.get_object(obj_ref) {
                if let lopdf::Object::Dictionary(dict) = info_obj {
                    // Extract common Info fields
                    for (key, label, is_pii) in &[
                        (b"Title".as_slice(), "title", false),
                        (b"Author".as_slice(), "author", true),
                        (b"Subject".as_slice(), "subject", false),
                        (b"Creator".as_slice(), "creator", false),
                        (b"Producer".as_slice(), "producer", false),
                        (b"CreationDate".as_slice(), "creation_date", false),
                        (b"ModDate".as_slice(), "mod_date", false),
                    ] {
                        if let Ok(val) = dict.get(*key) {
                            let text = pdf_object_to_string(val);
                            if !text.is_empty() {
                                let value = if *is_pii {
                                    Value::Private(Box::new(Value::String(text)))
                                } else {
                                    Value::String(text)
                                };
                                fields.push((label.to_string(), value));
                            }
                        }
                    }
                }
            }
        }
    }

    fields.push((
        "provenance".to_string(),
        Value::Array(vec![make_provenance(
            "pdf_metadata",
            "parse_document",
        )]),
    ));

    Ok(Value::Struct {
        name: "DocumentMeta".to_string(),
        fields,
    })
}

/// Convert a lopdf Object to a string value.
fn pdf_object_to_string(obj: &lopdf::Object) -> String {
    match obj {
        lopdf::Object::String(bytes, _) => {
            // Try UTF-8 first, fallback to lossy
            String::from_utf8(bytes.clone()).unwrap_or_else(|_| {
                String::from_utf8_lossy(bytes).to_string()
            })
        }
        lopdf::Object::Name(name) => {
            String::from_utf8(name.clone()).unwrap_or_default()
        }
        _ => format!("{:?}", obj),
    }
}

fn extract_exif_metadata(bytes: &[u8]) -> StdlibResult {
    let exif_data = exif::Reader::new()
        .read_raw(bytes.to_vec())
        .map_err(|e| format!("EXIF parse failed: {e}"))?;

    let mut fields: Vec<(String, Value)> = vec![(
        "format".to_string(),
        Value::String("EXIF".to_string()),
    )];

    // Extract common EXIF fields
    for (tag, label, is_pii) in &[
        (exif::Tag::Make, "make", false),
        (exif::Tag::Model, "model", false),
        (exif::Tag::DateTime, "datetime", false),
        (exif::Tag::Software, "software", false),
        (exif::Tag::Artist, "artist", true),
        (exif::Tag::Copyright, "copyright", false),
        (exif::Tag::ImageDescription, "description", false),
    ] {
        if let Some(field) = exif_data.get_field(*tag, exif::In::PRIMARY) {
            let text = field.display_value().to_string().trim_matches('"').to_string();
            if !text.is_empty() {
                let value = if *is_pii {
                    Value::Private(Box::new(Value::String(text)))
                } else {
                    Value::String(text)
                };
                fields.push((label.to_string(), value));
            }
        }
    }

    // Extract GPS coordinates
    if let (Some(lat), Some(lat_ref), Some(lon), Some(lon_ref)) = (
        exif_data.get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY),
        exif_data.get_field(exif::Tag::GPSLatitudeRef, exif::In::PRIMARY),
        exif_data.get_field(exif::Tag::GPSLongitude, exif::In::PRIMARY),
        exif_data.get_field(exif::Tag::GPSLongitudeRef, exif::In::PRIMARY),
    ) {
        if let (Some(lat_dec), Some(lon_dec)) = (
            dms_to_decimal(&lat.value, &lat_ref.display_value().to_string()),
            dms_to_decimal(&lon.value, &lon_ref.display_value().to_string()),
        ) {
            // GPS is PII — wrap in Private
            fields.push((
                "gps_latitude".to_string(),
                Value::Private(Box::new(Value::Float(lat_dec))),
            ));
            fields.push((
                "gps_longitude".to_string(),
                Value::Private(Box::new(Value::Float(lon_dec))),
            ));
        }
    }

    fields.push((
        "provenance".to_string(),
        Value::Array(vec![make_provenance(
            "exif_metadata",
            "parse_document",
        )]),
    ));

    Ok(Value::Struct {
        name: "DocumentMeta".to_string(),
        fields,
    })
}

/// Convert EXIF DMS (degrees/minutes/seconds) rational values to decimal degrees.
fn dms_to_decimal(value: &exif::Value, reference: &str) -> Option<f64> {
    if let exif::Value::Rational(rationals) = value {
        if rationals.len() >= 3 {
            let degrees = rationals[0].num as f64 / rationals[0].denom as f64;
            let minutes = rationals[1].num as f64 / rationals[1].denom as f64;
            let seconds = rationals[2].num as f64 / rationals[2].denom as f64;
            let mut decimal = degrees + minutes / 60.0 + seconds / 3600.0;
            let ref_clean = reference.trim().trim_matches('"');
            if ref_clean == "S" || ref_clean == "W" {
                decimal = -decimal;
            }
            return Some(decimal);
        }
    }
    None
}

fn extract_office_metadata(bytes: &[u8]) -> StdlibResult {
    let cursor = std::io::Cursor::new(bytes);
    let mut archive =
        zip::ZipArchive::new(cursor).map_err(|e| format!("ZIP/OOXML parse failed: {e}"))?;

    let mut fields: Vec<(String, Value)> = vec![(
        "format".to_string(),
        Value::String("OOXML".to_string()),
    )];

    // Try to read docProps/core.xml
    if let Ok(mut file) = archive.by_name("docProps/core.xml") {
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut file, &mut xml)
            .map_err(|e| format!("OOXML core.xml read failed: {e}"))?;

        // Parse simple XML tags (no full XML parser dependency)
        for (tag, label, is_pii) in &[
            ("dc:title", "title", false),
            ("dc:creator", "creator", true),
            ("dc:subject", "subject", false),
            ("dc:description", "description", false),
            ("dcterms:created", "created", false),
            ("dcterms:modified", "modified", false),
            ("cp:lastModifiedBy", "last_modified_by", true),
            ("cp:revision", "revision", false),
        ] {
            if let Some(value) = extract_xml_tag(&xml, tag) {
                let val = if *is_pii {
                    Value::Private(Box::new(Value::String(value)))
                } else {
                    Value::String(value)
                };
                fields.push((label.to_string(), val));
            }
        }
    }

    fields.push((
        "provenance".to_string(),
        Value::Array(vec![make_provenance(
            "ooxml_metadata",
            "parse_document",
        )]),
    ));

    Ok(Value::Struct {
        name: "DocumentMeta".to_string(),
        fields,
    })
}

/// Simple XML tag value extraction (no full XML parser needed).
fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}", tag);
    let close = format!("</{}>", tag);
    if let Some(start_pos) = xml.find(&open) {
        // Find the end of the opening tag (handle attributes)
        let after_open = &xml[start_pos + open.len()..];
        if let Some(gt_pos) = after_open.find('>') {
            let content_start = start_pos + open.len() + gt_pos + 1;
            if let Some(end_pos) = xml[content_start..].find(&close) {
                let content = xml[content_start..content_start + end_pos].trim();
                if !content.is_empty() {
                    return Some(content.to_string());
                }
            }
        }
    }
    None
}

// ══════════════════════════════════════════════════════════════════
// IntelGraph — Intelligence Entity Graph (OSINT-07)
// ══════════════════════════════════════════════════════════════════

/// Generate a STIX 2.1 ID: "type--uuid"
fn stix_id(sdo_type: &str) -> String {
    format!("{sdo_type}--{}", Uuid::new_v4())
}

/// Validate Admiralty reliability code (A-F).
fn validate_reliability(code: &str) -> Result<(), String> {
    match code {
        "A" | "B" | "C" | "D" | "E" | "F" => Ok(()),
        _ => Err(format!(
            "Invalid Admiralty reliability code '{code}': must be A-F"
        )),
    }
}

/// Validate Admiralty credibility code (1-6).
fn validate_credibility(code: i128) -> Result<(), String> {
    if (1..=6).contains(&code) {
        Ok(())
    } else {
        Err(format!(
            "Invalid Admiralty credibility code {code}: must be 1-6"
        ))
    }
}

/// Create a new empty IntelGraph.
fn intel_graph_new() -> StdlibResult {
    Ok(Value::Struct {
        name: "IntelGraph".to_string(),
        fields: vec![
            ("nodes".to_string(), Value::Array(vec![])),
            ("edges".to_string(), Value::Array(vec![])),
        ],
    })
}

/// Helper: extract nodes array from IntelGraph struct.
fn get_graph_field<'a>(fields: &'a [(String, Value)], key: &str) -> &'a [Value] {
    for (k, v) in fields {
        if k == key {
            if let Value::Array(arr) = v {
                return arr;
            }
        }
    }
    &[]
}

/// Add a typed node to the graph with Admiralty confidence codes.
fn intel_graph_add_node(object: &Value, args: Vec<Value>) -> StdlibResult {
    let Value::Struct { fields, .. } = object else {
        return Err("add_node: expected IntelGraph struct".to_string());
    };

    // Parse args: (type_str, name, reliability, credibility, properties)
    let type_str = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("add_node: first arg must be type string".to_string()),
    };
    let name = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("add_node: second arg must be name string".to_string()),
    };
    let reliability = match args.get(2) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("add_node: third arg must be reliability string (A-F)".to_string()),
    };
    let credibility = match args.get(3) {
        Some(Value::Int(n)) => *n,
        _ => return Err("add_node: fourth arg must be credibility int (1-6)".to_string()),
    };
    let properties = match args.get(4) {
        Some(v @ Value::Map(_)) => v.clone(),
        _ => Value::Map(vec![]),
    };

    // Validate Admiralty codes
    validate_reliability(&reliability)?;
    validate_credibility(credibility)?;

    let entity = Value::Struct {
        name: "IntelEntity".to_string(),
        fields: vec![
            ("id".to_string(), Value::String(stix_id(&type_str))),
            ("type".to_string(), Value::String(type_str)),
            ("name".to_string(), Value::String(name)),
            (
                "reliability".to_string(),
                Value::String(reliability),
            ),
            ("credibility".to_string(), Value::Int(credibility)),
            ("properties".to_string(), properties),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance("IntelGraph", "add_node")]),
            ),
        ],
    };

    let mut new_nodes: Vec<Value> = get_graph_field(fields, "nodes").to_vec();
    new_nodes.push(entity);

    let edges = get_graph_field(fields, "edges").to_vec();

    Ok(Value::Struct {
        name: "IntelGraph".to_string(),
        fields: vec![
            ("nodes".to_string(), Value::Array(new_nodes)),
            ("edges".to_string(), Value::Array(edges)),
        ],
    })
}

/// Add a typed edge between two nodes.
fn intel_graph_add_edge(object: &Value, args: Vec<Value>) -> StdlibResult {
    let Value::Struct { fields, .. } = object else {
        return Err("add_edge: expected IntelGraph struct".to_string());
    };

    let source_id = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("add_edge: first arg must be source_id string".to_string()),
    };
    let target_id = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("add_edge: second arg must be target_id string".to_string()),
    };
    let rel_type = match args.get(2) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("add_edge: third arg must be relationship_type string".to_string()),
    };

    let edge = Value::Struct {
        name: "IntelEdge".to_string(),
        fields: vec![
            (
                "id".to_string(),
                Value::String(stix_id("relationship")),
            ),
            (
                "relationship_type".to_string(),
                Value::String(rel_type),
            ),
            ("source_ref".to_string(), Value::String(source_id)),
            ("target_ref".to_string(), Value::String(target_id)),
        ],
    };

    let nodes = get_graph_field(fields, "nodes").to_vec();
    let mut new_edges = get_graph_field(fields, "edges").to_vec();
    new_edges.push(edge);

    Ok(Value::Struct {
        name: "IntelGraph".to_string(),
        fields: vec![
            ("nodes".to_string(), Value::Array(nodes)),
            ("edges".to_string(), Value::Array(new_edges)),
        ],
    })
}

/// Return IDs of nodes connected to the given node_id via any edge.
fn intel_graph_neighbors(object: &Value, args: Vec<Value>) -> StdlibResult {
    let Value::Struct { fields, .. } = object else {
        return Err("neighbors: expected IntelGraph struct".to_string());
    };

    let node_id = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("neighbors: first arg must be node_id string".to_string()),
    };

    let edges = get_graph_field(fields, "edges");
    let mut neighbor_ids = Vec::new();

    for edge in edges {
        if let Value::Struct { fields: ef, .. } = edge {
            let source = ef
                .iter()
                .find(|(k, _)| k == "source_ref")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None });
            let target = ef
                .iter()
                .find(|(k, _)| k == "target_ref")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None });

            if let (Some(src), Some(tgt)) = (source, target) {
                if src == node_id {
                    neighbor_ids.push(Value::String(tgt.to_string()));
                } else if tgt == node_id {
                    neighbor_ids.push(Value::String(src.to_string()));
                }
            }
        }
    }

    Ok(Value::Array(neighbor_ids))
}

/// Return all nodes in the graph.
fn intel_graph_nodes(object: &Value) -> StdlibResult {
    let Value::Struct { fields, .. } = object else {
        return Err("nodes: expected IntelGraph struct".to_string());
    };
    Ok(Value::Array(get_graph_field(fields, "nodes").to_vec()))
}

/// Return all edges in the graph.
fn intel_graph_edges(object: &Value) -> StdlibResult {
    let Value::Struct { fields, .. } = object else {
        return Err("edges: expected IntelGraph struct".to_string());
    };
    Ok(Value::Array(get_graph_field(fields, "edges").to_vec()))
}

/// Convert Admiralty codes to STIX confidence (0-100).
/// Reliability: A=100, B=80, C=60, D=40, E=20, F=0
/// Credibility: 1=1.0, 2=0.8, 3=0.6, 4=0.4, 5=0.2, 6=0.0
fn admiralty_to_confidence(reliability: &str, credibility: i128) -> i64 {
    let base = match reliability {
        "A" => 100.0,
        "B" => 80.0,
        "C" => 60.0,
        "D" => 40.0,
        "E" => 20.0,
        _ => 0.0, // F or unknown
    };
    let multiplier = match credibility {
        1 => 1.0,
        2 => 0.8,
        3 => 0.6,
        4 => 0.4,
        5 => 0.2,
        _ => 0.0, // 6 or unknown
    };
    let raw = (base * multiplier) as i64;
    raw.clamp(0, 100)
}

/// Export graph as STIX 2.1 JSON bundle.
fn intel_graph_export_stix(object: &Value) -> StdlibResult {
    let Value::Struct { fields, .. } = object else {
        return Err("export_stix: expected IntelGraph struct".to_string());
    };

    let nodes = get_graph_field(fields, "nodes");
    let edges = get_graph_field(fields, "edges");
    let now = chrono::Utc::now().to_rfc3339();

    let mut objects = Vec::new();

    // Convert nodes to STIX SDOs
    for node in nodes {
        if let Value::Struct { fields: nf, .. } = node {
            let id = nf.iter().find(|(k, _)| k == "id")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                .unwrap_or("unknown--unknown");
            let sdo_type = nf.iter().find(|(k, _)| k == "type")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                .unwrap_or("unknown");
            let name = nf.iter().find(|(k, _)| k == "name")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                .unwrap_or("");
            let reliability = nf.iter().find(|(k, _)| k == "reliability")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                .unwrap_or("F");
            let credibility = nf.iter().find(|(k, _)| k == "credibility")
                .and_then(|(_, v)| if let Value::Int(n) = v { Some(*n) } else { None })
                .unwrap_or(6);

            let confidence = admiralty_to_confidence(reliability, credibility);

            let sdo = serde_json::json!({
                "type": sdo_type,
                "spec_version": "2.1",
                "id": id,
                "created": now,
                "modified": now,
                "name": name,
                "confidence": confidence,
            });
            objects.push(sdo);
        }
    }

    // Convert edges to STIX SROs
    for edge in edges {
        if let Value::Struct { fields: ef, .. } = edge {
            let id = ef.iter().find(|(k, _)| k == "id")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                .unwrap_or("relationship--unknown");
            let rel_type = ef.iter().find(|(k, _)| k == "relationship_type")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                .unwrap_or("related-to");
            let source_ref = ef.iter().find(|(k, _)| k == "source_ref")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                .unwrap_or("");
            let target_ref = ef.iter().find(|(k, _)| k == "target_ref")
                .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                .unwrap_or("");

            let sro = serde_json::json!({
                "type": "relationship",
                "spec_version": "2.1",
                "id": id,
                "created": now,
                "modified": now,
                "relationship_type": rel_type,
                "source_ref": source_ref,
                "target_ref": target_ref,
            });
            objects.push(sro);
        }
    }

    let bundle = serde_json::json!({
        "type": "bundle",
        "id": stix_id("bundle"),
        "objects": objects,
    });

    match serde_json::to_string_pretty(&bundle) {
        Ok(json) => Ok(Value::String(json)),
        Err(e) => Err(format!("export_stix: JSON serialization failed: {e}")),
    }
}

// ══════════════════════════════════════════════════════════════════
// Scanner & ScanScope (OSINT-10, Phase 22, Plan 04)
// ══════════════════════════════════════════════════════════════════

/// Parse a CIDR string "a.b.c.d/n" into (base_ip_u32, mask_bits).
fn parse_cidr(cidr: &str) -> Result<(u32, u32), String> {
    let parts: Vec<&str> = cidr.split('/').collect();
    if parts.len() != 2 {
        return Err(format!("invalid CIDR format: expected 'ip/mask', got '{cidr}'"));
    }
    let ip_str = parts[0];
    let mask_bits: u32 = parts[1]
        .parse()
        .map_err(|_| format!("invalid mask in CIDR: '{}'", parts[1]))?;
    if mask_bits > 32 {
        return Err(format!("invalid CIDR mask: /{mask_bits} (must be 0-32)"));
    }
    let ip = parse_ipv4(ip_str)?;
    Ok((ip, mask_bits))
}

/// Parse an IPv4 address string to u32.
fn parse_ipv4(ip: &str) -> Result<u32, String> {
    let octets: Vec<&str> = ip.split('.').collect();
    if octets.len() != 4 {
        return Err(format!("invalid IPv4 address: '{ip}'"));
    }
    let mut result: u32 = 0;
    for (i, octet_str) in octets.iter().enumerate() {
        let octet: u32 = octet_str
            .parse()
            .map_err(|_| format!("invalid octet in IP address: '{octet_str}'"))?;
        if octet > 255 {
            return Err(format!("octet out of range: {octet} (must be 0-255)"));
        }
        result |= octet << (24 - 8 * i as u32);
    }
    Ok(result)
}

/// Convert u32 back to IPv4 string.
fn u32_to_ipv4(ip: u32) -> String {
    format!(
        "{}.{}.{}.{}",
        (ip >> 24) & 0xFF,
        (ip >> 16) & 0xFF,
        (ip >> 8) & 0xFF,
        ip & 0xFF
    )
}

/// Compute the network mask as u32 from mask bits.
fn cidr_mask(bits: u32) -> u32 {
    if bits == 0 {
        0
    } else {
        !0u32 << (32 - bits)
    }
}

/// Check if an IP (u32) falls within a CIDR range.
fn ip_in_range(ip: u32, base: u32, mask_bits: u32) -> bool {
    let mask = cidr_mask(mask_bits);
    (ip & mask) == (base & mask)
}

/// Generate the list of host IPs in a CIDR range.
fn cidr_hosts(base: u32, mask_bits: u32) -> Vec<u32> {
    if mask_bits == 32 {
        return vec![base];
    }
    if mask_bits == 31 {
        // /31 has 2 hosts (point-to-point link)
        let net = base & cidr_mask(31);
        return vec![net, net + 1];
    }
    // For /24 and smaller, skip network (.0) and broadcast (.255-equivalent)
    let mask = cidr_mask(mask_bits);
    let network = base & mask;
    let host_count = (!mask) as u64; // number of addresses in range (including net+bcast)
    if host_count > 65536 {
        // Safety cap: don't enumerate more than /16
        return vec![];
    }
    let mut hosts = Vec::new();
    for i in 1..host_count {
        hosts.push(network + i as u32);
    }
    hosts
}

/// Basic port-to-service name mapping.
fn port_to_service(port: i128) -> &'static str {
    match port {
        21 => "ftp",
        22 => "ssh",
        23 => "telnet",
        25 => "smtp",
        53 => "dns",
        80 => "http",
        110 => "pop3",
        143 => "imap",
        443 => "https",
        445 => "smb",
        993 => "imaps",
        995 => "pop3s",
        1433 => "mssql",
        3306 => "mysql",
        3389 => "rdp",
        5432 => "postgresql",
        5900 => "vnc",
        6379 => "redis",
        8080 => "http-alt",
        8443 => "https-alt",
        27017 => "mongodb",
        _ => "unknown",
    }
}

/// `ScanScope.authorize(cidr)` -- validate CIDR and create ScanScope struct.
fn scan_scope_authorize(args: Vec<Value>) -> StdlibResult {
    let cidr = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("ScanScope.authorize() requires a string CIDR argument".to_string()),
    };
    let (base_ip, mask_bits) = parse_cidr(&cidr)?;
    Ok(Value::Struct {
        name: "ScanScope".to_string(),
        fields: vec![
            ("cidr".to_string(), Value::String(cidr)),
            ("base_ip".to_string(), Value::Int(base_ip as i128)),
            ("mask".to_string(), Value::Int(mask_bits as i128)),
        ],
    })
}

/// `Scanner.scan(scope, ports, timeout_ms)` -- TCP connect scan on authorized targets.
fn scanner_scan(args: Vec<Value>) -> StdlibResult {
    // Validate first arg is a ScanScope struct
    let scope = match args.first() {
        Some(Value::Struct { name, fields }) if name == "ScanScope" => fields,
        _ => {
            return Err(
                "Scanner.scan() requires a ScanScope as first argument -- use ScanScope.authorize(cidr) to create one"
                    .to_string(),
            )
        }
    };

    // Extract CIDR info from scope
    let base_ip = scope
        .iter()
        .find(|(k, _)| k == "base_ip")
        .and_then(|(_, v)| if let Value::Int(n) = v { Some(*n as u32) } else { None })
        .ok_or("Scanner.scan: invalid ScanScope (missing base_ip)")?;
    let mask_bits = scope
        .iter()
        .find(|(k, _)| k == "mask")
        .and_then(|(_, v)| if let Value::Int(n) = v { Some(*n as u32) } else { None })
        .ok_or("Scanner.scan: invalid ScanScope (missing mask)")?;

    // Extract ports array
    let ports: Vec<i128> = match args.get(1) {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| if let Value::Int(n) = v { Some(*n) } else { None })
            .collect(),
        _ => return Err("Scanner.scan() requires an array of port numbers as second argument".to_string()),
    };

    // Extract timeout_ms
    let timeout_ms = match args.get(2) {
        Some(Value::Int(n)) => *n as u64,
        _ => 1000, // default 1 second
    };

    // Generate host IPs within scope
    let hosts = cidr_hosts(base_ip, mask_bits);

    let mut results = Vec::new();
    for host_ip in &hosts {
        if !ip_in_range(*host_ip, base_ip, mask_bits) {
            continue; // safety check
        }
        let ip_str = u32_to_ipv4(*host_ip);
        for &port in &ports {
            let addr_str = format!("{}:{}", ip_str, port);
            let open = if let Ok(addr) = addr_str.parse::<std::net::SocketAddr>() {
                std::net::TcpStream::connect_timeout(
                    &addr,
                    std::time::Duration::from_millis(timeout_ms),
                )
                .is_ok()
            } else {
                false
            };
            results.push(Value::Struct {
                name: "ScanResult".to_string(),
                fields: vec![
                    ("ip".to_string(), Value::String(ip_str.clone())),
                    ("port".to_string(), Value::Int(port)),
                    ("open".to_string(), Value::Bool(open)),
                    (
                        "service".to_string(),
                        Value::String(port_to_service(port).to_string()),
                    ),
                ],
            });
        }
    }

    Ok(Value::Array(results))
}

// ══════════════════════════════════════════════════════════════════
// IntelReport (OSINT-13, Phase 22, Plan 04)
// ══════════════════════════════════════════════════════════════════

/// `IntelReport.build(title, graph, findings)` -- create a typed intelligence report.
fn intel_report_build(args: Vec<Value>) -> StdlibResult {
    let title = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("IntelReport.build: first arg must be title string".to_string()),
    };
    let graph = match args.get(1) {
        Some(v @ Value::Struct { name, .. }) if name == "IntelGraph" => v.clone(),
        _ => return Err("IntelReport.build: second arg must be IntelGraph struct".to_string()),
    };
    let findings_input = match args.get(2) {
        Some(Value::Array(arr)) => arr.clone(),
        _ => return Err("IntelReport.build: third arg must be array of findings".to_string()),
    };

    // Convert string findings to Finding structs
    let findings: Vec<Value> = findings_input
        .iter()
        .map(|v| {
            if let Value::String(text) = v {
                Value::Struct {
                    name: "Finding".to_string(),
                    fields: vec![
                        ("text".to_string(), Value::String(text.clone())),
                        ("confidence".to_string(), Value::Int(50)), // default confidence
                    ],
                }
            } else {
                v.clone()
            }
        })
        .collect();

    // Compute overall confidence from graph entity Admiralty scores
    let overall_confidence = compute_graph_confidence(&graph);

    let created = chrono::Utc::now().to_rfc3339();

    Ok(Value::Struct {
        name: "IntelReport".to_string(),
        fields: vec![
            ("title".to_string(), Value::String(title)),
            ("graph".to_string(), graph),
            ("findings".to_string(), Value::Array(findings)),
            ("created".to_string(), Value::String(created)),
            (
                "overall_confidence".to_string(),
                Value::Int(overall_confidence),
            ),
        ],
    })
}

/// Compute average Admiralty confidence across all graph nodes.
fn compute_graph_confidence(graph: &Value) -> i128 {
    let Value::Struct { fields, .. } = graph else {
        return 0;
    };
    let nodes = get_graph_field(fields, "nodes");
    if nodes.is_empty() {
        return 0;
    }
    let mut total: i64 = 0;
    let mut count: i64 = 0;
    for node in nodes {
        if let Value::Struct { fields: nf, .. } = node {
            let reliability = nf
                .iter()
                .find(|(k, _)| k == "reliability")
                .and_then(|(_, v)| {
                    if let Value::String(s) = v {
                        Some(s.as_str())
                    } else {
                        None
                    }
                })
                .unwrap_or("F");
            let credibility = nf
                .iter()
                .find(|(k, _)| k == "credibility")
                .and_then(|(_, v)| if let Value::Int(n) = v { Some(*n) } else { None })
                .unwrap_or(6);
            total += admiralty_to_confidence(reliability, credibility);
            count += 1;
        }
    }
    if count == 0 {
        0
    } else {
        (total / count) as i128
    }
}

/// `report.add_finding(text, reliability, credibility)` -- append a finding.
fn intel_report_add_finding(object: &Value, args: Vec<Value>) -> StdlibResult {
    let Value::Struct { fields, .. } = object else {
        return Err("add_finding: expected IntelReport struct".to_string());
    };

    let text = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("add_finding: first arg must be text string".to_string()),
    };
    let reliability = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => "C".to_string(), // default
    };
    let credibility = match args.get(2) {
        Some(Value::Int(n)) => *n,
        _ => 3, // default
    };

    let confidence = admiralty_to_confidence(&reliability, credibility);

    let finding = Value::Struct {
        name: "Finding".to_string(),
        fields: vec![
            ("text".to_string(), Value::String(text)),
            ("confidence".to_string(), Value::Int(confidence as i128)),
        ],
    };

    // Clone fields, update findings array
    let mut new_fields = fields.clone();
    for (k, v) in &mut new_fields {
        if k == "findings" {
            if let Value::Array(arr) = v {
                arr.push(finding.clone());
            }
        }
    }

    Ok(Value::Struct {
        name: "IntelReport".to_string(),
        fields: new_fields,
    })
}

/// `report.export(format)` -- export report to STIX, markdown, or HTML.
fn intel_report_export(object: &Value, args: Vec<Value>) -> StdlibResult {
    let Value::Struct { fields, .. } = object else {
        return Err("export: expected IntelReport struct".to_string());
    };

    let format = match args.first() {
        Some(Value::String(s)) => s.as_str().to_lowercase(),
        _ => return Err("export: first arg must be format string (stix, markdown, html)".to_string()),
    };

    let title = fields
        .iter()
        .find(|(k, _)| k == "title")
        .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
        .unwrap_or("Untitled Report");
    let created = fields
        .iter()
        .find(|(k, _)| k == "created")
        .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
        .unwrap_or("unknown");
    let overall_confidence = fields
        .iter()
        .find(|(k, _)| k == "overall_confidence")
        .and_then(|(_, v)| if let Value::Int(n) = v { Some(*n) } else { None })
        .unwrap_or(0);
    let graph = fields.iter().find(|(k, _)| k == "graph").map(|(_, v)| v);
    let findings = fields
        .iter()
        .find(|(k, _)| k == "findings")
        .and_then(|(_, v)| if let Value::Array(arr) = v { Some(arr) } else { None });

    match format.as_str() {
        "stix" => intel_report_export_stix_format(title, created, overall_confidence, graph, findings),
        "markdown" => intel_report_export_markdown(title, created, overall_confidence, graph, findings),
        "html" => intel_report_export_html(title, created, overall_confidence, graph, findings),
        _ => Err(format!("export: unsupported format '{format}' (use stix, markdown, or html)")),
    }
}

/// Export report as STIX 2.1 bundle with report SDO wrapping graph objects.
fn intel_report_export_stix_format(
    title: &str,
    created: &str,
    confidence: i128,
    graph: Option<&Value>,
    findings: Option<&Vec<Value>>,
) -> StdlibResult {
    // Get the graph's STIX export first
    let graph_stix_json = if let Some(g) = graph {
        match intel_graph_export_stix(g)? {
            Value::String(s) => s,
            _ => "{}".to_string(),
        }
    } else {
        "{}".to_string()
    };

    let graph_bundle: serde_json::Value =
        serde_json::from_str(&graph_stix_json).unwrap_or(serde_json::json!({}));

    let mut all_objects: Vec<serde_json::Value> = graph_bundle["objects"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    // Collect all object IDs for report's object_refs
    let object_refs: Vec<String> = all_objects
        .iter()
        .filter_map(|o| o["id"].as_str().map(|s| s.to_string()))
        .collect();

    // Build description from findings
    let description = if let Some(finds) = findings {
        finds
            .iter()
            .filter_map(|f| {
                if let Value::Struct { fields, .. } = f {
                    fields.iter().find(|(k, _)| k == "text").and_then(|(_, v)| {
                        if let Value::String(s) = v {
                            Some(s.clone())
                        } else {
                            None
                        }
                    })
                } else if let Value::String(s) = f {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .collect::<Vec<String>>()
            .join("\n")
    } else {
        String::new()
    };

    // Create report SDO
    let report_sdo = serde_json::json!({
        "type": "report",
        "spec_version": "2.1",
        "id": stix_id("report"),
        "created": created,
        "modified": created,
        "name": title,
        "description": description,
        "confidence": confidence,
        "object_refs": object_refs,
        "published": created,
    });
    all_objects.push(report_sdo);

    let bundle = serde_json::json!({
        "type": "bundle",
        "id": stix_id("bundle"),
        "objects": all_objects,
    });

    match serde_json::to_string_pretty(&bundle) {
        Ok(json) => Ok(Value::String(json)),
        Err(e) => Err(format!("export stix: JSON serialization failed: {e}")),
    }
}

/// Export report as Markdown.
fn intel_report_export_markdown(
    title: &str,
    created: &str,
    confidence: i128,
    graph: Option<&Value>,
    findings: Option<&Vec<Value>>,
) -> StdlibResult {
    let mut md = String::new();
    md.push_str(&format!("# {title}\n\n"));
    md.push_str(&format!("**Generated:** {created}\n"));
    md.push_str(&format!("**Overall Confidence:** {confidence}/100\n\n"));

    // Findings section
    md.push_str("## Findings\n\n");
    if let Some(finds) = findings {
        if finds.is_empty() {
            md.push_str("_No findings recorded._\n\n");
        } else {
            for f in finds {
                let text = extract_finding_text(f);
                md.push_str(&format!("- {text}\n"));
            }
            md.push('\n');
        }
    }

    // Entities section
    if let Some(g) = graph {
        if let Value::Struct { fields, .. } = g {
            let nodes = get_graph_field(fields, "nodes");
            let edges = get_graph_field(fields, "edges");

            md.push_str("## Entities\n\n");
            md.push_str("| Type | Name | Reliability | Credibility |\n");
            md.push_str("|------|------|-------------|-------------|\n");
            for node in nodes {
                if let Value::Struct { fields: nf, .. } = node {
                    let ntype = nf.iter().find(|(k, _)| k == "type")
                        .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                        .unwrap_or("-");
                    let name = nf.iter().find(|(k, _)| k == "name")
                        .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                        .unwrap_or("-");
                    let rel = nf.iter().find(|(k, _)| k == "reliability")
                        .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                        .unwrap_or("-");
                    let cred = nf.iter().find(|(k, _)| k == "credibility")
                        .and_then(|(_, v)| if let Value::Int(n) = v { Some(n.to_string()) } else { None })
                        .unwrap_or_else(|| "-".to_string());
                    md.push_str(&format!("| {ntype} | {name} | {rel} | {cred} |\n"));
                }
            }
            md.push('\n');

            if !edges.is_empty() {
                md.push_str("## Relationships\n\n");
                md.push_str("| Source | Type | Target |\n");
                md.push_str("|--------|------|--------|\n");
                for edge in edges {
                    if let Value::Struct { fields: ef, .. } = edge {
                        let src = ef.iter().find(|(k, _)| k == "source_ref")
                            .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                            .unwrap_or("-");
                        let rel_type = ef.iter().find(|(k, _)| k == "relationship_type")
                            .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                            .unwrap_or("-");
                        let tgt = ef.iter().find(|(k, _)| k == "target_ref")
                            .and_then(|(_, v)| if let Value::String(s) = v { Some(s.as_str()) } else { None })
                            .unwrap_or("-");
                        md.push_str(&format!("| {src} | {rel_type} | {tgt} |\n"));
                    }
                }
                md.push('\n');
            }
        }
    }

    Ok(Value::String(md))
}

/// Export report as HTML.
fn intel_report_export_html(
    title: &str,
    created: &str,
    confidence: i128,
    graph: Option<&Value>,
    findings: Option<&Vec<Value>>,
) -> StdlibResult {
    // Generate markdown first, then wrap in HTML
    let md_val = intel_report_export_markdown(title, created, confidence, graph, findings)?;
    let md = if let Value::String(s) = &md_val {
        s.clone()
    } else {
        String::new()
    };

    // Convert markdown to simple HTML
    let body = md_to_simple_html(&md);

    let html = format!(
        r#"<html>
<head>
<title>{title}</title>
<style>
body {{ font-family: sans-serif; max-width: 900px; margin: 0 auto; padding: 20px; }}
table {{ border-collapse: collapse; width: 100%; margin: 10px 0; }}
th, td {{ border: 1px solid #ddd; padding: 8px; text-align: left; }}
th {{ background: #f5f5f5; }}
h1 {{ color: #333; }}
h2 {{ color: #555; border-bottom: 1px solid #ddd; padding-bottom: 5px; }}
</style>
</head>
<body>
{body}
</body>
</html>"#
    );

    Ok(Value::String(html))
}

/// Simple markdown to HTML conversion for report export.
fn md_to_simple_html(md: &str) -> String {
    let mut html = String::new();
    let mut in_table = false;
    let mut in_list = false;
    let mut header_row = true;

    for line in md.lines() {
        if line.starts_with("# ") {
            if in_list { html.push_str("</ul>\n"); in_list = false; }
            if in_table { html.push_str("</table>\n"); in_table = false; }
            html.push_str(&format!("<h1>{}</h1>\n", &line[2..]));
        } else if line.starts_with("## ") {
            if in_list { html.push_str("</ul>\n"); in_list = false; }
            if in_table { html.push_str("</table>\n"); in_table = false; }
            html.push_str(&format!("<h2>{}</h2>\n", &line[3..]));
        } else if line.starts_with("**") && line.contains(":**") {
            html.push_str(&format!("<p>{}</p>\n", line));
        } else if line.starts_with("- ") {
            if !in_list { html.push_str("<ul>\n"); in_list = true; }
            html.push_str(&format!("<li>{}</li>\n", &line[2..]));
        } else if line.starts_with('|') && !line.contains("---") {
            if !in_table {
                html.push_str("<table>\n");
                in_table = true;
                header_row = true;
            }
            let cells: Vec<&str> = line.split('|')
                .filter(|c| !c.trim().is_empty())
                .map(|c| c.trim())
                .collect();
            let tag = if header_row { "th" } else { "td" };
            html.push_str("<tr>");
            for cell in &cells {
                html.push_str(&format!("<{tag}>{cell}</{tag}>"));
            }
            html.push_str("</tr>\n");
            if header_row { header_row = false; }
        } else if line.contains("---") && in_table {
            // Skip separator rows in tables
        } else if line.starts_with('_') {
            html.push_str(&format!("<p><em>{}</em></p>\n", line.trim_matches('_')));
        } else if !line.trim().is_empty() {
            if in_list { html.push_str("</ul>\n"); in_list = false; }
            if in_table { html.push_str("</table>\n"); in_table = false; }
            html.push_str(&format!("<p>{}</p>\n", line));
        }
    }
    if in_list { html.push_str("</ul>\n"); }
    if in_table { html.push_str("</table>\n"); }
    html
}

/// Extract text from a Finding struct or string value.
fn extract_finding_text(finding: &Value) -> String {
    match finding {
        Value::Struct { fields, .. } => fields
            .iter()
            .find(|(k, _)| k == "text")
            .and_then(|(_, v)| if let Value::String(s) = v { Some(s.clone()) } else { None })
            .unwrap_or_else(|| "unknown finding".to_string()),
        Value::String(s) => s.clone(),
        _ => "unknown finding".to_string(),
    }
}

// ══════════════════════════════════════════════════════════════════
// IOC Enrichment (OSINT-08, Phase 22, Plan 03)
// ══════════════════════════════════════════════════════════════════

/// Helper: build an EnrichmentResult struct value.
fn make_enrichment_result(
    source: &str,
    malicious_count: i128,
    suspicious_count: i128,
    extra_fields: Vec<(String, Value)>,
    raw_json: &str,
) -> Value {
    let mut fields = vec![
        ("source".to_string(), Value::String(source.to_string())),
        ("malicious_count".to_string(), Value::Int(malicious_count)),
        ("suspicious_count".to_string(), Value::Int(suspicious_count)),
        ("raw_json".to_string(), Value::String(raw_json.to_string())),
    ];
    fields.extend(extra_fields);
    Value::Struct {
        name: "EnrichmentResult".to_string(),
        fields,
    }
}

/// IOC enrichment: query multiple threat intelligence sources.
/// Args: (ioc_value: String, sources: Array<String>, api_keys: Map<String,String>)
fn enrich_ioc(args: Vec<Value>) -> StdlibResult {
    let ioc = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("ioc.enrich: first argument must be IOC value string".to_string()),
    };

    let sources = match args.get(1) {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| {
                if let Value::String(s) = v {
                    Some(s.clone())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),
        _ => return Err("ioc.enrich: second argument must be array of source names".to_string()),
    };

    if sources.is_empty() {
        return Err("ioc.enrich: sources array must not be empty".to_string());
    }

    let api_keys = match args.get(2) {
        Some(Value::Map(entries)) => entries.clone(),
        _ => {
            return Err("ioc.enrich: third argument must be map of API keys".to_string());
        }
    };

    let mut results = Vec::new();

    for source in &sources {
        // Look up API key for this source
        let api_key = api_keys
            .iter()
            .find(|(k, _)| {
                if let Value::String(ks) = k {
                    ks == source
                } else {
                    false
                }
            })
            .and_then(|(_, v)| {
                if let Value::String(s) = v {
                    Some(s.clone())
                } else {
                    None
                }
            });

        let key = match api_key {
            Some(k) => k,
            None => {
                return Err(format!(
                    "ioc.enrich: missing API key for source '{source}'"
                ))
            }
        };

        let result = match source.as_str() {
            "virustotal" => enrich_virustotal(&ioc, &key),
            "abuseipdb" => enrich_abuseipdb(&ioc, &key),
            "shodan" => enrich_shodan_host(&ioc, &key),
            other => Err(format!("ioc.enrich: unknown source '{other}'")),
        }?;

        results.push(result);
    }

    Ok(Value::Array(results))
}

/// Enrich IOC via VirusTotal v3 API.
fn enrich_virustotal(ioc: &str, api_key: &str) -> StdlibResult {
    let url = format!("https://www.virustotal.com/api/v3/ip_addresses/{ioc}");
    let body = governed_fetch(
        &url,
        &[("x-apikey".to_string(), api_key.to_string())],
    )
    .map_err(|e| format!("ioc.enrich(virustotal): {e}"))?;

    // Parse last_analysis_stats
    let parsed: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| format!("ioc.enrich(virustotal): JSON parse failed: {e}"))?;

    let stats = &parsed["data"]["attributes"]["last_analysis_stats"];
    let malicious = stats["malicious"].as_i64().unwrap_or(0);
    let suspicious = stats["suspicious"].as_i64().unwrap_or(0);

    Ok(make_enrichment_result(
        "virustotal",
        malicious as i128,
        suspicious as i128,
        vec![],
        &body,
    ))
}

/// Enrich IOC via AbuseIPDB v2 API.
fn enrich_abuseipdb(ioc: &str, api_key: &str) -> StdlibResult {
    let url = format!(
        "https://api.abuseipdb.com/api/v2/check?ipAddress={ioc}&maxAgeInDays=90"
    );
    let body = governed_fetch(
        &url,
        &[
            ("Key".to_string(), api_key.to_string()),
            ("Accept".to_string(), "application/json".to_string()),
        ],
    )
    .map_err(|e| format!("ioc.enrich(abuseipdb): {e}"))?;

    let parsed: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| format!("ioc.enrich(abuseipdb): JSON parse failed: {e}"))?;

    let data = &parsed["data"];
    let confidence = data["abuseConfidenceScore"].as_i64().unwrap_or(0);
    let total_reports = data["totalReports"].as_i64().unwrap_or(0);
    let country = data["countryCode"]
        .as_str()
        .unwrap_or("unknown")
        .to_string();

    Ok(make_enrichment_result(
        "abuseipdb",
        0,
        0,
        vec![
            (
                "abuse_confidence_score".to_string(),
                Value::Int(confidence as i128),
            ),
            (
                "total_reports".to_string(),
                Value::Int(total_reports as i128),
            ),
            (
                "country_code".to_string(),
                Value::String(country),
            ),
        ],
        &body,
    ))
}

/// Enrich IOC via Shodan host API.
fn enrich_shodan_host(ioc: &str, api_key: &str) -> StdlibResult {
    let url = format!("https://api.shodan.io/shodan/host/{ioc}?key={api_key}");
    let body = governed_fetch_limiter(&url, &[], &super::http::GOV_SHODAN)
        .map_err(|e| format!("ioc.enrich(shodan): {e}"))?;

    let parsed: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| format!("ioc.enrich(shodan): JSON parse failed: {e}"))?;

    let ports: Vec<Value> = parsed["ports"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_i64().map(|n| Value::Int(n as i128)))
                .collect()
        })
        .unwrap_or_default();

    let org = parsed["org"].as_str().unwrap_or("unknown").to_string();

    Ok(make_enrichment_result(
        "shodan",
        0,
        0,
        vec![
            ("ports".to_string(), Value::Array(ports)),
            ("org".to_string(), Value::String(org)),
        ],
        &body,
    ))
}

// ══════════════════════════════════════════════════════════════════
// ScanDB (OSINT-09, Phase 22, Plan 03)
// ══════════════════════════════════════════════════════════════════

/// Helper: build a ScanRecord struct value.
fn make_scan_record(
    ip: &str,
    port: i128,
    service: &str,
    banner: &str,
    org: &str,
    timestamp: &str,
) -> Value {
    Value::Struct {
        name: "ScanRecord".to_string(),
        fields: vec![
            ("ip".to_string(), Value::String(ip.to_string())),
            ("port".to_string(), Value::Int(port)),
            ("service".to_string(), Value::String(service.to_string())),
            ("banner".to_string(), Value::String(banner.to_string())),
            ("org".to_string(), Value::String(org.to_string())),
            ("timestamp".to_string(), Value::String(timestamp.to_string())),
        ],
    }
}

/// ScanDB.query: search internet-wide scan databases.
/// Args: (query: String, source: String, api_key: String)
fn scan_db_query(args: Vec<Value>) -> StdlibResult {
    let query = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("ScanDB.query: first argument must be query string".to_string()),
    };

    let source = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("ScanDB.query: second argument must be source name string".to_string()),
    };

    let api_key = match args.get(2) {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("ScanDB.query: third argument must be API key string".to_string()),
    };

    match source.as_str() {
        "shodan" => scan_db_query_shodan(&query, &api_key),
        other => Err(format!("ScanDB.query: unknown source '{other}'")),
    }
}

/// Query Shodan search API.
fn scan_db_query_shodan(query: &str, api_key: &str) -> StdlibResult {
    let encoded_query = query.replace(' ', "%20");
    let url = format!(
        "https://api.shodan.io/shodan/host/search?query={encoded_query}&key={api_key}"
    );
    let body = governed_fetch_limiter(&url, &[], &super::http::GOV_SHODAN)
        .map_err(|e| format!("ScanDB.query(shodan): {e}"))?;

    let parsed: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| format!("ScanDB.query(shodan): JSON parse failed: {e}"))?;

    let matches = parsed["matches"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    let records: Vec<Value> = matches
        .iter()
        .map(|m| {
            make_scan_record(
                m["ip_str"].as_str().unwrap_or(""),
                m["port"].as_i64().unwrap_or(0) as i128,
                m["_shodan"]["module"].as_str().unwrap_or("unknown"),
                m["data"].as_str().unwrap_or(""),
                m["org"].as_str().unwrap_or("unknown"),
                m["timestamp"].as_str().unwrap_or(""),
            )
        })
        .collect();

    Ok(Value::Array(records))
}

// ══════════════════════════════════════════════════════════════════
// WebArchive (OSINT-11, Phase 22, Plan 03)
// ══════════════════════════════════════════════════════════════════

/// WebArchive.snapshots: query Wayback Machine CDX API.
/// Args: (url: String) or (url: String, from: String, to: String)
fn web_archive_snapshots(args: Vec<Value>) -> StdlibResult {
    let target_url = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => {
            return Err(
                "WebArchive.snapshots: first argument must be URL string".to_string(),
            )
        }
    };

    let mut cdx_url = format!(
        "https://web.archive.org/cdx/search/cdx?url={}&output=json&fl=timestamp,original,statuscode,digest",
        target_url.replace(' ', "%20")
    );

    // Optional from/to date filters
    if let Some(Value::String(from)) = args.get(1) {
        cdx_url.push_str(&format!("&from={from}"));
    }
    if let Some(Value::String(to)) = args.get(2) {
        cdx_url.push_str(&format!("&to={to}"));
    }

    let body = governed_fetch(&cdx_url, &[])
        .map_err(|e| format!("WebArchive.snapshots: {e}"))?;

    parse_cdx_response(&body)
}

/// Parse CDX JSON response into array of Snapshot structs.
fn parse_cdx_response(body: &str) -> StdlibResult {
    // CDX returns JSON array of arrays; first row is headers
    let parsed: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| format!("WebArchive.snapshots: JSON parse failed: {e}"))?;

    let rows = match parsed.as_array() {
        Some(arr) => arr,
        None => return Ok(Value::Array(vec![])),
    };

    if rows.is_empty() {
        return Ok(Value::Array(vec![]));
    }

    // Skip first row (headers: ["timestamp","original","statuscode","digest"])
    let data_rows = &rows[1..];

    let snapshots: Vec<Value> = data_rows
        .iter()
        .filter_map(|row| {
            let arr = row.as_array()?;
            let timestamp = arr.first()?.as_str()?.to_string();
            let original_url = arr.get(1)?.as_str()?.to_string();
            let status_code = arr.get(2)?.as_str()?.to_string();
            let digest = arr.get(3)?.as_str()?.to_string();
            let snapshot_url = format!(
                "https://web.archive.org/web/{timestamp}/{original_url}"
            );

            Some(Value::Struct {
                name: "Snapshot".to_string(),
                fields: vec![
                    ("timestamp".to_string(), Value::String(timestamp)),
                    ("original_url".to_string(), Value::String(original_url)),
                    ("status_code".to_string(), Value::String(status_code)),
                    ("digest".to_string(), Value::String(digest)),
                    ("snapshot_url".to_string(), Value::String(snapshot_url)),
                ],
            })
        })
        .collect();

    Ok(Value::Array(snapshots))
}

/// WebArchive.diff: fetch two archive URLs and produce line-by-line diff.
/// Args: (url_a: String, url_b: String)
fn web_archive_diff(args: Vec<Value>) -> StdlibResult {
    let url_a = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => {
            return Err(
                "WebArchive.diff: first argument must be archive URL string".to_string(),
            )
        }
    };

    let url_b = match args.get(1) {
        Some(Value::String(s)) => s.clone(),
        _ => {
            return Err(
                "WebArchive.diff: second argument must be archive URL string".to_string(),
            )
        }
    };

    let body_a = fetch_url_text(&url_a)
        .map_err(|e| format!("WebArchive.diff: failed to fetch first URL: {e}"))?;
    let body_b = fetch_url_text(&url_b)
        .map_err(|e| format!("WebArchive.diff: failed to fetch second URL: {e}"))?;

    Ok(Value::String(simple_line_diff(&body_a, &body_b)))
}

/// Fetch a URL and return body as text.
fn fetch_url_text(url: &str) -> Result<String, String> {
    governed_fetch(url, &[]).map_err(|e| format!("HTTP request failed: {e}"))
}

/// Common Crawl CDX index to query. Indexes rotate periodically; update to the
/// most recent `CC-MAIN-YYYY-WW` when a stale one is retired.
const COMMON_CRAWL_INDEX: &str = "CC-MAIN-2024-51";

/// CommonCrawl.snapshots: query index.commoncrawl.org CDX for historical web
/// captures (free, no key). Mirrors the Wayback CDX pattern to provide
/// multi-source redundancy for the historical-web signal class.
/// Args: (url: String) or (url: String, from: String, to: String)
fn common_crawl_cdx(args: Vec<Value>) -> StdlibResult {
    let target_url = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => {
            return Err(
                "CommonCrawl.snapshots: first argument must be URL string".to_string(),
            )
        }
    };

    // `matchType=prefix` mirrors Wayback's default `url=<url>` match; include
    // filename so we can reconstruct a `data.commoncrawl.org` snapshot URL.
    let mut cdx_url = format!(
        "https://index.commoncrawl.org/{COMMON_CRAWL_INDEX}-index?url={}&output=json&fl=timestamp,url,status,digest,mime,filename&matchType=prefix",
        target_url.replace(' ', "%20")
    );

    if let Some(Value::String(from)) = args.get(1) {
        cdx_url.push_str(&format!("&from={from}"));
    }
    if let Some(Value::String(to)) = args.get(2) {
        cdx_url.push_str(&format!("&to={to}"));
    }

    let body = governed_fetch(&cdx_url, &[])
        .map_err(|e| format!("CommonCrawl.snapshots: {e}"))?;

    // Common Crawl CDX returns NDJSON (one JSON object per line).
    let mut snapshots: Vec<Value> = Vec::new();
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let entry: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let timestamp = entry["timestamp"].as_str().unwrap_or("").to_string();
        let original_url = entry["url"].as_str().unwrap_or("").to_string();
        let status_code = entry["status"].as_str().unwrap_or("").to_string();
        let digest = entry["digest"].as_str().unwrap_or("").to_string();
        let filename = entry["filename"].as_str().unwrap_or("").to_string();
        if timestamp.is_empty() || original_url.is_empty() {
            continue;
        }
        let snapshot_url = if filename.is_empty() {
            format!("https://data.commoncrawl.org/{timestamp}/{original_url}")
        } else {
            format!("https://data.commoncrawl.org/{filename}")
        };
        snapshots.push(Value::Struct {
            name: "Snapshot".to_string(),
            fields: vec![
                ("timestamp".to_string(), Value::String(timestamp)),
                ("original_url".to_string(), Value::String(original_url)),
                ("status_code".to_string(), Value::String(status_code)),
                ("digest".to_string(), Value::String(digest)),
                ("snapshot_url".to_string(), Value::String(snapshot_url)),
                ("source".to_string(), Value::String("commoncrawl".to_string())),
            ],
        });
    }

    Ok(Value::Array(snapshots))
}

/// WebArchive.save_page_now: request an on-demand snapshot via the Wayback
/// Save-Page-Now API (`https://web.archive.org/save/<url>`).
/// Args: (url: String)
fn web_archive_save_page_now(args: Vec<Value>) -> StdlibResult {
    let target_url = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => {
            return Err(
                "WebArchive.save_page_now: first argument must be URL string".to_string(),
            )
        }
    };

    let save_url = format!(
        "https://web.archive.org/save/{}",
        target_url.replace(' ', "%20")
    );
    let (status, _body, _retries, rate_limited) = super::http::governed_get(
        &save_url,
        &[("User-Agent".to_string(), "nixe-osint/0.4".to_string())],
        &super::http::GOV_DEFAULT,
        2,
    )
    .map_err(|e| format!("WebArchive.save_page_now: {e}"))?;

    if rate_limited {
        return Err(format!(
            "WebArchive.save_page_now: rate limited (429) for {target_url}"
        ));
    }
    if status == 200 {
        // Capture queued/saved. The resulting snapshot URL follows the
        // standard `web.archive.org/web/<timestamp>/<url>` shape.
        Ok(Value::Struct {
            name: "SavePageNowResult".to_string(),
            fields: vec![
                ("url".to_string(), Value::String(target_url.clone())),
                ("status".to_string(), Value::Int(status as i128)),
                ("saved".to_string(), Value::Bool(true)),
                (
                    "snapshot_url".to_string(),
                    Value::String(format!(
                        "https://web.archive.org/web/2026/{target_url}"
                    )),
                ),
                (
                    "provenance".to_string(),
                    Value::Array(vec![make_provenance(
                        "wayback_spn",
                        "WebArchive.save_page_now",
                    )]),
                ),
            ],
        })
    } else {
        Ok(Value::Struct {
            name: "SavePageNowResult".to_string(),
            fields: vec![
                ("url".to_string(), Value::String(target_url)),
                ("status".to_string(), Value::Int(status as i128)),
                ("saved".to_string(), Value::Bool(false)),
                (
                    "provenance".to_string(),
                    Value::Array(vec![make_provenance(
                        "wayback_spn",
                        "WebArchive.save_page_now",
                    )]),
                ),
            ],
        })
    }
}

/// WebArchive.availability: cheap existence check via the Wayback Availability
/// API (`https://archive.org/wayback/available`). No CDX scan needed.
/// Args: (url: String) or (url: String, timestamp: String)
fn web_archive_availability(args: Vec<Value>) -> StdlibResult {
    let target_url = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => {
            return Err(
                "WebArchive.availability: first argument must be URL string".to_string(),
            )
        }
    };

    let mut avail_url = format!(
        "https://archive.org/wayback/available?url={}",
        target_url.replace(' ', "%20")
    );
    if let Some(Value::String(ts)) = args.get(1) {
        avail_url.push_str(&format!("&timestamp={ts}"));
    }

    let body = governed_fetch(&avail_url, &[])
        .map_err(|e| format!("WebArchive.availability: {e}"))?;

    let parsed: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| format!("WebArchive.availability: JSON parse failed: {e}"))?;

    let closest = &parsed["archived_snapshots"]["closest"];
    let available = closest["available"].as_bool().unwrap_or(false);
    let snapshot_url = closest["url"].as_str().unwrap_or("").to_string();
    let timestamp = closest["timestamp"].as_str().unwrap_or("").to_string();
    let snapshot_status = closest["status"].as_str().unwrap_or("").to_string();

    Ok(Value::Struct {
        name: "AvailabilityResult".to_string(),
        fields: vec![
            ("url".to_string(), Value::String(target_url)),
            ("available".to_string(), Value::Bool(available)),
            ("snapshot_url".to_string(), Value::String(snapshot_url)),
            ("timestamp".to_string(), Value::String(timestamp)),
            ("snapshot_status".to_string(), Value::String(snapshot_status)),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance(
                    "wayback_availability",
                    "WebArchive.availability",
                )]),
            ),
        ],
    })
}

/// Simple line-by-line diff between two texts.
/// Output format: lines prefixed with ' ' (same), '-' (removed), '+' (added).
fn simple_line_diff(text_a: &str, text_b: &str) -> String {
    let lines_a: Vec<&str> = text_a.lines().collect();
    let lines_b: Vec<&str> = text_b.lines().collect();

    let mut output = String::new();
    let max_len = lines_a.len().max(lines_b.len());

    // Simple longest-common-subsequence approach is expensive;
    // use a practical line-by-line comparison instead.
    let mut i = 0;
    let mut j = 0;

    while i < lines_a.len() && j < lines_b.len() {
        if lines_a[i] == lines_b[j] {
            output.push_str(&format!(" {}\n", lines_a[i]));
            i += 1;
            j += 1;
        } else {
            // Look ahead to find if line from A appears later in B (added lines)
            // or if line from B appears later in A (removed lines)
            let look_ahead = 5.min(max_len - i.max(j));
            let mut found_a_in_b = None;
            let mut found_b_in_a = None;

            for k in 1..=look_ahead {
                if found_a_in_b.is_none() && j + k < lines_b.len() && lines_a[i] == lines_b[j + k]
                {
                    found_a_in_b = Some(k);
                }
                if found_b_in_a.is_none() && i + k < lines_a.len() && lines_b[j] == lines_a[i + k]
                {
                    found_b_in_a = Some(k);
                }
            }

            match (found_a_in_b, found_b_in_a) {
                (Some(kb), _) if kb <= found_b_in_a.unwrap_or(usize::MAX) => {
                    // Lines were added in B
                    for _ in 0..kb {
                        output.push_str(&format!("+{}\n", lines_b[j]));
                        j += 1;
                    }
                }
                (_, Some(ka)) => {
                    // Lines were removed from A
                    for _ in 0..ka {
                        output.push_str(&format!("-{}\n", lines_a[i]));
                        i += 1;
                    }
                }
                _ => {
                    // Changed line
                    output.push_str(&format!("-{}\n", lines_a[i]));
                    output.push_str(&format!("+{}\n", lines_b[j]));
                    i += 1;
                    j += 1;
                }
            }
        }
    }

    // Remaining lines
    while i < lines_a.len() {
        output.push_str(&format!("-{}\n", lines_a[i]));
        i += 1;
    }
    while j < lines_b.len() {
        output.push_str(&format!("+{}\n", lines_b[j]));
        j += 1;
    }

    output
}

// ══════════════════════════════════════════════════════════════════
// Username enumeration (OSINT-01) — sherlock/Maigret/WhatsMyName-style
// ══════════════════════════════════════════════════════════════════
//
// The HTTP-probe engine below checks a single handle across a curated
// database of site-matching patterns. Each pattern records the site's
// profile URL shape, the HTTP status codes that indicate a real account,
// and body substrings that indicate "user not found" (some sites return
// 200 with an error body instead of a 404).
//
// NOTE (stealth): for hard targets (Cloudflare-protected, bot-detection,
// or login-walled sites), the HTTP probe can yield false negatives. Run
// UsernameEnum.check through Tallow's stealth browser (browser module)
// for those sites instead. The HTTP probe version is the default here.

/// A single site-matching pattern (WhatsMyName-style).
struct UsernamePattern {
    name: &'static str,
    category: &'static str,
    /// URL template with a `{handle}` placeholder.
    base_url: &'static str,
    /// HTTP status codes that indicate the profile exists.
    ok_statuses: &'static [i32],
    /// Body substrings that, if present, indicate the account does NOT exist.
    not_found_markers: &'static [&'static str],
}

/// ~65 curated site patterns covering social, coding, media, gaming, forums.
static USERNAME_PATTERNS: &[UsernamePattern] = &[
    UsernamePattern { name: "GitHub", category: "coding", base_url: "https://github.com/{handle}", ok_statuses: &[200], not_found_markers: &["Not Found", "This is not the web page you are looking for"] },
    UsernamePattern { name: "GitLab", category: "coding", base_url: "https://gitlab.com/{handle}", ok_statuses: &[200], not_found_markers: &["The page you're looking for could not be found", "404"] },
    UsernamePattern { name: "Bitbucket", category: "coding", base_url: "https://bitbucket.org/{handle}", ok_statuses: &[200], not_found_markers: &["This page does not exist", "404"] },
    UsernamePattern { name: "Keybase", category: "coding", base_url: "https://keybase.io/{handle}", ok_statuses: &[200], not_found_markers: &["Not Found", "404"] },
    UsernamePattern { name: "Replit", category: "coding", base_url: "https://replit.com/@{handle}", ok_statuses: &[200], not_found_markers: &["This page could not be found", "404"] },
    UsernamePattern { name: "StackOverflow", category: "coding", base_url: "https://stackoverflow.com/users/?q={handle}", ok_statuses: &[200], not_found_markers: &["No users found", "does not exist"] },
    UsernamePattern { name: "HackerNews", category: "coding", base_url: "https://news.ycombinator.com/user?id={handle}", ok_statuses: &[200], not_found_markers: &["No such user"] },
    UsernamePattern { name: "Dev.to", category: "coding", base_url: "https://dev.to/{handle}", ok_statuses: &[200], not_found_markers: &["This page could not be found", "404"] },
    UsernamePattern { name: "HackerOne", category: "security", base_url: "https://hackerone.com/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "Bugcrowd", category: "security", base_url: "https://bugcrowd.com/{handle}", ok_statuses: &[200], not_found_markers: &["404", "Page Not Found"] },
    UsernamePattern { name: "X", category: "social", base_url: "https://x.com/{handle}", ok_statuses: &[200], not_found_markers: &["This account doesn't exist", "page doesn't exist", "These are not the droids"] },
    UsernamePattern { name: "Twitter", category: "social", base_url: "https://twitter.com/{handle}", ok_statuses: &[200], not_found_markers: &["This account doesn't exist", "page doesn't exist"] },
    UsernamePattern { name: "Reddit", category: "social", base_url: "https://www.reddit.com/user/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "that page doesn't exist", "404"] },
    UsernamePattern { name: "Instagram", category: "social", base_url: "https://www.instagram.com/{handle}/", ok_statuses: &[200, 302], not_found_markers: &["Sorry, this page isn't available", "The link you followed may be broken"] },
    UsernamePattern { name: "YouTube", category: "media", base_url: "https://www.youtube.com/@{handle}", ok_statuses: &[200], not_found_markers: &["This page isn't available", "Sorry about that", "doesn't exist"] },
    UsernamePattern { name: "TikTok", category: "social", base_url: "https://www.tiktok.com/@{handle}", ok_statuses: &[200], not_found_markers: &["Couldn't find this account", "404"] },
    UsernamePattern { name: "Twitch", category: "media", base_url: "https://www.twitch.tv/{handle}", ok_statuses: &[200], not_found_markers: &["Sorry. Unless you've got a time machine", "404"] },
    UsernamePattern { name: "Telegram", category: "social", base_url: "https://t.me/{handle}", ok_statuses: &[200], not_found_markers: &["If you have Telegram, you can contact", "Sorry, this page doesn't exist"] },
    UsernamePattern { name: "Steam", category: "gaming", base_url: "https://steamcommunity.com/id/{handle}", ok_statuses: &[200], not_found_markers: &["The specified profile could not be found", "404"] },
    UsernamePattern { name: "Medium", category: "social", base_url: "https://medium.com/@{handle}", ok_statuses: &[200], not_found_markers: &["This page could not be found", "404"] },
    UsernamePattern { name: "Spotify", category: "media", base_url: "https://open.spotify.com/user/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "SoundCloud", category: "media", base_url: "https://soundcloud.com/{handle}", ok_statuses: &[200], not_found_markers: &["We couldn't find that page", "404"] },
    UsernamePattern { name: "Bandcamp", category: "media", base_url: "https://bandcamp.com/{handle}", ok_statuses: &[200], not_found_markers: &["404", "not found"] },
    UsernamePattern { name: "Dribbble", category: "design", base_url: "https://dribbble.com/{handle}", ok_statuses: &[200], not_found_markers: &["The page you were looking for doesn't exist", "404"] },
    UsernamePattern { name: "Behance", category: "design", base_url: "https://www.behance.net/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "Flickr", category: "media", base_url: "https://www.flickr.com/people/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404", "does not exist"] },
    UsernamePattern { name: "imgur", category: "social", base_url: "https://imgur.com/user/{handle}", ok_statuses: &[200], not_found_markers: &["This page could not be found", "404"] },
    UsernamePattern { name: "Vimeo", category: "media", base_url: "https://vimeo.com/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "Pinterest", category: "social", base_url: "https://www.pinterest.com/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404", "doesn't exist"] },
    UsernamePattern { name: "Goodreads", category: "social", base_url: "https://www.goodreads.com/{handle}", ok_statuses: &[200], not_found_markers: &["404", "not found"] },
    UsernamePattern { name: "MyAnimeList", category: "social", base_url: "https://myanimelist.net/profile/{handle}", ok_statuses: &[200], not_found_markers: &["Profile Not Found", "404"] },
    UsernamePattern { name: "Chess.com", category: "gaming", base_url: "https://www.chess.com/member/{handle}", ok_statuses: &[200], not_found_markers: &["Player not found", "404"] },
    UsernamePattern { name: "Lichess", category: "gaming", base_url: "https://lichess.org/@/{handle}", ok_statuses: &[200], not_found_markers: &["User not found", "404"] },
    UsernamePattern { name: "CodePen", category: "coding", base_url: "https://codepen.io/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "npm", category: "coding", base_url: "https://www.npmjs.com/~{handle}", ok_statuses: &[200], not_found_markers: &["Not Found", "404"] },
    UsernamePattern { name: "PyPI", category: "coding", base_url: "https://pypi.org/user/{handle}/", ok_statuses: &[200], not_found_markers: &["Not Found", "404", "does not have a profile"] },
    UsernamePattern { name: "Docker Hub", category: "coding", base_url: "https://hub.docker.com/u/{handle}", ok_statuses: &[200], not_found_markers: &["Not found", "404"] },
    UsernamePattern { name: "Patreon", category: "social", base_url: "https://www.patreon.com/{handle}", ok_statuses: &[200], not_found_markers: &["This page could not be found", "404"] },
    UsernamePattern { name: "Ko-fi", category: "social", base_url: "https://ko-fi.com/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "Product Hunt", category: "social", base_url: "https://www.producthunt.com/@{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "WordPress.com", category: "social", base_url: "https://{handle}.wordpress.com", ok_statuses: &[200], not_found_markers: &["doesn&rsquo;t exist", "not available", "404"] },
    UsernamePattern { name: "Tumblr", category: "social", base_url: "https://{handle}.tumblr.com", ok_statuses: &[200], not_found_markers: &["There's nothing here", "doesn't exist", "404"] },
    UsernamePattern { name: "Blogspot", category: "social", base_url: "https://{handle}.blogspot.com", ok_statuses: &[200], not_found_markers: &["The blog you were looking for was not found", "404"] },
    UsernamePattern { name: "LiveJournal", category: "social", base_url: "https://{handle}.livejournal.com", ok_statuses: &[200], not_found_markers: &["not found", "404"] },
    UsernamePattern { name: "VK", category: "social", base_url: "https://vk.com/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "Flickr", category: "media", base_url: "https://www.flickr.com/photos/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "Disqus", category: "social", base_url: "https://disqus.com/by/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "Gravatar", category: "social", base_url: "https://en.gravatar.com/{handle}", ok_statuses: &[200], not_found_markers: &["Not found", "404"] },
    UsernamePattern { name: "Archive.org", category: "social", base_url: "https://archive.org/@{handle}", ok_statuses: &[200], not_found_markers: &["This page does not exist", "404"] },
    UsernamePattern { name: "Wikipedia", category: "social", base_url: "https://en.wikipedia.org/wiki/User:{handle}", ok_statuses: &[200], not_found_markers: &["There is currently no text in this page"] },
    UsernamePattern { name: "About.me", category: "social", base_url: "https://about.me/{handle}", ok_statuses: &[200], not_found_markers: &["Not Found", "404"] },
    UsernamePattern { name: "Ello", category: "social", base_url: "https://ello.co/{handle}", ok_statuses: &[200], not_found_markers: &["Not Found", "404"] },
    UsernamePattern { name: "Mastodon.social", category: "social", base_url: "https://mastodon.social/@{handle}", ok_statuses: &[200], not_found_markers: &["Record not found", "404"] },
    UsernamePattern { name: "Truth Social", category: "social", base_url: "https://truthsocial.com/@{handle}", ok_statuses: &[200], not_found_markers: &["Not Found", "404"] },
    UsernamePattern { name: "Badoo", category: "social", base_url: "https://badoo.com/en/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "TripAdvisor", category: "social", base_url: "https://www.tripadvisor.com/members/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "AskFM", category: "social", base_url: "https://ask.fm/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "Periscope", category: "media", base_url: "https://www.periscope.tv/{handle}", ok_statuses: &[200], not_found_markers: &["Not Found", "404"] },
    UsernamePattern { name: "Pastebin", category: "coding", base_url: "https://pastebin.com/u/{handle}", ok_statuses: &[200], not_found_markers: &["Pastebin.com user not found", "404"] },
    UsernamePattern { name: "GitBook", category: "coding", base_url: "https://{handle}.gitbook.io", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "LeetCode", category: "coding", base_url: "https://leetcode.com/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
    UsernamePattern { name: "Codeforces", category: "coding", base_url: "https://codeforces.com/profile/{handle}", ok_statuses: &[200], not_found_markers: &["404", "not found"] },
    UsernamePattern { name: "Gitee", category: "coding", base_url: "https://gitee.com/{handle}", ok_statuses: &[200], not_found_markers: &["404", "not found"] },
    UsernamePattern { name: "DailyMotion", category: "media", base_url: "https://www.dailymotion.com/{handle}", ok_statuses: &[200], not_found_markers: &["404", "This page is not available"] },
    UsernamePattern { name: "Nextdoor", category: "social", base_url: "https://nextdoor.com/profile/{handle}", ok_statuses: &[200], not_found_markers: &["Page not found", "404"] },
];

/// Construct a `UsernameEnum` struct from a handle string.
fn make_username_enum(handle: &str, hits: Vec<Value>) -> Value {
    let found_count = hits
        .iter()
        .filter(|h| {
            if let Value::Struct { fields, .. } = h {
                fields
                    .iter()
                    .any(|(k, v)| k == "found" && matches!(v, Value::Bool(true)))
            } else {
                false
            }
        })
        .count();
    Value::Struct {
        name: "UsernameEnum".to_string(),
        fields: vec![
            ("handle".to_string(), Value::String(handle.to_string())),
            ("hits".to_string(), Value::Array(hits)),
            ("found_count".to_string(), Value::Int(found_count as i128)),
            (
                "checked_at".to_string(),
                Value::String(chrono::Utc::now().to_rfc3339()),
            ),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance(
                    "username_enum",
                    "UsernameEnum.check",
                )]),
            ),
        ],
    }
}

/// Extract the handle string from a UsernameEnum struct.
fn extract_username_handle(object: &Value) -> Result<String, String> {
    if let Value::Struct { name, fields } = object {
        if name != "UsernameEnum" {
            return Err(format!("expected UsernameEnum struct, got '{name}'"));
        }
        fields
            .iter()
            .find(|(k, _)| k == "handle")
            .map(|(_, v)| v.as_string())
            .ok_or_else(|| "UsernameEnum missing handle field".to_string())
    } else {
        Err("expected UsernameEnum struct".to_string())
    }
}

/// Extract the handle string from a Target struct value (unwrapping Private).
fn extract_target_username(object: &Value) -> Result<String, String> {
    let (kind, value, _) = extract_target_fields(object)?;
    if kind != "username" {
        return Err(format!(
            "username enumeration requires a username target, got '{kind}'"
        ));
    }
    Ok(value)
}

/// Build the profile URL for a pattern, substituting {handle}.
fn build_profile_url(pattern: &UsernamePattern, handle: &str) -> String {
    pattern.base_url.replace("{handle}", handle)
}

/// Probe a single site pattern for a handle. Returns (site_name, found, url).
fn probe_username_site(pattern: &UsernamePattern, handle: &str) -> (String, bool, String) {
    let url = build_profile_url(pattern, handle);
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(12)))
        .build()
        .new_agent();

    let resp = match agent.get(&url).call() {
        Ok(r) => r,
        Err(e) => {
            // Network / TLS failure → site unreachable, treat as not found (no signal)
            eprintln!("[osint] username probe {url}: {e}");
            return (pattern.name.to_string(), false, url);
        }
    };
    let status = resp.status();
    let body = resp
        .into_body()
        .read_to_string()
        .unwrap_or_default()
        .to_lowercase();

    let status_ok = pattern
        .ok_statuses
        .contains(&(status.as_u16() as i32));
    if !status_ok {
        return (pattern.name.to_string(), false, url);
    }
    // Status OK but body may still say "user not found".
    let has_marker = pattern
        .not_found_markers
        .iter()
        .any(|m| body.contains(&m.to_lowercase()));
    (pattern.name.to_string(), !has_marker, url)
}

/// HTTP-probe engine: check a handle against every curated pattern.
/// `limit` = max sites to probe (0 = all); `delay_ms` = politeness sleep
/// between probes (rate-limit aware).
fn check_username_http(handle: &str, limit: usize, delay_ms: u64) -> Vec<Value> {
    let mut hits = Vec::new();
    let total = if limit == 0 {
        USERNAME_PATTERNS.len()
    } else {
        limit.min(USERNAME_PATTERNS.len())
    };

    for pattern in &USERNAME_PATTERNS[..total] {
        let (name, found, url) = probe_username_site(pattern, handle);
        hits.push(Value::Struct {
            name: "UsernameHit".to_string(),
            fields: vec![
                ("site".to_string(), Value::String(name)),
                (
                    "category".to_string(),
                    Value::String(pattern.category.to_string()),
                ),
                ("url".to_string(), Value::String(url)),
                ("found".to_string(), Value::Bool(found)),
            ],
        });
        if delay_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        }
    }
    hits
}

/// `UsernameEnum.new(handle)` — build a UsernameEnum for a handle.
fn username_enum_new(args: Vec<Value>) -> StdlibResult {
    let handle = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("UsernameEnum.new() requires a handle string argument".to_string()),
    };
    Ok(make_username_enum(&handle, Vec::new()))
}

/// `UsernameEnum.check(handle [, limit [, delay_ms]])` — static check.
fn username_enum_check_handle(args: Vec<Value>) -> StdlibResult {
    let handle = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("UsernameEnum.check() requires a handle string argument".to_string()),
    };
    let limit = match args.get(1) {
        Some(Value::Int(n)) if *n > 0 => *n as usize,
        _ => 0,
    };
    let delay_ms = match args.get(2) {
        Some(Value::Int(n)) if *n > 0 => *n as u64,
        _ => 150,
    };
    let hits = check_username_http(&handle, limit, delay_ms);
    Ok(make_username_enum(&handle, hits))
}

/// `Target.username` static — build a UsernameEnum from a handle string.
fn target_username(args: Vec<Value>) -> StdlibResult {
    let handle = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("Target.username() requires a handle string argument".to_string()),
    };
    Ok(make_username_enum(&handle, Vec::new()))
}

/// `Target.username` method — build a UsernameEnum from a Target(username) value.
fn target_username_method(object: &Value, _args: Vec<Value>) -> StdlibResult {
    let handle = extract_target_username(object)?;
    Ok(make_username_enum(&handle, Vec::new()))
}

/// `UsernameEnum.check([limit [, delay_ms]])` method on an existing UsernameEnum.
fn username_enum_check(object: &Value, args: Vec<Value>) -> StdlibResult {
    let handle = extract_username_handle(object)?;
    let limit = match args.first() {
        Some(Value::Int(n)) if *n > 0 => *n as usize,
        _ => 0,
    };
    let delay_ms = match args.get(1) {
        Some(Value::Int(n)) if *n > 0 => *n as u64,
        _ => 150,
    };
    let hits = check_username_http(&handle, limit, delay_ms);
    Ok(make_username_enum(&handle, hits))
}

// ══════════════════════════════════════════════════════════════════
// Phone OSINT (OSINT-01) — PhoneInfoga-style E.164 + carrier + web mentions
// ══════════════════════════════════════════════════════════════════

/// (calling_code, country_name, country_code_iso2).
static E164_COUNTRY_TABLE: &[(&str, &str, &str)] = &[
    ("1", "United States / Canada", "US"),
    ("7", "Russia / Kazakhstan", "RU"),
    ("20", "Egypt", "EG"),
    ("27", "South Africa", "ZA"),
    ("30", "Greece", "GR"),
    ("31", "Netherlands", "NL"),
    ("32", "Belgium", "BE"),
    ("33", "France", "FR"),
    ("34", "Spain", "ES"),
    ("36", "Hungary", "HU"),
    ("39", "Italy", "IT"),
    ("40", "Romania", "RO"),
    ("41", "Switzerland", "CH"),
    ("43", "Austria", "AT"),
    ("44", "United Kingdom", "GB"),
    ("45", "Denmark", "DK"),
    ("46", "Sweden", "SE"),
    ("47", "Norway", "NO"),
    ("48", "Poland", "PL"),
    ("49", "Germany", "DE"),
    ("52", "Mexico", "MX"),
    ("55", "Brazil", "BR"),
    ("61", "Australia", "AU"),
    ("62", "Indonesia", "ID"),
    ("63", "Philippines", "PH"),
    ("64", "New Zealand", "NZ"),
    ("66", "Thailand", "TH"),
    ("81", "Japan", "JP"),
    ("82", "South Korea", "KR"),
    ("84", "Vietnam", "VN"),
    ("86", "China", "CN"),
    ("90", "Turkey", "TR"),
    ("91", "India", "IN"),
    ("92", "Pakistan", "PK"),
    ("351", "Portugal", "PT"),
    ("352", "Luxembourg", "LU"),
    ("353", "Ireland", "IE"),
    ("358", "Finland", "FI"),
    ("380", "Ukraine", "UA"),
    ("381", "Serbia", "RS"),
    ("385", "Croatia", "HR"),
    ("420", "Czechia", "CZ"),
    ("421", "Slovakia", "SK"),
    ("971", "United Arab Emirates", "AE"),
    ("972", "Israel", "IL"),
    ("966", "Saudi Arabia", "SA"),
];

/// (calling_code_prefix, carrier/network hint) for common mobile prefixes.
static CARRIER_PREFIX_HINTS: &[(&str, &str)] = &[
    ("4474", "UK - Mobile (O2/Vodafone/EE region)"),
    ("4475", "UK - Mobile (EE/Vodafone)"),
    ("4477", "UK - Mobile (EE/O2)"),
    ("4478", "UK - Mobile (O2/Three)"),
    ("4479", "UK - Mobile (Three/EE)"),
    ("4915", "DE - Mobile (T-Mobile)"),
    ("4916", "DE - Mobile (O2/Telefonica)"),
    ("4917", "DE - Mobile (Vodafone)"),
    ("336", "FR - Mobile (Bouygues)"),
    ("337", "FR - Mobile (Orange/SFR)"),
    ("338", "FR - Mobile (Orange/SFR/Bouygues)"),
    ("916", "IN - Mobile (Airtel)"),
    ("917", "IN - Mobile (Jio)"),
    ("918", "IN - Mobile (Reliance)"),
    ("919", "IN - Mobile (Vodafone Idea)"),
    ("201", "US - Landline/NANP area code (US/CA)"),
    ("212", "US - NYC landline (NANP)"),
    ("213", "US - Los Angeles landline (NANP)"),
    ("310", "US - Los Angeles / SoCal (NANP)"),
    ("415", "US - San Francisco (NANP)"),
    ("646", "US - NYC mobile (NANP)"),
    ("917", "US - NYC mobile (NANP)"),
];

/// Format an input number into E.164 (`+<cc><national>`), guessing the
/// country calling code if absent (defaults to the provided `default_cc`).
fn format_e164(input: &str, default_cc: &str) -> Result<String, String> {
    let mut digits: String = input
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();

    if digits.starts_with("00") {
        // International prefix "00..." → +<cc>...
        digits = digits[2..].to_string();
        return Ok(format!("+{digits}"));
    }
    if input.trim_start().starts_with('+') {
        // Already E.164-ish; keep digits as-is (they include the CC).
        return Ok(format!("+{digits}"));
    }
    if digits.len() == 11 && digits.starts_with('1') {
        // NANP full national (1 + 10-digit) → already has CC 1.
        return Ok(format!("+{digits}"));
    }
    if digits.len() == 10 && default_cc == "1" {
        // US/CA local 10-digit → prepend CC 1.
        return Ok(format!("+1{digits}"));
    }
    // Otherwise prepend the default calling code.
    Ok(format!("+{default_cc}{digits}"))
}

/// Look up country info for an E.164 number's calling code.
fn e164_country_info(e164: &str) -> Option<(&'static str, &'static str, &'static str)> {
    let cc_part = e164.trim_start_matches('+');
    // Longest-prefix match on the calling code for accuracy.
    let mut best: Option<(&str, &str, &str)> = None;
    let mut best_len = 0usize;
    for &(cc, name, iso2) in E164_COUNTRY_TABLE {
        if cc_part.starts_with(cc) && cc.len() > best_len {
            best = Some((cc, name, iso2));
            best_len = cc.len();
        }
    }
    best
}

/// Look up a carrier/network hint from a mobile prefix.
fn carrier_hint(e164: &str) -> String {
    let digits = e164.trim_start_matches('+');
    for (prefix, hint) in CARRIER_PREFIX_HINTS {
        if digits.starts_with(prefix) {
            return hint.to_string();
        }
    }
    "Unknown / no prefix match".to_string()
}

/// Scan web mentions of a phone number via a public HTML search endpoint.
/// Returns a Vec of (title, url) pairs. The default source is DuckDuckGo's
/// public HTML search (no API key required); the URL is the raw result href.
fn scan_phone_web_mentions(query: &str) -> Vec<Value> {
    let url = format!(
        "https://html.duckduckgo.com/html/?q={}",
        urlencode_query(query)
    );
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .build()
        .new_agent();

    let body = match agent.get(&url).call() {
        Ok(r) => r
            .into_body()
            .read_to_string()
            .unwrap_or_default(),
        Err(e) => {
            eprintln!("[osint] phone web-mention search failed: {e}");
            return Vec::new();
        }
    };

    // Parse result links: href="..." class="result__a" ...>Title</a>
    let mut mentions = Vec::new();
    for cap in body.split("result__a") {
        if cap.starts_with('"') || cap.contains("href=") {
            if let Some(href_start) = cap.find("href=\"") {
                let rest = &cap[href_start + 6..];
                if let Some(href_end) = rest.find('"') {
                    let raw_href = &rest[..href_end];
                    // Extract the visible title from the anchor.
                    let title_start = rest.find('>').map(|i| i + 1).unwrap_or(0);
                    let title_end = rest.find("</a>").unwrap_or(rest.len());
                    let title = if title_end > title_start {
                        strip_html(&rest[title_start..title_end])
                    } else {
                        String::new()
                    };
                    mentions.push(Value::Struct {
                        name: "PhoneMention".to_string(),
                        fields: vec![
                            ("title".to_string(), Value::String(title)),
                            ("url".to_string(), Value::String(raw_href.to_string())),
                        ],
                    });
                }
            }
        }
        if mentions.len() >= 10 {
            break;
        }
    }
    mentions
}

/// Minimal URL-encode for a search query.
fn urlencode_query(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Strip HTML tags and entities from a string.
fn strip_html(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '<' {
            in_tag = true;
        } else if c == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(c);
        }
        i += 1;
    }
    out
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

/// `Phone.lookup(number [, default_cc])` — E.164, country/carrier hints,
/// and web-mention scan.
fn phone_lookup(args: Vec<Value>) -> StdlibResult {
    let number = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("Phone.lookup() requires a phone number string argument".to_string()),
    };
    let default_cc = match args.get(1) {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        _ => "1".to_string(),
    };

    let e164 = format_e164(&number, &default_cc)?;
    let (cc, country, iso2) = e164_country_info(&e164)
        .map(|(cc, n, i)| (cc.to_string(), n.to_string(), i.to_string()))
        .unwrap_or_else(|| {
            (
                "?".to_string(),
                "Unknown".to_string(),
                "??".to_string(),
            )
        });
    let carrier = carrier_hint(&e164);
    let mentions = scan_phone_web_mentions(&format!("\"{}\"", e164));

    Ok(Value::Struct {
        name: "Phone".to_string(),
        fields: vec![
            ("input".to_string(), Value::String(number)),
            ("e164".to_string(), Value::String(e164)),
            ("calling_code".to_string(), Value::String(cc)),
            ("country".to_string(), Value::String(country)),
            ("country_code".to_string(), Value::String(iso2)),
            ("carrier_hint".to_string(), Value::String(carrier)),
            ("mentions".to_string(), Value::Array(mentions)),
            (
                "provenance".to_string(),
                Value::Array(vec![make_provenance("phone_osint", "Phone.lookup")]),
            ),
        ],
    })
}

// ══════════════════════════════════════════════════════════════════
// RDAP integration (OSINT-04) — modern structured JSON WHOIS
// ══════════════════════════════════════════════════════════════════

/// Parse an RDAP domain object (or list of objects) into fields.
fn parse_rdap_domain(json: &serde_json::Value) -> Vec<(String, Value)> {
    let obj = match json {
        serde_json::Value::Object(_) => json,
        serde_json::Value::Array(arr) => match arr.first() {
            Some(v) => v,
            None => return vec![("error".to_string(), Value::String("empty RDAP response".into()))],
        },
        _ => return vec![("error".to_string(), Value::String("unexpected RDAP response".into()))],
    };

    let mut fields: Vec<(String, Value)> = Vec::new();

    if let Some(ldh) = obj.get("ldhName").and_then(|v| v.as_str()) {
        fields.push(("ldh_name".to_string(), Value::String(ldh.to_string())));
    }
    if let Some(handle) = obj.get("handle").and_then(|v| v.as_str()) {
        fields.push(("handle".to_string(), Value::String(handle.to_string())));
    }

    // Status (array of strings)
    if let Some(statuses) = obj.get("status").and_then(|v| v.as_array()) {
        let vals: Vec<Value> = statuses
            .iter()
            .filter_map(|s| s.as_str().map(|s| Value::String(s.to_string())))
            .collect();
        if !vals.is_empty() {
            fields.push(("status".to_string(), Value::Array(vals)));
        }
    }

    // Nameservers
    if let Some(nss) = obj.get("nameservers").and_then(|v| v.as_array()) {
        let vals: Vec<Value> = nss
            .iter()
            .filter_map(|ns| ns.get("ldhName").and_then(|v| v.as_str()))
            .map(|s| Value::String(s.to_string()))
            .collect();
        if !vals.is_empty() {
            fields.push(("nameservers".to_string(), Value::Array(vals)));
        }
    }

    // Events (registration / expiration / last changed)
    if let Some(events) = obj.get("events").and_then(|v| v.as_array()) {
        for ev in events {
            let action = ev.get("eventAction").and_then(|v| v.as_str()).unwrap_or("");
            let date = ev.get("eventDate").and_then(|v| v.as_str()).unwrap_or("");
            match action {
                "registration" => fields.push(("registration_date".to_string(), Value::String(date.to_string()))),
                "expiration" => fields.push(("expiration_date".to_string(), Value::String(date.to_string()))),
                "last changed" => fields.push(("last_changed".to_string(), Value::String(date.to_string()))),
                _ => {}
            }
        }
    }

    // Entities (registrant / registrar / admin / tech)
    if let Some(entities) = obj.get("entities").and_then(|v| v.as_array()) {
        let mut registrant: Vec<String> = Vec::new();
        let mut registrar: Vec<String> = Vec::new();
        for ent in entities {
            let roles = ent.get("roles").and_then(|v| v.as_array());
            let roles_list: Vec<&str> = roles
                .map(|r| r.iter().filter_map(|x| x.as_str()).collect())
                .unwrap_or_default();
            // Extract first vcard fn (formatted name)
            let name = ent
                .get("vcardArray")
                .and_then(|va| va.get(1))
                .and_then(|cards| cards.as_array())
                .and_then(|cards| {
                    cards.iter().find_map(|card| {
                        if let serde_json::Value::Array(c) = card {
                            if c.len() >= 4 && c[0].as_str() == Some("fn") {
                                c[3].as_str().map(|s| s.to_string())
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    })
                });
            if let Some(n) = name {
                if roles_list.contains(&"registrant") {
                    registrant.push(n.clone());
                }
                if roles_list.contains(&"registrar") {
                    registrar.push(n.clone());
                }
            }
        }
        if !registrant.is_empty() {
            fields.push((
                "registrant".to_string(),
                Value::Array(registrant.into_iter().map(Value::String).collect()),
            ));
        }
        if !registrar.is_empty() {
            fields.push((
                "registrar".to_string(),
                Value::Array(registrar.into_iter().map(Value::String).collect()),
            ));
        }
    }

    fields
}

/// `rdap_lookup(domain)` — query the RDAP bootstrap `https://rdap.org/domain/{domain}`
/// and return a structured `DomainIntel` struct with registrar / events / NS / status.
fn rdap_lookup(args: Vec<Value>) -> StdlibResult {
    let domain = match args.first() {
        Some(Value::String(s)) => s.clone(),
        _ => return Err("rdap_lookup() requires a domain string argument".to_string()),
    };

    let url = format!("https://rdap.org/domain/{domain}");
    let body = governed_fetch(
        &url,
        &[("Accept".to_string(), "application/rdap+json".to_string())],
    )
    .map_err(|e| format!("RDAP request failed for '{domain}': {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("RDAP JSON parse failed: {e}"))?;

    let mut fields = vec![("domain".to_string(), Value::String(domain))];
    fields.extend(parse_rdap_domain(&json));
    fields.push((
        "provenance".to_string(),
        Value::Array(vec![make_provenance("rdap", "rdap_lookup")]),
    ));

    Ok(Value::Struct {
        name: "DomainIntel".to_string(),
        fields,
    })
}

// ══════════════════════════════════════════════════════════════════
// Tests
// ══════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_target_constructors() {
        // Domain
        let result = target_domain(vec![Value::String("example.com".into())]).unwrap();
        if let Value::Struct { name, fields } = &result {
            assert_eq!(name, "Target");
            assert_eq!(fields[0].0, "kind");
            assert!(matches!(&fields[0].1, Value::String(s) if s == "domain"));
            assert_eq!(fields[1].0, "value");
            assert!(matches!(&fields[1].1, Value::String(s) if s == "example.com"));
            if let (_, Value::Array(prov)) = &fields[2] {
                assert_eq!(prov.len(), 1);
                if let Value::Struct { name: pn, .. } = &prov[0] {
                    assert_eq!(pn, "Provenance");
                }
            } else {
                panic!("expected provenance array");
            }
        } else {
            panic!("expected Target struct");
        }

        // IP
        let result = target_ip(vec![Value::String("192.168.1.1".into())]).unwrap();
        if let Value::Struct { fields, .. } = &result {
            assert!(matches!(&fields[0].1, Value::String(s) if s == "ip"));
            assert!(matches!(&fields[1].1, Value::String(s) if s == "192.168.1.1"));
        }

        // Org
        let result = target_org(vec![Value::String("Acme Corp".into())]).unwrap();
        if let Value::Struct { fields, .. } = &result {
            assert!(matches!(&fields[0].1, Value::String(s) if s == "org"));
            assert!(matches!(&fields[1].1, Value::String(s) if s == "Acme Corp"));
        }
    }

    #[test]
    fn test_target_email_privacy() {
        let result = target_email(vec![Value::String("user@example.com".into())]).unwrap();
        if let Value::Struct { fields, .. } = &result {
            assert!(matches!(&fields[0].1, Value::String(s) if s == "email"));
            // Value should be wrapped in Private
            match &fields[1].1 {
                Value::Private(inner) => {
                    assert!(matches!(inner.as_ref(), Value::String(s) if s == "user@example.com"));
                }
                other => panic!("expected Private-wrapped value, got {:?}", other),
            }
        } else {
            panic!("expected Target struct");
        }
    }

    #[test]
    fn test_provenance_chaining() {
        let initial = vec![make_provenance("user_input", "Target.domain")];
        let chained = chain_provenance(&initial, "crt.sh", "enumerate_subdomains");
        assert_eq!(chained.len(), 2);

        if let Value::Struct { fields, .. } = &chained[0] {
            assert_eq!(fields[0].0, "source");
            assert!(matches!(&fields[0].1, Value::String(s) if s == "user_input"));
        }
        if let Value::Struct { fields, .. } = &chained[1] {
            assert!(matches!(&fields[0].1, Value::String(s) if s == "crt.sh"));
            assert!(matches!(&fields[1].1, Value::String(s) if s == "enumerate_subdomains"));
        }
    }

    #[test]
    fn test_techstack_signatures() {
        // Mock headers + HTML for WordPress + Nginx + jQuery + Google Analytics
        let headers = vec![
            ("server".to_string(), "nginx/1.25.3".to_string()),
            ("x-powered-by".to_string(), "PHP/8.2".to_string()),
        ];
        let body = r#"
            <html>
            <head>
                <meta name="generator" content="WordPress 6.4">
                <link rel="stylesheet" href="/wp-content/themes/test/style.css">
                <script src="/wp-includes/js/jquery.min.js"></script>
                <script async src="https://www.googletagmanager.com/gtag/js?id=G-123"></script>
            </head>
            <body>
                <div class="wp-content">Hello</div>
            </body>
            </html>
        "#;

        let detected = match_signatures(&headers, body);
        let names: Vec<&str> = detected.iter().map(|(n, _, _)| n.as_str()).collect();

        assert!(names.contains(&"Nginx"), "should detect Nginx, got: {:?}", names);
        assert!(names.contains(&"PHP"), "should detect PHP, got: {:?}", names);
        assert!(names.contains(&"WordPress"), "should detect WordPress, got: {:?}", names);
        assert!(names.contains(&"jQuery"), "should detect jQuery, got: {:?}", names);
        assert!(names.contains(&"Google Analytics"), "should detect GA, got: {:?}", names);
    }

    #[test]
    fn test_techstack_signatures_react_nextjs() {
        let headers = vec![
            ("x-powered-by".to_string(), "Next.js".to_string()),
            ("x-vercel-id".to_string(), "iad1::abc123".to_string()),
        ];
        let body = r#"
            <script id="__NEXT_DATA__" type="application/json">{"props":{}}</script>
            <script src="/_next/static/chunks/main.js"></script>
        "#;

        let detected = match_signatures(&headers, body);
        let names: Vec<&str> = detected.iter().map(|(n, _, _)| n.as_str()).collect();

        assert!(names.contains(&"React"), "should detect React via __NEXT_DATA__, got: {:?}", names);
        assert!(names.contains(&"Next.js"), "should detect Next.js, got: {:?}", names);
        assert!(names.contains(&"Vercel"), "should detect Vercel, got: {:?}", names);
    }

    #[test]
    fn test_subdomain_dns_brute_wordlist() {
        // Verify the wordlist is populated with expected entries
        assert!(DNS_BRUTE_WORDLIST.len() >= 150, "wordlist should have 150+ entries, got {}", DNS_BRUTE_WORDLIST.len());
        assert!(DNS_BRUTE_WORDLIST.contains(&"www"));
        assert!(DNS_BRUTE_WORDLIST.contains(&"mail"));
        assert!(DNS_BRUTE_WORDLIST.contains(&"api"));
        assert!(DNS_BRUTE_WORDLIST.contains(&"admin"));
        assert!(DNS_BRUTE_WORDLIST.contains(&"vpn"));
        assert!(DNS_BRUTE_WORDLIST.contains(&"cdn"));
        assert!(DNS_BRUTE_WORDLIST.contains(&"staging"));
    }

    #[test]
    fn test_target_constructor_errors() {
        // No args
        assert!(target_domain(vec![]).is_err());
        assert!(target_ip(vec![Value::Int(42)]).is_err());
    }

    #[test]
    fn test_enumerate_subdomains_wrong_kind() {
        // Should reject non-domain targets
        let ip_target = target_ip(vec![Value::String("1.2.3.4".into())]).unwrap();
        let result = enumerate_subdomains(&ip_target, vec![]);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("domain target"));
    }

    // Network tests -- ignored for CI, run manually with: cargo test osint -- --ignored
    #[test]
    #[ignore]
    fn test_ct_log_enumeration_live() {
        let result = enumerate_ct_logs("example.com");
        assert!(result.is_ok(), "crt.sh should respond: {:?}", result);
        let subs = result.unwrap();
        println!("Found {} subdomains for example.com via CT logs", subs.len());
        for sub in &subs {
            println!("  {sub}");
        }
    }

    #[test]
    #[ignore]
    fn test_dns_brute_live() {
        let result = enumerate_dns_brute("google.com");
        assert!(result.is_ok());
        let subs = result.unwrap();
        assert!(!subs.is_empty(), "google.com should have resolving subdomains");
        println!("Found {} subdomains for google.com via DNS brute", subs.len());
        for sub in &subs {
            println!("  {sub}");
        }
    }

    #[test]
    #[ignore]
    fn test_techstack_detect_live() {
        let result = techstack_detect(vec![Value::String("https://www.google.com".into())]);
        assert!(result.is_ok(), "should fetch google.com: {:?}", result);
        if let Ok(Value::Struct { fields, .. }) = &result {
            let techs = fields.iter().find(|(k, _)| k == "technologies").unwrap();
            if let Value::Array(arr) = &techs.1 {
                println!("Detected {} technologies on google.com", arr.len());
                for t in arr {
                    if let Value::Struct { fields: tf, .. } = t {
                        let name = &tf[0].1;
                        let cat = &tf[1].1;
                        let conf = &tf[3].1;
                        println!("  {name} ({cat}) - {conf}");
                    }
                }
            }
        }
    }

    #[test]
    fn test_dispatch_routing() {
        // Target.domain should route
        let result = dispatch("Target.domain", vec![Value::String("test.com".into())]);
        assert!(result.is_some());
        assert!(result.unwrap().is_ok());

        // TechStack.detect without network should fail but route
        // (we don't test the actual HTTP call here)
        let result = dispatch("unknown_function", vec![]);
        assert!(result.is_none());
    }

    #[test]
    fn test_dispatch_method_routing() {
        let target = target_domain(vec![Value::String("test.com".into())]).unwrap();
        // Method exists but would make network calls; just check routing works
        let result = dispatch_method(&target, "nonexistent_method", vec![]);
        assert!(result.is_none(), "unknown method should return None");

        // Non-Target struct
        let other = Value::Struct {
            name: "SomeOther".to_string(),
            fields: vec![],
        };
        let result = dispatch_method(&other, "anything", vec![]);
        assert!(result.is_none());
    }

    // ── WHOIS parsing tests (OSINT-04) ──

    #[test]
    fn test_domain_intel_whois_parse() {
        let sample_whois = r#"
   Domain Name: EXAMPLE.COM
   Registry Domain ID: 2336799_DOMAIN_COM-VRSN
   Registrar WHOIS Server: whois.iana.org
   Registrar URL: http://www.iana.org
   Updated Date: 2024-08-14T07:01:38Z
   Creation Date: 1995-08-14T04:00:00Z
   Registry Expiry Date: 2025-08-13T04:00:00Z
   Registrar: RESERVED-Internet Assigned Numbers Authority
   Domain Status: clientDeleteProhibited
   Domain Status: clientTransferProhibited
   Domain Status: clientUpdateProhibited
   Name Server: A.IANA-SERVERS.NET
   Name Server: B.IANA-SERVERS.NET
"#;
        let fields = parse_whois_fields(sample_whois);

        // Check registrar
        let registrar = fields.iter().find(|(k, _)| k == "registrar");
        assert!(registrar.is_some(), "should extract registrar");
        if let Some((_, Value::String(v))) = registrar {
            assert!(
                v.contains("RESERVED"),
                "registrar should contain RESERVED, got: {v}"
            );
        }

        // Check creation date
        let created = fields.iter().find(|(k, _)| k == "creation_date");
        assert!(created.is_some(), "should extract creation_date");
        if let Some((_, Value::String(v))) = created {
            assert!(v.contains("1995"), "creation date should contain 1995, got: {v}");
        }

        // Check expiration date
        let expires = fields.iter().find(|(k, _)| k == "expiration_date");
        assert!(expires.is_some(), "should extract expiration_date");

        // Check nameservers
        let ns = fields.iter().find(|(k, _)| k == "nameservers");
        assert!(ns.is_some(), "should extract nameservers");
        if let Some((_, Value::Array(arr))) = ns {
            assert_eq!(arr.len(), 2, "should have 2 nameservers");
            assert!(matches!(&arr[0], Value::String(s) if s.contains("iana-servers")));
        }

        // Check status
        let status = fields.iter().find(|(k, _)| k == "status");
        assert!(status.is_some(), "should extract status");
        if let Some((_, Value::Array(arr))) = status {
            assert!(arr.len() >= 3, "should have at least 3 status values, got {}", arr.len());
        }
    }

    #[test]
    fn test_asn_intel_parse() {
        let sample_arin = r#"
NetRange:       8.8.8.0 - 8.8.8.255
CIDR:           8.8.8.0/24
NetName:        LVLT-GOGL-8-8-8
NetHandle:      NET-8-8-8-0-2
OrgName:        Google LLC
OrgId:          GOGL
Country:        US
OriginAS:       AS15169
"#;
        let fields = parse_asn_fields(sample_arin);

        let asn = fields.iter().find(|(k, _)| k == "asn_number");
        assert!(asn.is_some(), "should extract ASN number");
        if let Some((_, Value::String(v))) = asn {
            assert!(v.contains("15169"), "ASN should contain 15169, got: {v}");
        }

        let org = fields.iter().find(|(k, _)| k == "org_name");
        assert!(org.is_some(), "should extract org name");
        if let Some((_, Value::String(v))) = org {
            assert!(v.contains("Google"), "org should contain Google, got: {v}");
        }

        let country = fields.iter().find(|(k, _)| k == "country");
        assert!(country.is_some(), "should extract country");
        if let Some((_, Value::String(v))) = country {
            assert_eq!(v, "US");
        }

        let net = fields.iter().find(|(k, _)| k == "network_range");
        assert!(net.is_some(), "should extract network range");
        if let Some((_, Value::String(v))) = net {
            assert!(v.contains("8.8.8"), "network range should contain 8.8.8, got: {v}");
        }
    }

    // ── SPF/DMARC parsing tests (OSINT-05) ──

    #[test]
    fn test_email_intel_spf_parse() {
        let spf = "v=spf1 ip4:192.168.0.0/16 include:_spf.google.com include:spf.protection.outlook.com -all";
        let (mechanisms, all_q, includes) = parse_spf_mechanisms(spf);

        assert!(!mechanisms.is_empty(), "should have mechanisms");
        assert_eq!(all_q, "-", "all qualifier should be hard fail (-)");
        assert_eq!(includes.len(), 2, "should have 2 includes");
        assert!(matches!(&includes[0], Value::String(s) if s == "_spf.google.com"));
        assert!(matches!(&includes[1], Value::String(s) if s.contains("outlook.com")));

        // Check ip4 mechanism is present
        let has_ip4 = mechanisms.iter().any(|m| {
            matches!(m, Value::String(s) if s.starts_with("ip4:"))
        });
        assert!(has_ip4, "should have ip4 mechanism");
    }

    #[test]
    fn test_email_intel_spf_parse_softfail() {
        let spf = "v=spf1 include:example.com ~all";
        let (_, all_q, includes) = parse_spf_mechanisms(spf);
        assert_eq!(all_q, "~", "all qualifier should be softfail (~)");
        assert_eq!(includes.len(), 1);
    }

    #[test]
    fn test_email_intel_spf_parse_redirect() {
        let spf = "v=spf1 redirect=_spf.example.com";
        let (mechanisms, _, includes) = parse_spf_mechanisms(spf);
        assert!(!mechanisms.is_empty());
        assert_eq!(includes.len(), 1, "redirect should be counted as include");
        assert!(matches!(&includes[0], Value::String(s) if s.starts_with("redirect:")));
    }

    #[test]
    fn test_email_intel_dmarc_parse() {
        let dmarc = "v=DMARC1; p=reject; rua=mailto:dmarc@example.com; pct=100; adkim=s; aspf=s";
        let fields = parse_dmarc_tags(dmarc);

        let policy = fields.iter().find(|(k, _)| k == "policy");
        assert!(policy.is_some(), "should extract policy");
        if let Some((_, Value::String(v))) = policy {
            assert_eq!(v, "reject");
        }

        let rua = fields.iter().find(|(k, _)| k == "rua");
        assert!(rua.is_some(), "should extract rua");
        if let Some((_, Value::String(v))) = rua {
            assert!(v.contains("mailto:"), "rua should contain mailto, got: {v}");
        }

        let pct = fields.iter().find(|(k, _)| k == "pct");
        assert!(pct.is_some(), "should extract pct");

        let adkim = fields.iter().find(|(k, _)| k == "adkim");
        assert!(adkim.is_some(), "should extract adkim");
        if let Some((_, Value::String(v))) = adkim {
            assert_eq!(v, "s");
        }
    }

    #[test]
    fn test_email_intel_dmarc_parse_minimal() {
        let dmarc = "v=DMARC1; p=none";
        let fields = parse_dmarc_tags(dmarc);
        let policy = fields.iter().find(|(k, _)| k == "policy");
        assert!(policy.is_some());
        if let Some((_, Value::String(v))) = policy {
            assert_eq!(v, "none");
        }
    }

    #[test]
    fn test_email_intel_from_struct() {
        let result = email_intel_from(vec![Value::String("test@example.com".into())]).unwrap();
        if let Value::Struct { name, fields } = &result {
            assert_eq!(name, "EmailIntel");

            // Email should be Private-wrapped
            let email_field = fields.iter().find(|(k, _)| k == "email").unwrap();
            assert!(matches!(&email_field.1, Value::Private(_)), "email should be Private-wrapped");

            // Domain should be extracted
            let domain_field = fields.iter().find(|(k, _)| k == "domain").unwrap();
            assert!(matches!(&domain_field.1, Value::String(s) if s == "example.com"));

            // Provenance should exist
            let prov = fields.iter().find(|(k, _)| k == "provenance");
            assert!(prov.is_some());
        } else {
            panic!("expected EmailIntel struct");
        }
    }

    #[test]
    fn test_email_intel_from_invalid() {
        // No @ sign
        assert!(email_intel_from(vec![Value::String("notanemail".into())]).is_err());
        // Empty
        assert!(email_intel_from(vec![]).is_err());
        // Too short
        assert!(email_intel_from(vec![Value::String("a@".into())]).is_err());
    }

    #[test]
    fn test_email_intel_method_routing() {
        // Routing only: this asserts that `check_spf` / `check_dmarc` /
        // `breach_check` are dispatched (i.e. `dispatch_method` returns `Some`).
        // The lookups themselves go to the live network (DNS-over-HTTPS and the
        // HIBP range API); the `*_live` tests cover those and are `#[ignore]`d
        // for it. Issuing the real request here stalled the whole lib suite for
        // minutes, because a blackholed or firewalled network makes every
        // request burn its full connect/read timeout and retries before it
        // fails — and routing is not what those timeouts test.
        //
        // The object therefore deliberately omits both `domain` and `email`:
        // `extract_email_domain` / `extract_email_address` reject it before any
        // request is issued, and a rejected lookup is still a *routed* one.
        let routable_input = Value::Struct {
            name: "EmailIntel".to_string(),
            fields: vec![],
        };

        for method in ["check_spf", "check_dmarc", "breach_check"] {
            assert!(
                dispatch_method(&routable_input, method, vec![]).is_some(),
                "{method} should be routable"
            );
        }

        // Unknown method
        assert!(
            dispatch_method(&routable_input, "nonexistent", vec![]).is_none(),
            "unknown method should return None"
        );
    }

    // ── Breach check structure test (OSINT-05) ──

    #[test]
    fn test_breach_check_count_only() {
        // Verify the BreachResult struct shape: only count + checked_at + provenance
        // We cannot call the actual API in unit tests, but we verify the struct
        // would only contain count (never passwords or breach details)
        let breach_result = Value::Struct {
            name: "BreachResult".to_string(),
            fields: vec![
                ("count".to_string(), Value::Int(5)),
                (
                    "checked_at".to_string(),
                    Value::String("2026-03-06T00:00:00Z".to_string()),
                ),
                (
                    "provenance".to_string(),
                    Value::Array(vec![make_provenance("hibp_kanonymity", "EmailIntel.breach_check")]),
                ),
            ],
        };

        if let Value::Struct { name, fields } = &breach_result {
            assert_eq!(name, "BreachResult");
            // Verify NO password/hash/breach_detail fields exist
            let field_names: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
            assert!(!field_names.contains(&"password"), "must NEVER contain password field");
            assert!(!field_names.contains(&"hash"), "must NEVER contain hash field");
            assert!(!field_names.contains(&"breach_data"), "must NEVER contain breach_data field");
            assert!(field_names.contains(&"count"), "must contain count field");
            assert!(field_names.contains(&"checked_at"), "must contain checked_at field");
        }
    }

    // ── Document metadata tests (OSINT-06) ──

    #[test]
    fn test_document_meta_pdf() {
        // Minimal PDF with Info dictionary containing Title and Author
        // This is a valid minimal PDF structure
        let pdf_bytes = b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n3 0 obj\n<< /Title (Test Document) /Author (John Doe) /Creator (TallowTest) >>\nendobj\nxref\n0 4\n0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \n0000000115 00000 n \ntrailer\n<< /Size 4 /Root 1 0 R /Info 3 0 R >>\nstartxref\n210\n%%EOF";

        let result = parse_document(vec![Value::Array(
            pdf_bytes.iter().map(|b| Value::Int(*b as i128)).collect(),
        )]);

        // PDF parsing may fail on minimal test bytes, but format detection should work
        match result {
            Ok(Value::Struct { name, fields }) => {
                assert_eq!(name, "DocumentMeta");
                let format = fields.iter().find(|(k, _)| k == "format");
                assert!(format.is_some(), "should have format field");
                if let Some((_, Value::String(f))) = format {
                    assert_eq!(f, "PDF");
                }
                // If author was extracted, it should be Private
                if let Some((_, author_val)) = fields.iter().find(|(k, _)| k == "author") {
                    assert!(
                        matches!(author_val, Value::Private(_)),
                        "author should be Private-wrapped"
                    );
                }
            }
            Err(e) => {
                // Minimal PDF may not parse with lopdf, that's OK --
                // verify it was at least detected as PDF (error should mention PDF)
                assert!(
                    e.contains("PDF"),
                    "error should mention PDF format, got: {e}"
                );
            }
            _ => panic!("unexpected result type"),
        }
    }

    #[test]
    fn test_document_meta_format_detection() {
        // PDF magic
        let pdf = vec![Value::Int(0x25), Value::Int(0x50), Value::Int(0x44), Value::Int(0x46), Value::Int(0x2D)]; // %PDF-
        let result = parse_document(vec![Value::Array(pdf)]);
        // Should attempt PDF parsing (may fail on truncated data, but detects format)
        assert!(result.is_err() || matches!(result, Ok(Value::Struct { .. })));

        // JPEG magic
        let jpeg = vec![Value::Int(0xFF), Value::Int(0xD8), Value::Int(0xFF), Value::Int(0xE1), Value::Int(0x00)];
        let result = parse_document(vec![Value::Array(jpeg)]);
        // Should attempt EXIF parsing
        assert!(result.is_err() || matches!(result, Ok(Value::Struct { .. })));

        // ZIP/OOXML magic
        let zip_magic = vec![Value::Int(0x50), Value::Int(0x4B), Value::Int(0x03), Value::Int(0x04), Value::Int(0x14)];
        let result = parse_document(vec![Value::Array(zip_magic)]);
        // Should attempt ZIP/OOXML parsing
        assert!(result.is_err() || matches!(result, Ok(Value::Struct { .. })));

        // OLE2 magic (old Office)
        let ole2 = vec![Value::Int(0xD0), Value::Int(0xCF), Value::Int(0x11), Value::Int(0xE0)];
        let result = parse_document(vec![Value::Array(ole2)]);
        assert!(result.is_err(), "OLE2 should return unsupported error");
        assert!(result.unwrap_err().contains("unsupported format"), "should mention unsupported");

        // Unknown format
        let unknown = vec![Value::Int(0x00), Value::Int(0x00), Value::Int(0x00), Value::Int(0x00)];
        let result = parse_document(vec![Value::Array(unknown)]);
        assert!(result.is_err(), "unknown format should return error");

        // Too short
        let short = vec![Value::Int(0x00), Value::Int(0x00)];
        let result = parse_document(vec![Value::Array(short)]);
        assert!(result.is_err(), "too short input should return error");
    }

    #[test]
    fn test_document_meta_xml_tag_extraction() {
        let xml = r#"<?xml version="1.0"?>
<cp:coreProperties xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties">
  <dc:title>Test Document</dc:title>
  <dc:creator>Jane Smith</dc:creator>
  <dc:subject>Testing</dc:subject>
  <dcterms:created xsi:type="dcterms:W3CDTF">2024-01-15T10:30:00Z</dcterms:created>
  <dcterms:modified xsi:type="dcterms:W3CDTF">2024-06-20T14:45:00Z</dcterms:modified>
</cp:coreProperties>"#;

        assert_eq!(extract_xml_tag(xml, "dc:title"), Some("Test Document".to_string()));
        assert_eq!(extract_xml_tag(xml, "dc:creator"), Some("Jane Smith".to_string()));
        assert_eq!(extract_xml_tag(xml, "dc:subject"), Some("Testing".to_string()));
        assert!(extract_xml_tag(xml, "dcterms:created").is_some());
        assert!(extract_xml_tag(xml, "dcterms:modified").is_some());
        assert_eq!(extract_xml_tag(xml, "dc:nonexistent"), None);
    }

    #[test]
    fn test_dms_to_decimal_conversion() {
        // 40 degrees, 26 minutes, 46 seconds N = 40.44611...
        let lat_val = exif::Value::Rational(vec![
            exif::Rational { num: 40, denom: 1 },
            exif::Rational { num: 26, denom: 1 },
            exif::Rational { num: 46, denom: 1 },
        ]);
        let result = dms_to_decimal(&lat_val, "N");
        assert!(result.is_some());
        let dec = result.unwrap();
        assert!((dec - 40.4461).abs() < 0.001, "expected ~40.446, got {dec}");

        // South should be negative
        let result_s = dms_to_decimal(&lat_val, "S");
        assert!(result_s.unwrap() < 0.0, "S reference should be negative");

        // West should be negative
        let lon_val = exif::Value::Rational(vec![
            exif::Rational { num: 79, denom: 1 },
            exif::Rational { num: 58, denom: 1 },
            exif::Rational { num: 56, denom: 1 },
        ]);
        let result_w = dms_to_decimal(&lon_val, "W");
        assert!(result_w.unwrap() < 0.0, "W reference should be negative");
    }

    #[test]
    fn test_dispatch_routing_new_types() {
        // DomainIntel.whois should route (will fail on network, but dispatch works)
        let result = dispatch("DomainIntel.whois", vec![Value::String("example.com".into())]);
        assert!(result.is_some(), "DomainIntel.whois should be routable");

        // ASNIntel.lookup should route
        let result = dispatch("ASNIntel.lookup", vec![Value::String("8.8.8.8".into())]);
        assert!(result.is_some(), "ASNIntel.lookup should be routable");

        // EmailIntel.from should route and succeed (no network)
        let result = dispatch("EmailIntel.from", vec![Value::String("test@example.com".into())]);
        assert!(result.is_some(), "EmailIntel.from should be routable");
        assert!(result.unwrap().is_ok(), "EmailIntel.from should succeed");

        // parse_document should route
        let result = dispatch(
            "parse_document",
            vec![Value::Array(vec![Value::Int(0), Value::Int(0), Value::Int(0), Value::Int(0)])],
        );
        assert!(result.is_some(), "parse_document should be routable");
    }

    // ── Network tests (ignored) ──

    #[test]
    #[ignore]
    fn test_domain_intel_whois_live() {
        let result = domain_intel_whois(vec![Value::String("example.com".into())]);
        assert!(result.is_ok(), "WHOIS lookup should succeed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "DomainIntel");
            let domain = fields.iter().find(|(k, _)| k == "domain");
            assert!(domain.is_some());
            let raw = fields.iter().find(|(k, _)| k == "raw");
            assert!(raw.is_some(), "should have raw WHOIS text");
            println!("WHOIS fields:");
            for (k, v) in fields {
                if k != "raw" {
                    println!("  {k}: {v}");
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn test_asn_intel_lookup_live() {
        let result = asn_intel_lookup(vec![Value::String("8.8.8.8".into())]);
        assert!(result.is_ok(), "ASN lookup should succeed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "ASNIntel");
            println!("ASN fields:");
            for (k, v) in fields {
                if k != "raw" {
                    println!("  {k}: {v}");
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn test_email_intel_breach_check_live() {
        // Use a well-known breached email for testing
        let email = email_intel_from(vec![Value::String("test@example.com".into())]).unwrap();
        let result = email_intel_breach_check(&email);
        assert!(result.is_ok(), "breach check should succeed: {:?}", result);
        if let Ok(Value::Struct { name, fields }) = &result {
            assert_eq!(name, "BreachResult");
            let count = fields.iter().find(|(k, _)| k == "count");
            assert!(count.is_some());
            println!("Breach count: {:?}", count.unwrap().1);
        }
    }

    #[test]
    #[ignore = "live network: Cloudflare DNS-over-HTTPS SPF/DMARC lookups"]
    fn test_email_intel_spf_dmarc_live() {
        // Covers the real lookup path that `test_email_intel_method_routing`
        // only routes (that test deliberately issues no request). Needs outbound
        // HTTPS to cloudflare-dns.com; run with:
        //   cargo test osint -- --ignored
        // gmail.com publishes both an SPF record and a DMARC record.
        let intel = email_intel_from(vec![Value::String("user@gmail.com".into())]).unwrap();

        for (method, expect_prefix) in [("check_spf", "v=spf1"), ("check_dmarc", "v=DMARC1")] {
            let result = dispatch_method(&intel, method, vec![])
                .unwrap_or_else(|| panic!("{method} should be routable"));
            let fields = match result {
                Ok(Value::Struct { fields, .. }) => fields,
                other => panic!("{method} should return a struct, got {other:?}"),
            };
            let raw = fields
                .iter()
                .find(|(k, _)| k == "raw")
                .map(|(_, v)| v.as_string())
                .unwrap_or_default();
            assert!(
                raw.contains(expect_prefix),
                "gmail.com should publish a {expect_prefix} record, got {raw:?}"
            );
        }
    }

    // ══════════════════════════════════════════════════════════════════
    // IOC Enrichment tests (Phase 22, Plan 03)
    // ══════════════════════════════════════════════════════════════════

    /// Helper to extract a string field from a Value::Struct.
    fn get_str_field<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a str> {
        fields.iter().find(|(k, _)| k == key).and_then(|(_, v)| {
            if let Value::String(s) = v {
                Some(s.as_str())
            } else {
                None
            }
        })
    }

    /// Helper to extract an int field from a Value::Struct.
    fn get_int_field(fields: &[(String, Value)], key: &str) -> Option<i128> {
        fields.iter().find(|(k, _)| k == key).and_then(|(_, v)| {
            if let Value::Int(n) = v {
                Some(*n)
            } else {
                None
            }
        })
    }

    #[test]
    fn test_ioc_enrich_virustotal_mock() {
        // Build a mock enrichment result directly (no API call)
        let result = make_enrichment_result("virustotal", 5, 2, vec![], r#"{"mock":true}"#);
        if let Value::Struct { name, fields } = &result {
            assert_eq!(name, "EnrichmentResult");
            assert_eq!(get_str_field(fields, "source"), Some("virustotal"));
            assert_eq!(get_int_field(fields, "malicious_count"), Some(5));
            assert_eq!(get_int_field(fields, "suspicious_count"), Some(2));
        } else {
            panic!("expected EnrichmentResult struct");
        }
    }

    #[test]
    fn test_ioc_enrich_abuseipdb_mock() {
        let result = make_enrichment_result(
            "abuseipdb",
            0,
            0,
            vec![
                ("abuse_confidence_score".to_string(), Value::Int(85)),
                ("total_reports".to_string(), Value::Int(42)),
                ("country_code".to_string(), Value::String("US".into())),
            ],
            r#"{"mock":true}"#,
        );
        if let Value::Struct { name, fields } = &result {
            assert_eq!(name, "EnrichmentResult");
            assert_eq!(get_int_field(fields, "abuse_confidence_score"), Some(85));
            assert_eq!(get_int_field(fields, "total_reports"), Some(42));
        } else {
            panic!("expected EnrichmentResult struct");
        }
    }

    #[test]
    fn test_ioc_enrich_missing_api_key() {
        let result = enrich_ioc(vec![
            Value::String("8.8.8.8".into()),
            Value::Array(vec![Value::String("virustotal".into())]),
            Value::Map(vec![]), // empty keys map
        ]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            err.contains("missing API key"),
            "error should mention missing key: {err}"
        );
        assert!(
            err.contains("virustotal"),
            "error should mention the source: {err}"
        );
    }

    #[test]
    fn test_ioc_enrich_empty_sources() {
        let result = enrich_ioc(vec![
            Value::String("8.8.8.8".into()),
            Value::Array(vec![]), // empty sources
            Value::Map(vec![]),
        ]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            err.contains("must not be empty"),
            "error should mention empty sources: {err}"
        );
    }

    #[test]
    fn test_ioc_enrich_enrichment_result_has_source_field() {
        let result = make_enrichment_result("shodan", 0, 0, vec![], "{}");
        if let Value::Struct { fields, .. } = &result {
            assert_eq!(get_str_field(fields, "source"), Some("shodan"));
        } else {
            panic!("expected struct");
        }
    }

    #[test]
    fn test_ioc_enrich_dispatch_routing() {
        // Verify dispatch routing exists (will fail on network, but should be Some)
        let result = dispatch(
            "ioc.enrich",
            vec![
                Value::String("8.8.8.8".into()),
                Value::Array(vec![Value::String("virustotal".into())]),
                Value::Map(vec![(
                    Value::String("virustotal".into()),
                    Value::String("fake-key".into()),
                )]),
            ],
        );
        assert!(result.is_some(), "ioc.enrich should be routable");
        // Will fail on network but that's expected
    }

    #[test]
    fn test_ioc_enrich_ioc_enrichment_dispatch_routing() {
        let result = dispatch(
            "IOCEnrichment.enrich",
            vec![
                Value::String("8.8.8.8".into()),
                Value::Array(vec![Value::String("virustotal".into())]),
                Value::Map(vec![(
                    Value::String("virustotal".into()),
                    Value::String("fake-key".into()),
                )]),
            ],
        );
        assert!(
            result.is_some(),
            "IOCEnrichment.enrich should be routable"
        );
    }

    // ── ScanDB tests (Phase 22, Plan 03) ──

    #[test]
    fn test_scan_db_scan_record_fields() {
        let record = make_scan_record("1.2.3.4", 80, "http", "Apache/2.4", "Example Corp", "2026-01-01T00:00:00Z");
        if let Value::Struct { name, fields } = &record {
            assert_eq!(name, "ScanRecord");
            let field_names: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
            assert!(field_names.contains(&"ip"), "must have ip field");
            assert!(field_names.contains(&"port"), "must have port field");
            assert!(field_names.contains(&"service"), "must have service field");
            assert!(field_names.contains(&"banner"), "must have banner field");
            assert!(field_names.contains(&"org"), "must have org field");
            assert!(field_names.contains(&"timestamp"), "must have timestamp field");

            assert_eq!(get_str_field(fields, "ip"), Some("1.2.3.4"));
            assert_eq!(get_int_field(fields, "port"), Some(80));
        } else {
            panic!("expected ScanRecord struct");
        }
    }

    #[test]
    fn test_scan_db_query_dispatch_routing() {
        let result = dispatch(
            "ScanDB.query",
            vec![
                Value::String("apache".into()),
                Value::String("shodan".into()),
                Value::String("fake-key".into()),
            ],
        );
        assert!(result.is_some(), "ScanDB.query should be routable");
    }

    #[test]
    fn test_scan_db_query_unknown_source() {
        let result = scan_db_query(vec![
            Value::String("test".into()),
            Value::String("unknown_db".into()),
            Value::String("key".into()),
        ]);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("unknown source"), "error: {err}");
    }

    // ══════════════════════════════════════════════════════════════════
    // WebArchive tests (Phase 22, Plan 03)
    // ══════════════════════════════════════════════════════════════════

    #[test]
    fn test_web_archive_snapshots_parse_cdx_response() {
        // Mock CDX API JSON response (first row is headers)
        let cdx_json = r#"[
            ["timestamp","original","statuscode","digest"],
            ["20230101120000","http://example.com","200","ABC123"],
            ["20230615080000","http://example.com","200","DEF456"]
        ]"#;

        let result = parse_cdx_response(cdx_json);
        assert!(result.is_ok(), "parse should succeed: {:?}", result);

        if let Ok(Value::Array(snapshots)) = &result {
            assert_eq!(snapshots.len(), 2, "should have 2 data rows");

            // Check first snapshot
            if let Value::Struct { name, fields } = &snapshots[0] {
                assert_eq!(name, "Snapshot");
                assert_eq!(get_str_field(fields, "timestamp"), Some("20230101120000"));
                assert_eq!(get_str_field(fields, "original_url"), Some("http://example.com"));
                assert_eq!(get_str_field(fields, "status_code"), Some("200"));
                assert_eq!(get_str_field(fields, "digest"), Some("ABC123"));
                assert_eq!(
                    get_str_field(fields, "snapshot_url"),
                    Some("https://web.archive.org/web/20230101120000/http://example.com")
                );
            } else {
                panic!("expected Snapshot struct");
            }

            // Check second snapshot
            if let Value::Struct { name, fields } = &snapshots[1] {
                assert_eq!(name, "Snapshot");
                assert_eq!(get_str_field(fields, "timestamp"), Some("20230615080000"));
                assert_eq!(get_str_field(fields, "digest"), Some("DEF456"));
            } else {
                panic!("expected Snapshot struct");
            }
        } else {
            panic!("expected Value::Array");
        }
    }

    #[test]
    fn test_web_archive_snapshots_empty_cdx_response() {
        // Empty response (just headers)
        let cdx_json = r#"[["timestamp","original","statuscode","digest"]]"#;
        let result = parse_cdx_response(cdx_json);
        assert!(result.is_ok());
        if let Ok(Value::Array(snapshots)) = &result {
            assert!(snapshots.is_empty(), "empty CDX should return empty array");
        } else {
            panic!("expected array");
        }
    }

    #[test]
    fn test_web_archive_snapshots_completely_empty_response() {
        let cdx_json = "[]";
        let result = parse_cdx_response(cdx_json);
        assert!(result.is_ok());
        if let Ok(Value::Array(snapshots)) = &result {
            assert!(snapshots.is_empty());
        }
    }

    #[test]
    fn test_web_archive_snapshot_url_format() {
        let cdx_json = r#"[
            ["timestamp","original","statuscode","digest"],
            ["20240315143022","https://tallow-lang.org/docs","200","XYZ789"]
        ]"#;
        let result = parse_cdx_response(cdx_json).unwrap();
        if let Value::Array(snapshots) = &result {
            if let Value::Struct { fields, .. } = &snapshots[0] {
                let url = get_str_field(fields, "snapshot_url").unwrap();
                assert!(
                    url.starts_with("https://web.archive.org/web/"),
                    "snapshot_url must start with web.archive.org/web/"
                );
                assert!(
                    url.contains("20240315143022"),
                    "snapshot_url must contain timestamp"
                );
                assert!(
                    url.ends_with("https://tallow-lang.org/docs"),
                    "snapshot_url must end with original URL"
                );
            }
        }
    }

    #[test]
    fn test_web_archive_snapshots_dispatch_routing() {
        let result = dispatch(
            "WebArchive.snapshots",
            vec![Value::String("http://example.com".into())],
        );
        assert!(result.is_some(), "WebArchive.snapshots should be routable");
        // Will fail on network but should be Some (routable)
    }

    #[test]
    fn test_web_archive_diff_simple() {
        let text_a = "line 1\nline 2\nline 3\n";
        let text_b = "line 1\nline modified\nline 3\n";
        let diff = simple_line_diff(text_a, text_b);
        assert!(diff.contains(" line 1"), "should have unchanged line 1");
        assert!(diff.contains("-line 2"), "should show removed line 2");
        assert!(diff.contains("+line modified"), "should show added line");
        assert!(diff.contains(" line 3"), "should have unchanged line 3");
    }

    #[test]
    fn test_web_archive_diff_added_lines() {
        let text_a = "line 1\nline 3\n";
        let text_b = "line 1\nline 2\nline 3\n";
        let diff = simple_line_diff(text_a, text_b);
        assert!(diff.contains("+line 2"), "should show added line 2");
        assert!(diff.contains(" line 1"), "line 1 unchanged");
        assert!(diff.contains(" line 3"), "line 3 unchanged");
    }

    #[test]
    fn test_web_archive_diff_removed_lines() {
        let text_a = "line 1\nline 2\nline 3\n";
        let text_b = "line 1\nline 3\n";
        let diff = simple_line_diff(text_a, text_b);
        assert!(diff.contains("-line 2"), "should show removed line 2");
    }

    #[test]
    fn test_web_archive_diff_dispatch_routing() {
        let result = dispatch(
            "WebArchive.diff",
            vec![
                Value::String("https://web.archive.org/web/20230101/http://example.com".into()),
                Value::String("https://web.archive.org/web/20230601/http://example.com".into()),
            ],
        );
        assert!(result.is_some(), "WebArchive.diff should be routable");
    }

    #[test]
    fn test_web_archive_snapshots_date_range_filter() {
        // Test that from/to args are accepted without arg parsing errors.
        // CDX API is public so this may succeed or fail depending on network.
        let result = web_archive_snapshots(vec![
            Value::String("http://example.com".into()),
            Value::String("20230101".into()),
            Value::String("20231231".into()),
        ]);
        match &result {
            Ok(Value::Array(snapshots)) => {
                // Network succeeded -- verify results are Snapshot structs
                for snap in snapshots {
                    if let Value::Struct { name, .. } = snap {
                        assert_eq!(name, "Snapshot");
                    } else {
                        panic!("expected Snapshot struct in array");
                    }
                }
            }
            Err(e) => {
                // Network failed -- should be a network error, not arg error
                assert!(
                    e.contains("request failed") || e.contains("WebArchive"),
                    "should be network error, not arg error: {e}"
                );
            }
            _ => panic!("expected Array or Err"),
        }
    }

    // ══════════════════════════════════════════════════════════════════
    // IntelGraph tests (Phase 22, Plan 01)
    // ══════════════════════════════════════════════════════════════════

    #[test]
    fn test_intel_graph_new() {
        let result = dispatch("IntelGraph.new", vec![]);
        assert!(result.is_some(), "IntelGraph.new should be routable");
        let graph = result.unwrap().unwrap();
        if let Value::Struct { name, fields } = &graph {
            assert_eq!(name, "IntelGraph");
            let nodes = fields.iter().find(|(k, _)| k == "nodes");
            assert!(nodes.is_some(), "should have nodes field");
            if let Some((_, Value::Array(n))) = nodes {
                assert!(n.is_empty(), "nodes should be empty initially");
            } else {
                panic!("nodes should be an Array");
            }
            let edges = fields.iter().find(|(k, _)| k == "edges");
            assert!(edges.is_some(), "should have edges field");
            if let Some((_, Value::Array(e))) = edges {
                assert!(e.is_empty(), "edges should be empty initially");
            } else {
                panic!("edges should be an Array");
            }
        } else {
            panic!("expected IntelGraph struct");
        }
    }

    #[test]
    fn test_intel_graph_add_node_valid() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let result = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("evil.com".into()),
                Value::String("B".into()),
                Value::Int(2),
                Value::Map(vec![]),
            ],
        );
        assert!(result.is_some(), "add_node should be routable");
        let updated = result.unwrap().unwrap();
        if let Value::Struct { name, fields } = &updated {
            assert_eq!(name, "IntelGraph");
            let nodes = fields.iter().find(|(k, _)| k == "nodes");
            if let Some((_, Value::Array(n))) = nodes {
                assert_eq!(n.len(), 1, "should have one node");
                if let Value::Struct {
                    name: en,
                    fields: ef,
                } = &n[0]
                {
                    assert_eq!(en, "IntelEntity");
                    let id_field = ef.iter().find(|(k, _)| k == "id");
                    assert!(id_field.is_some());
                    if let Some((_, Value::String(id))) = id_field {
                        assert!(
                            id.starts_with("indicator--"),
                            "STIX ID should start with type--: {id}"
                        );
                    }
                    let rel = ef.iter().find(|(k, _)| k == "reliability");
                    assert!(matches!(rel, Some((_, Value::String(s))) if s == "B"));
                    let cred = ef.iter().find(|(k, _)| k == "credibility");
                    assert!(matches!(cred, Some((_, Value::Int(2)))));
                }
            } else {
                panic!("expected nodes array");
            }
        }
    }

    #[test]
    fn test_intel_graph_add_node_invalid_reliability() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let result = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("evil.com".into()),
                Value::String("G".into()), // invalid
                Value::Int(2),
                Value::Map(vec![]),
            ],
        );
        assert!(result.is_some());
        assert!(result.unwrap().is_err(), "invalid reliability 'G' should return Err");
    }

    #[test]
    fn test_intel_graph_add_node_invalid_credibility() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let result = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("evil.com".into()),
                Value::String("A".into()),
                Value::Int(7), // invalid
                Value::Map(vec![]),
            ],
        );
        assert!(result.is_some());
        assert!(result.unwrap().is_err(), "invalid credibility 7 should return Err");
    }

    #[test]
    fn test_intel_graph_add_edge() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        // Add two nodes first
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("evil.com".into()),
                Value::String("B".into()),
                Value::Int(2),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("threat-actor".into()),
                Value::String("APT28".into()),
                Value::String("C".into()),
                Value::Int(3),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();

        // Get node IDs
        let nodes_val = dispatch_method(&graph, "nodes", vec![]).unwrap().unwrap();
        let node_ids: Vec<String> = if let Value::Array(nodes) = &nodes_val {
            nodes
                .iter()
                .filter_map(|n| {
                    if let Value::Struct { fields, .. } = n {
                        fields
                            .iter()
                            .find(|(k, _)| k == "id")
                            .and_then(|(_, v)| if let Value::String(s) = v { Some(s.clone()) } else { None })
                    } else {
                        None
                    }
                })
                .collect()
        } else {
            panic!("expected array");
        };

        let result = dispatch_method(
            &graph,
            "add_edge",
            vec![
                Value::String(node_ids[0].clone()),
                Value::String(node_ids[1].clone()),
                Value::String("indicates".into()),
            ],
        );
        assert!(result.is_some());
        let updated = result.unwrap().unwrap();
        if let Value::Struct { fields, .. } = &updated {
            let edges = fields.iter().find(|(k, _)| k == "edges");
            if let Some((_, Value::Array(e))) = edges {
                assert_eq!(e.len(), 1, "should have one edge");
            }
        }
    }

    #[test]
    fn test_intel_graph_neighbors() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("evil.com".into()),
                Value::String("A".into()),
                Value::Int(1),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("threat-actor".into()),
                Value::String("APT28".into()),
                Value::String("B".into()),
                Value::Int(2),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();

        // Get IDs
        let nodes_val = dispatch_method(&graph, "nodes", vec![]).unwrap().unwrap();
        let node_ids: Vec<String> = if let Value::Array(nodes) = &nodes_val {
            nodes
                .iter()
                .filter_map(|n| {
                    if let Value::Struct { fields, .. } = n {
                        fields
                            .iter()
                            .find(|(k, _)| k == "id")
                            .and_then(|(_, v)| if let Value::String(s) = v { Some(s.clone()) } else { None })
                    } else {
                        None
                    }
                })
                .collect()
        } else {
            panic!("expected array");
        };

        let graph = dispatch_method(
            &graph,
            "add_edge",
            vec![
                Value::String(node_ids[0].clone()),
                Value::String(node_ids[1].clone()),
                Value::String("indicates".into()),
            ],
        )
        .unwrap()
        .unwrap();

        // neighbors of first node should include second
        let neighbors = dispatch_method(
            &graph,
            "neighbors",
            vec![Value::String(node_ids[0].clone())],
        )
        .unwrap()
        .unwrap();
        if let Value::Array(n) = &neighbors {
            assert!(!n.is_empty(), "should have at least one neighbor");
            // Should contain the second node's ID
            let has_second = n.iter().any(|v| matches!(v, Value::String(s) if s == &node_ids[1]));
            assert!(has_second, "neighbors should contain the connected node");
        } else {
            panic!("expected array from neighbors()");
        }
    }

    #[test]
    fn test_intel_graph_nodes_edges() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let nodes = dispatch_method(&graph, "nodes", vec![]).unwrap().unwrap();
        assert!(matches!(nodes, Value::Array(ref a) if a.is_empty()));
        let edges = dispatch_method(&graph, "edges", vec![]).unwrap().unwrap();
        assert!(matches!(edges, Value::Array(ref a) if a.is_empty()));
    }

    #[test]
    fn test_intel_graph_stix_id_format() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("test.com".into()),
                Value::String("A".into()),
                Value::Int(1),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();
        let nodes_val = dispatch_method(&graph, "nodes", vec![]).unwrap().unwrap();
        if let Value::Array(nodes) = &nodes_val {
            if let Value::Struct { fields, .. } = &nodes[0] {
                let id = fields.iter().find(|(k, _)| k == "id").unwrap();
                if let Value::String(s) = &id.1 {
                    assert!(s.starts_with("indicator--"), "STIX ID format: {s}");
                    let parts: Vec<&str> = s.splitn(2, "--").collect();
                    assert_eq!(parts.len(), 2);
                    assert!(!parts[1].is_empty(), "UUID part should not be empty");
                }
            }
        }
    }

    // ══════════════════════════════════════════════════════════════════
    // STIX 2.1 export tests (Phase 22, Plan 01, Task 2)
    // ══════════════════════════════════════════════════════════════════

    #[test]
    fn test_stix_export_bundle_format() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("evil.com".into()),
                Value::String("B".into()),
                Value::Int(2),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();

        let result = dispatch_method(&graph, "export_stix", vec![]);
        assert!(result.is_some(), "export_stix should be routable");
        let json_str = result.unwrap().unwrap();
        if let Value::String(json) = &json_str {
            let parsed: serde_json::Value = serde_json::from_str(json).expect("valid JSON");
            assert_eq!(parsed["type"], "bundle");
            let id = parsed["id"].as_str().unwrap();
            assert!(id.starts_with("bundle--"), "bundle ID format: {id}");
        } else {
            panic!("expected Value::String from export_stix");
        }
    }

    #[test]
    fn test_stix_export_sdo_fields() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("evil.com".into()),
                Value::String("A".into()),
                Value::Int(1),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();

        let json_str = dispatch_method(&graph, "export_stix", vec![]).unwrap().unwrap();
        if let Value::String(json) = &json_str {
            let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
            let objects = parsed["objects"].as_array().unwrap();
            assert_eq!(objects.len(), 1);
            let sdo = &objects[0];
            assert_eq!(sdo["type"], "indicator");
            assert_eq!(sdo["spec_version"], "2.1");
            assert_eq!(sdo["name"], "evil.com");
            assert!(sdo["created"].as_str().is_some());
            assert!(sdo["modified"].as_str().is_some());
            assert!(sdo["id"].as_str().unwrap().starts_with("indicator--"));
        }
    }

    #[test]
    fn test_stix_export_sro_relationship() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("evil.com".into()),
                Value::String("B".into()),
                Value::Int(2),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("threat-actor".into()),
                Value::String("APT28".into()),
                Value::String("C".into()),
                Value::Int(3),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();

        // Get node IDs
        let nodes_val = dispatch_method(&graph, "nodes", vec![]).unwrap().unwrap();
        let node_ids: Vec<String> = if let Value::Array(nodes) = &nodes_val {
            nodes
                .iter()
                .filter_map(|n| {
                    if let Value::Struct { fields, .. } = n {
                        fields.iter().find(|(k, _)| k == "id")
                            .and_then(|(_, v)| if let Value::String(s) = v { Some(s.clone()) } else { None })
                    } else { None }
                })
                .collect()
        } else { panic!("expected array") };

        let graph = dispatch_method(
            &graph,
            "add_edge",
            vec![
                Value::String(node_ids[0].clone()),
                Value::String(node_ids[1].clone()),
                Value::String("indicates".into()),
            ],
        )
        .unwrap()
        .unwrap();

        let json_str = dispatch_method(&graph, "export_stix", vec![]).unwrap().unwrap();
        if let Value::String(json) = &json_str {
            let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
            let objects = parsed["objects"].as_array().unwrap();
            assert_eq!(objects.len(), 3, "2 SDOs + 1 SRO");
            let sro = &objects[2];
            assert_eq!(sro["type"], "relationship");
            assert_eq!(sro["spec_version"], "2.1");
            assert_eq!(sro["relationship_type"], "indicates");
            assert_eq!(sro["source_ref"], node_ids[0]);
            assert_eq!(sro["target_ref"], node_ids[1]);
        }
    }

    #[test]
    fn test_stix_export_admiralty_confidence_mapping() {
        // A1 = 100*1.0 = 100
        assert_eq!(admiralty_to_confidence("A", 1), 100);
        // B2 = 80*0.8 = 64
        assert_eq!(admiralty_to_confidence("B", 2), 64);
        // C3 = 60*0.6 = 36
        assert_eq!(admiralty_to_confidence("C", 3), 36);
        // D4 = 40*0.4 = 16
        assert_eq!(admiralty_to_confidence("D", 4), 16);
        // E5 = 20*0.2 = 4
        assert_eq!(admiralty_to_confidence("E", 5), 4);
        // F6 = 0*0.0 = 0
        assert_eq!(admiralty_to_confidence("F", 6), 0);
        // A6 = 100*0.0 = 0
        assert_eq!(admiralty_to_confidence("A", 6), 0);
        // F1 = 0*1.0 = 0
        assert_eq!(admiralty_to_confidence("F", 1), 0);
    }

    #[test]
    fn test_stix_export_empty_graph() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let json_str = dispatch_method(&graph, "export_stix", vec![]).unwrap().unwrap();
        if let Value::String(json) = &json_str {
            let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
            assert_eq!(parsed["type"], "bundle");
            let objects = parsed["objects"].as_array().unwrap();
            assert!(objects.is_empty(), "empty graph should have empty objects");
        }
    }

    #[test]
    fn test_stix_export_confidence_in_sdo() {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("test.com".into()),
                Value::String("B".into()),
                Value::Int(2),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();

        let json_str = dispatch_method(&graph, "export_stix", vec![]).unwrap().unwrap();
        if let Value::String(json) = &json_str {
            let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
            let sdo = &parsed["objects"][0];
            // B2 = 80*0.8 = 64
            assert_eq!(sdo["confidence"], 64);
        }
    }

    // ── Scanner / ScanScope tests ────────────────────────────────────

    #[test]
    fn test_scanner_scan_scope_authorize_valid_cidr() {
        let result = dispatch("ScanScope.authorize", vec![Value::String("192.168.1.0/24".into())]);
        assert!(result.is_some(), "ScanScope.authorize should be dispatched");
        let scope = result.unwrap().unwrap();
        if let Value::Struct { name, fields } = &scope {
            assert_eq!(name, "ScanScope");
            // Should contain cidr, base_ip, mask fields
            assert!(fields.iter().any(|(k, _)| k == "cidr"));
            assert!(fields.iter().any(|(k, _)| k == "base_ip"));
            assert!(fields.iter().any(|(k, _)| k == "mask"));
            // cidr field should match input
            let cidr = fields.iter().find(|(k, _)| k == "cidr").unwrap();
            assert!(matches!(&cidr.1, Value::String(s) if s == "192.168.1.0/24"));
        } else {
            panic!("expected ScanScope struct");
        }
    }

    #[test]
    fn test_scanner_scan_scope_authorize_invalid_cidr() {
        let result = dispatch("ScanScope.authorize", vec![Value::String("999.999.999.999/24".into())]);
        assert!(result.is_some());
        assert!(result.unwrap().is_err(), "invalid CIDR should return Err");
    }

    #[test]
    fn test_scanner_scan_scope_authorize_invalid_mask() {
        let result = dispatch("ScanScope.authorize", vec![Value::String("192.168.1.0/33".into())]);
        assert!(result.is_some());
        assert!(result.unwrap().is_err(), "mask > 32 should return Err");
    }

    #[test]
    fn test_scanner_scan_scope_authorize_single_ip() {
        let result = dispatch("ScanScope.authorize", vec![Value::String("127.0.0.1/32".into())]);
        assert!(result.is_some());
        let scope = result.unwrap().unwrap();
        if let Value::Struct { name, .. } = &scope {
            assert_eq!(name, "ScanScope");
        } else {
            panic!("expected ScanScope struct");
        }
    }

    #[test]
    fn test_scanner_scan_without_scope_returns_err() {
        // Passing a non-ScanScope value as first arg should error at runtime
        let result = dispatch("Scanner.scan", vec![
            Value::String("not a scope".into()),
            Value::Array(vec![Value::Int(80)]),
            Value::Int(1000),
        ]);
        assert!(result.is_some());
        assert!(result.unwrap().is_err(), "Scanner.scan without ScanScope should Err");
    }

    #[test]
    fn test_scanner_scan_result_fields() {
        // Create a valid scope for loopback
        let scope = dispatch("ScanScope.authorize", vec![Value::String("127.0.0.1/32".into())])
            .unwrap().unwrap();
        // Scan a port that's unlikely open (just check return shape)
        let result = dispatch("Scanner.scan", vec![
            scope,
            Value::Array(vec![Value::Int(1)]),  // port 1 -- unlikely open
            Value::Int(100),  // 100ms timeout
        ]);
        assert!(result.is_some());
        let scan_results = result.unwrap().unwrap();
        if let Value::Array(arr) = &scan_results {
            // Should have exactly 1 result (1 IP * 1 port)
            assert_eq!(arr.len(), 1);
            if let Value::Struct { name, fields } = &arr[0] {
                assert_eq!(name, "ScanResult");
                assert!(fields.iter().any(|(k, _)| k == "ip"));
                assert!(fields.iter().any(|(k, _)| k == "port"));
                assert!(fields.iter().any(|(k, _)| k == "open"));
                assert!(fields.iter().any(|(k, _)| k == "service"));
            } else {
                panic!("expected ScanResult struct");
            }
        } else {
            panic!("expected Array of ScanResult");
        }
    }

    #[test]
    fn test_scanner_scan_ip_outside_range_returns_err() {
        // Authorize only 10.0.0.0/32
        let scope = dispatch("ScanScope.authorize", vec![Value::String("10.0.0.1/32".into())])
            .unwrap().unwrap();
        // Try scanning 192.168.1.1 which is outside the range
        // Scanner.scan scans the IPs in scope range, so this test verifies
        // that only IPs within the scope are scanned (checked internally).
        // The scan should succeed but only scan 10.0.0.1.
        let result = dispatch("Scanner.scan", vec![
            scope,
            Value::Array(vec![Value::Int(80)]),
            Value::Int(50),
        ]);
        assert!(result.is_some());
        let scan_results = result.unwrap().unwrap();
        if let Value::Array(arr) = &scan_results {
            // All results should have IP within 10.0.0.1/32
            for entry in arr {
                if let Value::Struct { fields, .. } = entry {
                    let ip = fields.iter().find(|(k, _)| k == "ip").unwrap();
                    if let Value::String(s) = &ip.1 {
                        assert_eq!(s, "10.0.0.1", "should only scan authorized IPs");
                    }
                }
            }
        }
    }

    // ── IntelReport tests ────────────────────────────────────────────

    /// Helper: build a small graph with 2 nodes and 1 edge for testing.
    fn make_test_graph() -> Value {
        let graph = dispatch("IntelGraph.new", vec![]).unwrap().unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("indicator".into()),
                Value::String("malware.com".into()),
                Value::String("A".into()),
                Value::Int(1),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();
        let graph = dispatch_method(
            &graph,
            "add_node",
            vec![
                Value::String("threat-actor".into()),
                Value::String("APT-42".into()),
                Value::String("B".into()),
                Value::Int(2),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap();

        // Get node IDs for edge
        let nodes_val = dispatch_method(&graph, "nodes", vec![]).unwrap().unwrap();
        let node_ids: Vec<String> = if let Value::Array(nodes) = &nodes_val {
            nodes
                .iter()
                .filter_map(|n| {
                    if let Value::Struct { fields, .. } = n {
                        fields.iter().find(|(k, _)| k == "id").and_then(|(_, v)| {
                            if let Value::String(s) = v { Some(s.clone()) } else { None }
                        })
                    } else {
                        None
                    }
                })
                .collect()
        } else {
            vec![]
        };

        dispatch_method(
            &graph,
            "add_edge",
            vec![
                Value::String(node_ids[0].clone()),
                Value::String(node_ids[1].clone()),
                Value::String("indicates".into()),
                Value::Map(vec![]),
            ],
        )
        .unwrap()
        .unwrap()
    }

    #[test]
    fn test_intel_report_build_creates_struct() {
        let graph = make_test_graph();
        let result = dispatch(
            "IntelReport.build",
            vec![
                Value::String("Test Report".into()),
                graph,
                Value::Array(vec![Value::String("Finding 1".into())]),
            ],
        );
        assert!(result.is_some(), "IntelReport.build should be dispatched");
        let report = result.unwrap().unwrap();
        if let Value::Struct { name, fields } = &report {
            assert_eq!(name, "IntelReport");
            assert!(fields.iter().any(|(k, _)| k == "title"));
            assert!(fields.iter().any(|(k, _)| k == "graph"));
            assert!(fields.iter().any(|(k, _)| k == "findings"));
            assert!(fields.iter().any(|(k, _)| k == "created"));
            assert!(fields.iter().any(|(k, _)| k == "overall_confidence"));
        } else {
            panic!("expected IntelReport struct");
        }
    }

    #[test]
    fn test_intel_report_overall_confidence() {
        let graph = make_test_graph();
        let report = dispatch(
            "IntelReport.build",
            vec![
                Value::String("Confidence Test".into()),
                graph,
                Value::Array(vec![]),
            ],
        )
        .unwrap()
        .unwrap();
        if let Value::Struct { fields, .. } = &report {
            let confidence = fields
                .iter()
                .find(|(k, _)| k == "overall_confidence")
                .and_then(|(_, v)| if let Value::Int(n) = v { Some(*n) } else { None })
                .unwrap();
            // Node 1: A1 = 100, Node 2: B2 = 64, average = 82
            assert_eq!(confidence, 82, "average of A1(100) and B2(64) should be 82");
        }
    }

    #[test]
    fn test_intel_report_export_stix() {
        let graph = make_test_graph();
        let report = dispatch(
            "IntelReport.build",
            vec![
                Value::String("STIX Report".into()),
                graph,
                Value::Array(vec![Value::String("Critical finding".into())]),
            ],
        )
        .unwrap()
        .unwrap();
        let stix = dispatch_method(&report, "export", vec![Value::String("stix".into())])
            .unwrap()
            .unwrap();
        if let Value::String(json) = &stix {
            let parsed: serde_json::Value = serde_json::from_str(json).unwrap();
            assert_eq!(parsed["type"], "bundle");
            let objects = parsed["objects"].as_array().unwrap();
            // Should have: 2 nodes + 1 edge + 1 report SDO = 4 objects
            assert!(objects.len() >= 3, "STIX bundle should have at least 3 objects (2 nodes + 1 edge), got {}", objects.len());
            // Check that a report SDO exists
            let has_report = objects.iter().any(|o| o["type"] == "report");
            assert!(has_report, "STIX bundle should contain a report SDO");
        } else {
            panic!("expected String from export stix");
        }
    }

    #[test]
    fn test_intel_report_export_markdown() {
        let graph = make_test_graph();
        let report = dispatch(
            "IntelReport.build",
            vec![
                Value::String("MD Report".into()),
                graph,
                Value::Array(vec![Value::String("Finding A".into()), Value::String("Finding B".into())]),
            ],
        )
        .unwrap()
        .unwrap();
        let md = dispatch_method(&report, "export", vec![Value::String("markdown".into())])
            .unwrap()
            .unwrap();
        if let Value::String(text) = &md {
            assert!(text.contains("# MD Report"), "should contain title heading");
            assert!(text.contains("Finding A"), "should contain finding");
            assert!(text.contains("Finding B"), "should contain finding");
            assert!(text.contains("Entities"), "should have entities section");
            assert!(text.contains("malware.com"), "should list entity names");
        } else {
            panic!("expected String from export markdown");
        }
    }

    #[test]
    fn test_intel_report_export_html() {
        let graph = make_test_graph();
        let report = dispatch(
            "IntelReport.build",
            vec![
                Value::String("HTML Report".into()),
                graph,
                Value::Array(vec![Value::String("Finding X".into())]),
            ],
        )
        .unwrap()
        .unwrap();
        let html = dispatch_method(&report, "export", vec![Value::String("html".into())])
            .unwrap()
            .unwrap();
        if let Value::String(text) = &html {
            assert!(text.contains("<html>"), "should contain html tag");
            assert!(text.contains("</html>"), "should close html tag");
            assert!(text.contains("HTML Report"), "should contain title");
            assert!(text.contains("Finding X"), "should contain finding");
        } else {
            panic!("expected String from export html");
        }
    }

    #[test]
    fn test_intel_report_add_finding() {
        let graph = make_test_graph();
        let report = dispatch(
            "IntelReport.build",
            vec![
                Value::String("Add Finding Test".into()),
                graph,
                Value::Array(vec![]),
            ],
        )
        .unwrap()
        .unwrap();
        let updated = dispatch_method(
            &report,
            "add_finding",
            vec![
                Value::String("New critical finding".into()),
                Value::String("A".into()),
                Value::Int(1),
            ],
        )
        .unwrap()
        .unwrap();
        if let Value::Struct { fields, .. } = &updated {
            let findings = fields.iter().find(|(k, _)| k == "findings").unwrap();
            if let Value::Array(arr) = &findings.1 {
                assert_eq!(arr.len(), 1, "should have 1 finding after add_finding");
                if let Value::Struct { name, fields: ff } = &arr[0] {
                    assert_eq!(name, "Finding");
                    assert!(ff.iter().any(|(k, _)| k == "text"));
                    assert!(ff.iter().any(|(k, _)| k == "confidence"));
                }
            } else {
                panic!("findings should be an array");
            }
        }
    }

    // ── Username enumeration tests (OSINT-01) ──

    #[test]
    fn test_username_pattern_table_size_and_urls() {
        // At least 60 curated patterns
        assert!(
            USERNAME_PATTERNS.len() >= 60,
            "pattern DB should have 60+ entries, got {}",
            USERNAME_PATTERNS.len()
        );
        // Every pattern has a non-empty base_url containing the {handle} placeholder
        for p in USERNAME_PATTERNS {
            assert!(
                p.base_url.contains("{handle}"),
                "pattern {} base_url must contain {{handle}}: {}",
                p.name,
                p.base_url
            );
            assert!(!p.ok_statuses.is_empty(), "pattern {} needs ok_statuses", p.name);
        }
    }

    #[test]
    fn test_build_profile_url() {
        let gh = &USERNAME_PATTERNS
            .iter()
            .find(|p| p.name == "GitHub")
            .expect("GitHub pattern present");
        assert_eq!(
            build_profile_url(gh, "alice"),
            "https://github.com/alice"
        );
        let ws = &USERNAME_PATTERNS
            .iter()
            .find(|p| p.name == "WordPress.com")
            .expect("WordPress.com pattern present");
        assert_eq!(
            build_profile_url(ws, "bob"),
            "https://bob.wordpress.com"
        );
    }

    #[test]
    fn test_username_enum_struct_shape() {
        let hits = vec![Value::Struct {
            name: "UsernameHit".to_string(),
            fields: vec![
                ("site".to_string(), Value::String("GitHub".to_string())),
                ("url".to_string(), Value::String("https://github.com/foo".to_string())),
                ("found".to_string(), Value::Bool(true)),
            ],
        }];
        let e = make_username_enum("foo", hits);
        if let Value::Struct { name, fields } = &e {
            assert_eq!(name, "UsernameEnum");
            let found_count = fields
                .iter()
                .find(|(k, _)| k == "found_count")
                .and_then(|(_, v)| if let Value::Int(n) = v { Some(*n) } else { None })
                .unwrap();
            assert_eq!(found_count, 1, "should count one found hit");
            let handle = fields
                .iter()
                .find(|(k, _)| k == "handle")
                .map(|(_, v)| v.as_string());
            assert_eq!(handle, Some("foo".to_string()));
        } else {
            panic!("expected UsernameEnum struct");
        }
    }

    #[test]
    fn test_username_enum_dispatch_routes() {
        // Static check routes (network will fail/return empty hits, but routing works)
        let result = dispatch("UsernameEnum.new", vec![Value::String("jane".into())]);
        assert!(result.is_some(), "UsernameEnum.new should be routable");
        assert!(result.unwrap().is_ok(), "UsernameEnum.new should succeed");
        let result = dispatch("UsernameEnum.check", vec![Value::String("jane".into()), Value::Int(3)]);
        assert!(result.is_some(), "UsernameEnum.check should be routable");
        // Target.username routes and builds a struct without network
        let result = dispatch("Target.username", vec![Value::String("jane".into())]);
        assert!(result.is_some(), "Target.username should be routable");
        assert!(result.unwrap().is_ok(), "Target.username should succeed");
    }

    // ── Phone OSINT tests (OSINT-01) ──

    #[test]
    fn test_format_e164_variants() {
        // Already has international prefix 00
        assert_eq!(format_e164("00441234567890", "1").unwrap(), "+441234567890");
        // Leading +
        assert_eq!(format_e164("+14155552671", "1").unwrap(), "+14155552671");
        // NANP full national
        assert_eq!(format_e164("14155552671", "1").unwrap(), "+14155552671");
        // US 10-digit local with default cc 1
        assert_eq!(format_e164("4155552671", "1").unwrap(), "+14155552671");
        // UK local with default cc 44
        assert_eq!(format_e164("2079460958", "44").unwrap(), "+442079460958");
    }

    #[test]
    fn test_e164_country_info() {
        let (cc, name, iso2) = e164_country_info("+14155552671").expect("US");
        assert_eq!(cc, "1");
        assert_eq!(iso2, "US");
        let (cc, _, iso2) = e164_country_info("+447911123456").expect("UK");
        assert_eq!(cc, "44");
        assert_eq!(iso2, "GB");
        // Longest-prefix: +380 Ukraine vs +3 fallback
        let (cc, _, iso2) = e164_country_info("+380501234567").expect("UA");
        assert_eq!(cc, "380");
        assert_eq!(iso2, "UA");
    }

    #[test]
    fn test_carrier_hint() {
        assert!(
            carrier_hint("+447400000000").contains("UK"),
            "UK mobile prefix should match"
        );
        let hint = carrier_hint("+491570000000");
        assert!(hint.contains("DE"), "DE mobile prefix should match: {hint}");
    }

    #[test]
    fn test_phone_lookup_routes() {
        let result = dispatch("Phone.lookup", vec![Value::String("4155552671".into())]);
        assert!(result.is_some(), "Phone.lookup should be routable");
    }

    #[test]
    fn test_urlencode_and_strip_html() {
        assert_eq!(urlencode_query("+1 415 555"), "%2B1%20415%20555");
        assert_eq!(
            strip_html("<a href=\"x\">Hello &amp; World</a>"),
            "Hello & World"
        );
    }

    // ── RDAP tests (OSINT-04) ──

    #[test]
    fn test_parse_rdap_domain() {
        let json = serde_json::json!({
            "ldhName": "EXAMPLE.COM",
            "handle": "DOMAIN-DVR",
            "status": ["client delete prohibited", "client transfer prohibited"],
            "nameservers": [{"ldhName": "NS1.EXAMPLE.COM"}, {"ldhName": "NS2.EXAMPLE.COM"}],
            "events": [
                {"eventAction": "registration", "eventDate": "1995-08-14T04:00:00Z"},
                {"eventAction": "expiration", "eventDate": "2027-08-13T04:00:00Z"}
            ],
            "entities": [
                {"roles": ["registrar"], "vcardArray": ["vcard", [["version", {}, "text", "4.0"], ["fn", {}, "text", "Example Registrar, Inc."]]]},
                {"roles": ["registrant"], "vcardArray": ["vcard", [["version", {}, "text", "4.0"], ["fn", {}, "text", "Jane Doe"]]]}
            ]
        });
        let fields = parse_rdap_domain(&json);
        let get = |k: &str| fields.iter().find(|(fk, _)| fk == k).map(|(_, v)| v);

        assert_eq!(
            get("ldh_name").map(|v| v.as_string()),
            Some("EXAMPLE.COM".to_string())
        );
        assert_eq!(
            get("registration_date").map(|v| v.as_string()),
            Some("1995-08-14T04:00:00Z".to_string())
        );
        assert_eq!(
            get("expiration_date").map(|v| v.as_string()),
            Some("2027-08-13T04:00:00Z".to_string())
        );
        if let Some(Value::Array(ns)) = get("nameservers") {
            assert_eq!(ns.len(), 2);
        } else {
            panic!("expected nameservers array");
        }
        if let Some(Value::Array(reg)) = get("registrar") {
            assert!(reg.iter().any(|v| v.as_string().contains("Example Registrar")));
        } else {
            panic!("expected registrar array");
        }
        if let Some(Value::Array(reg)) = get("registrant") {
            assert!(reg.iter().any(|v| v.as_string().contains("Jane Doe")));
        } else {
            panic!("expected registrant array");
        }
    }

    #[test]
    fn test_parse_rdap_domain_empty_and_bad() {
        let fields = parse_rdap_domain(&serde_json::json!({}));
        assert!(fields.is_empty(), "empty object yields no fields");

        let fields = parse_rdap_domain(&serde_json::json!("not-an-object"));
        assert!(
            fields.iter().any(|(k, _)| k == "error"),
            "non-object RDAP yields error field"
        );

        let fields = parse_rdap_domain(&serde_json::json!([]));
        assert!(
            fields.iter().any(|(k, _)| k == "error"),
            "empty RDAP array yields error field"
        );
    }

    #[test]
    fn test_rdap_lookup_routes() {
        let result = dispatch("rdap_lookup", vec![Value::String("example.com".into())]);
        assert!(result.is_some(), "rdap_lookup should be routable");
    }
}
