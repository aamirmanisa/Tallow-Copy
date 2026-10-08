# Tallow System Security & Zero-Trust Architecture Audit

**Agent:** 05 (system security / zero-trust)
**Date:** 2026-08-15
**Workspace:** `/mnt/Personal/Nixe` (Tallow, Rust ~323K LOC — browser/scraper + OSINT + compiler)
**Model of analysis:** NIST SP 800-207 Zero Trust — *"never trust, always verify"* — every process, dependency,
node, extension, and service is treated as **potentially compromised**. No implicit trust is granted to any
component based on location, ownership, or internal network position.
**Method:** Ground-truth inspection of `src/browser/process.rs`, `src/browser/juggler.rs`, `src/browser/cdp.rs`,
`src/vault/db.rs`, `src/vault/entry.rs`, `src/vault/pqc.rs`, `src/sandbox_pass.rs`, `src/interp.rs`,
`src/runtime/crypto_ffi.rs`, `src/stdlib/http.rs`, `src/net/ip_pool.rs` + external primary sources
(NIST SP 800-207 / SP 800-207A, Chromium Linux Sandbox design, kernel Landlock & seccomp docs). Focused on
**system architecture / privilege boundaries** — does not re-audit cryptography (see agent03) or compiler passes.

> **Upstream crypto findings referenced but not re-audited:** real ChaCha20/XChaCha20-Poly1305, AES-256-GCM,
> ML-KEM-768, Shamir, HSM PKCS#11 (cryptoki). Two hardening items just landed by a peer: (1) the PQC "second
> layer" was replaced from an *unauthenticated* BLAKE3-XOR keystream to a real AES-256-GCM AEAD keyed by the
> ML-KEM secret; (2) `PQCKeyPair` now derives `zeroize` (and `Debug` removed). Vault uses Argon2id. These are
> **crypto-layer** wins; the gaps below are **system-layer**.

---

## 1. Scope & Reading Map

| Audit surface | Files inspected | External baseline |
|---|---|---|
| Browser child-process privilege / sandbox flags | `src/browser/process.rs` | Chromium Linux Sandbox (`chrome://sandbox`), Site Isolation |
| IPC: CDP, Juggler pipe, Unix socket | `src/browser/cdp.rs`, `src/browser/juggler.rs` | CDP security model |
| Process isolation / privilege separation | `src/main.rs`, `src/browser/process.rs`, `src/interp.rs` | NIST SP 800-207 (never trust a process) |
| Kernel sandboxing (seccomp / landlock / namespaces) | `src/sandbox_pass.rs`, `src/interp.rs` | `seccomp(2)`, Landlock LSM, namespace(7) |
| Filesystem permissions | `src/vault/db.rs`, `src/vault/*.rs` | POSIX DAC / umask |
| Network permissions / SSRF | `src/stdlib/http.rs`, `src/net/ip_pool.rs`, `src/browser/process.rs` | OWASP SSRF, loopback binding |
| Secret exposure in memory | `src/vault/db.rs`, `src/vault/entry.rs`, `src/vault/pqc.rs`, `src/runtime/crypto_ffi.rs` | zeroize, mlock, `MLOCKALL` |

**Headline verdict (see §2 for evidence):** Tallow is **one monolithic, fully-privileged Rust process** that
spawns a **sandbox-weakened, unauthenticated-control-plane** browser child. There is **no privilege separation,
no runtime-active kernel sandbox, no namespaces, no Landlock, and no memory-locking**. The seccomp-BPF filter
that exists is **real code but never installed at runtime**. Every local process that shares the account/desktop
(and any RCE in the browser renderer, the Juggler child, or a `.tl` script) can reach **all** of Tallow's
secrets — vault plaintext, cookies, sessions, proxy creds, proxy egress, and the unauthenticated CDP control
plane that can read every page and every cookie.

---

## 2. Tallow Process Architecture (current, verified)

