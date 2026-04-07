// tests/tex_mex_test.tl
import hackthecart.import.tex_mex_gotcha_seed

fn main() {
    let n = seed_tex_mex_synonyms()?
    if n != 30 { print("FAIL: expected 30, got {n}"); exit(1) }
    print("PASS: seeded 30 tex-mex synonyms")
}
