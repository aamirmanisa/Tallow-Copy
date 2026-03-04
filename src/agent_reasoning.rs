//! Agent Reasoning Engine -- pluggable backends for cognitive reasoning.
//!
//! Three backend modes:
//! - **CloudLLM**: OpenAI-compatible API via HTTP POST (GPT-4, Claude, etc.)
//! - **LocalLLM**: Ollama API via HTTP POST (llama3, mistral, etc.)
//! - **RuleEngine**: Condition-action rules evaluated against working memory
//!
//! Tiered inference routing:
//! - Secret data -> local-only backends (never sent to cloud APIs)
//! - Private data -> depends on LlmPolicy (local_only, redact_private, allow_cloud)
//! - Public data -> any backend
//!
//! All reasoning steps are logged in an auditable chain.

use std::time::Duration;

// ── LlmPolicy ─────────────────────────────────────────────────────────────

/// Policy controlling which inference backends an agent may use.
/// Parsed from `llm_policy:` field in @agent_task annotations.
#[derive(Debug, Clone, PartialEq)]
pub enum LlmPolicy {
    /// Only local inference backends (LocalLLM, RuleEngine). No cloud API calls.
    LocalOnly,
    /// Redact private fields before sending to cloud. Secret still blocked.
    RedactPrivate,
    /// Requires trusted execution environment. Treated as LocalOnly for now.
    TeeRequired,
    /// Any backend is acceptable (default for public data).
    AllowCloud,
}

impl LlmPolicy {
    /// Parse from annotation string value (e.g., ".local_only").
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "local_only" => Some(LlmPolicy::LocalOnly),
            "redact_private" => Some(LlmPolicy::RedactPrivate),
            "tee_required" => Some(LlmPolicy::TeeRequired),
            "allow_cloud" => Some(LlmPolicy::AllowCloud),
            _ => None,
        }
    }
}

// ── DataSensitivity ────────────────────────────────────────────────────────

/// Sensitivity level of data being processed, determines routing constraints.
#[derive(Debug, Clone, PartialEq)]
pub enum DataSensitivity {
    /// Secret data -- must use local-only inference, never cloud.
    Secret,
    /// Private data -- depends on LlmPolicy.
    Private,
    /// Public data -- any backend is fine.
    Public,
}

// ── Tiered Routing ─────────────────────────────────────────────────────────

/// Check if a backend is acceptable for the given data sensitivity and policy.
///
/// Returns `Ok(true)` if the backend is acceptable.
/// Returns `Err(message)` if the backend is NOT acceptable for this sensitivity+policy.
pub fn route_inference(
    sensitivity: &DataSensitivity,
    policy: &LlmPolicy,
    backend: &ReasoningBackend,
) -> Result<bool, String> {
    let is_local = matches!(backend, ReasoningBackend::LocalLLM { .. } | ReasoningBackend::RuleEngine { .. });

    match sensitivity {
        DataSensitivity::Secret => {
            if is_local {
                Ok(true)
            } else {
                Err("secret data requires local inference -- cannot send to cloud API".to_string())
            }
        }
        DataSensitivity::Private => {
            match policy {
                LlmPolicy::LocalOnly | LlmPolicy::TeeRequired => {
                    if is_local {
                        Ok(true)
                    } else {
                        Err("llm_policy: .local_only requires local inference for private data".to_string())
                    }
                }
                LlmPolicy::RedactPrivate => {
                    // Caller must redact private fields before sending, but backend is OK
                    Ok(true)
                }
                LlmPolicy::AllowCloud => {
                    Ok(true)
                }
            }
        }
        DataSensitivity::Public => {
            Ok(true)
        }
    }
}

// ── Cloud Provider Detection ───────────────────────────────────────────────

/// Detected cloud API provider for format selection.
#[derive(Debug, Clone, PartialEq)]
pub enum CloudProvider {
    OpenAI,
    Anthropic,
}

/// Detect provider from API URL.
fn detect_provider(api_url: &str) -> CloudProvider {
    let url_lower = api_url.to_lowercase();
    if url_lower.contains("anthropic.com") || url_lower.contains("claude") {
        CloudProvider::Anthropic
    } else {
        CloudProvider::OpenAI
    }
}

// ── ReasoningBackend ─────────────────────────────────────────────────────────

/// Pluggable reasoning backend for the Brain.
#[derive(Debug, Clone)]
pub enum ReasoningBackend {
    CloudLLM {
        api_url: String,
        api_key: String,
        model: String,
    },
    LocalLLM {
        url: String,
        model: String,
    },
    RuleEngine {
        rules: Vec<Rule>,
    },
}

