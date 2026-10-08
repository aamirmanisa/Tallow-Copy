# Agent 06 — Doctor/Toolchain

## Summary

Static inspection found that `scripts/tallow_doctor.ps1` already covers several important Phase 1 bootstrap checks: default binary/script existence, `tallow --version`, binary SHA-256, PowerShell version/execution policy, artifact writeability, selected toolchain commands, Windows PE imports/VC++ runtime DLLs, browser discovery, and candidate binary inventory.

The main stabilization issue is that the doctor is currently strongly Windows-oriented while the bootstrap docs mention Linux/macOS use. It uses Windows path separators/locations, checks Windows DLLs unconditionally, defaults to `.tallow-bin\tallow.exe`, checks `powershell` but not `pwsh`, and documents browser/version/`tallow browser path` behavior that is not fully implemented in the current script. In this live Linux environment, Rust/Git/Node/npm are present, but neither `pwsh` nor `powershell` is on `PATH`, and `./target/release/tallow` is missing, so no safe local Tallow launch was possible.

## Evidence inspected

- `/mnt/Personal/Nixe/scripts/tallow_doctor.ps1`
  - Lines 433-650 contain the active check orchestration and JSON report write.
  - Lines 327-388 implement generic command/version probing.
  - Lines 459-487 implement binary existence, `--version`, launch exit code, and SHA-256 checks.
  - Lines 489-500 implement PowerShell version/execution-policy checks.
  - Lines 502-509 implement artifact writeability probe.
  - Lines 511-544 implement Windows PE import and VC++ runtime DLL checks.
  - Lines 546-550 implement toolchain command checks.
  - Lines 552-600 implement browser/default-browser/cache checks.
  - Lines 602-625 implement candidate binary inventory.
- `/mnt/Personal/Nixe/docs/operations/tallow-doctor.md`
  - Documents intended doctor output: binary path/version/hash, launch exit code, runtime DLLs, script path, PowerShell policy/version, PATH tool availability, browser/default browser/cache, selected `tallow browser path`, candidate inventory, and artifact write status.
- `/mnt/Personal/Nixe/docs/operations/tallow-runtime-bootstrap.md`
  - Defines current gate as doctor first, then smoke ladder.
  - Documents known Windows `0xC0000135` launch failure from missing runtime components.
  - Lists expected dev commands: `cargo`, `rustc`, `rustup`, `git`, `node`, `npm`.
  - Notes Linux/macOS setup expectations and that browser checks should follow successful CLI startup.

## Current doctor coverage

- PATH / command discovery: **partially covered**
  - Uses `Get-Command` in `Test-ToolCommand` for `powershell`, `cargo`, `rustc`, `rustup`, `git`, `node`, `npm`, `pnpm`, `cmake`, `cl`, `link`, and `lld`.
  - Uses `Get-PathDirectories` for DLL lookup, but splits `$env:Path` only on `;`, which is correct for Windows but wrong for Linux/macOS PowerShell where `:` is the normal separator.
- Rust / Cargo / Git / Node / npm: **covered**
  - Version probes are attempted with `--version`.
  - `rustup` is also checked.
- PowerShell version and execution policy: **covered for PowerShell hosts**
  - Checks `$PSVersionTable.PSVersion.Major -ge 5`.
  - Reads effective execution policy and policy list.
  - The required tool list checks `powershell`, but not `pwsh`, so PowerShell 7-only systems are under-detected.
- Runtime DLL/shared libraries: **Windows PE/VC++ only**
  - Parses PE import table for direct imports.
  - Searches binary dir, Windows system dirs, and PATH for non-api-set imports.
  - Checks `vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140.dll`, and `ucrtbase.dll` unconditionally.
  - No Linux ELF or macOS Mach-O shared-library inspection is present.
- Browser availability: **partially covered**
  - Checks Windows Chrome locations, `chrome.exe`, `chrome`, default browser registry association, and a few fallback commands (`msedge.exe`, `firefox.exe`, `brave.exe`).
  - Checks two managed cache locations derived from LocalAppData and USERPROFILE.
  - Does not appear to probe browser executable versions.
  - Does not appear to run `tallow browser path` or `tallow browser list`, despite the doctor docs describing a selected `tallow browser path` comparison.
