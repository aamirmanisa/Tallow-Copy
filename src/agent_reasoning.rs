//! Agent Reasoning Engine -- pluggable backends for cognitive reasoning.
//!
//! Three backend modes:
//! - **CloudLLM**: OpenAI-compatible API via HTTP POST (GPT-4, Claude, etc.)
//! - **LocalLLM**: Ollama API via HTTP POST (llama3, mistral, etc.)
//! - **RuleEngine**: Condition-action rules evaluated against working memory
//!
//! All reasoning steps are logged in an auditable chain.

use std::time::Duration;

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

    // Extract tokens_used from Ok result for cloud backend
    let (response, tokens_used, success) = match result {
        Ok((resp, tokens)) => (resp, tokens, true),
        Err(e) => (format!("reasoning error: {e}"), None, false),
    };

    ReasoningResult {
        response,
        duration_ms,
        backend_name: backend.name().to_string(),
        tokens_used,
        success,
    }
}

// ── Cloud LLM backend ────────────────────────────────────────────────────────

/// Send a prompt to an OpenAI-compatible API endpoint.
fn reason_cloud(
    backend: &ReasoningBackend,
    prompt: &str,
    timeout_secs: u64,
) -> Result<(String, Option<u32>), String> {
    let ReasoningBackend::CloudLLM {
        api_url,
        api_key,
        model,
    } = backend
    else {
        return Err("reason_cloud called with non-cloud backend".to_string());
    };

    let url = resolve_cloud_url(api_url);

    let body = serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": 1024
    });

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build()
        .new_agent();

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

    let json: serde_json::Value =
        serde_json::from_str(&body_str).map_err(|e| format!("cloud LLM response parse failed: {e}"))?;

    parse_cloud_response(&json)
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

/// Parse an OpenAI-compatible chat completion response.
/// Extracted as a separate function for unit testing with mock JSON.
pub fn parse_cloud_response(json: &serde_json::Value) -> Result<(String, Option<u32>), String> {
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

    let tokens = json
        .get("usage")
        .and_then(|u| u.get("total_tokens"))
        .and_then(|t| t.as_u64())
        .map(|t| t as u32);

    Ok((content.to_string(), tokens))
}

// ── Local LLM backend (Ollama) ───────────────────────────────────────────────

/// Send a prompt to an Ollama API endpoint.
fn reason_local(
    backend: &ReasoningBackend,
    prompt: &str,
    timeout_secs: u64,
) -> Result<(String, Option<u32>), String> {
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
/// Extracted as a separate function for unit testing with mock JSON.
pub fn parse_local_response(json: &serde_json::Value) -> Result<(String, Option<u32>), String> {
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

    Ok((response.to_string(), None))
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
) -> Result<(String, Option<u32>), String> {
    if rules.is_empty() {
        return Ok((format!("No rules matched for: {prompt}"), None));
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
        Ok((format!("No rules matched for: {prompt}"), None))
    } else {
        Ok((fired_actions.join("; "), None))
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
                "total_tokens": 150
            }
        });
        let (content, tokens) = parse_cloud_response(&json).unwrap();
        assert_eq!(content, "The answer is 42.");
        assert_eq!(tokens, Some(150));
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
        let (content, tokens) = parse_cloud_response(&json).unwrap();
        assert_eq!(content, "hello");
        assert_eq!(tokens, None);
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

    // ── Local response parsing tests ──────────────────────────────────────

    #[test]
    fn parse_local_response_valid() {
        let json = serde_json::json!({
            "response": "Local model says hello!"
        });
        let (content, tokens) = parse_local_response(&json).unwrap();
        assert_eq!(content, "Local model says hello!");
        assert_eq!(tokens, None);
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

    // ── Rule engine tests ─────────────────────────────────────────────────

    #[test]
    fn rule_engine_no_rules() {
        let result = reason_rules("test prompt", &[], &[]);
        let (resp, _) = result.unwrap();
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
        let (resp, _) = reason_rules("what?", &rules, &wm).unwrap();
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
        let (resp, _) = reason_rules("query", &rules, &wm_partial).unwrap();
        assert!(resp.contains("No rules matched"), "got: {resp}");

        // Both present -> should match
        let wm_full = vec![
            ("price".to_string(), "100".to_string()),
            ("level".to_string(), "high".to_string()),
        ];
        let (resp, _) = reason_rules("query", &rules, &wm_full).unwrap();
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
        let (resp, _) = reason_rules("check", &rules, &wm).unwrap();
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
        let (resp, _) = reason_rules("go", &rules, &wm).unwrap();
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
        let (resp, _) = reason_rules("go", &rules, &wm).unwrap();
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
        let (resp, _) = reason_rules("check", &rules, &wm_key).unwrap();
        assert_eq!(resp, "adjust cooling");

        // Condition matches the VALUE
        let wm_val = vec![("sensor".to_string(), "temperature_high".to_string())];
        let (resp, _) = reason_rules("check", &rules, &wm_val).unwrap();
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
            success: true,
        };
        assert_eq!(result.response, "test response");
        assert_eq!(result.duration_ms, 42);
        assert_eq!(result.backend_name, "rule_engine");
        assert_eq!(result.tokens_used, Some(100));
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
