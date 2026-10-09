// Archive the workstation Nixe tree onto the NAS.
//
// One plain tar per top-level DIRECTORY, plus a single `_top-level-files.tar` for the
// loose files at the root. Plain (uncompressed) so the NAS can extract it directly.
//
// The destination is a SIBLING of the nightly server mirror (Nixe/current), which
// nightly-nixe-sync.timer owns and prunes on the NAS with MIRROR_DELETES=yes — never
// write into current/. Default destination: 02_Business/Nixe/workstation/<date>/
//
// Usage
//   tallow run scripts/nixe-workstation-to-nas.tl
//   NAS_ONLY=omnix         tallow run scripts/nixe-workstation-to-nas.tl   # one entry (smoke test)
//   NAS_DEST=/tmp/nas-test NAS_ONLY=omnix tallow run scripts/nixe-workstation-to-nas.tl
//
// Env
//   NAS_SRC     source root         (default /mnt/Personal/Nixe)
//   NAS_DEST    destination dir     (default .../Nixe/workstation/<date>)
//   NAS_ONLY    archive just this one top-level entry
//   NAS_SKIP    name to skip        (default target — regenerable build output)
//   NAS_VERIFY  1 = read each archive back and compare entry counts (default 1)

import tallow.env
import tallow.fs
import tallow.process

fn sh(cmd: String) -> String {
    process.exec("sh", ["-c", cmd]).unwrap().stdout.trim()
}

/// Single-quote a path for the shell.
fn sq(s: String) -> String {
    "'" + s.replace("'", "'\\''") + "'"
}

/// Compare an archive's member count against the on-disk entry count of a path.
/// Returns "OK <source> <members>" or "FAIL <source> <members>".
fn verify_against_tree(path: String, out: String) -> String {
    let cmd = "s=$(find " + sq(path) + " | wc -l); t=$(tar -tf " + sq(out) + " 2>/dev/null | wc -l); tol=$((s / 100 + 1)); if [ $t -gt 0 ] && [ $((s - t)) -le $tol ]; then echo OK $s $t; else echo FAIL $s $t; fi"
    process.exec("sh", ["-c", cmd]).unwrap().stdout.trim()
}

/// Compare a member count against an expected count. Tolerates 1% drift, matching the
/// read-back comparison, and reports `OK <expected> <members>` or `FAIL <expected> <members>`.
fn verify_members(expected: String, members: String) -> String {
    let cmd = "s=" + sq(expected) + "; t=" + sq(members) + "; tol=$((s / 100 + 1)); d=$((s > t ? s - t : t - s)); if [ $t -gt 0 ] && [ $d -le $tol ]; then echo OK $s $t; else echo FAIL $s $t; fi"
    process.exec("sh", ["-c", cmd]).unwrap().stdout.trim()
}

/// Compare an archive's member count against an exact expected count.
fn verify_count(expected: String, out: String) -> String {
    let cmd = "t=$(tar -tf " + sq(out) + " 2>/dev/null | wc -l); if [ $t -eq " + expected + " ]; then echo OK " + expected + " $t; else echo FAIL " + expected + " $t; fi"
    process.exec("sh", ["-c", cmd]).unwrap().stdout.trim()
}