- Writable artifact dirs: **covered**
  - Creates `artifacts\doctor` and writes a timestamped probe file.
  - The probe file is not cleaned up.
- Binary version/hash: **covered**
  - Runs configured binary with `--version`.
  - Captures launch exit code.
  - Calculates SHA-256 via `Get-FileHash`.
- Basic Tallow launch: **minimal coverage**
  - `--version` is used as the basic launch probe.
  - No timeout is enforced, and no additional minimal launch commands (`version`, `--help`, `check examples/hello_simple.tl`) are part of this doctor.

## Live environment checks

- Workdir used: `/mnt/Personal/Nixe`.
- `cargo`: found at `/usr/bin/cargo`; version `cargo 1.96.0 (30a34c682 2026-05-25)`.
- `rustc`: found at `/usr/bin/rustc`; version `rustc 1.96.0 (ac68faa20 2026-05-25)`.
- `git`: found at `/usr/bin/git`; version `git version 2.54.0`.
- `node`: found at `/usr/bin/node`; version `v26.1.0`.
- `npm`: found at `/usr/bin/npm`; version `11.16.0`.
- `pwsh`: not found.
- `powershell`: not found.
- `./target/release/tallow`: missing, so `./target/release/tallow --version` was not run.
- File search also found no `tallow.exe` and no `target/release/tallow` binary under the repo.

## Gaps / blockers

- The current environment cannot run the PowerShell doctor because neither `pwsh` nor `powershell` is installed.
- The current environment cannot run a safe local `./target/release/tallow --version` because `./target/release/tallow` is absent.
- The script default binary path is Windows-specific: `.tallow-bin\tallow.exe`.
- The doctor performs Windows DLL checks unconditionally; these would be noisy or invalid on Linux/macOS.
- PATH directory splitting for DLL lookup uses `;` only, so it is not cross-platform.
- Docs and script appear out of sync for browser details:
  - Docs say browser path/version information is reported when detectable.
  - Docs say selected `tallow browser path` is reported for comparison.
  - Script currently inventories browser/cache/default association but does not run `tallow browser path` and does not clearly collect browser executable versions.
- Tool severity is too broad for first-gate bootstrap: `pnpm`, `cmake`, `cl`, `link`, and `lld` are useful but should remain advisory unless a specific release/build mode requires them.
- Basic launch probe lacks timeout protection.
- Artifact write probe leaves timestamped files behind.

## Proposed edits

Do not apply in this pass; proposed for a later doctor/toolchain stabilization edit:

1. Add platform detection early:
   - Use `$IsWindows`, `$IsLinux`, `$IsMacOS` when available, with fallback to `[System.Runtime.InteropServices.RuntimeInformation]`.
   - Select default binary candidates by platform: `.tallow-bin/tallow.exe` on Windows, `target/release/tallow` or `.tallow-bin/tallow` on Unix-like systems.
2. Fix PATH handling:
   - Replace hard-coded `-split ';'` with `[System.IO.Path]::PathSeparator`.
   - Add an explicit PATH summary check: number of entries, duplicate entries, missing/nonexistent entries, and discovered source for each required command.
3. Modernize PowerShell detection:
   - Probe both `pwsh` and `powershell`.
   - Treat current host PowerShell version as authoritative for script execution.
   - Keep execution-policy checks Windows-oriented/advisory on non-Windows.
4. Split toolchain requirements by scenario:
   - Runtime gate required: launchable Tallow binary, artifact writeability, runtime shared libraries, `git` if repo metadata is required.
   - Development gate required: `cargo`, `rustc`, `rustup`, `git`, `node`, `npm`.
   - Release/build advisory unless selected: `pnpm`, `cmake`, `cl`, `link`, `lld`.
5. Make runtime dependency checks platform-specific:
   - Windows: keep PE import parsing and VC++ DLL checks.
   - Linux: inspect ELF dynamic deps with `ldd` or `readelf -d` when available; report missing `not found` entries.
   - macOS: inspect Mach-O deps with `otool -L` when available.
   - Skip Windows DLL checks outside Windows unless inspecting a Windows `.exe` artifact explicitly.