```
                    ┌────────────────────────────────────────────────┐
   user terminal ──►│  tallow (single Rust process, uid = user)      │
                    │  - interp.rs (33 arbitrary fs ops)             │
                    │  - stdlib: http/fs/net/stealth_http            │
                    │  - vault: decrypted plaintext held in memory   │
                    │  - agent runtime, actors, hot-reload           │
                    └───────────────┬────────────────────────────────┘
                                    │ spawn (same uid, NO seccomp/ns/landlock)
                 ┌──────────────────┼──────────────────────────────┐
                 ▼                  ▼                              ▼
   Chromium/Chrome            Camoufox (Firefox ESR)           Firefox (geckodriver)
   - --remote-debugging-      - Juggler pipe on inherited      (Juggler pipe)
     port={port} on             fd 3/4 (private, good)
     127.0.0.1 (UNAUTHED)     - -no-remote -profile <tmp>
   - --no-sandbox (non-       - NO sandbox (Firefox has no
     headless, goto_antibot     SUID sandbox; Playwright runs
     relaunch)                  it unsandboxed)
   - stealth/max flags DISABLE
     site-per-process, GPU
     sandbox, renderer limit=5
```

- The **browser child runs as the same user** with the same ambient capabilities (filesystem, network, sockets) as
  the parent. A renderer RCE = full user compromise, unless Chromium's own sandbox is active.
- **CDP control plane is unauthenticated** and, per Chrome's model, grants *complete* control of the browser:
  read/modify any page DOM, read all cookies, execute arbitrary JS, exfiltrate session/local storage, drive
  navigation through the configured proxy. It is the highest-value local target in the whole product.
- **Juggler (Firefox-family) pipe** is the *better* design — commands/responses flow over inherited file
  descriptors 3/4 (`dup2` in `juggler.rs:84-98`), private to the forked child and the parent. But the Firefox
  child itself runs **without a sandbox**, and `CdpClient::connect_pipe` returns a documented honest error
  (unwired), so the browser side of Juggler is not production-path anyway.

---

## 3. Findings (each: integration · replaces · threat mitigated · new risks · cost · validation)

### F-01 — Unauthenticated CDP control plane on a loopback TCP port (LOCAL → browser = full compromise)

- **Where it integrates:** `src/browser/process.rs:250` passes `--remote-debugging-port={port}`; `src/browser/cdp.rs:180`
  `CdpClient::connect(ws_url)` opens the WebSocket with `tokio_tungstenite::connect_async` — **no token, no auth,
  no origin check**.
- **What it replaces / does now:** Chrome's debugging endpoint. Chrome binds it to `127.0.0.1` by default, which
  limits the **network** reach, but **any process running as the same user — or able to reach loopback — can
  connect with zero authentication** and fully own the browser. The WS URL (`ws://127.0.0.1:{port}/devtools/...`)
  is even broadcast on stderr, making discovery trivial.
- **Threat it should mitigate (zero-trust):** a compromised local process, a malicious `.tl` script, or any
  container/netns peer must NOT be able to seize the browser session. Today it can: read every cookie, every page,
  execute arbitrary JS, and drive traffic through Tallow's proxy — collapsing the entire scraping/OSINT isolation.
- **New risks introduced by the fix:** binding to a UNIX-domain socket + random credential changes permissions
  semantics; a token embedded in argv is visible in `/proc/<pid>/cmdline` and `ps`.
- **Cost:** Low–Medium. Preferred: switch to `--remote-debugging-pipe` (already documented at `process.rs:90-100` and
  `cdp.rs:connect_pipe`) — the fd-pipe transport is private and needs no TCP port. Fallback: `--remote-debugging-address=127.0.0.1`
  (explicit loopback) + a **random per-launch bearer token** checked server-side, or a throwaway UNIX socket
  (`--remote-debugging-socket-name` in `/tmp` with `0700`) + socket ownership check.
- **Validation:** `ss -ltnp | grep tallow` confirms the listener; attempt a bare WS connect with no credentials and
  show it is rejected after fix (before fix it succeeds). For the pipe path, unit-test `connect_pipe` returns a
  working `CdpClient` (currently `test_connect_pipe_returns_error` asserts the *error* path — flip the test to
  assert success).

### F-02 — Chromium sandbox deliberately weakened / disabled (renderer RCE ⇒ full user compromise)

- **Where it integrates:** `src/browser/process.rs:261` `--no-sandbox` on the non-headless (Wayland) path;
  `src/interp.rs:15681` `--no-sandbox` in the `goto_antibot` relaunch closure; `process.rs:118`
  `--disable-gpu-sandbox`; `process.rs:150` (`max_performance_flags`) adds
  `--disable-features=...IsolateOrigins,site-per-process` **and** `--renderer-process-limit=5`;
  `process.rs:293` (stealth) adds `--disable-features=IsolateOrigins,site-per-process`.