fn main() {
    let src  = env.get_or("NAS_SRC", "/mnt/Personal/Nixe")
    let skip = env.get_or("NAS_SKIP", "target")
    let only = env.get_or("NAS_ONLY", "")
    let date = sh("date +%F")
    let dest = env.get_or("NAS_DEST", "/mnt/NAS/aamirmanisa/02_Business/Nixe/workstation/" + date)
    // Verification modes:
    //   full (default) — read each archive back off the NAS and count its members
    //                    (independent, but costs a full second read of every byte)
    //   members        — count the members tar prints while writing and compare that to
    //                    a walk of the source tree; no read-back
    //   none           — skip verification
    // NAS_VERIFY=1 and NAS_VERIFY=0 keep their old meaning (full / none).
    let verify_raw = env.get_or("NAS_VERIFY", "full")
    var verify = "full"
    if verify_raw == "0" || verify_raw == "none" {
        verify = "none"
    }
    if verify_raw == "members" {
        verify = "members"
    }

    // NAS_PLAN_ONLY=1: inspect the engine's typed plan for every top-level entry and stop.
    // Nothing is written, no archive is built, and the destination is not created - a read-only
    // preview that reports the engine's own numbers (file count, bytes, small-file split and its
    // bundling recommendation) instead of counting members with the shell.
    let planning = env.get_or("NAS_PLAN_ONLY", "") == "1"

    print("source      = " + src)
    print("destination = " + dest)
    print("skip=[" + skip + "]  only=[" + only + "]  verify=" + verify)

    if !fs.is_dir(src) {
        print("FATAL: source is not a directory: " + src)
        return
    }
    if !planning {
        fs.mkdir(dest)
    }

    let entries = fs.list_dir(src).unwrap()
    print("top-level entries listed = " + entries.len.to_string())

    var shipped = 0
    var failed = 0
    var skipped = 0
    var file_args = ""
    var file_count = 0
    var report = "entry\trc\tsize\tmembers\tsource_entries\n"
    var planned_files = 0
    var planned_bytes = 0
    var planned_bundles = 0

    for e in entries {
        if e == skip || e == "." || e == ".." {
            skipped = skipped + 1
            continue
        }
        if only.len > 0 && e != only {
            continue
        }
        if e.contains("'") {
            print("SKIP (unsafe name): " + e)
            skipped = skipped + 1
            continue
        }
        if !fs.is_dir(src + "/" + e) {
            // loose top-level file (or symlink) — collected into one archive below
            file_args = file_args + " " + sq(e)
            file_count = file_count + 1
            continue
        }

        let path = src + "/" + e
        let out = dest + "/" + e + ".tar"

        if planning {
            // The plan is built with a dry-run mode, so this walks and stats the tree and writes
            // nothing at all.
            let p = CopyEngine.plan(path, dest + "/" + e, "dry_run")
            var bundle = "no"
            if p.bundle_recommended == true {
                bundle = "yes"
            }
            planned_files = planned_files + p.total_files
            planned_bytes = planned_bytes + p.total_bytes
            if p.bundle_recommended == true {
                planned_bundles = planned_bundles + 1
            }
            print("[PLAN] " + e + "  files=" + p.total_files.to_string() + "  bytes=" + p.total_bytes.to_string() + "  small=" + p.small_files.to_string() + " (" + p.small_file_bytes.to_string() + " bytes)  actions=" + p.actions.len.to_string() + "  bundle=" + bundle)
            continue
        }

        // In "members" mode tar lists each member as it writes, so the count comes from the
        // write itself; the listing is counted in the shell and never kept in memory.
        var cmd = "tar -cpf " + sq(out) + " --warning=no-file-changed -C " + sq(src) + " -- " + sq(e)
        if verify == "members" {
            cmd = "t=$(mktemp); tar -cvf " + sq(out) + " --warning=no-file-changed -C " + sq(src) + " -- " + sq(e) + " > $t; rc=$?; wc -l < $t; rm -f $t; exit $rc"
        }
        let r = process.exec("sh", ["-c", cmd]).unwrap()

        var members = "0"
        var source_entries = "0"
        var verdict = "n/a"
        if verify == "full" {
            let v = verify_against_tree(path, out)
            let parts = v.split(" ")
            if v.starts_with("OK") == true {
                verdict = "OK"
            } else {
                verdict = "FAIL"
            }
            if parts.len >= 3 {
                source_entries = parts[1]
                members = parts[2]
            }
        } else if verify == "members" {
            members = r.stdout.trim()
            source_entries = sh("find " + sq(path) + " | wc -l")
            let v = verify_members(source_entries, members)
            if v.starts_with("OK") == true {
                verdict = "OK"
            } else {
                verdict = "FAIL"
            }
        }

        // tar: 0 = clean, 1 = "file changed as we read it" (expected on a live tree)
        if r.status > 1 || verdict == "FAIL" {
            failed = failed + 1
        } else {
            shipped = shipped + 1
        }
        let size = sh("stat -c%s " + sq(out) + " 2>/dev/null || echo 0")
        print("[" + verdict + "] " + e + "/  rc=" + r.status.to_string() + "  size=" + size + "  members=" + members + "/" + source_entries)
        if r.stderr.len > 0 {
            print("    stderr: " + r.stderr.trim())
        }
        report = report + e + "\t" + r.status.to_string() + "\t" + size + "\t" + members + "\t" + source_entries + "\n"
    }

    if planning {
        print("PLAN ONLY: files=" + planned_files.to_string() + "  bytes=" + planned_bytes.to_string() + "  entries_recommending_bundle=" + planned_bundles.to_string() + "  (nothing was written)")
        return
    }

    // Loose top-level files travel as one archive.
    if file_count > 0 && only.len == 0 {
        let out = dest + "/_top-level-files.tar"
        var cmd = "tar -cpf " + sq(out) + " --warning=no-file-changed -C " + sq(src) + file_args
        if verify == "members" {
            cmd = "t=$(mktemp); tar -cvf " + sq(out) + " --warning=no-file-changed -C " + sq(src) + file_args + " > $t; rc=$?; wc -l < $t; rm -f $t; exit $rc"
        }
        let r = process.exec("sh", ["-c", cmd]).unwrap()
        var verdict = "n/a"
        var members = "0"
        if verify == "members" {
            members = r.stdout.trim()
            let v = verify_members(file_count.to_string(), members)
            if v.starts_with("OK") == true {
                verdict = "OK"
            } else {
                verdict = "FAIL"
            }
        } else if verify == "full" {
            let v = verify_count(file_count.to_string(), out)
            if v.starts_with("OK") == true {
                verdict = "OK"
            } else {
                verdict = "FAIL"
            }
            let parts = v.split(" ")
            if parts.len >= 3 {
                members = parts[2]
            }
        }
        if r.status > 1 || verdict == "FAIL" {
            failed = failed + 1
        } else {
            shipped = shipped + 1
        }
        let size = sh("stat -c%s " + sq(out) + " 2>/dev/null || echo 0")
        print("[" + verdict + "] _top-level-files.tar  rc=" + r.status.to_string() + "  size=" + size + "  members=" + members + "/" + file_count.to_string())
        if r.stderr.len > 0 {
            print("    stderr: " + r.stderr.trim())
        }
        report = report + "_top-level-files\t" + r.status.to_string() + "\t" + size + "\t" + members + "\t" + file_count.to_string() + "\n"
    }

    print("shipped=" + shipped.to_string() + "  failed=" + failed.to_string() + "  skipped=" + skipped.to_string())

    let status = "\{\n  \"source\": \"" + src + "\",\n  \"dest\": \"" + dest + "\",\n  \"date\": \"" + date + "\",\n  \"shipped\": " + shipped.to_string() + ",\n  \"failed\": " + failed.to_string() + ",\n  \"skipped\": " + skipped.to_string() + ",\n  \"verify\": \"" + verify + "\"\n\}\n"
    fs.write_file(dest + "/_transfer-status.json", status)
    fs.write_file(dest + "/_transfer-report.tsv", report)
    print("wrote " + dest + "/_transfer-status.json")
}