6. Harden binary launch probes:
   - Run `--version` with a timeout.
   - Capture stdout, stderr, exit code, elapsed time, and command path separately.
   - Optionally add `version` and `--help` as advisory probes, while leaving full smoke ladder to `phase1_smoke_ladder.ps1`.
7. Align browser implementation with docs:
   - Inventory system browsers cross-platform (`chrome`, `chromium`, `google-chrome`, `msedge`, `firefox`, `brave-browser`, and Windows `.exe` names).
   - Run safe `--version` probes for discovered browser executables.
   - If Tallow binary launch succeeds, run `tallow browser path` and maybe `tallow browser list` with timeout and no install/download behavior.
   - Add Tallow data-dir-aware cache discovery, including env/config-derived `data_dir/tallow/browsers`, not only LocalAppData and USERPROFILE.
8. Clean up artifact write probe:
   - Write and remove a deterministic temp probe file, or include cleanup status in the report.
   - Write JSON reports atomically via temp file then rename.
9. Add explicit docs/script parity tests:
   - Ensure every field listed in `docs/operations/tallow-doctor.md` has a corresponding check or mark the doc item as future/advisory.

## Commands run and exact outputs

```text
$ pwd
/mnt/Personal/Nixe

$ for c in cargo rustc git node npm pwsh powershell; do command -v "$c"; done
/usr/bin/cargo
/usr/bin/rustc
/usr/bin/git
/usr/bin/node
/usr/bin/npm

$ for c in cargo rustc git node npm pwsh powershell; do if command -v "$c" >/dev/null 2>&1; then printf "##  --version\n" "$c"; "$c" --version 2>&1; fi; done
## cargo --version
cargo 1.96.0 (30a34c682 2026-05-25)
## rustc --version
rustc 1.96.0 (ac68faa20 2026-05-25)
## git --version
git version 2.54.0
## node --version
v26.1.0
## npm --version
11.16.0

$ if [ -e ./target/release/tallow ]; then ls -l ./target/release/tallow; ./target/release/tallow --version; else printf "./target/release/tallow: missing\n"; fi
./target/release/tallow: missing
```

```text
$ for c in cargo rustc git node npm pwsh powershell; do printf "COMMAND: %s\n" "$c"; command -v "$c" || printf "NOT FOUND (exit %s)\n" "$?"; done
COMMAND: cargo
/usr/bin/cargo
COMMAND: rustc
/usr/bin/rustc
COMMAND: git
/usr/bin/git
COMMAND: node
/usr/bin/node
COMMAND: npm
/usr/bin/npm
COMMAND: pwsh
NOT FOUND (exit 1)
COMMAND: powershell
NOT FOUND (exit 1)

$ for c in cargo rustc git node npm; do printf "COMMAND: %s --version\n" "$c"; "$c" --version 2>&1; printf "EXIT: %s\n" "$?"; done
COMMAND: cargo --version
cargo 1.96.0 (30a34c682 2026-05-25)
EXIT: 0
COMMAND: rustc --version
rustc 1.96.0 (ac68faa20 2026-05-25)
EXIT: 0
COMMAND: git --version
git version 2.54.0
EXIT: 0
COMMAND: node --version
v26.1.0
EXIT: 0
COMMAND: npm --version
11.16.0
EXIT: 0

$ if [ -e ./target/release/tallow ]; then ./target/release/tallow --version; else printf "./target/release/tallow: missing\n"; fi
./target/release/tallow: missing
```

Additional safe file-discovery checks performed with tooling:

```text
search_files /mnt/Personal/Nixe scripts/tallow_doctor.ps1 -> /mnt/Personal/Nixe/scripts/tallow_doctor.ps1
search_files /mnt/Personal/Nixe docs/operations/tallow-doctor.md -> /mnt/Personal/Nixe/docs/operations/tallow-doctor.md
search_files /mnt/Personal/Nixe docs/operations/tallow-runtime-bootstrap.md -> /mnt/Personal/Nixe/docs/operations/tallow-runtime-bootstrap.md
search_files /mnt/Personal/Nixe target/release/tallow -> no results
search_files /mnt/Personal/Nixe tallow.exe -> no results
```

## Files changed

- Created `/mnt/Personal/Nixe/docs/mega/phase0-agent-reports/agent-06-doctor-toolchain-report.md`.