impl ReasoningBackend {
    /// Construct a ReasoningBackend from string configuration values.
    pub fn from_config(
        backend_type: &str,
        model: &str,
        api_key: &str,
        api_url: &str,
        url: &str,
    ) -> Self {
        match backend_type {
            "cloud_llm" => ReasoningBackend::CloudLLM {
                api_url: if api_url.is_empty() {
                    "https://api.openai.com/v1/chat/completions".to_string()
                } else {
                    api_url.to_string()
                },
                api_key: api_key.to_string(),
                model: if model.is_empty() {
                    "gpt-4".to_string()
                } else {
                    model.to_string()
                },
            },
            "local_llm" => ReasoningBackend::LocalLLM {
                url: if url.is_empty() {
                    "http://localhost:11434".to_string()
                } else {
                    url.to_string()
                },
                model: if model.is_empty() {
                    "llama3.2".to_string()
                } else {
                    model.to_string()
                },
            },
            // Default to rule engine for "rule_engine", "rule", or unknown values
            _ => ReasoningBackend::RuleEngine { rules: Vec::new() },
        }
    }

    /// Human-readable name for this backend type.
    pub fn name(&self) -> &str {
        match self {
            ReasoningBackend::CloudLLM { .. } => "cloud_llm",
            ReasoningBackend::LocalLLM { .. } => "local_llm",
            ReasoningBackend::RuleEngine { .. } => "rule_engine",
        }
    }
}

// ── Rule ─────────────────────────────────────────────────────────────────────

/// A condition-action rule for the rule-based reasoning engine.
#[derive(Debug, Clone)]
pub struct Rule {
    pub name: String,
    /// Patterns to match against working memory items (case-insensitive).
    pub conditions: Vec<String>,
    /// Conclusion or response when all conditions match.
    pub action: String,
    /// Higher priority rules are evaluated first.
    pub priority: i32,
}

// ── ReasoningResult ──────────────────────────────────────────────────────────

/// Result of a single reasoning step.
#[derive(Debug, Clone)]
pub struct ReasoningResult {
    pub response: String,
    pub duration_ms: u64,
    pub backend_name: String,
    pub tokens_used: Option<u32>,
    pub input_tokens: Option<u32>,
    pub output_tokens: Option<u32>,
    pub success: bool,
}

// ── Main dispatch ────────────────────────────────────────────────────────────

/// Execute a reasoning step using the configured backend.
///
/// For CloudLLM/LocalLLM, makes HTTP calls with the given timeout.
/// For RuleEngine, evaluates conditions against working memory items.
pub fn reason_with_backend(
    backend: &ReasoningBackend,
    prompt: &str,
    working_memory_items: &[(String, String)],
    timeout_secs: u64,
) -> ReasoningResult {
    let start = std::time::Instant::now();
    let result = match backend {
        ReasoningBackend::CloudLLM { .. } => reason_cloud(backend, prompt, timeout_secs),
        ReasoningBackend::LocalLLM { .. } => reason_local(backend, prompt, timeout_secs),
        ReasoningBackend::RuleEngine { rules } => reason_rules(prompt, rules, working_memory_items),
    };
    let duration_ms = start.elapsed().as_millis() as u64;

    // Extract tokens from Ok result
    let (response, input_tokens, output_tokens, success) = match result {
        Ok((resp, inp, out)) => (resp, inp, out, true),
        Err(e) => (format!("reasoning error: {e}"), None, None, false),
    };

    let tokens_used = match (input_tokens, output_tokens) {
        (Some(i), Some(o)) => Some(i + o),
        (Some(i), None) => Some(i),
        (None, Some(o)) => Some(o),
        (None, None) => None,
    };

    ReasoningResult {
        response,
        duration_ms,
        backend_name: backend.name().to_string(),
        tokens_used,
        input_tokens,
        output_tokens,
        success,
    }
}

// ── Cloud LLM backend ────────────────────────────────────────────────────────

