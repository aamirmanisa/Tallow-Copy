// nixe-transfer-report.tl - write a transfer report, in Markdown, into the vault.
//
// A transfer should leave behind evidence of what actually landed. This script reads the destination
// (never writes to it), verifies it against the source when one is given, and writes one additive
// note: transfer-report-<date>.md with `generated_by` in the front matter, so a generated note can
// never be mistaken for a hand-written one. Nothing is ever deleted or rewritten.
//
// It exercises the script-level audit binding - `Transfer.verify_transfer(source, target, verify)`,
// which returns the same JSON the CLI prints - and is intended to run after the nightly sync, where
// "did last night's transfer actually land" is the question worth answering twice.
//
// Environment:
//   REPORT_DST     destination directory to report on           (required)
//   REPORT_SRC     source directory to verify against           (optional; inventory-only without it)
//   REPORT_VERIFY  size | hash | hash-all                       (default: size)
//   REPORT_OUT     directory to write the note into             (default: <vault>/01_Projects/Nixe/transfer-reports)
//   REPORT_DATE    date used in the file name                   (default: today)
//
// Output: one Markdown note, plus a machine-readable `STATUS=` line on stdout:
//   STATUS=clean        destination read, and it agrees with the source
//   STATUS=differences  the audit found differing, extra or errored files
//   STATUS=inventory    no source was given, so nothing was verified
//   STATUS=fatal        a required directory was missing or unusable
//
// Sizes come from the shell (`stat -c%s`, `du -sb`) rather than `fs.file_size`, which is declared in
// the standard library but not bound in the runtime - calling it is a runtime error.

fn run_shell(cmd: String) -> String {
    process.exec("sh", ["-c", cmd]).unwrap().stdout.trim()
}

fn size_of(path: String) -> String {
    let size = run_shell("stat -c%s '" + path + "' 2>/dev/null")
    if size == "" {
        return "0"
    }
    return size
}

fn main() {
    let date = env.get_or("REPORT_DATE", run_shell("date +%F"))
    let dst = env.get_or("REPORT_DST", "")
    if dst == "" {
        print("FATAL: REPORT_DST is required (the destination directory to report on)")
        print("STATUS=fatal")
        return
    }
    if !fs.is_dir(dst) {
        print("FATAL: destination is not a directory: " + dst)
        print("STATUS=fatal")
        return
    }

    let src = env.get_or("REPORT_SRC", "")
    let verify = env.get_or("REPORT_VERIFY", "size")
    let out_dir = env.get_or("REPORT_OUT", "/mnt/Personal/Aamir's Dashboard/01_Projects/Nixe/transfer-reports")

    print("destination = " + dst)
    if src == "" {
        print("source      = (none given - inventory only)")
    } else {
        print("source      = " + src)
    }
    print("verify      = " + verify)

    // 1. What the destination actually holds. Read-only: list, stat, never touch.
    let entries = fs.list_dir(dst).unwrap()
    var files = 0
    var subdirs = 0
    var table = ""
    for e in entries {
        if e == "." || e == ".." {
            continue
        }
        let full = dst + "/" + e
        if fs.is_file(full) {
            files = files + 1
            table = table + "| " + e + " | " + size_of(full) + " |\n"
        } else {
            subdirs = subdirs + 1
        }
    }
    var total_bytes = run_shell("du -sb '" + dst + "' 2>/dev/null | cut -f1")
    if total_bytes == "" {
        total_bytes = "0"
    }
    print("destination holds " + files.to_string() + " file(s), " + subdirs.to_string() + " subdir(s), " + total_bytes + " bytes")

    // 2. Verify against the source when one was given, using the script-level audit binding.
    var status = "inventory"
    var verification = "_No source was given, so nothing was verified. This report records what the destination holds._"
    var raw_audit = ""
    if src != "" {
        if !fs.is_dir(src) {
            print("FATAL: source is not a directory: " + src)
            print("STATUS=fatal")
            return
        }
        let audit = Transfer.verify_transfer(src, dst, verify)
        raw_audit = audit
        let result = json.parse(audit)?
        // The audit reports COUNTS for *Files and byte totals alongside them; the lists (`differing`,
        // `extra`, `problems`) name the entries. `clean` is the audit's own verdict - take it rather
        // than re-deriving one.
        let matching = result.matchingFiles
        let differing = result.differingFiles
        let extra = result.extraFiles
        let errored = result.errorFiles
        if result.clean {
            status = "clean"
        } else {
            status = "differences"
        }
        print("audit: matching=" + matching.to_string() + " differing=" + differing.to_string() + " extra=" + extra.to_string() + " errors=" + errored.to_string())
        verification = "- matching: " + matching.to_string() + " file(s), " + result.matchingBytes.to_string() + " bytes\n- differing: " + differing.to_string() + " file(s), " + result.differingBytes.to_string() + " bytes\n- extra in destination: " + extra.to_string() + " file(s), " + result.extraBytes.to_string() + " bytes\n- errored: " + errored.to_string() + "\n- verify mode: " + verify
    }

    // 3. One additive note per run.
    let note = "---\ngenerated_by: scripts/nixe-transfer-report.tl\ngenerated_at: " + date + "\nstatus: " + status + "\ndestination: " + dst + "\nsource: " + src + "\nverify: " + verify + "\n---\n\n# Transfer report - " + date + "\n\n## Destination\n\n`" + dst + "`\n\n- files: " + files.to_string() + "\n- subdirectories: " + subdirs.to_string() + "\n- bytes: " + total_bytes + "\n\n## Verification\n\n" + verification + "\n\n## Destination contents\n\n| entry | bytes |\n| --- | --- |\n" + table + "\n"

    let out_path = out_dir + "/transfer-report-" + date + ".md"
    fs.mkdir(out_dir)
    fs.write_file(out_path, note)
    if fs.exists(out_path) {
        print("report written: " + out_path)
    } else {
        print("FATAL: could not write the report to " + out_path)
        print("STATUS=fatal")
        return
    }

    if raw_audit != "" {
        let audit_path = out_dir + "/transfer-report-" + date + ".audit.json"
        fs.write_file(audit_path, raw_audit)
    }
    print("STATUS=" + status)
}
