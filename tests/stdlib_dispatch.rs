//! Integration tests for stdlib dispatch infrastructure.
//!
//! Tests the full pipeline: lex -> parse -> typecheck -> interpret/privacy-check
//! Verifies:
//! 1. Module-qualified calls route through stdlib dispatch
//! 2. Backward compatibility with existing builtins (db.*, KeyPair.*, fetch, print)
//! 3. Privacy pass catches secret/private data in I/O sinks (fs.write_file, log.info)
//! 4. Typeck detects http.get/http.post as network-touching (requiring @legal)

use tallow::interp::Interpreter;
use tallow::legal_pass::LegalPass;
use tallow::lexer;
use tallow::parser;
use tallow::privacy_pass::PrivacyPass;
use tallow::typeck::TypeChecker;

// ── Helpers ──────────────────────────────────────────────────────────────────

fn run_interp(source: &str) -> Result<tallow::interp::Value, tallow::interp::RuntimeError> {
    let (tokens, lex_errors) = lexer::tokenize(source);
    assert!(lex_errors.is_empty(), "lex errors: {lex_errors:?}");
    let program = parser::Parser::parse(tokens).expect("parse error");
    let mut interp = Interpreter::new();
    interp.run(&program)
}

fn run_interp_output(source: &str) -> (tallow::interp::Value, Vec<String>) {
    let (tokens, lex_errors) = lexer::tokenize(source);
    assert!(lex_errors.is_empty(), "lex errors: {lex_errors:?}");
    let program = parser::Parser::parse(tokens).expect("parse error");
    let mut interp = Interpreter::new();
    let result = interp.run(&program).unwrap();
    (result, interp.output)
}

fn run_privacy_pass(source: &str) -> tallow::error::Diagnostics {
    let (tokens, _) = lexer::tokenize(source);
    let program = parser::Parser::parse(tokens).unwrap();
    let (env, _) = TypeChecker::new(&program).check();
    PrivacyPass::new(&program, &env).check()
}

fn run_legal_pass(source: &str) -> tallow::error::Diagnostics {
    let (tokens, errors) = lexer::tokenize(source);
    assert!(errors.is_empty(), "lex errors: {errors:?}");
    let program = parser::Parser::parse(tokens).expect("parse error");
    let (env, _) = TypeChecker::new(&program).check();
    let (diags, _) = LegalPass::new(&program, &env).check();
    diags
}

// ── 1. Dispatch routing tests ────────────────────────────────────────────────

#[test]
fn stdlib_dispatch_fs_read_file_routes_through_stdlib() {
    // fs.read_file is now implemented in stdlib/fs.rs (Phase 12-05).
    // Reading a nonexistent file should produce fs.read_file error, NOT "undefined function".
    let result = run_interp(
        r#"
        fn main() {
            fs.read_file("__nonexistent_test_file__.txt")
        }
        "#,
    );
    assert!(result.is_err(), "fs.read_file on missing file should error");
    let err_msg = format!("{}", result.unwrap_err());
    assert!(
        err_msg.contains("fs.read_file"),
        "Expected 'fs.read_file' error, got: {err_msg}"
    );
    assert!(
        !err_msg.contains("undefined function"),
        "Should NOT be 'undefined function' error, got: {err_msg}"
    );
}

#[test]
fn stdlib_dispatch_fs_write_file_works() {
    // fs.write_file is now implemented (Phase 12-05). Writing to a valid temp path should work.
    let tmp = std::env::temp_dir().join("tallow_dispatch_test.txt");
    let path_str = tmp.to_string_lossy().replace('\\', "/");
    let result = run_interp(
        &format!(
            r#"
            fn main() {{
                fs.write_file("{path_str}", "dispatch test")
            }}
            "#
        ),
    );
    assert!(result.is_ok(), "fs.write_file should succeed: {:?}", result.err());
    let content = std::fs::read_to_string(&tmp).expect("file should exist");
    assert_eq!(content, "dispatch test");
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn stdlib_dispatch_math_tan_now_works() {
    // math.tan is now implemented in stdlib/math.rs (Phase 12-01).
    let result = run_interp(
        r#"
        fn main() {
            let x = math.tan(0.0)
            print(x)
        }
        "#,
    );
    assert!(result.is_ok(), "math.tan should work: {:?}", result.err());
}

// ── 2. Backward compatibility tests ──────────────────────────────────────────

#[test]
fn backward_compat_db_memory_still_works() {
    // db.memory() is an existing builtin -- NOT a stdlib module function.
    // The dispatch hook should return None for "db" (unknown module),
    // letting it fall through to the existing match arm.
    let (_, output) = run_interp_output(
        r#"
        fn main() {
            let conn = db.memory()
            print("db ok")
        }
        "#,
    );
    assert_eq!(output, vec!["db ok"]);
}

#[test]
fn backward_compat_fs_exists_still_works() {
    // fs.exists is implemented inline in interp.rs. The stdlib stub returns
    // None for it, so it falls through to the inline implementation.
    let (_, output) = run_interp_output(
        r#"
        fn main() {
            print(fs.exists("/nonexistent_path_99999"))
        }
        "#,
    );
    assert_eq!(output, vec!["false"]);
}

#[test]
fn backward_compat_math_sqrt_still_works() {
    let (_, output) = run_interp_output(
        r#"
        fn main() {
            print(math.sqrt(9.0))
        }
        "#,
    );
    assert_eq!(output, vec!["3"]);
}

#[test]
fn backward_compat_log_info_still_works() {
    let (_, output) = run_interp_output(
        r#"
        fn main() {
            log.info("test message")
        }
        "#,
    );
    assert_eq!(output.len(), 1);
    assert!(output[0].starts_with("[INFO] ["), "should have structured format: {}", output[0]);
    assert!(output[0].ends_with("] test message"), "should end with message: {}", output[0]);
}

#[test]
fn backward_compat_time_now_still_works() {
    let result = run_interp(
        r#"
        fn main() {
            let t = time.now()
        }
        "#,
    );
    assert!(result.is_ok(), "time.now() should work: {:?}", result.err());
}

#[test]
fn backward_compat_json_parse_still_works() {
    // Build JSON from a map literal, then parse it back — avoids escape issues
    let (_, output) = run_interp_output(
        r#"fn main() {
            let m = {"x": 42}
            let s = m.to_json()
            let result = json.parse(s)
            if let Ok(data) = result {
                print("json ok")
            }
        }"#,
    );
    assert_eq!(output, vec!["json ok"]);
}

