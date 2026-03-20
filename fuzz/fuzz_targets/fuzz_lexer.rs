#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        // Lexer must never panic on any input
        let (tokens, _errors) = tallow::lexer::tokenize(s);
        let _ = tokens;
    }
});
