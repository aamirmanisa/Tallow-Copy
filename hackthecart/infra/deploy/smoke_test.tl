// hackthecart/infra/deploy/smoke_test.tl
// Post-deploy smoke test (W6-T10). Run as part of systemd oneshot
// `hackthecart-smoke-test.service` after every deploy, and invoked
// manually from deploy.sh stage 10 as a final gate.
//
// Verifies that every critical component is reachable and producing
// the expected response shape. Exits 0 on full pass, non-zero on any
// failure with a clear message identifying which component is broken.

import tallow.http
import tallow.db
import tallow.log
import tallow.process

struct ComponentResult {
    name:   String,
    ok:     bool,
    detail: String
}

fn main() -> i32 {
    tallow.log.info("smoke test starting")

    let results = [
        check_postgres(),
        check_meilisearch(),
        check_fastembed(),
        check_api_search(),
        check_api_typeahead(),
        check_api_honesty_audit(),
        check_systemd_services()
    ]

    var passed: u32 = 0
    var failed: u32 = 0
    for r in results {
        if r.ok {
            tallow.log.info("  [PASS] {r.name}: {r.detail}")
            passed = passed + 1
        } else {
            tallow.log.error("  [FAIL] {r.name}: {r.detail}")
            failed = failed + 1
        }
    }

    tallow.log.info("smoke test: {passed} passed, {failed} failed")
    if failed > 0 { 1 } else { 0 }
}

// ----- Component checks -----

fn check_postgres() -> ComponentResult {
    match tallow.db.query("SELECT 1 AS alive") {
        Ok(_) -> ComponentResult { name: "postgres", ok: true, detail: "SELECT 1 ok" }
        Err(e) -> ComponentResult { name: "postgres", ok: false, detail: "{e}" }
    }
}

fn check_meilisearch() -> ComponentResult {
    match tallow.http.get("http://127.0.0.1:7700/health") {
        Ok(resp) -> {
            if resp.status == 200 {
                ComponentResult { name: "meilisearch", ok: true, detail: "200 /health" }
            } else {
                ComponentResult {
                    name: "meilisearch", ok: false,
                    detail: "unexpected status {resp.status}"
                }
            }
        }
        Err(e) -> ComponentResult { name: "meilisearch", ok: false, detail: "{e}" }
    }
}

fn check_fastembed() -> ComponentResult {
    match tallow.http.get("http://127.0.0.1:8090/health") {
        Ok(resp) if resp.status == 200 ->
            ComponentResult { name: "fastembed", ok: true, detail: "200 /health" }
        Ok(resp) ->
            ComponentResult {
                name: "fastembed", ok: false,
                detail: "unexpected status {resp.status}"
            }
        Err(e) -> ComponentResult { name: "fastembed", ok: false, detail: "{e}" }
    }
}

fn check_api_search() -> ComponentResult {
    match tallow.http.get("http://127.0.0.1:8080/api/v1/search?q=eggs") {
        Ok(resp) if resp.status == 200 -> {
            let parsed = tallow.json.parse(resp.text())
            if parsed.is_ok() {
                ComponentResult {
                    name: "api /search", ok: true, detail: "200 + valid JSON"
                }
            } else {
                ComponentResult {
                    name: "api /search", ok: false, detail: "invalid JSON body"
                }
            }
        }
        Ok(resp) -> ComponentResult {
            name: "api /search", ok: false,
            detail: "status {resp.status}"
        }
        Err(e) -> ComponentResult { name: "api /search", ok: false, detail: "{e}" }
    }
}

fn check_api_typeahead() -> ComponentResult {
    match tallow.http.get("http://127.0.0.1:8080/api/v1/search/typeahead?q=ch") {
        Ok(resp) if resp.status == 200 ->
            ComponentResult { name: "api /typeahead", ok: true, detail: "200" }
        Ok(resp) -> ComponentResult {
            name: "api /typeahead", ok: false, detail: "status {resp.status}"
        }
        Err(e) -> ComponentResult { name: "api /typeahead", ok: false, detail: "{e}" }
    }
}

fn check_api_honesty_audit() -> ComponentResult {
    match tallow.http.get("http://127.0.0.1:8080/honesty-audit.json") {
        Ok(resp) if resp.status == 200 ->
            ComponentResult {
                name: "api /honesty-audit", ok: true,
                detail: "200 + {resp.body.len} bytes"
            }
        Ok(resp) -> ComponentResult {
            name: "api /honesty-audit", ok: false,
            detail: "status {resp.status}"
        }
        Err(e) -> ComponentResult { name: "api /honesty-audit", ok: false, detail: "{e}" }
    }
}

fn check_systemd_services() -> ComponentResult {
    let required = [
        "hackthecart-api.service",
        "hackthecart-fastembed.service",
        "hackthecart-indexer.service",
        "meilisearch.service",
        "crawler-t5-prime.service"
    ]
    var missing: []String = []
    for svc in required {
        let result = tallow.process.run("systemctl", ["is-active", svc])
        if result.stdout.trim() != "active" {
            missing.push(svc)
        }
    }
    if missing.len == 0 {
        ComponentResult {
            name: "systemd services",
            ok: true,
            detail: "{required.len} units active"
        }
    } else {
        ComponentResult {
            name: "systemd services",
            ok: false,
            detail: "inactive: {missing.join(\", \")}"
        }
    }
}