/// Send a prompt to an OpenAI-compatible or Anthropic API endpoint.
fn reason_cloud(
    backend: &ReasoningBackend,
    prompt: &str,
    timeout_secs: u64,
) -> Result<(String, Option<u32>, Option<u32>), String> {
    let ReasoningBackend::CloudLLM {
        api_url,
        api_key,
        model,
    } = backend
    else {
        return Err("reason_cloud called with non-cloud backend".to_string());
    };

    let provider = detect_provider(api_url);

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build()
        .new_agent();

    match provider {
        CloudProvider::Anthropic => {
            let url = resolve_anthropic_url(api_url);
            let body = serde_json::json!({
                "model": model,
                "max_tokens": 4096,
                "messages": [{"role": "user", "content": prompt}]
            });

            let resp = agent
                .post(&url)
                .header("x-api-key", api_key)
                .header("anthropic-version", "2023-06-01")
                .header("Content-Type", "application/json")
                .send_json(&body)
                .map_err(|e| format!("Anthropic API request failed: {e}"))?;

            let body_str = resp
                .into_body()
                .read_to_string()
                .map_err(|e| format!("Anthropic API response read failed: {e}"))?;

            let json: serde_json::Value = serde_json::from_str(&body_str)
                .map_err(|e| format!("Anthropic API response parse failed: {e}"))?;

            parse_anthropic_response(&json)
        }
        CloudProvider::OpenAI => {
            let url = resolve_cloud_url(api_url);
            let body = serde_json::json!({
                "model": model,
                "messages": [{"role": "user", "content": prompt}],
                "max_tokens": 1024
            });

            let resp = agent
                .post(&url)
                .header("Authorization", &format!("Bearer {api_key}"))
                .header("Content-Type", "application/json")
                .send_json(&body)
                .map_err(|e| format!("cloud LLM request failed: {e}"))?;

            let body_str = resp
                .into_body()
                .read_to_string()
                .map_err(|e| format!("cloud LLM response read failed: {e}"))?;

            let json: serde_json::Value = serde_json::from_str(&body_str)
                .map_err(|e| format!("cloud LLM response parse failed: {e}"))?;

            parse_cloud_response(&json)
        }
    }
}

/// Resolve the cloud API URL: if it already ends with a completions path, use as-is.
/// Otherwise, append `/v1/chat/completions`.
pub fn resolve_cloud_url(api_url: &str) -> String {
    if api_url.ends_with("/completions") || api_url.ends_with("/chat") {
        api_url.to_string()
    } else {
        let base = api_url.trim_end_matches('/');
        format!("{base}/v1/chat/completions")
    }
}

/// Resolve the Anthropic API URL: if it already ends with /messages, use as-is.
/// Otherwise, append `/v1/messages`.
pub fn resolve_anthropic_url(api_url: &str) -> String {
    if api_url.ends_with("/messages") {
        api_url.to_string()
    } else {
        let base = api_url.trim_end_matches('/');
        format!("{base}/v1/messages")
    }
}

/// Parse an OpenAI-compatible chat completion response.
/// Returns (text, input_tokens, output_tokens).
pub fn parse_cloud_response(json: &serde_json::Value) -> Result<(String, Option<u32>, Option<u32>), String> {
    let content = json
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .ok_or_else(|| {
            let err_msg = json
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .unwrap_or("unexpected response format");
            format!("cloud LLM: {err_msg}")
        })?;

    let input_tokens = json
        .get("usage")
        .and_then(|u| u.get("prompt_tokens"))
        .and_then(|t| t.as_u64())
        .map(|t| t as u32);

    let output_tokens = json
        .get("usage")
        .and_then(|u| u.get("completion_tokens"))
        .and_then(|t| t.as_u64())
        .map(|t| t as u32);

    Ok((content.to_string(), input_tokens, output_tokens))
}

/// Parse an Anthropic Messages API response.
/// Returns (text, input_tokens, output_tokens).
pub fn parse_anthropic_response(json: &serde_json::Value) -> Result<(String, Option<u32>, Option<u32>), String> {
    let content = json
        .get("content")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("text"))
        .and_then(|t| t.as_str())
        .ok_or_else(|| {
            let err_msg = json
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .unwrap_or("unexpected response format");
            format!("Anthropic API: {err_msg}")
        })?;

    let input_tokens = json
        .get("usage")
        .and_then(|u| u.get("input_tokens"))
        .and_then(|t| t.as_u64())
        .map(|t| t as u32);

    let output_tokens = json
        .get("usage")
        .and_then(|u| u.get("output_tokens"))
        .and_then(|t| t.as_u64())
        .map(|t| t as u32);

    Ok((content.to_string(), input_tokens, output_tokens))
}

// ── Local LLM backend (Ollama) ───────────────────────────────────────────────

