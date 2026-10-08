#!/usr/bin/env python3
"""Normalize legacy Tallow target manifests into target-manifest v2.

This is Linux-native and stdlib-only by design. It is a producer-migration
adapter for Phase 2 BLK-008: v1/string targets -> canonical v2 object targets.
It does not execute requests and does not prove launcher/runtime support.
"""
from __future__ import annotations

import argparse
import copy
import hashlib
import json
import re
import sys
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OUTPUT_DIR = ROOT / "artifacts" / "phase2" / "normalized-targets"

METHODS = {"GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"}
BODY_KINDS = {"none", "json", "form", "text", "bytes_ref"}
BODY_REDACTIONS = {"none", "hash", "omit"}
BROWSER_FALLBACK_MODES = {"never", "reasoned", "always"}
ARTIFACT_CAPTURE_BODY = {"none", "redacted", "full"}
ARTIFACT_SCREENSHOT_HAR = {"never", "on_fallback_failure", "always"}
SOURCE_AUTHORITIES = {"public_web", "owned_system", "licensed_api", "user_provided", "unknown"}
LEGAL_BASES = {"legitimate_interest", "contract", "consent", "public_task", "research", "unknown"}
PII_POLICIES = {"no_pii_expected", "redact", "allow_with_approval", "block"}
ROBOTS_MODES = {"strict", "advisory", "off"}

TOP_ALLOWED = {
    "schema_version",
    "manifest_id",
    "description",
    "targets",
    "defaults",
    "policy",
    "migration",
    "schedule",
    "tags",
}
TARGET_ALLOWED = {
    "id",
    "url",
    "method",
    "headers",
    "body",
    "graphql",
    "auth_ref",
    "extraction_schema_ref",
    "browser_fallback",
    "artifact_policy",
    "compliance",
    "retry",
    "tags",
}
DEFAULTS_ALLOWED = {"headers", "retry", "browser_fallback", "artifact_policy"}
POLICY_ALLOWED = {"allowlist", "denylist", "robots", "rate_limits", "cost_budget", "approval_mode"}
LEGACY_TOP_KEYS = {"targets", "headers", "auth", "retry", "per_domain", "policy", "schema_version", "description", "tags", "schedule"}
LEGACY_TARGET_KEYS = {
    "id",
    "name",
    "url",
    "target_url",
    "method",
    "headers",
    "payload",
    "body",
    "graphql",
    "auth",
    "auth_ref",
    "extraction_schema_ref",
    "browser_fallback",
    "artifact_policy",
    "compliance",
    "retry",
    "tags",
}


class NormalizationError(Exception):
    """Raised when normalization cannot produce a valid v2 manifest."""


class Context:
    def __init__(self, mode: str) -> None:
        self.mode = mode
        self.warnings: list[dict[str, str]] = []
        self.actions: list[dict[str, str]] = []
        self.errors: list[dict[str, str]] = []

    def warn(self, code: str, path: str, message: str) -> None:
        self.warnings.append({"code": code, "path": path, "message": message})

    def action(self, code: str, path: str, message: str) -> None:
        self.actions.append({"code": code, "path": path, "message": message})

    def error(self, code: str, path: str, message: str) -> None:
        self.errors.append({"code": code, "path": path, "message": message})


