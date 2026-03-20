Tallow v0.4.0 — Privacy-First Systems Language
================================================

Single binary. Zero dependencies. 70 commands.
177K lines of Rust. 4,678 tests. 29 compiler passes.

QUICK START
===========

  tallow run examples/hello_simple.tl       # Run a program
  tallow build examples/hello_simple.tl     # Compile to .exe
  tallow new my-project                     # Create new project

  # File transfer
  tallow send myfile.txt                    # Send with code phrase
  tallow receive 742-falcon-ember           # Receive on another device
  tallow encrypt secrets.db out.enc --password "pw"

  # NAS/drive sync (parallel, skip unchanged)
  tallow delta-sync ./project \\NAS\backup --mirror -j 16

  # Browser automation
  tallow run examples/browser_demo.tl

  # Generate docs
  tallow doc

INSTALL
=======

  Run install.ps1 in PowerShell to add tallow to your PATH:
    powershell -ExecutionPolicy Bypass -File install.ps1

REQUIREMENTS
============

  Required:
  - Windows 10/11 x64

  Optional:
  - LLVM/Clang (for tallow build): winget install LLVM.LLVM
  - Chrome (for browser): tallow browser install
  - ffmpeg (for video recording): tallow ffmpeg install

DOCUMENTATION
=============

  Open these in your browser:
  - docs/tallow-complete-reference.html     Full language reference
  - docs/getting-started.html               Beginner tutorial
  - docs/browser-reference.html             Browser automation guide
  - docs/transfer-reference.html            File transfer guide
  - docs/api/index.html                     Auto-generated API docs

WHAT'S INSIDE
=============

  70 CLI Commands:
  - Core: build, run, check, fmt, lint, doc, test, repl, lsp, targets
  - Package: add, remove, update, install, why, tree, patch, cache, outdated
  - Enterprise: licenses, vendor, workspace, check-deps, audit --deps
  - Transfer: send, receive, share, chat, group-chat, relay, watch, discover
  - Crypto: hash, encrypt, decrypt, encrypt-dir, decrypt-dir, speed-test
  - Sync: copy, delta-sync (22 flags, parallel, VSS locked files), pack, unpack
  - Browser: browser install/list/path/remove, ffmpeg install/path/version
  - Compliance: audit (--cra/--nis2/--dora), sast, sbom, sign, verify, pia

  Browser Automation (270 features):
  - 119 real CDP methods controlling actual Chrome
  - 163 device profiles, 7 stealth profiles
  - 4K video recording, PII auto-redaction
  - Share by link, live browser view

  TallowTransfer:
  - QUIC encrypted P2P transfer with code phrases
  - 22-flag parallel delta-sync with target cache
  - AES-256-GCM + Argon2id encryption
  - VSS locked file copy (Outlook, SQL Server, Exchange)
  - Encrypted chat, share by link, signal server

  42 NIST Crypto Algorithms:
  - ML-KEM-768 (PQC default), ML-DSA, Argon2id, BLAKE3, AES-256-GCM
  - CNSA 2.0 aligned (NSA classified-capable)

BINARY
======

  tallow.exe: 20.5 MB (single file, all features embedded)
  Startup: <1ms
  Tests: 4,678 passing

LICENSE
=======

  Proprietary — All rights reserved
