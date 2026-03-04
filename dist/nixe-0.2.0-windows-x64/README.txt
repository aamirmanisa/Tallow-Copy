NIXE 0.2.0 — Privacy-First Systems Language
============================================

WHAT'S NEW IN v0.2
------------------
  - Browser automation via CDP (Chromium DevTools Protocol)
  - Anti-detection: stealth profiles, fingerprint randomization, TLS mimicry
  - Network/WebSocket interception with HAR recording
  - AI agent architecture with L1-L5 autonomy levels
  - 8 compile-time agent safety guarantees
  - Brain: 4-region memory system (working/episodic/semantic/procedural)
  - Pluggable reasoning engine (CloudLLM/LocalLLM/RuleEngine)
  - PQC-encrypted typed channels for agent communication
  - Emotional modeling, skill learning, memory rollback
  - OTel observability, crash recovery, graceful shutdown

QUICK START
-----------
  1. Run: powershell -ExecutionPolicy Bypass -File install.ps1
     (or manually add this folder to your PATH)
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
  - Chromium/Chrome (for browser automation features)

EXAMPLES
--------
  See the examples/ directory for working code samples.

  Core language:
    nixe run examples/showcase.nx         Full language feature demo
    nixe run examples/mega_test.nx        40-test integration suite
    nixe run examples/pqc_crypto.nx       Post-quantum cryptography
    nixe run examples/sqlite_demo.nx      Embedded SQLite database

  v0.2 — Browser & Agent:
    nixe run examples/browser_demo.nx     CDP browser automation
    nixe run examples/agent_demo.nx       Agent system with permissions
    nixe run examples/agent_memory_demo.nx  Agent brain + 4 memory regions
    nixe run examples/channels_demo.nx    PQC-encrypted typed channels

  Compile to native:
    nixe build examples/showcase.nx       Compile to native binary

FILE EXTENSION
--------------
  .nx

DOCUMENTATION
-------------
  https://nixe-lang.org (coming soon)

LICENSE
-------
  MIT
