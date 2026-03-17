NIXE 0.1.0 — Privacy-First Systems Language
============================================

QUICK START
-----------
1. Add this folder to your PATH
2. Run: nixe version
3. Create a project: nixe new hello
4. Run it: cd hello && nixe run src/main.nx
5. Build native binary: nixe build src/main.nx

COMMANDS
--------
  nixe build <file>     Compile to native binary (.exe)
  nixe run <file>       Interpret and run
  nixe check <file>     Type-check only
  nixe audit <file>     Legal compliance report
  nixe new <name>       Create new project
  nixe fmt <file>       Format source code
  nixe lint <file>      Static analysis
  nixe doc <file>       Generate documentation
  nixe test [path]      Run tests
  nixe lsp              Start IDE language server
  nixe repl             Interactive REPL
  nixe version          Print version

REQUIREMENTS
------------
  - LLVM/clang (for `nixe build` — native compilation)
    Install: winget install LLVM.LLVM
  - No runtime dependencies for `nixe run` (interpreter)

EXAMPLES
--------
  See the examples/ directory for working code samples.

  nixe run examples/showcase.nx     Full feature demo
  nixe run examples/mega_test.nx    40-test integration suite
  nixe build examples/showcase.nx   Compile to native binary

FILE EXTENSION
--------------
  .nx

DOCUMENTATION
-------------
  https://nixe-lang.org (coming soon)

LICENSE
-------
  MIT