- **What it replaces / does now:** Chromium's own defense-in-depth — the **setuid/namespace + seccomp-bpf sandbox**
  that confines renderer/GPU/network processes (see Chromium *Linux Sandboxing*), plus **Site Isolation**
  (cross-origin process separation). Stealth/max flags explicitly **turn these off** to save memory and reduce the
  number of network processes.
- **Threat it should mitigate:** an attacker-controlled web page that achieves renderer code execution must be
  confined so it *cannot* read the user's files, sockets, or other pages. With sandbox disabled and Site Isolation
  off, a single renderer compromise on a scraped page = arbitrary read/write as the user + access to every other
  page/cookie in the same browser profile.
- **New risks introduced by the fix:** re-enabling Site Isolation/`--renderer-process-limit` raises memory/footprint
  and can change some fingerprinting heuristics (more processes = a slightly different Chrome internal profile).
- **Cost:** Low. This is *removing* unsafe flags. Recommendation: **never pass `--no-sandbox`**; keep default
  headless (which does NOT pass it — the default path already retains the sandbox); strip `--disable-gpu-sandbox`,
  `--disable-features=IsolateOrigins,site-per-process`, and `--renderer-process-limit=5` from stealth/max flags
  (or gate them behind an explicit `performance_trade_security: true` opt-in).
- **Validation:** run `chrome://sandbox` (or `chrome://gpu`) in a launched profile and confirm renderer/GPU report
  *Sandboxed: yes*; grep the flag assembly for the three disabling flags and assert they are absent by default.

### F-03 — No runtime-active kernel sandbox: seccomp exists but is NEVER installed (sandbox is a no-op)

- **Where it integrates:** `src/sandbox_pass.rs::install_seccomp_filter` is a **real** kernel-enforced seccomp-BPF
  installer (deny-by-default, `prctl(PR_SET_NO_NEW_PRIVS)` → `PR_SET_SECCOMP`) with an arch-correct cBPF builder —
  **but there is zero call-site** outside its own module and tests. `src/interp.rs:24393-24395` does **not** install
  BPF; it computes a **BLAKE3 content hash** of an allow-list with a comment "use libseccomp or seccomp_export_bpf(3)".
- **What it replaces / does now:** nothing at runtime. `@sandbox`/`@sandboxed` annotations are validated by the
  compiler pass (`sandbox_pass.rs`) but the resulting policy is **not enforced on any executing process**. The
  documented, working kernel primitive is dead code.
- **Threat it should mitigate:** a `.tl` script or in-interpreter bug must not be able to make arbitrary syscalls
  (open arbitrary files, bind sockets, exec). Deny-by-default seccomp would force sandboxed units to declare
  exactly what they touch.
- **New risks introduced by the fix:** seccomp is irreversible per-process and easy to get wrong (a missing
  `exit`/`openat`/`ioctl` entry breaks the sandboxed unit at runtime). Must be installed in a **forked child**, never
  the parent (the audit already notes this).
- **Cost:** Medium. Wire `install_seccomp_filter` into a fork+`exec` sandbox shim in `sandbox_pass.rs`, run
  sandboxed `.tl` units inside it, and set the default action to `RET_ERRNO|EPERM` (deny-by-default) with an
  explicit allow-list derived from the `@sandbox` annotation. Add Landlock on top for filesystem confinement.
- **Validation:** a test that runs a sandboxed function that calls an unlisted syscall (e.g. `bind`/`openat` of a
  disallowed path) and asserts `EPERM`; assert `install_seccomp_filter` is referenced from a non-test caller via
  `rg "install_seccomp_filter" src/ | grep -v sandbox_pass.rs`.

### F-04 — No privilege separation / namespaces / Landlock / bubblewrap for the browser or scripts

- **Where it integrates:** global. Tallow and its browser children run as one user with full ambient capability;
  `src/main.rs` sets no `mlock`, `setrlimit`, `setuid`, `capset`, or namespace; `src/interp.rs` exposes ~33
  arbitrary `fs` read/write sites so a `.tl` script can read/write **anything the user can**. No `unshare`/`CLONE_NEW*`,
  no bubblewrap/firejail, no Landlock `landlock_restrict_self` (Landlock exists only as doc comments in
  `sandbox_pass.rs:484-490`).
- **What it replaces / does now:** the OS ambient trust model — the opposite of NIST SP 800-207's "never trust a
  process." There is no boundary between "scripting runtime that can touch anything" and "the secrets it handles."
- **Threat it should mitigate:** a bug in a scraped page (via renderer RCE), a malicious `.tl` module, or a
  compromised dependency must be confined to a minimal set of filesystem paths, network endpoints, and syscalls,
  not handed the whole user profile and all sockets.
