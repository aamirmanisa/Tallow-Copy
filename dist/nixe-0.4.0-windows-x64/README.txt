Nixe v0.4.0 — Privacy-First Systems Language
=============================================

WHAT'S IN v0.4.0
  Language & Compiler:
  - 29 compiler passes (legal, privacy, agent, crypto, safety, EU compliance)
  - 42,300-line interpreter + 19,008-line LLVM codegen
  - Error recovery (shows ALL errors, not just the first)
  - 4,627 tests passing, 177K lines of Rust

  67 CLI Commands:
  - Core: build, run, check, fmt, lint, doc, test, repl, lsp
  - Package: add, remove, update, install, why, tree, patch, cache, outdated
  - Enterprise: licenses, vendor, workspace, check-deps, audit --deps
  - Transfer: send, receive, share, chat, group-chat, relay, watch, discover
  - Crypto: hash, encrypt, decrypt, encrypt-dir, decrypt-dir, speed-test
  - Sync: copy, delta-sync (22 flags), pack, unpack
  - Compliance: audit, sast, sbom, sign, verify, smt-export, pia

  Browser Automation:
  - 119 real CDP methods controlling actual Chrome
  - 163 device profiles (iPhone, iPad, Pixel, Galaxy, Desktop)
  - 7 stealth profiles with anti-detection
  - PII auto-redaction (email, phone, SSN, credit card, IP)
  - Share by link, live browser view

  NixeTransfer:
  - QUIC encrypted file transfer with code phrases
  - 22-flag delta-sync (parallel, mirror, exclude, verify, job files)
  - AES-256-GCM file/directory encryption with Argon2id
  - Encrypted 1-to-1 + group chat
  - Share by link (anyone downloads via browser)
  - Relay server for NAT traversal

  Cryptography:
  - 42 NIST algorithms (ML-KEM-768, ML-DSA, Argon2id, BLAKE3, AES-256-GCM)
  - Post-quantum crypto by default (FIPS 203/204/205)
  - CNSA 2.0 profile (NSA classified-capable)

  Enterprise Package Manager:
  - PubGrub dependency resolver with BLAKE3 lockfile
  - Content-addressed hardlink store (87% disk savings)
  - License compliance audit (allowed/banned SPDX lists)
  - Vendor mode for air-gapped environments
  - Private registry authentication
  - Dependency policies (pin strategy, max age, require integrity)

QUICK START
  nixe run examples/full_demo.nx        # Run a demo
  nixe build examples/mega_test.nx      # Compile to .exe
  nixe new my-project                   # Create new project

  # Browser scraping
  nixe run examples/browser_demo.nx     # Automate Chrome

  # File transfer
  nixe send myfile.txt                  # Send with code phrase
  nixe receive 742-falcon-ember         # Receive on another machine
  nixe encrypt secrets.db out.enc --password "pw"  # Encrypt

  # NAS sync (parallel, skip unchanged)
  nixe delta-sync E:/project //NAS/backup --mirror -j 16 --exclude-dir .git

  # Generate docs
  nixe doc                              # HTML API reference

INSTALL
  Run install.ps1 in PowerShell to add nixe to your PATH:
    powershell -ExecutionPolicy Bypass -File install.ps1

REQUIREMENTS
  - Windows 10/11 x64
  - LLVM/Clang (for nixe build): winget install LLVM.LLVM
  - Chrome (for browser automation): nixe browser install

DOCUMENTATION
  Open these in your browser:
  - docs/nixe-complete-reference.html   Full language reference
  - docs/getting-started.html           Beginner tutorial
  - docs/browser-reference.html         Browser automation guide
  - docs/transfer-reference.html        File transfer guide
  - docs/api/index.html                 Auto-generated API docs

BINARY SIZE
  nixe.exe: 20.5 MB (single binary, zero dependencies)
  Startup: <1ms
  Contains: compiler + interpreter + browser + transfer + crypto + 67 commands

LICENSE
  Proprietary — All rights reserved
