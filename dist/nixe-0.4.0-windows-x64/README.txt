Nixe v0.4.0 — Privacy-First Systems Language
=============================================

Single binary. Zero dependencies. 68 commands.
177K lines of Rust. 4,627 tests. 29 compiler passes.

WHAT'S INSIDE
=============

  Compiler & Language:
  - 29 compiler passes (legal, privacy, agent, crypto, EU compliance, safety)
  - 42,300-line interpreter + 19,008-line LLVM codegen (92% parity)
  - Error recovery (shows ALL errors, not just first)
  - Generics, closures, pattern matching, Result<T>, ? operator

  68 CLI Commands:
  - Core:       build, run, check, fmt, lint, doc, test, repl, lsp, targets
  - Package:    add, remove, update, install, why, tree, patch, cache, outdated
  - Enterprise: licenses, vendor, workspace, check-deps, audit --deps
  - Transfer:   send, receive, share, chat, group-chat, relay, watch, discover
  - Crypto:     hash, encrypt, decrypt, encrypt-dir, decrypt-dir, speed-test
  - Sync:       copy, delta-sync (22 flags, parallel), pack, unpack
  - Browser:    browser install/list/path/remove
  - Video:      ffmpeg install/path/version/remove
  - Compliance: audit (--cra/--nis2/--dora), sast, sbom, sign, verify, pia, smt-export

  Browser Automation (Real Chrome via CDP):
  - 119 real CDP methods controlling actual Chrome/Chromium
  - 163 device profiles (iPhone, iPad, Pixel, Galaxy, Desktop)
  - 7 stealth profiles with anti-detection
  - 4K video recording (3840x2160, 30/60fps, AVI MJPEG or MP4 via ffmpeg)
  - Screenshots (PNG), PDF export
  - PII auto-redaction (email, phone, SSN, credit card, IP)
  - Console message capture
  - Cookie/session save/restore
  - Share by link, live browser view
  - Auto-unwrap Results (browser.new_page().title() just works)

  NixeTransfer:
  - QUIC encrypted P2P file transfer with code phrases
  - 22-flag parallel delta-sync (mirror, exclude, verify, job files, run-hours)
  - AES-256-GCM file/directory encryption with Argon2id
  - Encrypted 1-to-1 + group chat
  - Share by link (anyone downloads via browser — no Nixe needed)
  - Relay server for NAT traversal
  - LAN discovery, watch mode, retention policies

  Cryptography (42 NIST Algorithms):
  - PQC: ML-KEM-512/768/1024 (FIPS 203), ML-DSA-44/65/87 (FIPS 204)
  - AEAD: AES-256-GCM, ChaCha20-Poly1305, XChaCha20
  - Hash: BLAKE3, SHA-256/384/512, SHA3-256/384/512
  - KDF: Argon2id, HKDF, PBKDF2
  - Signing: Ed25519, ML-DSA, SLH-DSA
  - CNSA 2.0 profile (NSA classified-capable)

  Enterprise Package Manager:
  - PubGrub dependency resolver with BLAKE3 lockfile
  - Content-addressed hardlink store (87% disk savings)
  - License compliance audit (allowed/banned SPDX lists)
  - Vendor mode for air-gapped environments
  - Private registry authentication
  - Dependency policies, phantom dep detection
  - Inline script dependencies (// /// script block)

QUICK START
===========

  # Run a demo
  nixe run examples/full_demo.nx

  # Compile to standalone .exe
  nixe build examples/mega_test.nx

  # Create new project
  nixe new my-project

  # Browser scraping
  nixe run examples/browser_demo.nx

  # Send a file
  nixe send myfile.txt

  # Encrypt a file
  nixe encrypt secrets.db out.enc --password "pw"

  # Sync to NAS (parallel, skip unchanged)
  nixe delta-sync ./project //NAS/backup --mirror -j 16 --exclude-dir .git

  # Generate API docs
  nixe doc

  # Install ffmpeg for video recording
  nixe ffmpeg install

  # Speed test
  nixe speed-test

INSTALL
=======

  Run install.ps1 in PowerShell to add nixe to your PATH:
    powershell -ExecutionPolicy Bypass -File install.ps1

REQUIREMENTS
============

  Required:
  - Windows 10/11 x64

  Optional:
  - LLVM/Clang (for nixe build): winget install LLVM.LLVM
  - Chrome (for browser): nixe browser install (or already installed)
  - ffmpeg (for video recording): nixe ffmpeg install

DOCUMENTATION
=============

  Open these in your browser:
  - docs/nixe-complete-reference.html   Full language reference (2800 lines)
  - docs/getting-started.html           Beginner tutorial
  - docs/browser-reference.html         Browser automation guide
  - docs/transfer-reference.html        File transfer guide
  - docs/api/index.html                 Auto-generated API docs (33 modules)

BINARY
======

  nixe.exe: 20.5 MB (single file, all features embedded)
  Startup: <1ms
  Tests: 4,627 passing

LICENSE
=======

  Proprietary — All rights reserved