/// Send a prompt to an Ollama API endpoint.
fn reason_local(
    backend: &ReasoningBackend,
    prompt: &str,
    timeout_secs: u64,
) -> Result<(String, Option<u32>, Option<u32>), String> {
    let ReasoningBackend::LocalLLM { url, model } = backend else {
        return Err("reason_local called with non-local backend".to_string());
    };

    let api_url = format!("{}/api/generate", url.trim_end_matches('/'));

    let body = serde_json::json!({
        "model": model,
        "prompt": prompt,
        "stream": false
    });

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build()
        .new_agent();

    let resp = agent
        .post(&api_url)
        .header("Content-Type", "application/json")
        .send_json(&body)
        .map_err(|e| format!("local LLM request failed (is Ollama running?): {e}"))?;

    let body_str = resp
        .into_body()
        .read_to_string()
        .map_err(|e| format!("local LLM response read failed: {e}"))?;

    let json: serde_json::Value =
        serde_json::from_str(&body_str).map_err(|e| format!("local LLM response parse failed: {e}"))?;

    parse_local_response(&json)
}

/// Parse an Ollama generate response.
/// Returns (text, input_tokens, output_tokens).
pub fn parse_local_response(json: &serde_json::Value) -> Result<(String, Option<u32>, Option<u32>), String> {
    let response = json
        .get("response")
        .and_then(|r| r.as_str())
        .ok_or_else(|| {
            let err_msg = json
                .get("error")
                .and_then(|e| e.as_str())
                .unwrap_or("unexpected response format");
            format!("local LLM: {err_msg}")
        })?;

    let input_tokens = json
        .get("prompt_eval_count")
        .and_then(|t| t.as_u64())
        .map(|t| t as u32);

    let output_tokens = json
        .get("eval_count")
        .and_then(|t| t.as_u64())
        .map(|t| t as u32);

    Ok((response.to_string(), input_tokens, output_tokens))
}

// ── Rule-based backend ───────────────────────────────────────────────────────