def stable_json(data: Any) -> str:
    return json.dumps(data, indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def read_json_input(path_arg: str) -> tuple[Any, bytes, str]:
    if path_arg == "-":
        text = sys.stdin.read()
        return json.loads(text), text.encode("utf-8"), "<stdin>"
    path = Path(path_arg)
    if not path.is_absolute():
        path = ROOT / path
    raw = path.read_bytes()
    return json.loads(raw.decode("utf-8")), raw, str(path.relative_to(ROOT) if path.is_relative_to(ROOT) else path)


def default_output_path(input_arg: str, source_hash: str) -> Path:
    if input_arg == "-":
        stem = "stdin"
    else:
        stem = Path(input_arg).name
        if stem.endswith(".json"):
            stem = stem[:-5]
    return DEFAULT_OUTPUT_DIR / f"{stem}.{source_hash[:12]}.target-manifest.v2.json"


def default_report_path(output_path: Path) -> Path:
    name = output_path.name
    suffix = ".target-manifest.v2.json"
    if name.endswith(suffix):
        name = name[: -len(suffix)] + ".normalization-report.json"
    else:
        name = output_path.stem + ".normalization-report.json"
    return output_path.with_name(name)


def rel_path(path: Path) -> str:
    try:
        return str(path.relative_to(ROOT))
    except ValueError:
        return str(path)


def is_http_url(value: Any) -> bool:
    if not isinstance(value, str):
        return False
    parsed = urlparse(value)
    return parsed.scheme in {"http", "https"} and bool(parsed.netloc)


def host_for_url(url: str) -> str:
    parsed = urlparse(url)
    host = parsed.hostname or "unknown-host"
    return host.lower()


def sanitize_id(value: str) -> str:
    cleaned = re.sub(r"[^A-Za-z0-9_.:-]+", "_", value.strip())
    cleaned = cleaned.strip("._:-")
    return cleaned or "target"


def generated_target_id(url: str, index: int, used: set[str]) -> str:
    parsed = urlparse(url)
    host = sanitize_id((parsed.hostname or "target").replace(".", "_"))
    path = sanitize_id((parsed.path or "/").strip("/").replace("/", "_"))
    if not path:
        path = "root"
    digest = hashlib.sha256(f"{index}:{url}".encode("utf-8")).hexdigest()[:8]
    base = sanitize_id(f"target_{host}_{path}_{digest}")[:96]
    candidate = base
    n = 2
    while candidate in used:
        candidate = f"{base}_{n}"
        n += 1
    used.add(candidate)
    return candidate


def require_dict(value: Any, path: str) -> dict[str, Any]:
    if not isinstance(value, dict):
        raise NormalizationError(f"{path} must be an object")
    return value


def clone_json(value: Any) -> Any:
    return copy.deepcopy(value)


def unique_strings(values: list[Any]) -> list[str]:
    seen: set[str] = set()
    out: list[str] = []
    for value in values:
        if not isinstance(value, str):
            continue
        if value not in seen:
            seen.add(value)
            out.append(value)
    return out


def normalize_headers(value: Any, ctx: Context, path: str) -> dict[str, str] | None:
    if value is None:
        return None
    if not isinstance(value, dict):
        ctx.error("headers.type", path, "headers must be an object")
        return None
    out: dict[str, str] = {}
    for key, val in value.items():
        if not isinstance(key, str) or not key:
            ctx.error("headers.key", path, "header names must be non-empty strings")
            continue
        if not isinstance(val, str):
            ctx.warn("headers.value_coerced", f"{path}.{key}", "header value coerced to string")
            val = str(val)
        out[key] = val
    return out or None


def map_retry(value: Any, ctx: Context, path: str) -> dict[str, Any] | None:
    if value is None:
        return None
    if not isinstance(value, dict):
        ctx.error("retry.type", path, "retry must be an object")
        return None
    out: dict[str, Any] = {}
    max_attempts = value.get("max_attempts")
    if max_attempts is not None:
        if isinstance(max_attempts, int) and 1 <= max_attempts <= 10:
            out["max_attempts"] = max_attempts
        else:
            ctx.error("retry.max_attempts", path, "max_attempts must be an integer in [1, 10]")
    backoff = value.get("backoff_ms")
    if backoff is not None:
        if isinstance(backoff, list) and all(isinstance(v, int) and v >= 0 for v in backoff):
            out["backoff_ms"] = backoff
        else:
            ctx.error("retry.backoff_ms", path, "backoff_ms must be an array of non-negative integers")
    kinds: list[str] = []
    if isinstance(value.get("retry_on_error_kinds"), list):
        kinds.extend(str(v) for v in value["retry_on_error_kinds"] if isinstance(v, str))
    if value.get("retry_on_transport_errors") is True:
        kinds.extend(["transport", "dns", "tls", "timeout"])
    statuses = value.get("retry_on_status")
    if isinstance(statuses, list):
        for status in statuses:
            if not isinstance(status, int):
                ctx.warn("retry.status_ignored", path, f"ignored non-integer retry_on_status value: {status!r}")
                continue
            if status == 408:
                kinds.append("timeout")
            elif status == 429:
                kinds.append("rate_limited")
            elif 400 <= status <= 499:
                kinds.append("http_4xx")
            elif 500 <= status <= 599:
                kinds.append("http_5xx")
    if kinds:
        out["retry_on_error_kinds"] = unique_strings(kinds)
    if "wave_concurrency" in value:
        ctx.warn("retry.wave_concurrency_dropped", path, "v2 retry does not carry wave_concurrency; keep scheduler concurrency outside target manifest v2")
    unknown = sorted(set(value) - {"max_attempts", "retry_on_error_kinds", "retry_on_transport_errors", "retry_on_status", "backoff_ms", "wave_concurrency"})
    for key in unknown:
        ctx.warn("retry.unknown_key_dropped", f"{path}.{key}", "unknown retry key is not representable in v2 retry")
    return out or None


def normalize_body(value: Any, ctx: Context, path: str) -> dict[str, Any] | None:
    if value is None:
        return None
    if isinstance(value, dict) and "kind" in value:
        out = clone_json(value)
        kind = out.get("kind")
        if kind not in BODY_KINDS:
            ctx.error("body.kind", path, f"invalid body kind: {kind!r}")
        redaction = out.get("redaction")
        if redaction is not None and redaction not in BODY_REDACTIONS:
            ctx.error("body.redaction", path, f"invalid body redaction: {redaction!r}")
        unknown = sorted(set(out) - {"kind", "value", "content_type", "redaction"})
        for key in unknown:
            ctx.error("body.unknown_key", f"{path}.{key}", "body has key not allowed by v2 schema")
        return out
    if isinstance(value, (dict, list, int, float, bool)):
        ctx.action("body.payload_mapped", path, "legacy payload mapped to v2 JSON body with hash redaction")
        return {
            "content_type": "application/json",
            "kind": "json",
            "redaction": "hash",
            "value": value,
        }
    if isinstance(value, str):
        ctx.action("body.payload_mapped", path, "legacy string payload mapped to v2 text body with hash redaction")
        return {
            "content_type": "text/plain; charset=utf-8",
            "kind": "text",
            "redaction": "hash",
            "value": value,
        }
    ctx.error("body.unsupported", path, f"unsupported body/payload value type: {type(value).__name__}")
    return None


def normalize_graphql(value: Any, ctx: Context, path: str) -> dict[str, Any] | None:
    if value is None:
        return None
    if not isinstance(value, dict):
        ctx.error("graphql.type", path, "graphql must be an object")
        return None
    out = clone_json(value)
    if "operation_type" not in out:
        ctx.error("graphql.operation_type", path, "graphql.operation_type is required when graphql metadata is present")
    elif out["operation_type"] not in {"query", "mutation"}:
        ctx.error("graphql.operation_type", path, "graphql.operation_type must be query or mutation")
    unknown = sorted(set(out) - {"operation_type", "operation_name", "query_ref", "variables"})
    for key in unknown:
        ctx.error("graphql.unknown_key", f"{path}.{key}", "graphql key is not allowed by v2 schema")
    return out


def normalize_browser_fallback(value: Any, ctx: Context, path: str, default_mode: str) -> dict[str, Any]:
    if value is None:
        return {"mode": default_mode}
    if not isinstance(value, dict):
        ctx.error("browser_fallback.type", path, "browser_fallback must be an object")
        return {"mode": default_mode}
    out = clone_json(value)
    mode = out.get("mode")
    if mode not in BROWSER_FALLBACK_MODES:
        ctx.error("browser_fallback.mode", path, "browser_fallback.mode must be never, reasoned, or always")
    unknown = sorted(set(out) - {"mode", "reasons", "max_fallbacks_per_domain"})
    for key in unknown:
        ctx.error("browser_fallback.unknown_key", f"{path}.{key}", "browser_fallback key is not allowed by v2 schema")
    return out


def normalize_artifact_policy(value: Any, ctx: Context, path: str, default_capture_body: str) -> dict[str, Any]:
    if value is None:
        return {
            "capture_body": default_capture_body,
            "har": "never",
            "response_snippet_bytes": 4096,
            "screenshots": "never",
        }
    if not isinstance(value, dict):
        ctx.error("artifact_policy.type", path, "artifact_policy must be an object")
        return {"capture_body": default_capture_body}
    out = clone_json(value)
    if "capture_body" in out and out["capture_body"] not in ARTIFACT_CAPTURE_BODY:
        ctx.error("artifact_policy.capture_body", path, "capture_body must be none, redacted, or full")
    for key in ("screenshots", "har"):
        if key in out and out[key] not in ARTIFACT_SCREENSHOT_HAR:
            ctx.error("artifact_policy.mode", f"{path}.{key}", f"{key} must be never, on_fallback_failure, or always")
    unknown = sorted(set(out) - {"capture_body", "screenshots", "har", "response_snippet_bytes"})
    for key in unknown:
        ctx.error("artifact_policy.unknown_key", f"{path}.{key}", "artifact_policy key is not allowed by v2 schema")
    return out


def robots_mode_from_policy(policy: dict[str, Any] | None, fallback: str) -> str:
    if isinstance(policy, dict):
        robots = policy.get("robots")
        if isinstance(robots, dict) and robots.get("mode") in ROBOTS_MODES:
            return str(robots["mode"])
    return fallback


def synthesize_compliance(args: argparse.Namespace, policy: dict[str, Any] | None) -> dict[str, Any]:
    robots_mode = robots_mode_from_policy(policy, args.default_robots_mode)
    return {
        "legal_basis": "unknown",
        "pii_policy": "redact",
        "purpose": args.default_purpose,
        "requires_approval": True,
        "retention_days": args.default_retention_days,
        "robots_mode": robots_mode,
        "source_authority": "public_web",
    }


def normalize_compliance(value: Any, ctx: Context, path: str, args: argparse.Namespace, policy: dict[str, Any] | None, synthesized: bool) -> dict[str, Any]:
    if value is None:
        if args.mode in {"strict", "production"} and not args.allow_synthesized_compliance:
            ctx.error("compliance.missing", path, "compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode")
        ctx.warn("compliance.synthesized", path, "synthesized conservative compliance metadata; this is not production-gated proof")
        return synthesize_compliance(args, policy)
    if not isinstance(value, dict):
        ctx.error("compliance.type", path, "compliance must be an object")
        return synthesize_compliance(args, policy)
    out = clone_json(value)
    defaults = synthesize_compliance(args, policy)
    for key, default in defaults.items():
        if key not in out and key != "requires_approval":
            if args.mode in {"strict", "production"} and not args.allow_synthesized_compliance:
                ctx.error("compliance.key_missing", f"{path}.{key}", "required compliance key is missing")
            ctx.warn("compliance.key_synthesized", f"{path}.{key}", "missing compliance key synthesized conservatively")
            out[key] = default
    if out.get("source_authority") not in SOURCE_AUTHORITIES:
        ctx.error("compliance.source_authority", path, "invalid source_authority")
    if out.get("legal_basis") not in LEGAL_BASES:
        ctx.error("compliance.legal_basis", path, "invalid legal_basis")
    if out.get("pii_policy") not in PII_POLICIES:
        ctx.error("compliance.pii_policy", path, "invalid pii_policy")
    if not isinstance(out.get("purpose"), str) or not out.get("purpose"):
        ctx.error("compliance.purpose", path, "purpose must be a non-empty string")
    if not isinstance(out.get("retention_days"), int) or out.get("retention_days") < 1:
        ctx.error("compliance.retention_days", path, "retention_days must be a positive integer")
    if out.get("robots_mode") not in ROBOTS_MODES:
        ctx.error("compliance.robots_mode", path, "robots_mode must be strict, advisory, or off")
    if args.mode == "production":
        if out.get("legal_basis") == "unknown":
            ctx.error("compliance.production_unknown_legal_basis", path, "production mode rejects unknown legal_basis")
        if out.get("requires_approval") is True:
            ctx.error("compliance.production_requires_approval", path, "production mode rejects targets that still require approval")
        if synthesized:
            ctx.error("compliance.production_synthesized", path, "production mode rejects synthesized compliance")
    unknown = sorted(set(out) - {"source_authority", "purpose", "legal_basis", "pii_policy", "retention_days", "robots_mode", "requires_approval", "approval_ref"})
    for key in unknown:
        ctx.error("compliance.unknown_key", f"{path}.{key}", "compliance key is not allowed by v2 schema")
    return out


def synthesize_policy(urls: list[str], args: argparse.Namespace) -> dict[str, Any]:
    hosts = sorted({host_for_url(url) for url in urls})
    patterns: list[str] = []
    for url in urls:
        parsed = urlparse(url)
        if parsed.scheme and parsed.netloc:
            pattern = f"{parsed.scheme}://{parsed.netloc}/*"
            if pattern not in patterns:
                patterns.append(pattern)
    per_domain = {
        host: {
            "concurrent": 4,
            "cooldown_ms": 250,
            "requests_per_minute": 60,
        }
        for host in hosts
    }
    return {
        "allowlist": {
            "domains": hosts,
            "url_patterns": patterns,
        },
        "approval_mode": "required_for_sensitive",
        "denylist": {},
        "rate_limits": {
            "per_domain": per_domain or {"default": {"concurrent": 4, "cooldown_ms": 250, "requests_per_minute": 60}},
            "per_ip_pool": {
                "default": {
                    "concurrent": 8,
                    "cooldown_ms": 100,
                    "requests_per_minute": 120,
                }
            },
        },
        "robots": {
            "mode": args.default_robots_mode,
        },
    }


def normalize_policy(value: Any, urls: list[str], ctx: Context, args: argparse.Namespace) -> tuple[dict[str, Any], bool]:
    synthesized = False
    if value is None:
        synthesized = True
        if args.mode in {"strict", "production"} and not args.allow_synthesized_policy:
            ctx.error("policy.missing", "policy", "policy is missing; pass --allow-synthesized-policy to synthesize in strict/production mode")
        ctx.warn("policy.synthesized", "policy", "synthesized conservative allowlist/rate-limit policy from target URLs")
        return synthesize_policy(urls, args), synthesized
    if not isinstance(value, dict):
        ctx.error("policy.type", "policy", "policy must be an object")
        return synthesize_policy(urls, args), True
    out = clone_json(value)
    synthetic = synthesize_policy(urls, args)
    for key in ("allowlist", "denylist", "robots", "rate_limits"):
        if key not in out:
            synthesized = True
            if args.mode in {"strict", "production"} and not args.allow_synthesized_policy:
                ctx.error("policy.key_missing", f"policy.{key}", "required policy key is missing")
            ctx.warn("policy.key_synthesized", f"policy.{key}", "missing policy key synthesized conservatively")
            out[key] = synthetic[key]
    unknown = sorted(set(out) - POLICY_ALLOWED)
    for key in unknown:
        ctx.error("policy.unknown_key", f"policy.{key}", "policy key is not allowed by target-manifest v2")
    robots = out.get("robots")
    if not isinstance(robots, dict) or robots.get("mode") not in ROBOTS_MODES:
        ctx.error("policy.robots", "policy.robots", "policy.robots.mode must be strict, advisory, or off")
    return out, synthesized


def extract_legacy_targets(data: dict[str, Any]) -> tuple[list[Any], str]:
    if isinstance(data.get("targets"), list):
        return data["targets"], "targets"
    input_obj = data.get("input")
    if isinstance(input_obj, dict) and isinstance(input_obj.get("targets"), list):
        return input_obj["targets"], "input.targets"
    raise NormalizationError("legacy manifest must contain targets[] or input.targets[]")


def target_url_from_entry(entry: Any) -> str | None:
    if isinstance(entry, str):
        return entry
    if isinstance(entry, dict):
        value = entry.get("url") or entry.get("target_url")
        return value if isinstance(value, str) else None
    return None


def normalize_legacy_manifest(data: dict[str, Any], ctx: Context, args: argparse.Namespace, source_ref: str, source_hash: str) -> dict[str, Any]:
    if not args.allow_unknown_legacy_keys:
        allowed_top = LEGACY_TOP_KEYS | {"input", "run", "limits"}
        for key in sorted(set(data) - allowed_top):
            if ctx.mode in {"strict", "production"}:
                ctx.error("legacy.unknown_top_key", key, "unknown legacy top-level key")
            else:
                ctx.warn("legacy.unknown_top_key", key, "unknown legacy top-level key ignored")
    raw_targets, targets_path = extract_legacy_targets(data)
    if not raw_targets:
        ctx.error("targets.empty", targets_path, "targets must be non-empty")
        raw_targets = []
    urls: list[str] = []
    for i, entry in enumerate(raw_targets):
        url = target_url_from_entry(entry)
        if url:
            urls.append(url)
    policy, policy_synthesized = normalize_policy(data.get("policy"), urls, ctx, args)

    global_headers = normalize_headers(data.get("headers"), ctx, "headers")
    global_retry = map_retry(data.get("retry"), ctx, "retry")
    per_domain = data.get("per_domain") if isinstance(data.get("per_domain"), dict) else {}
    if data.get("auth") and not args.auth_ref:
        auth = data.get("auth")
        if not (isinstance(auth, dict) and auth.get("mode") == "none"):
            message = "legacy inline auth is not copied into v2; pass --auth-ref to reference a vault/secret entry"
            if args.mode in {"strict", "production"}:
                ctx.error("auth.inline_not_migrated", "auth", message)
            else:
                ctx.warn("auth.inline_not_migrated", "auth", message)

    defaults: dict[str, Any] = {}
    if global_headers:
        defaults["headers"] = global_headers
    if global_retry:
        defaults["retry"] = global_retry
    defaults["artifact_policy"] = normalize_artifact_policy(None, ctx, "defaults.artifact_policy", args.default_capture_body)
    defaults["browser_fallback"] = normalize_browser_fallback(None, ctx, "defaults.browser_fallback", args.default_browser_fallback)

    used_ids: set[str] = set()
    targets: list[dict[str, Any]] = []
    for index, entry in enumerate(raw_targets):
        path = f"{targets_path}[{index}]"
        if isinstance(entry, str):
            target_obj: dict[str, Any] = {"url": entry}
            ctx.action("target.string_migrated", path, "legacy string target migrated to v2 object target")
        elif isinstance(entry, dict):
            target_obj = clone_json(entry)
            if not args.allow_unknown_legacy_keys:
                unknown = sorted(set(target_obj) - LEGACY_TARGET_KEYS)
                for key in unknown:
                    if args.mode in {"strict", "production"}:
                        ctx.error("legacy.target_unknown_key", f"{path}.{key}", "unknown legacy target key")
                    else:
                        ctx.warn("legacy.target_unknown_key", f"{path}.{key}", "unknown legacy target key ignored")
            ctx.action("target.object_migrated", path, "legacy object target migrated to v2 object target")
        else:
            ctx.error("target.type", path, "target must be a URL string or object with url")
            continue

        url = target_url_from_entry(target_obj)
        if not is_http_url(url):
            ctx.error("target.url", path, "target URL must be HTTP(S)")
            continue
        assert isinstance(url, str)
        method = str(target_obj.get("method") or "GET").upper()
        if method not in METHODS:
            ctx.error("target.method", path, f"unsupported HTTP method: {method}")
            method = "GET"
        tid = target_obj.get("id") or target_obj.get("name")
        if isinstance(tid, str) and tid.strip():
            tid = sanitize_id(tid)
            if tid in used_ids:
                ctx.warn("target.id_duplicate", path, f"duplicate target id {tid!r}; generating deterministic id")
                tid = generated_target_id(url, index, used_ids)
            else:
                used_ids.add(tid)
        else:
            tid = generated_target_id(url, index, used_ids)

        target: dict[str, Any] = {
            "compliance": normalize_compliance(target_obj.get("compliance"), ctx, f"{path}.compliance", args, policy, synthesized=True),
            "id": tid,
            "method": method,
            "url": url,
        }

        host = host_for_url(url)
        target_headers: dict[str, str] = {}
        domain_override = per_domain.get(host) if isinstance(per_domain, dict) else None
        if isinstance(domain_override, dict):
            domain_headers = normalize_headers(domain_override.get("headers"), ctx, f"per_domain.{host}.headers")
            if domain_headers:
                target_headers.update(domain_headers)
            domain_retry = map_retry(domain_override.get("retry"), ctx, f"per_domain.{host}.retry")
            if domain_retry:
                target["retry"] = domain_retry
            if domain_override.get("auth") and not args.auth_ref:
                ctx.warn("auth.domain_inline_not_migrated", f"per_domain.{host}.auth", "domain inline auth is not copied into v2; use --auth-ref")
        object_headers = normalize_headers(target_obj.get("headers"), ctx, f"{path}.headers")
        if object_headers:
            target_headers.update(object_headers)
        if target_headers:
            target["headers"] = target_headers

        if args.auth_ref:
            target["auth_ref"] = args.auth_ref
        elif isinstance(target_obj.get("auth_ref"), str) and target_obj.get("auth_ref"):
            target["auth_ref"] = target_obj["auth_ref"]
        elif target_obj.get("auth"):
            message = "target inline auth is not copied into v2; use auth_ref"
            if args.mode in {"strict", "production"}:
                ctx.error("auth.target_inline_not_migrated", f"{path}.auth", message)
            else:
                ctx.warn("auth.target_inline_not_migrated", f"{path}.auth", message)

        body_source = target_obj.get("body") if "body" in target_obj else target_obj.get("payload")
        body = normalize_body(body_source, ctx, f"{path}.body")
        if body is not None:
            target["body"] = body
        graphql = normalize_graphql(target_obj.get("graphql"), ctx, f"{path}.graphql")
        if graphql is not None:
            target["graphql"] = graphql
        if isinstance(target_obj.get("extraction_schema_ref"), str):
            target["extraction_schema_ref"] = target_obj["extraction_schema_ref"]
        if target_obj.get("browser_fallback") is not None:
            target["browser_fallback"] = normalize_browser_fallback(target_obj.get("browser_fallback"), ctx, f"{path}.browser_fallback", args.default_browser_fallback)
        if target_obj.get("artifact_policy") is not None:
            target["artifact_policy"] = normalize_artifact_policy(target_obj.get("artifact_policy"), ctx, f"{path}.artifact_policy", args.default_capture_body)
        target_retry = map_retry(target_obj.get("retry"), ctx, f"{path}.retry")
        if target_retry:
            target["retry"] = target_retry
        tags = target_obj.get("tags")
        if isinstance(tags, list):
            target["tags"] = unique_strings(tags)
        targets.append(target)

    manifest_id = args.manifest_id or sanitize_id(f"normalized-{Path(source_ref).stem}-{source_hash[:12]}")
    raw_input_tags = data.get("tags")
    input_tags: list[Any] = raw_input_tags if isinstance(raw_input_tags, list) else []
    manifest: dict[str, Any] = {
        "defaults": defaults,
        "description": args.description or "Generated by scripts/normalize_tallow_targets.py from a legacy Tallow target manifest.",
        "manifest_id": manifest_id,
        "migration": {
            "from_schema_versions": [str(data.get("schema_version") or "legacy-string-targets"), "configs/tallow/targets.schema.json"],
            "notes": "Linux-native Phase 2 BLK-008 v1->v2 normalization. Legacy string targets became object targets with deterministic ids and method GET; synthesized compliance remains approval-required.",
            "string_targets_default_method": "GET",
        },
        "policy": policy,
        "schema_version": "tallow.target_manifest.v2",
        "schedule": clone_json(data.get("schedule")) if isinstance(data.get("schedule"), dict) else {"mode": "manual"},
        "tags": unique_strings(["phase2", "normalized", "blk-008", *input_tags]),
        "targets": targets,
    }
    if policy_synthesized:
        ctx.action("policy.synthesized", "policy", "manifest policy was synthesized from target URLs")
    return manifest


def normalize_existing_v2(data: dict[str, Any], ctx: Context, args: argparse.Namespace) -> dict[str, Any]:
    manifest = clone_json(data)
    if args.manifest_id:
        manifest["manifest_id"] = args.manifest_id
    if args.description:
        manifest["description"] = args.description
    ctx.action("manifest.v2_canonicalized", "manifest", "existing v2 manifest canonicalized and validated")
    return manifest


def validate_v2_manifest(manifest: Any, label: str) -> list[dict[str, str]]:
    violations: list[dict[str, str]] = []

    def add(code: str, path: str, message: str) -> None:
        violations.append({"code": code, "path": path, "message": message})

    if not isinstance(manifest, dict):
        add("manifest.type", label, "manifest must be an object")
        return violations
    unknown_top = sorted(set(manifest) - TOP_ALLOWED)
    for key in unknown_top:
        add("manifest.unknown_key", f"{label}.{key}", "top-level key is not allowed by v2 schema")
    for key in ("schema_version", "manifest_id", "targets", "policy"):
        if key not in manifest:
            add("manifest.required", f"{label}.{key}", "required top-level key missing")
    if manifest.get("schema_version") != "tallow.target_manifest.v2":
        add("manifest.schema_version", f"{label}.schema_version", "schema_version must be tallow.target_manifest.v2")
    if not isinstance(manifest.get("manifest_id"), str) or not re.match(r"^[A-Za-z0-9_.:-]+$", str(manifest.get("manifest_id", ""))):
        add("manifest.manifest_id", f"{label}.manifest_id", "manifest_id must match ^[A-Za-z0-9_.:-]+$")
    defaults = manifest.get("defaults")
    if defaults is not None:
        if not isinstance(defaults, dict):
            add("defaults.type", f"{label}.defaults", "defaults must be an object")
        else:
            for key in sorted(set(defaults) - DEFAULTS_ALLOWED):
                add("defaults.unknown_key", f"{label}.defaults.{key}", "defaults key is not allowed by v2 schema")
    policy = manifest.get("policy")
    if not isinstance(policy, dict):
        add("policy.type", f"{label}.policy", "policy must be an object")
    else:
        for key in ("allowlist", "denylist", "robots", "rate_limits"):
            if key not in policy:
                add("policy.required", f"{label}.policy.{key}", "required policy key missing")
        for key in sorted(set(policy) - POLICY_ALLOWED):
            add("policy.unknown_key", f"{label}.policy.{key}", "policy key is not allowed by v2 schema")
        robots = policy.get("robots")
        if not isinstance(robots, dict) or robots.get("mode") not in ROBOTS_MODES:
            add("policy.robots", f"{label}.policy.robots", "robots.mode must be strict, advisory, or off")
    targets = manifest.get("targets")
    if not isinstance(targets, list) or not targets:
        add("targets.type", f"{label}.targets", "targets must be a non-empty array")
        return violations
    ids: set[str] = set()
    for index, target in enumerate(targets):
        path = f"{label}.targets[{index}]"
        if not isinstance(target, dict):
            add("target.type", path, "target must be an object, not a legacy string")
            continue
        for key in sorted(set(target) - TARGET_ALLOWED):
            add("target.unknown_key", f"{path}.{key}", "target key is not allowed by v2 schema")
        tid = target.get("id")
        if not isinstance(tid, str) or not re.match(r"^[A-Za-z0-9_.:-]+$", tid):
            add("target.id", f"{path}.id", "target id is required and must match ^[A-Za-z0-9_.:-]+$")
        elif tid in ids:
            add("target.id_unique", f"{path}.id", f"duplicate target id: {tid}")
        else:
            ids.add(tid)
        if not is_http_url(target.get("url")):
            add("target.url", f"{path}.url", "target url must be HTTP(S)")
        if target.get("method") not in METHODS:
            add("target.method", f"{path}.method", "target method is required and must be valid")
        body = target.get("body")
        if body is not None:
            if not isinstance(body, dict):
                add("target.body", f"{path}.body", "body must be an object")
            else:
                if body.get("kind") not in BODY_KINDS:
                    add("target.body.kind", f"{path}.body.kind", "invalid body kind")
                if body.get("redaction") is not None and body.get("redaction") not in BODY_REDACTIONS:
                    add("target.body.redaction", f"{path}.body.redaction", "invalid body redaction")
        compliance = target.get("compliance")
        if not isinstance(compliance, dict):
            add("target.compliance", f"{path}.compliance", "compliance object is required")
        else:
            for key in ("source_authority", "purpose", "legal_basis", "pii_policy", "retention_days", "robots_mode"):
                if key not in compliance:
                    add("target.compliance.required", f"{path}.compliance.{key}", "required compliance key missing")
            if compliance.get("source_authority") not in SOURCE_AUTHORITIES:
                add("target.compliance.source_authority", f"{path}.compliance.source_authority", "invalid source_authority")
            if compliance.get("legal_basis") not in LEGAL_BASES:
                add("target.compliance.legal_basis", f"{path}.compliance.legal_basis", "invalid legal_basis")
            if compliance.get("pii_policy") not in PII_POLICIES:
                add("target.compliance.pii_policy", f"{path}.compliance.pii_policy", "invalid pii_policy")
            if compliance.get("robots_mode") not in ROBOTS_MODES:
                add("target.compliance.robots_mode", f"{path}.compliance.robots_mode", "invalid robots_mode")
            if not isinstance(compliance.get("retention_days"), int) or compliance.get("retention_days", 0) < 1:
                add("target.compliance.retention_days", f"{path}.compliance.retention_days", "retention_days must be positive integer")
    return violations


def build_report(
    args: argparse.Namespace,
    ctx: Context,
    source_ref: str,
    source_hash: str,
    output_path: Path | None,
    output_hash: str | None,
    target_count: int,
) -> dict[str, Any]:
    return {
        "schema_version": "tallow.target_normalization_report.v1",
        "mode": args.mode,
        "passed": not ctx.errors,
        "source": {
            "path": source_ref,
            "sha256": source_hash,
        },
        "output": {
            "path": rel_path(output_path) if output_path else None,
            "sha256": output_hash,
        },
        "target_count": target_count,
        "actions": ctx.actions,
        "warnings": ctx.warnings,
        "errors": ctx.errors,
    }


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Normalize Tallow target manifests to tallow.target_manifest.v2")
    parser.add_argument("--input", required=True, help="Input JSON manifest path, or '-' for stdin")
    parser.add_argument("--output", help="Output v2 manifest path. Defaults to artifacts/phase2/normalized-targets/<input>.<sha12>.target-manifest.v2.json")
    parser.add_argument("--report-path", help="Optional normalization report path. Defaults to sibling report when --write-report-default is used")
    parser.add_argument("--write-report-default", action="store_true", help="Write the default sibling normalization report when --report-path is omitted")
    parser.add_argument("--stdout", action="store_true", help="Write normalized manifest JSON to stdout instead of a file")
    parser.add_argument("--check", action="store_true", help="Validate normalization without writing the normalized manifest")
    parser.add_argument("--mode", choices=["compat", "strict", "production"], default="compat", help="Normalization strictness")
    parser.add_argument("--manifest-id", help="Override manifest_id")
    parser.add_argument("--description", help="Override description")
    parser.add_argument("--auth-ref", help="Vault/secret reference to use when legacy auth is present")
    parser.add_argument("--default-purpose", default="legacy_target_migration", help="Purpose used for synthesized compliance")
    parser.add_argument("--default-retention-days", type=int, default=30, help="Retention days used for synthesized compliance")
    parser.add_argument("--default-robots-mode", choices=sorted(ROBOTS_MODES), default="advisory", help="Robots mode used for synthesized policy/compliance")
    parser.add_argument("--default-browser-fallback", choices=sorted(BROWSER_FALLBACK_MODES), default="never", help="Default browser fallback mode")
    parser.add_argument("--default-capture-body", choices=sorted(ARTIFACT_CAPTURE_BODY), default="redacted", help="Default artifact body capture policy")
    parser.add_argument("--allow-synthesized-policy", action="store_true", help="Allow missing policy synthesis in strict/production mode")
    parser.add_argument("--allow-synthesized-compliance", action="store_true", help="Allow missing compliance synthesis in strict/production mode")
    parser.add_argument("--allow-unknown-legacy-keys", action="store_true", help="Ignore unknown keys in legacy input")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv or sys.argv[1:])
    ctx = Context(args.mode)
    try:
        data, raw, source_ref = read_json_input(args.input)
        source_hash = sha256_hex(raw)
        if not isinstance(data, dict):
            raise NormalizationError("input manifest must be a JSON object")
        if data.get("schema_version") == "tallow.target_manifest.v2":
            manifest = normalize_existing_v2(data, ctx, args)
        else:
            manifest = normalize_legacy_manifest(data, ctx, args, source_ref, source_hash)
        violations = validate_v2_manifest(manifest, "normalized_manifest")
        for violation in violations:
            ctx.error(violation["code"], violation["path"], violation["message"])
        if ctx.errors:
            raise NormalizationError(f"normalization failed with {len(ctx.errors)} error(s)")
        output_json = stable_json(manifest)
        output_hash = sha256_hex(output_json.encode("utf-8"))
        output_path: Path | None = None
        if args.output:
            output_path = Path(args.output)
            if not output_path.is_absolute():
                output_path = ROOT / output_path
        elif not args.stdout:
            output_path = default_output_path(args.input, source_hash)
        report_path: Path | None = None
        if args.report_path:
            report_path = Path(args.report_path)
            if not report_path.is_absolute():
                report_path = ROOT / report_path
        elif args.write_report_default and output_path is not None:
            report_path = default_report_path(output_path)
        if args.stdout and not args.check:
            sys.stdout.write(output_json)
        if output_path is not None and not args.check:
            output_path.parent.mkdir(parents=True, exist_ok=True)
            output_path.write_text(output_json, encoding="utf-8")
        report = build_report(args, ctx, source_ref, source_hash, output_path, output_hash, len(manifest.get("targets", [])))
        if report_path is not None:
            report_path.parent.mkdir(parents=True, exist_ok=True)
            report_path.write_text(stable_json(report), encoding="utf-8")
        if args.check:
            destination = rel_path(output_path) if output_path else "stdout"
            print(f"target normalization check passed: {destination}")
        elif not args.stdout:
            print(f"target manifest normalized: {rel_path(output_path) if output_path else 'stdout'}")
        if ctx.warnings:
            print(f"normalization warnings: {len(ctx.warnings)}", file=sys.stderr)
        return 0
    except (OSError, json.JSONDecodeError, NormalizationError) as exc:
        if isinstance(exc, NormalizationError) and ctx.errors:
            for error in ctx.errors[:20]:
                print(f"- {error['code']} {error['path']}: {error['message']}", file=sys.stderr)
        print(f"target normalization failed: {exc}", file=sys.stderr)
        try:
            report_path = Path(args.report_path) if args.report_path else None
            if report_path is not None:
                if not report_path.is_absolute():
                    report_path = ROOT / report_path
                report_path.parent.mkdir(parents=True, exist_ok=True)
                source_hash = locals().get("source_hash", "")
                source_ref = locals().get("source_ref", args.input)
                report = build_report(args, ctx, source_ref, source_hash, None, None, 0)
                report_path.write_text(stable_json(report), encoding="utf-8")
        except Exception:
            pass
        return 1


if __name__ == "__main__":
    sys.exit(main())
