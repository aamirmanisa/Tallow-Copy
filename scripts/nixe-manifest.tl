// nixe-manifest.tl - write a transfer manifest, and verify a tree against one later.
//
// Resolution, per the one question a manifest exists to answer: "is this tree still exactly what was
// sent?" - asked on a machine that no longer has the source. `Transfer.verify_transfer` compares two
// live trees; a manifest outlives the source, so a copy on the far side can be proved later, by anyone,
// without the originals.
//
// The format and the walk both belong to the copy engine, and this script calls it:
// `Transfer.manifest_create` writes, `Transfer.manifest_check` reads and reports. An earlier version of
// this file walked the tree and emitted the TSV itself, which meant two implementations of one format -
// the second of which would only be found to disagree during an incident. The format is plain TSV, one
// line per file:
//
//     # nixe manifest v1
//     relative/path<TAB>bytes<TAB>blake3-hex
//
// Plain because a manifest is read by humans during an incident and by scripts afterwards; JSON needs
// escaping rules to stay parseable, TSV needs none as long as paths contain no tabs or newlines. The
// engine refuses such paths rather than writing a manifest that cannot be read back. Content is hashed
// with blake3, so the proof is over bytes, not sizes.
//
// Environment:
//   MANIFEST_MODE  create | verify          (required)
//   MANIFEST_ROOT  tree to manifest/verify  (required)
//   MANIFEST_FILE  manifest path            (required)
//   MANIFEST_ALGO  blake3 (only value)      (optional; the engine hashes with blake3, so anything else
//                                            is refused rather than silently producing a blake3 manifest)
//
// Output: a `STATUS=` line - `created`, `clean`, `drift`, or `fatal` - plus per-file detail on stdout
// when verifying. Exit is always 0: the STATUS line is the verdict, so a caller cannot mistake a normal
// "drift found" run for a crash, or a crash for a clean tree.


import tallow.env
import tallow.fs
import tallow.json
import tallow.process

fn run_shell(cmd: String) -> String {
    process.exec("sh", ["-c", cmd]).unwrap().stdout.trim()
}

fn fatal(message: String) {
    print("FATAL: " + message)
    print("STATUS=fatal")
}

fn main() {
    let mode = env.get_or("MANIFEST_MODE", "")
    let root = env.get_or("MANIFEST_ROOT", "")
    let manifest = env.get_or("MANIFEST_FILE", "")
    let algo = env.get_or("MANIFEST_ALGO", "blake3")

    if mode == "" || root == "" || manifest == "" {
        fatal("MANIFEST_MODE, MANIFEST_ROOT and MANIFEST_FILE are all required")
        return
    }
    if !fs.is_dir(root) {
        fatal("MANIFEST_ROOT is not a directory: " + root)
        return
    }
    // The engine hashes with blake3. Accepting "sha256" here would write a manifest that says one thing
    // and contains another, so it is refused instead.
    if algo != "blake3" {
        fatal("MANIFEST_ALGO must be blake3 (the only supported value), got: " + algo)
        return
    }
    print("mode  = " + mode)
    print("root  = " + root)
    print("algo  = " + algo)

    if mode == "create" {
        fs.mkdir(run_shell("dirname '" + manifest + "'"))
        let entries = Transfer.manifest_create(root, manifest)
        if !fs.exists(manifest) {
            fatal("could not write the manifest to " + manifest)
            return
        }
        print("manifest = " + manifest + " (" + entries.to_string() + " entries)")
        print("STATUS=created")
        return
    }

    if mode != "verify" {
        fatal("MANIFEST_MODE must be create or verify, got: " + mode)
        return
    }
    if !fs.exists(manifest) {
        fatal("manifest does not exist: " + manifest)
        return
    }

    // The engine reports what it found; this script only decides how to say it. `extra` is reported and
    // never acted on - a manifest is a record of what was sent, not an authority to remove anything -
    // and `clean` is the engine's own verdict rather than one re-derived here.
    let report = json.parse(Transfer.manifest_check(root, manifest))?
    let missing = report.missing
    let changed = report.changed
    let extra = report.extra
    let unsafe = report.skippedUnsafe

    var detail = ""
    for entry in missing {
        detail = detail + "MISSING  " + entry + "\n"
    }
    for entry in changed {
        detail = detail + "CHANGED  " + entry + "\n"
    }
    for entry in extra {
        detail = detail + "EXTRA    " + entry + "\n"
    }
    for entry in unsafe {
        detail = detail + "UNSAFE   " + entry + " (not checked)\n"
    }

    print("checked=" + report.checked.to_string() + " missing=" + missing.len.to_string() + " changed=" + changed.len.to_string() + " extra=" + extra.len.to_string() + " skipped=" + unsafe.len.to_string())
    if detail != "" {
        print(detail.trim())
    }
    if missing.len + changed.len == 0 {
        print("STATUS=clean")
    } else {
        print("STATUS=drift")
    }
}
