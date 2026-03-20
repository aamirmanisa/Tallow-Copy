#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        let (tokens, _) = tallow::lexer::tokenize(s);
        // Parser must never panic — must return Ok or Err
        let _ = tallow::parser::Parser::parse(tokens);
    }
});
