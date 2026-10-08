//! SEC1 honesty-sweep verification (wave2, 2026-09-05).
//!
//! Proves the four S1–S4 fixes end-to-end through the public stdlib surface.
//! The unit tests added inside `src/stdlib/{gama_api,crypto,copy_engine,agent}.rs`
//! carry the same assertions; this file exists so the fixes are executable even
//! when unrelated in-flight unit-test code breaks the `cargo test --lib` binary.
//!
//! Offline by design: no live network calls.

use tallow::interp::Value;
use tallow::stdlib;

fn field<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    fields.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn step(name: &str, action: &str, args: Vec<Value>) -> Value {
    Value::Struct {
        name: "PlaybookStep".into(),
        fields: vec![
            ("name".into(), Value::String(name.into())),
            ("action".into(), Value::String(action.into())),
            ("args".into(), Value::Array(args)),
        ],
    }
}

// ── S1: gama_api ───────────────────────────────────────────────────────

#[test]
fn s1_brute_login_off_by_default_and_capped_when_opted_in() {
    // All environment reads/writes for this module are confined to this single
    // test so parallel tests cannot race on the opt-in variable.
    let env = "TALLOW_GAMA_PROBE_ALLOWED";
    let preset = std::env::var(env).map(|v| v.trim() == "1").unwrap_or(false);
    // Safety: single-threaded env mutation confined to this test (edition 2024
    // marks set_var/remove_var unsafe).
    if !preset {
        // Default (no opt-in): refused before any I/O, naming the gate/env.
        let r = stdlib::dispatch(
            "gama_api",
            "brute_login",
            vec![Value::Int(100_000), Value::Int(100_001)],
        );
        let msg = match r {
            Some(Err(m)) => m,
            other => panic!("brute_login must refuse by default, got {other:?}"),
        };
        assert!(msg.contains(env), "err should name the opt-in env: {msg}");
        assert!(msg.contains("disabled by default"), "err should say disabled: {msg}");
    }

    // With the opt-in granted, the mandatory per-run attempt cap still refuses
    // a 101-attempt range BEFORE any network I/O.
    unsafe { std::env::set_var(env, "1") };
    let r = stdlib::dispatch(
        "gama_api",
        "brute_login",
        vec![Value::Int(0), Value::Int(100)],
    );
    let msg = match r {
        Some(Err(m)) => m,
        other => panic!("wide range must hit the attempt cap, got {other:?}"),
    };
    assert!(msg.contains("cap"), "err should mention the rate-limit cap: {msg}");

    if !preset {
        unsafe { std::env::remove_var(env) };
    }
}

#[test]
fn s1_transport_errors_and_missing_args_surface_as_err() {
    // Missing-arg errors are Err, not Ok("error...").
    let r = stdlib::dispatch("gama_api", "login", vec![]);
    assert!(matches!(r, Some(Err(_))), "login() missing arg must be Err, got {r:?}");
    let r = stdlib::dispatch("gama_api", "get_main_menu", vec![]);
    assert!(matches!(r, Some(Err(_))), "missing token must be Err, got {r:?}");
    assert!(stdlib::dispatch("gama_api", "no_such_fn", vec![]).is_none());
}

#[test]
fn s1_get_config_does_not_leak_vendor_headers() {
    let v = stdlib::dispatch("gama_api", "get_config", vec![])
        .expect("get_config should route")
        .expect("get_config should succeed");

    fn contains(value: &Value, needle: &str) -> bool {
        match value {
            Value::String(s) => s.contains(needle),
            Value::Array(items) => items.iter().any(|i| contains(i, needle)),
            Value::Map(entries) => entries
                .iter()
                .any(|(k, val)| contains(k, needle) || contains(val, needle)),
            _ => false,
        }
    }
    assert!(matches!(&v, Value::Map(_)), "expected an object map, got {v:?}");
    assert!(!contains(&v, "werfjkachi"), "get_config leaks the vendor header value");
    assert!(!contains(&v, "login_header"), "get_config leaks a login_header key");
    assert!(!contains(&v, "data_header"), "get_config leaks a data_header key");
}

// ── S2: crypto Tpm.seal plaintext echo ─────────────────────────────────

#[test]
fn s2_tpm_seal_no_plaintext_echo_and_roundtrip() {
    let sealed = stdlib::dispatch(
        "crypto",
        "tpm_seal",
        vec![
            Value::String("hunter2-secret".into()),
            Value::String("pcr-0,pcr-7".into()),
        ],
    )
    .expect("tpm_seal should route")
    .expect("tpm_seal should succeed");

    let Value::Struct { name, fields } = &sealed else {
        panic!("expected TpmSealedData struct, got {sealed:?}");
    };
    assert_eq!(name, "TpmSealedData");
    // No plaintext echo anywhere in the sealed struct.
    assert!(
        fields.iter().all(|(k, _)| k != "original_data"),
        "sealed struct must not carry original_data"
    );
    for (k, v) in fields {
        if let Value::String(s) = v {
            assert!(
                !s.contains("hunter2-secret"),
                "sealed struct leaks plaintext via field '{k}'"
            );
        }
    }

    // Correct policy still round-trips through unseal.
    let unsealed = stdlib::dispatch(
        "crypto",
        "tpm_unseal",
        vec![sealed.clone(), Value::String("pcr-0,pcr-7".into())],
    )
    .expect("tpm_unseal should route")
    .expect("tpm_unseal should succeed");
    assert_eq!(unsealed.as_string(), "hunter2-secret");

    // Wrong policy is an honest error.
    let bad = stdlib::dispatch(
        "crypto",
        "tpm_unseal",
        vec![sealed, Value::String("pcr-0,pcr-1".into())],
    )
    .expect("tpm_unseal should route");
    assert!(bad.is_err(), "wrong PCR policy must fail the AEAD check");
}