- **New risks introduced by the fix:** Landlock/seccomp/namespace layers add startup complexity and can break
  legitimate browser (GPU/audio) and network behaviors if over-restrictive; ordering Landlock restrict_self after
  Chrome spawns requires care.
- **Cost:** High (foundational). Recommended staged order: (1) browser child wrapped in bubblewrap/landlock with
  read-only FS + only the temp profile writable; (2) sandboxed `.tl` units in `unshare` namespaces + seccomp;
  (3) `RLIMIT_*` / `setrlimit` on child processes; (4) drop supplementary caps. This is the single biggest
  structural change in the report.
- **Validation:** `ps`/`bwrap --info`-style introspection shows child mount/pid/net namespaces; a test script that
  attempts `fs.write` outside the granted root returns `EPERM`/`PermissionDenied`.

### F-05 — Vault `.twv` file written with default (world-readable) permissions; unlocked plaintext held in memory

- **Where it integrates:** `src/vault/db.rs:300-336` `save()` writes via `std::fs::write(path, &out)` — **no
  `set_permissions(0o600)`**, so the file inherits the process umask (typically `0644` → group/world **readable**).
  `open()` (`db.rs:241-295`) decrypts the whole payload into a plaintext `Vec<u8>` and deserializes into a
  `VaultDatabase` holding **every secret in cleartext in heap** for the lifetime of the session; `derive_key`
  (`db.rs:163-181`) returns a `[u8; 32]` that is **never zeroized**; the `password: &str` is never zeroized.
- **What it replaces / does now:** a passphrase-protected encrypted store (AES-256-GCM + Argon2id — the crypto is
  real) but the **ciphertext file is loose on disk and the plaintext/keys linger in memory**.
- **Threat it should mitigate:** at-rest disclosure to other local users (the `0644` vault) and memory disclosure
  (core dumps, `/proc/<pid>/mem`, side channels, forensic memory capture) of vault secrets.
- **New risks introduced by the fix:** `set_permissions(0o600)` can fail if the target FS is non-POSIX (FAT);
  `Zeroizing`/zeroize of the decrypted `Vec` must not break `VaultDatabase` ownership (use `Zeroizing<Vec<u8>>`
  during `serde_json::from_slice`, then re-wrap the parsed struct in a zeroize-on-drop container).
- **Cost:** Low. Add `0o600` on create (`OpenOptions` + `set_permissions` after write, and refuse to `open()` a
  file with group/world bits), wrap key+plaintext buffers in `zeroize::Zeroizing`, and consider `mlockall`/`mlock`
  for the vault region.
- **Validation:** `stat -c %a vault.twv` must read `600` after `save`; a unit test asserts `save` then re-`open`
  works and the on-disk perms are `0o600`; a test that a second user cannot `open()` (perm check) passes.

### F-06 — Secret-bearing structs derive `Debug` (secrets leak via logs / derived prints)

- **Where it integrates:** `src/vault/entry.rs:9-108` — every entry type (`Login`, `Card`, `Identity`, `SecureNote`,
  `SSHKey`, `APIKey`, `TOTP`) derives `Debug` alongside `Serialize`; `src/vault/pqc.rs:57` `PQCEntry` derives `Debug`.
  (Peer already removed `Debug` from `PQCKeyPair` — this is the broader class.)
- **What it replaces / does now:** Rust's auto `Debug` — any `{:?}` logging, error propagation, or `dbg!` prints the
  **secret material in cleartext** to logs/stderr. This is the same bug class as known blocker BLK-016
  (`validate-config` printing secrets via derived `Debug`).
- **Threat it should mitigate:** accidental secret disclosure into audit logs, crash logs, trace/recording archives,
  and stderr that other local processes/forensics can read.
- **New risks introduced by the fix:** manual `Debug` impls are boilerplate; risk that a hand-written impl still
  exposes a redacted-but-recoverable field. Keep serialization for persistence but implement `Debug` that prints
  only non-secret fields (or `[REDACTED]`).
- **Cost:** Low. Replace `#[derive(Debug)]` on entry structs with manual redacting `Debug`.
- **Validation:** `format!("{:?}", entry)` yields no field values for secret fields; `rg 'derive\\([^)]*Debug' src/vault/` returns only redacting impls.

### F-07 — No memory-locking / key hygiene in the FFI crypto boundary (compiled-binary plaintext)