// ── 3. Privacy violation tests (I/O sinks) ───────────────────────────────────

#[test]
fn privacy_fs_write_file_with_secret_is_error() {
    // Writing a secret type to a file should be caught by the privacy pass.
    let diags = run_privacy_pass(
        r#"
        type Password = secret String
        fn leak(pw: Password) {
            fs.write_file("log.txt", pw)
        }
        "#,
    );
    assert!(
        diags.has_errors(),
        "fs.write_file with secret should produce privacy error"
    );
    let errors: Vec<_> = diags.items.iter().filter(|d| d.code == "E0201").collect();
    assert!(
        !errors.is_empty(),
        "Expected E0201 (secret type cannot be serialized), got: {:?}",
        diags.items
    );
}

#[test]
fn privacy_fs_write_file_with_private_is_error() {
    let diags = run_privacy_pass(
        r#"
        type Email = private String
        fn leak(email: Email) {
            fs.write_file("log.txt", email)
        }
        "#,
    );
    assert!(
        diags.has_errors(),
        "fs.write_file with private type should produce privacy error"
    );
    let errors: Vec<_> = diags.items.iter().filter(|d| d.code == "E0200").collect();
    assert!(
        !errors.is_empty(),
        "Expected E0200 (private type cannot be logged), got: {:?}",
        diags.items
    );
}

#[test]
fn privacy_log_info_with_private_is_error() {
    // Logging a private type without .redact()/.hash() should be caught.
    let diags = run_privacy_pass(
        r#"
        type Email = private String
        fn leak(email: Email) {
            log.info(email)
        }
        "#,
    );
    assert!(
        diags.has_errors(),
        "log.info with private type should produce privacy error"
    );
    let errors: Vec<_> = diags.items.iter().filter(|d| d.code == "E0200").collect();
    assert!(
        !errors.is_empty(),
        "Expected E0200 (private type cannot be logged), got: {:?}",
        diags.items
    );
}

#[test]
fn privacy_log_info_with_redacted_is_ok() {
    // Using .redact() on a private type before logging is the SAFE path.
    let diags = run_privacy_pass(
        r#"
        type Email = private String
        fn safe_log(email: Email) {
            log.info(email.redact())
        }
        "#,
    );
    assert!(
        !diags.has_errors(),
        "log.info with .redact() should NOT produce error: {:?}",
        diags.items
    );
}

// ── 4. Network detection tests (typeck) ──────────────────────────────────────

#[test]
fn typeck_http_get_requires_legal_annotation() {
    // A function containing http.get() without @legal should produce a legal error.
    // The typeck pass marks the function as network-touching, then the legal pass
    // produces E0100 for missing @legal.
    let diags = run_legal_pass(
        r#"fn scrape(url: String) -> String {
            http.get(url)
        }"#,
    );
    assert!(
        diags.has_errors(),
        "http.get without @legal should produce error"
    );
    let legal_errors: Vec<_> = diags.items.iter().filter(|d| d.code == "E0100").collect();
    assert!(
        !legal_errors.is_empty(),
        "Expected E0100 (missing @legal), got: {:?}",
        diags.items
    );
}

#[test]
fn typeck_http_post_requires_legal_annotation() {
    let diags = run_legal_pass(
        r#"fn send_data(url: String) {
            http.post(url)
        }"#,
    );
    assert!(
        diags.has_errors(),
        "http.post without @legal should produce error"
    );
    let legal_errors: Vec<_> = diags.items.iter().filter(|d| d.code == "E0100").collect();
    assert!(
        !legal_errors.is_empty(),
        "Expected E0100, got: {:?}",
        diags.items
    );
}

#[test]
fn typeck_http_get_with_legal_is_ok() {
    // Adding @legal annotation should satisfy the requirement.
    let diags = run_legal_pass(
        r#"@legal(basis: .public_data, purpose: "test")
        fn scrape(url: String) -> String {
            http.get(url)
        }"#,
    );
    assert!(
        !diags.has_errors(),
        "http.get with @legal should not produce error: {:?}",
        diags.items
    );
}

#[test]
fn typeck_net_connect_requires_legal_annotation() {
    let diags = run_legal_pass(
        r#"fn connect_to(host: String) {
            net.connect(host)
        }"#,
    );
    assert!(
        diags.has_errors(),
        "net.connect without @legal should produce error"
    );
    let legal_errors: Vec<_> = diags.items.iter().filter(|d| d.code == "E0100").collect();
    assert!(
        !legal_errors.is_empty(),
        "Expected E0100, got: {:?}",
        diags.items
    );
}
