#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        if s.len() > 10_000 {
            return; // limit input size to prevent slow units
        }
        let (tokens, lex_errors) = nixe::lexer::tokenize(s);
        if !lex_errors.is_empty() {
            return; // only fuzz syntactically valid inputs
        }
        if let Ok(program) = nixe::parser::Parser::parse(tokens) {
            let mut interp = nixe::interp::Interpreter::new();
            // Interpreter must never panic — must return Ok or Err
            let _ = interp.run(&program);
        }
    }
});