- **Where it integrates:** `src/runtime/crypto_ffi.rs` — `tallow_aes256_gcm_encrypt/decrypt` (and peers) return
  heap-allocated buffers via `Box::into_raw` that the caller frees with `tallow_free_bytes`; plaintext/ciphertext
  live in **unlocked heap**, no `mlock`, no zeroize on the returned buffers or the passed-in key/nonce slices.
- **What it replaces / does now:** the FFI boundary between compiled Tallow binaries and the runtime. Correct ABI,
  but no memory-hardening; secrets are pageable and swappable, and a core dump of a Tallow-compiled binary exposes
  plaintext.
- **Threat it should mitigate:** memory disclosure (core dumps, swap, `/proc/<pid>/mem`, hibernation images).
- **New risks introduced by the fix:** `mlock` is a privilege-bounded resource (RLIMIT_MEMLOCK) — overuse can exhaust
  it; `Zeroizing` on return requires a symmetric change in the generated-caller glue.
- **Cost:** Low–Medium. Zeroize key/nonce/plaintext buffers before returning/on drop; `mlock` only the key and
  plaintext working regions, fall back gracefully when `mlock` is denied.
- **Validation:** a test asserts the returned plaintext buffer is zeroed after `tallow_free_bytes`; grep confirms
  `mlock`/`Zeroizing` in `crypto_ffi.rs`.

### F-08 — Arbitrary filesystem + SSRF-prone network from `.tl` scripts (no capability model)

- **Where it integrates:** `src/interp.rs` exposes ~33 `fs::read/write/open` sites; `src/stdlib/fs.rs`, `http.rs`,
  `net.rs` provide unrestricted file/network access. `src/stdlib/http.rs` has a token-bucket **rate governor** but
  **no allowlist / SSRF guard** — a script can `fetch` loopback, metadata endpoints, or internal services, and
  `net/ip_pool.rs:129` binds only a loopback listener (no egress diversity, but also confirms the local-binding
  pattern is reachable).
- **What it replaces / does now:** the current model grants a `.tl` script (and anything it can influence) the
  user's **full** filesystem and network authority. NIST SP 800-207 requires least privilege per workload.
- **Threat it should mitigate:** malicious/compromised scripts reading secrets, overwriting configs, or probing
  internal/cloud-metadata (SSRF) endpoints; exfiltration of local data.
- **New risks introduced by the fix:** a capability/policy layer adds friction for legitimate OSINT scripts and
  requires a policy schema (per-script path allow/deny + URL allow/deny + a loopback/metadata blocklist).
- **Cost:** Medium. Add a runtime policy object (path prefix allowlist, URL scheme+host allowlist, deny
  `169.254.169.254`/`localhost`/loopback metadata by default unless explicitly permitted), enforced at the
  `fs`/`http`/`net` dispatch boundary.
- **Validation:** a script calling `http.get("http://169.254.169.254/latest/meta-data/")` is blocked by default;
  `fs.read` outside the allowed root is blocked; policy file hot-reloads.

### F-09 — Child environment hygiene: proxy leak & temp profile world-readable

- **Where it integrates:** `src/browser/process.rs:322-333` **correctly strips** `http_proxy`/`https_proxy`/
  `all_proxy`/`no_proxy` (and caps) from the child env, and `process.rs:334-339` sets `--proxy-server` +
  `--proxy-bypass-list=localhost;127.0.0.1` so the CDP connection is not itself proxied. `process.rs:345-347` drops
  `--user-data-dir` in `std::env::temp_dir()/tallow-chrome-{port}` — created with default temp perms (world-readable
  dir, unencrypted cookies/session DB, no cleanup on kill → residual forensic evidence).
- **What it replaces / does now:** the proxy handling is a **good** control (keep it). The temp user-data-dir is a
  **residual-evidence + credential-exposure** gap: cookies, local/session storage, and the SQLite session DB
  (`browser/session.rs`) persist in a shared `/tmp` directory readable by other local users and not scrubbed.
- **Threat it should mitigate:** post-exit disclosure of scraped cookies/sessions to other local processes, and
  cross-job correlation via a shared profile dir.
- **New risks introduced by the fix:** per-job `0700` profile dirs and teardown/scrub (`browser/scrub.rs` exists but
  is not the default lifecycle) add I/O and can break profile-reuse caching.
- **Cost:** Low–Medium. Create the temp profile dir with `0o700` (`DirBuilder` + `set_permissions`), scrub it on
  `Drop`/`kill` (`process.rs:421-429`), and confirm the session DB is only opened under that private dir.
