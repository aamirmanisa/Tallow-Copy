//! Standard library: `nixe.osint` -- OSINT intelligence types and operations.
//!
//! Provides Target seed types with provenance tracking, subdomain enumeration
//! via CT logs and DNS brute-force, and Wappalyzer-style technology fingerprinting.

use super::StdlibResult;
use crate::interp::Value;

use std::collections::HashSet;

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
        _ => None,
    }
}

/// Dispatch method calls on Target/SubdomainResult/TechStack structs.
pub fn dispatch_method(object: &Value, method: &str, args: Vec<Value>) -> Option<StdlibResult> {
    if let Value::Struct { name, .. } = object {
        match name.as_str() {
            "Target" => match method {
                "enumerate_subdomains" => Some(enumerate_subdomains(object, args)),
                _ => None,
            },
            "SubdomainResult" | "TechStack" | "Technology" | "Provenance" => {
                // Future methods; for now no instance methods on these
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
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .new_agent();
    let resp = agent
        .get(&url)
        .call()
        .map_err(|e| format!("crt.sh request failed: {e}"))?;

    let body = resp
        .into_body()
        .read_to_string()
        .map_err(|e| format!("crt.sh response read failed: {e}"))?;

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
}
