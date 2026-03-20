#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        if s.len() > 10_000 {
            return; // limit input size to prevent slow units
        }
        let (tokens, lex_errors) = tallow::lexer::tokenize(s);
        if !lex_errors.is_empty() {
            return; // only fuzz syntactically valid inputs
        }
        if let Ok(program) = tallow::parser::Parser::parse(tokens) {
            let mut interp = tallow::interp::Interpreter::new();
            // Interpreter must never panic — must return Ok or Err
            let _ = interp.run(&program);
        }
    }
});