- **Validation:** `stat -c %a` on a launched profile dir is `700`; after `kill()`, the dir and its cookies are gone;
  a second local user cannot traverse it.

### F-10 — Remote vs local attack surface summary

| Surface | Reachability | Auth | Zero-trust status |
|---|---|---|---|
| CDP WebSocket | loopback (local) | **none** | ❌ critical — any local process owns the browser |
| Juggler pipe (fd 3/4) | inherited-fd (private) | n/a (private) | ✅ good design (unwired today) |
| `--remote-debugging-pipe` | inherited-fd | n/a | ✅ recommended migration path (unwired today) |
| `tallow-daemon` REST / mesh | none found in src/bin | n/a | n/a (see note) |
| `net/ip_pool.rs` listener | 127.0.0.1 | n/a | ✅ loopback-only |
| `.tl` fs/http/net | full ambient | n/a | ❌ no capability model (F-08) |
| Vault `.twv` at rest | file | 0644 | ❌ world-readable ciphertext (F-05) |
| Browser renderer (web pages) | remote | Chromium sandbox (if on) | ⚠️ weakened by flags (F-02) |

*Note:* `mesh.rs`/`sync.rs`/transfer networking are the QUIC/P2P data-plane (audited in agent02). No in-tree
`tallow-daemon` REST listener was found in `src/bin/`; if a daemon is added, it must bind loopback + authenticate
(auth/authorization for remote-facing control is currently absent everywhere).

---

## 4. Recommended Zero-Trust Hardening Roadmap (prioritized)

**Priority 0 (immediate, low cost, highest ROI):**

1. **F-01** — Migrate browser control to the fd-pipe transport (`--remote-debugging-pipe` + `connect_pipe`); if TCP
   CDP stays, enforce a random per-launch bearer token + explicit `127.0.0.1` binding. Kills the #1 local attack
   surface.
2. **F-05 + F-09** — `0o600` the `.twv`; `0o700` + scrub the browser temp profile; refuse to `open()` a world-readable
   vault. Stops credential disclosure at rest.
3. **F-02** — Remove `--no-sandbox`, `--disable-gpu-sandbox`, `--disable-features=IsolateOrigins,site-per-process`,
   `--renderer-process-limit=5` from the default/stealth launch paths. Restore Chromium's built-in sandbox.

**Priority 1 (medium cost, structural):**

4. **F-06 + F-07** — Redacting `Debug` on all vault entry types; zeroize + `mlock` key/plaintext buffers across
   `db.rs` and `crypto_ffi.rs`.
5. **F-03** — Wire `install_seccomp_filter` (deny-by-default) into a fork+exec sandbox shim so `@sandbox` units are
   actually enforced; add Landlock for filesystem confinement.
6. **F-08** — Runtime capability policy for `.tl` fs/http/net: path allowlist, URL allowlist, loopback/metadata SSRF
   blocklist.

**Priority 2 (foundational):**

7. **F-04** — Wrap the browser child (and optionally sandboxed scripts) in namespaces / bubblewrap / Landlock with a
   read-only FS; `setrlimit` on children; drop supplementary caps. This is the definitive answer to "never trust a
   process" for the largest structural exposure.

---

## 5. External References

- NIST SP 800-207, *Zero Trust Architecture* — `https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-207.pdf`
- NIST SP 800-207A, *Zero Trust Architecture Model for Access Control in Network Infrastructure* — `https://csrc.nist.gov/pubs/sp/800/207/a/final`
- Chromium *Linux Sandboxing* (setuid/namespace + seccomp-bpf, `chrome://sandbox`) — `https://chromium.googlesource.com/chromium/src/+/0e94f26e8/docs/linux_sandboxing.md`
- Chromium *The Linux Sandbox* design — `https://chromium.googlesource.com/chromium/src/+/HEAD/sandbox/linux/README.md`
- Chromium *Site Isolation* — `https://www.chromium.org/Home/chromium-security/guts/`
- Kernel *Landlock LSM* documentation — `https://docs.kernel.org/security/landlock.html`; userspace API — `https://docs.kernel.org/userspace-api/landlock.html`
- `seccomp(2)` / `prctl(2)` — Linux man-pages (unprivileged via `PR_SET_NO_NEW_PRIVS`)

---

*This report is defensive research. Nothing here was executed against live targets; all findings are from source
inspection of `/mnt/Personal/Nixe`. No credentials or secrets were printed during analysis.*
