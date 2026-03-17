Nixe v0.3.0 — Privacy-First Systems Language
=============================================

WHAT'S NEW IN v0.3.0
- 14 real stdlib modules: fs, json, time, env, math, rand, log, url, process, regex, crypto, compress, http, net
- Full crypto suite: BLAKE3, AES-256-GCM, ChaCha20-Poly1305, Argon2id, bcrypt, scrypt, Ed25519, X25519
- Package manager: nixe add/remove/update/install with PubGrub resolver
- Content-addressed cache with BLAKE3 hashes and deterministic lockfile
- Auto-install: nixe run auto-fetches missing dependencies
- Compiled stdlib: math/env/time/fs/json callable from native binaries
- 3,182 tests passing, 84 requirements satisfied

QUICK START
  nixe run examples/full_demo.nx     # Run a demo
  nixe build examples/mega_test.nx   # Compile to native binary
  nixe new my-project                # Create new project
  nixe add some-package              # Add a dependency

INSTALL
  Run install.ps1 in PowerShell to add nixe to your PATH:
    powershell -ExecutionPolicy Bypass -File install.ps1

REQUIREMENTS
  - Windows 10/11 x64
  - LLVM/Clang (for nixe build): winget install LLVM.LLVM

DOCUMENTATION
  https://nixe-lang.org (coming soon)
  See CLAUDE.md in source for full language specification