/// Evaluate rules against working memory items.
///
/// Rules are sorted by priority (descending). A rule fires when ALL of its
/// conditions match at least one working memory item (key or value, case-insensitive).
fn reason_rules(
    prompt: &str,
    rules: &[Rule],
    working_memory_items: &[(String, String)],
) -> Result<(String, Option<u32>, Option<u32>), String> {
    if rules.is_empty() {
        return Ok((format!("No rules matched for: {prompt}"), None, None));
    }

    // Sort rules by priority descending
    let mut sorted_rules: Vec<&Rule> = rules.iter().collect();
    sorted_rules.sort_by(|a, b| b.priority.cmp(&a.priority));

    // Combine prompt with working memory for matching context
    let mut match_items: Vec<(String, String)> = working_memory_items
        .iter()
        .map(|(k, v)| (k.to_lowercase(), v.to_lowercase()))
        .collect();
    // Also match against the prompt itself
    match_items.push(("__prompt".to_string(), prompt.to_lowercase()));

    let mut fired_actions = Vec::new();

    for rule in &sorted_rules {
        let all_match = rule.conditions.iter().all(|condition| {
            let cond_lower = condition.to_lowercase();
            match_items
                .iter()
                .any(|(k, v)| k.contains(&cond_lower) || v.contains(&cond_lower))
        });

        if all_match {
            fired_actions.push(rule.action.clone());
        }
    }

    if fired_actions.is_empty() {
        Ok((format!("No rules matched for: {prompt}"), None, None))
    } else {
        Ok((fired_actions.join("; "), None, None))
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── from_config tests ─────────────────────────────────────────────────

    #[test]
    fn from_config_cloud_llm() {
        let backend =
            ReasoningBackend::from_config("cloud_llm", "gpt-4", "sk-test", "https://api.openai.com/v1/chat/completions", "");
        match backend {
            ReasoningBackend::CloudLLM {
                api_url,
                api_key,
                model,
            } => {
                assert_eq!(api_url, "https://api.openai.com/v1/chat/completions");
                assert_eq!(api_key, "sk-test");
                assert_eq!(model, "gpt-4");
            }
            _ => panic!("expected CloudLLM"),
        }
    }

    #[test]
    fn from_config_cloud_llm_default_url() {
        let backend = ReasoningBackend::from_config("cloud_llm", "gpt-4o", "key", "", "");
        match backend {
            ReasoningBackend::CloudLLM { api_url, .. } => {
                assert_eq!(api_url, "https://api.openai.com/v1/chat/completions");
            }
            _ => panic!("expected CloudLLM"),
        }
    }

    #[test]
    fn from_config_local_llm() {
        let backend = ReasoningBackend::from_config("local_llm", "llama3.2", "", "", "http://localhost:11434");
        match backend {
            ReasoningBackend::LocalLLM { url, model } => {
                assert_eq!(url, "http://localhost:11434");
                assert_eq!(model, "llama3.2");
            }
            _ => panic!("expected LocalLLM"),
        }
    }

    #[test]
    fn from_config_local_llm_default_url() {
        let backend = ReasoningBackend::from_config("local_llm", "mistral", "", "", "");
        match backend {
            ReasoningBackend::LocalLLM { url, .. } => {
                assert_eq!(url, "http://localhost:11434");
            }
            _ => panic!("expected LocalLLM"),
        }
    }

    #[test]
    fn from_config_rule_engine() {
        let backend = ReasoningBackend::from_config("rule_engine", "", "", "", "");
        assert!(matches!(backend, ReasoningBackend::RuleEngine { .. }));
    }

    #[test]
    fn from_config_unknown_defaults_to_rule_engine() {
        let backend = ReasoningBackend::from_config("unknown_thing", "", "", "", "");
        assert!(matches!(backend, ReasoningBackend::RuleEngine { .. }));
    }

    // ── Backend name tests ────────────────────────────────────────────────

    #[test]
    fn backend_name_cloud() {
        let b = ReasoningBackend::CloudLLM {
            api_url: String::new(),
            api_key: String::new(),
            model: String::new(),
        };
        assert_eq!(b.name(), "cloud_llm");
    }

    #[test]
    fn backend_name_local() {
        let b = ReasoningBackend::LocalLLM {
            url: String::new(),
            model: String::new(),
        };
        assert_eq!(b.name(), "local_llm");
    }

    #[test]
    fn backend_name_rule() {
        let b = ReasoningBackend::RuleEngine { rules: Vec::new() };
        assert_eq!(b.name(), "rule_engine");
    }

    // ── Cloud URL resolution tests ────────────────────────────────────────

    #[test]
    fn resolve_cloud_url_already_has_completions() {
        let url = resolve_cloud_url("https://api.openai.com/v1/chat/completions");
        assert_eq!(url, "https://api.openai.com/v1/chat/completions");
    }

    #[test]
    fn resolve_cloud_url_base_only() {
        let url = resolve_cloud_url("https://api.openai.com");
        assert_eq!(url, "https://api.openai.com/v1/chat/completions");
    }

    #[test]
    fn resolve_cloud_url_trailing_slash() {
        let url = resolve_cloud_url("https://api.custom.com/");
        assert_eq!(url, "https://api.custom.com/v1/chat/completions");
    }

    // ── Cloud response parsing tests ──────────────────────────────────────

    #[test]
    fn parse_cloud_response_valid() {
        let json = serde_json::json!({
            "choices": [{
                "message": {
                    "content": "The answer is 42."
                }
            }],
            "usage": {
                "prompt_tokens": 50,
                "completion_tokens": 100,
                "total_tokens": 150
            }
        });
        let (content, inp, out) = parse_cloud_response(&json).unwrap();
        assert_eq!(content, "The answer is 42.");
        assert_eq!(inp, Some(50));
        assert_eq!(out, Some(100));
    }

    #[test]
    fn parse_cloud_response_no_usage() {
        let json = serde_json::json!({
            "choices": [{
                "message": {
                    "content": "hello"
                }
            }]
        });
        let (content, inp, out) = parse_cloud_response(&json).unwrap();
        assert_eq!(content, "hello");
        assert_eq!(inp, None);
        assert_eq!(out, None);
    }

    #[test]
    fn parse_cloud_response_error() {
        let json = serde_json::json!({
            "error": {
                "message": "invalid API key"
            }
        });
        let err = parse_cloud_response(&json).unwrap_err();
        assert!(err.contains("invalid API key"), "got: {err}");
    }

    #[test]
    fn parse_cloud_response_empty() {
        let json = serde_json::json!({});
        let err = parse_cloud_response(&json).unwrap_err();
        assert!(err.contains("unexpected response format"), "got: {err}");
    }

    // ── Anthropic response parsing tests ──────────────────────────────────

    #[test]
    fn parse_anthropic_response_valid() {
        let json = serde_json::json!({
            "content": [{
                "type": "text",
                "text": "Hello from Claude."
            }],
            "usage": {
                "input_tokens": 25,
                "output_tokens": 42
            }
        });
        let (text, inp, out) = parse_anthropic_response(&json).unwrap();
        assert_eq!(text, "Hello from Claude.");
        assert_eq!(inp, Some(25));
        assert_eq!(out, Some(42));
    }

    #[test]
    fn parse_anthropic_response_no_usage() {
        let json = serde_json::json!({
            "content": [{
                "type": "text",
                "text": "answer"
            }]
        });
        let (text, inp, out) = parse_anthropic_response(&json).unwrap();
        assert_eq!(text, "answer");
        assert_eq!(inp, None);
        assert_eq!(out, None);
    }

    #[test]
    fn parse_anthropic_response_error() {
        let json = serde_json::json!({
            "error": {
                "message": "invalid x-api-key"
            }
        });
        let err = parse_anthropic_response(&json).unwrap_err();
        assert!(err.contains("invalid x-api-key"), "got: {err}");
    }

    // ── Local response parsing tests ──────────────────────────────────────

    #[test]
    fn parse_local_response_valid() {
        let json = serde_json::json!({
            "response": "Local model says hello!"
        });
        let (content, inp, out) = parse_local_response(&json).unwrap();
        assert_eq!(content, "Local model says hello!");
        assert_eq!(inp, None);
        assert_eq!(out, None);
    }

    #[test]
    fn parse_local_response_with_tokens() {
        let json = serde_json::json!({
            "response": "Local answer",
            "prompt_eval_count": 30,
            "eval_count": 55
        });
        let (content, inp, out) = parse_local_response(&json).unwrap();
        assert_eq!(content, "Local answer");
        assert_eq!(inp, Some(30));
        assert_eq!(out, Some(55));
    }

    #[test]
    fn parse_local_response_error() {
        let json = serde_json::json!({
            "error": "model not found"
        });
        let err = parse_local_response(&json).unwrap_err();
        assert!(err.contains("model not found"), "got: {err}");
    }

    #[test]
    fn parse_local_response_empty() {
        let json = serde_json::json!({});
        let err = parse_local_response(&json).unwrap_err();
        assert!(err.contains("unexpected response format"), "got: {err}");
    }

    // ── Route inference tests ─────────────────────────────────────────────

    #[test]
    fn route_inference_secret_cloud_rejected() {
        let backend = ReasoningBackend::CloudLLM {
            api_url: "https://api.openai.com".to_string(),
            api_key: "sk-test".to_string(),
            model: "gpt-4".to_string(),
        };
        let result = route_inference(&DataSensitivity::Secret, &LlmPolicy::AllowCloud, &backend);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("secret data requires local inference"));
    }

    #[test]
    fn route_inference_secret_local_ok() {
        let backend = ReasoningBackend::LocalLLM {
            url: "http://localhost:11434".to_string(),
            model: "llama3".to_string(),
        };
        assert!(route_inference(&DataSensitivity::Secret, &LlmPolicy::AllowCloud, &backend).is_ok());
    }

    #[test]
    fn route_inference_secret_rule_engine_ok() {
        let backend = ReasoningBackend::RuleEngine { rules: vec![] };
        assert!(route_inference(&DataSensitivity::Secret, &LlmPolicy::AllowCloud, &backend).is_ok());
    }

    #[test]
    fn route_inference_public_cloud_ok() {
        let backend = ReasoningBackend::CloudLLM {
            api_url: "https://api.openai.com".to_string(),
            api_key: "sk-test".to_string(),
            model: "gpt-4".to_string(),
        };
        assert!(route_inference(&DataSensitivity::Public, &LlmPolicy::AllowCloud, &backend).is_ok());
    }

    #[test]
    fn route_inference_private_redact_private_cloud_ok() {
        let backend = ReasoningBackend::CloudLLM {
            api_url: "https://api.openai.com".to_string(),
            api_key: "sk-test".to_string(),
            model: "gpt-4".to_string(),
        };
        assert!(route_inference(&DataSensitivity::Private, &LlmPolicy::RedactPrivate, &backend).is_ok());
    }

    #[test]
    fn route_inference_private_local_only_cloud_rejected() {
        let backend = ReasoningBackend::CloudLLM {
            api_url: "https://api.openai.com".to_string(),
            api_key: "sk-test".to_string(),
            model: "gpt-4".to_string(),
        };
        let result = route_inference(&DataSensitivity::Private, &LlmPolicy::LocalOnly, &backend);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("local_only requires local inference"));
    }

    #[test]
    fn route_inference_private_local_only_local_ok() {
        let backend = ReasoningBackend::LocalLLM {
            url: "http://localhost:11434".to_string(),
            model: "llama3".to_string(),
        };
        assert!(route_inference(&DataSensitivity::Private, &LlmPolicy::LocalOnly, &backend).is_ok());
    }

    // ── Cloud provider detection tests ────────────────────────────────────

    #[test]
    fn detect_anthropic_from_url() {
        assert_eq!(detect_provider("https://api.anthropic.com/v1/messages"), CloudProvider::Anthropic);
        assert_eq!(detect_provider("https://claude.example.com/api"), CloudProvider::Anthropic);
    }

    #[test]
    fn detect_openai_from_url() {
        assert_eq!(detect_provider("https://api.openai.com/v1/chat/completions"), CloudProvider::OpenAI);
        assert_eq!(detect_provider("https://custom-llm.example.com"), CloudProvider::OpenAI);
    }

    // ── Anthropic URL resolution tests ────────────────────────────────────

    #[test]
    fn resolve_anthropic_url_already_has_messages() {
        let url = resolve_anthropic_url("https://api.anthropic.com/v1/messages");
        assert_eq!(url, "https://api.anthropic.com/v1/messages");
    }

    #[test]
    fn resolve_anthropic_url_base_only() {
        let url = resolve_anthropic_url("https://api.anthropic.com");
        assert_eq!(url, "https://api.anthropic.com/v1/messages");
    }

    // ── LlmPolicy parsing tests ──────────────────────────────────────────

    #[test]
    fn llm_policy_from_str_all_values() {
        assert_eq!(LlmPolicy::from_str("local_only"), Some(LlmPolicy::LocalOnly));
        assert_eq!(LlmPolicy::from_str("redact_private"), Some(LlmPolicy::RedactPrivate));
        assert_eq!(LlmPolicy::from_str("tee_required"), Some(LlmPolicy::TeeRequired));
        assert_eq!(LlmPolicy::from_str("allow_cloud"), Some(LlmPolicy::AllowCloud));
        assert_eq!(LlmPolicy::from_str("invalid"), None);
    }

    // ── Rule engine tests ─────────────────────────────────────────────────

    #[test]
    fn rule_engine_no_rules() {
        let result = reason_rules("test prompt", &[], &[]);
        let (resp, _, _) = result.unwrap();
        assert!(resp.contains("No rules matched"), "got: {resp}");
    }

    #[test]
    fn rule_engine_single_condition_match() {
        let rules = vec![Rule {
            name: "price_alert".to_string(),
            conditions: vec!["price".to_string()],
            action: "check pricing".to_string(),
            priority: 1,
        }];
        let wm = vec![("price".to_string(), "100".to_string())];
        let (resp, _, _) = reason_rules("what?", &rules, &wm).unwrap();
        assert_eq!(resp, "check pricing");
    }

    #[test]
    fn rule_engine_multiple_conditions_all_must_match() {
        let rules = vec![Rule {
            name: "high_price_alert".to_string(),
            conditions: vec!["price".to_string(), "high".to_string()],
            action: "negotiate".to_string(),
            priority: 1,
        }];

        // Only "price" in WM, not "high" -> should not match
        let wm_partial = vec![("price".to_string(), "100".to_string())];
        let (resp, _, _) = reason_rules("query", &rules, &wm_partial).unwrap();
        assert!(resp.contains("No rules matched"), "got: {resp}");

        // Both present -> should match
        let wm_full = vec![
            ("price".to_string(), "100".to_string()),
            ("level".to_string(), "high".to_string()),
        ];
        let (resp, _, _) = reason_rules("query", &rules, &wm_full).unwrap();
        assert_eq!(resp, "negotiate");
    }

    #[test]
    fn rule_engine_case_insensitive() {
        let rules = vec![Rule {
            name: "test".to_string(),
            conditions: vec!["URGENT".to_string()],
            action: "handle urgently".to_string(),
            priority: 1,
        }];
        let wm = vec![("status".to_string(), "urgent task".to_string())];
        let (resp, _, _) = reason_rules("check", &rules, &wm).unwrap();
        assert_eq!(resp, "handle urgently");
    }

    #[test]
    fn rule_engine_priority_ordering() {
        let rules = vec![
            Rule {
                name: "low".to_string(),
                conditions: vec!["task".to_string()],
                action: "low priority action".to_string(),
                priority: 1,
            },
            Rule {
                name: "high".to_string(),
                conditions: vec!["task".to_string()],
                action: "high priority action".to_string(),
                priority: 10,
            },
            Rule {
                name: "mid".to_string(),
                conditions: vec!["task".to_string()],
                action: "mid priority action".to_string(),
                priority: 5,
            },
        ];
        let wm = vec![("task".to_string(), "something".to_string())];
        let (resp, _, _) = reason_rules("go", &rules, &wm).unwrap();
        // Highest priority first
        assert!(resp.starts_with("high priority action"), "got: {resp}");
        assert!(resp.contains("mid priority action"));
        assert!(resp.ends_with("low priority action"), "got: {resp}");
    }

    #[test]
    fn rule_engine_multiple_rules_joined() {
        let rules = vec![
            Rule {
                name: "r1".to_string(),
                conditions: vec!["alpha".to_string()],
                action: "action_a".to_string(),
                priority: 2,
            },
            Rule {
                name: "r2".to_string(),
                conditions: vec!["beta".to_string()],
                action: "action_b".to_string(),
                priority: 1,
            },
        ];
        let wm = vec![
            ("alpha".to_string(), "yes".to_string()),
            ("beta".to_string(), "yes".to_string()),
        ];
        let (resp, _, _) = reason_rules("go", &rules, &wm).unwrap();
        assert_eq!(resp, "action_a; action_b");
    }

    #[test]
    fn rule_engine_condition_matches_key_or_value() {
        let rules = vec![Rule {
            name: "test".to_string(),
            conditions: vec!["temperature".to_string()],
            action: "adjust cooling".to_string(),
            priority: 1,
        }];

        // Condition matches the KEY
        let wm_key = vec![("temperature".to_string(), "72".to_string())];
        let (resp, _, _) = reason_rules("check", &rules, &wm_key).unwrap();
        assert_eq!(resp, "adjust cooling");

        // Condition matches the VALUE
        let wm_val = vec![("sensor".to_string(), "temperature_high".to_string())];
        let (resp, _, _) = reason_rules("check", &rules, &wm_val).unwrap();
        assert_eq!(resp, "adjust cooling");
    }

    // ── ReasoningResult construction test ──────────────────────────────────

    #[test]
    fn reasoning_result_construction() {
        let result = ReasoningResult {
            response: "test response".to_string(),
            duration_ms: 42,
            backend_name: "rule_engine".to_string(),
            tokens_used: Some(100),
            input_tokens: Some(40),
            output_tokens: Some(60),
            success: true,
        };
        assert_eq!(result.response, "test response");
        assert_eq!(result.duration_ms, 42);
        assert_eq!(result.backend_name, "rule_engine");
        assert_eq!(result.tokens_used, Some(100));
        assert_eq!(result.input_tokens, Some(40));
        assert_eq!(result.output_tokens, Some(60));
        assert!(result.success);
    }

    // ── reason_with_backend integration test (rule engine only, no network) ──

    #[test]
    fn reason_with_backend_rule_engine() {
        let backend = ReasoningBackend::RuleEngine {
            rules: vec![Rule {
                name: "greet".to_string(),
                conditions: vec!["hello".to_string()],
                action: "wave back".to_string(),
                priority: 1,
            }],
        };
        let wm = vec![("greeting".to_string(), "hello world".to_string())];
        let result = reason_with_backend(&backend, "respond", &wm, 30);
        assert!(result.success);
        assert_eq!(result.response, "wave back");
        assert_eq!(result.backend_name, "rule_engine");
        assert!(result.duration_ms < 1000); // should be nearly instant
    }

    #[test]
    fn reason_with_backend_rule_engine_no_match() {
        let backend = ReasoningBackend::RuleEngine { rules: Vec::new() };
        let result = reason_with_backend(&backend, "test prompt", &[], 30);
        assert!(result.success);
        assert!(result.response.contains("No rules matched"), "got: {}", result.response);
    }

    // ── ReasoningStep chain cap test ──────────────────────────────────────

    #[test]
    fn reasoning_chain_cap_at_1000() {
        use crate::agent_memory::{Brain, BrainConfig, ReasoningStep};

        let mut brain = Brain::new(BrainConfig {
            working_capacity: 5,
            persistence_path: ":memory:".to_string(),
            ..BrainConfig::default()
        })
        .unwrap();

        for i in 0..1050 {
            brain.record_reasoning_step(ReasoningStep {
                step_number: i,
                backend: "test".to_string(),
                prompt: format!("prompt {i}"),
                response: format!("response {i}"),
                timestamp: "2026-01-01T00:00:00Z".to_string(),
                duration_ms: 1,
                tokens_used: None,
            });
        }

        assert_eq!(brain.reasoning_chain.len(), 1000);
        // Oldest entries should have been dropped
        assert_eq!(brain.reasoning_chain[0].step_number, 50);
    }
}
