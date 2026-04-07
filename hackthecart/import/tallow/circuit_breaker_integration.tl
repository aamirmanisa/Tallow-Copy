// hackthecart/import/tallow/circuit_breaker_integration.tl
// Redis-backed circuit breaker wrapper. Spec: W5-T9.
//
// Wraps the existing Rust circuit_breaker.rs module via the Tallow
// dispatch layer. Each tier crawler imports this file and wraps its
// per-domain call with `with_circuit_breaker(domain, f)` — on 5
// consecutive failures for a domain, the circuit opens for 10 minutes,
// preventing further calls and saving IP reputation.

import tallow.db
import tallow.log
import tallow.time

const FAILURE_THRESHOLD: u32 = 5
const OPEN_DURATION: Duration = 10.minutes
const REDIS_KEY_PREFIX: String = "htc:cb:"

struct CircuitState {
    domain:       String,
    state:        String,   // "closed" | "open" | "half-open"
    failures:     u32,
    opened_at:    Timestamp?,
    last_failure: Timestamp?
}

fn with_circuit_breaker<T>(domain: String, f: fn() -> Result<T>) -> Result<T> {
    let state = load_state(domain)?

    if state.state == "open" {
        let elapsed = tallow.time.now() - state.opened_at.unwrap()
        if elapsed < OPEN_DURATION {
            bail "circuit open for {domain}, retry in {OPEN_DURATION - elapsed}"
        }
        // Transition to half-open and try one request.
        save_state(domain, CircuitState {
            domain: domain, state: "half-open", failures: 0,
            opened_at: None, last_failure: state.last_failure
        })?
    }

    match f() {
        Ok(value) -> {
            // Success closes the circuit.
            save_state(domain, CircuitState {
                domain: domain, state: "closed", failures: 0,
                opened_at: None, last_failure: None
            })?
            Ok(value)
        }
        Err(e) -> {
            let new_failures = state.failures + 1
            if new_failures >= FAILURE_THRESHOLD {
                save_state(domain, CircuitState {
                    domain:       domain,
                    state:        "open",
                    failures:     new_failures,
                    opened_at:    Some(tallow.time.now()),
                    last_failure: Some(tallow.time.now())
                })?
                tallow.log.warn(
                    "circuit OPEN for {domain} after {new_failures} failures"
                )
            } else {
                save_state(domain, CircuitState {
                    domain:       domain,
                    state:        state.state,
                    failures:     new_failures,
                    opened_at:    state.opened_at,
                    last_failure: Some(tallow.time.now())
                })?
            }
            Err(e)
        }
    }
}

fn load_state(domain: String) -> Result<CircuitState> {
    let key = "{REDIS_KEY_PREFIX}{domain}"
    let raw = tallow.db.redis_get(key)?

    if raw == None {
        Ok(CircuitState {
            domain: domain, state: "closed", failures: 0,
            opened_at: None, last_failure: None
        })
    } else {
        tallow.json.parse::<CircuitState>(raw.unwrap())
    }
}

fn save_state(domain: String, state: CircuitState) -> Result<()> {
    let key = "{REDIS_KEY_PREFIX}{domain}"
    let encoded = tallow.json.stringify(state)
    tallow.db.redis_set(key, encoded, ttl: 1.hour)?
    Ok(())
}