// ── S3: the copy path a .tl script actually reaches moves real bytes ────

#[test]
fn s3_copy_path_copies_real_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src.bin");
    let dst = tmp.path().join("dst.bin");
    let payload = b"real bytes \x00\x01\x02\xff";
    std::fs::write(&src, payload).unwrap();

    // `FileCopy.copy(src, dst)` in .tl is mapped by the interpreter onto
    // transfer.dispatch("fast_copy", ...) (interp.rs), which routes through the
    // tallow-copy-engine crate. This test guards that surface, not the retired
    // src/stdlib/copy_engine.rs module (deleted: it was a second, weaker copy
    // implementation with no dispatch entry, unreachable from .tl).
    let stats = tallow::stdlib::transfer::dispatch(
        "fast_copy",
        vec![
            Value::String(src.to_string_lossy().into_owned()),
            Value::String(dst.to_string_lossy().into_owned()),
        ],
    )
    .expect("fast_copy must be a registered transfer function")
    .expect("fast_copy must perform real I/O and succeed");

    assert_eq!(std::fs::read(&dst).unwrap(), payload, "destination bytes");
    let bytes_copied = match &stats {
        Value::Struct { fields, .. } => fields
            .iter()
            .find(|(key, _)| key == "bytes_copied")
            .map(|(_, value)| value.clone()),
        other => panic!("expected CopyStats struct, got {other:?}"),
    };
    assert!(
        matches!(bytes_copied, Some(Value::Int(n)) if n == payload.len() as i128),
        "real byte count, got {bytes_copied:?}"
    );

    // Missing source: honest error, never a silent success.
    let missing = tmp.path().join("nope.txt");
    let err = tallow::stdlib::transfer::dispatch(
        "fast_copy",
        vec![
            Value::String(missing.to_string_lossy().into_owned()),
            Value::String(dst.to_string_lossy().into_owned()),
        ],
    )
    .expect("fast_copy must be a registered transfer function")
    .expect_err("a missing source must error");
    assert!(!err.is_empty(), "error message must not be empty");
}

// ── S4: agent Playbook.execute honest dispatch ─────────────────────────

fn spawn_pb(name: &str, steps: Vec<Value>) -> Value {
    stdlib::dispatch("agent", "spawn", vec![Value::String(name.into()), Value::Array(steps)])
        .expect("spawn should route")
        .expect("spawn should succeed")
}

#[test]
fn s4_playbook_unsupported_action_errs_not_simulated() {
    let pb = spawn_pb("p", vec![step("fetch-page", "fetch", vec![])]);
    let r = stdlib::dispatch_method(&pb, "execute", vec![]);
    let msg = match r {
        Some(Err(m)) => m,
        other => panic!("'fetch' must not simulate success; got {other:?}"),
    };
    assert!(msg.contains("does not implement"), "{msg}");
    assert!(msg.contains("fetch"), "error names the action: {msg}");
}

#[test]
fn s4_playbook_record_honors_args() {
    let pb = spawn_pb(
        "p",
        vec![step("capture", "record", vec![Value::String("note".into()), Value::Int(42)])],
    );
    let ex = stdlib::dispatch_method(&pb, "execute", vec![])
        .expect("execute should route")
        .expect("record is supported and should succeed");
    let Value::Struct { fields, .. } = ex else { panic!("expected Playbook") };

    // Executed steps carry the args (not discarded).
    let Value::Array(executed) = field(&fields, "steps").unwrap() else {
        panic!("steps must be an array");
    };
    let Value::Struct { fields: sf, .. } = &executed[0] else { panic!() };
    assert!(matches!(field(sf, "args"), Some(Value::Array(a)) if a.len() == 2));

    // StepResult records the args verbatim as output.
    let Value::Array(results) = field(&fields, "results").unwrap() else {
        panic!("results must be an array");
    };
    let Value::Struct { fields: rf, .. } = &results[0] else { panic!() };
    assert!(matches!(field(rf, "status"), Some(Value::String(s)) if s == "succeeded"));
    let Value::Array(output) = field(rf, "output").unwrap() else {
        panic!("record step must have an output array");
    };
    assert_eq!(output.len(), 2);
    assert_eq!(output[0].as_string(), "note");
    assert!(matches!(output[1], Value::Int(42)));
}

#[test]
fn s4_playbook_fail_records_reason() {
    let pb = spawn_pb(
        "p",
        vec![step("x", "fail", vec![Value::String("denied".into())])],
    );
    let ex = stdlib::dispatch_method(&pb, "execute", vec![])
        .expect("execute should route")
        .expect("execute should succeed");
    let Value::Struct { fields, .. } = ex else { panic!() };
    let Value::Array(results) = field(&fields, "results").unwrap() else {
        panic!("results must be an array");
    };
    let Value::Struct { fields: rf, .. } = &results[0] else { panic!() };
    assert!(matches!(field(rf, "status"), Some(Value::String(s)) if s == "failed"));
    assert!(matches!(field(rf, "reason"), Some(Value::String(s)) if s == "denied"));
}
