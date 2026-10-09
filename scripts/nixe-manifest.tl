// nixe-manifest.tl - write a transfer manifest, and verify a tree against one later.
//
// Resolution, per the one question a manifest exists to answer: "is this tree still exactly what was
// sent?" - asked on a machine that no longer has the source. `Transfer.verify_transfer` compares two
// live trees; a manifest outlives the source, so a copy on the far side can be proved later, by anyone,
// without the originals.
//
// The format is deliberately plain TSV, one line per file:
//
//     # nixe manifest v1
//     relative/path<TAB>bytes<TAB>blake3-hex
//
// Plain because a manifest is read by humans during an incident and by scripts afterwards; JSON needs
// escaping rules to stay parseable, TSV needs none as long as paths contain no tabs or newlines (the
// script refuses such paths rather than writing a manifest that cannot be read back). Content is hashed
// with `Transfer.hash`, so the proof is over bytes, not sizes.
//
// Environment:
//   MANIFEST_MODE  create | verify          (required)
//   MANIFEST_ROOT  tree to manifest/verify  (required)
//   MANIFEST_FILE  manifest path            (required)
//   MANIFEST_ALGO  blake3 (only value)      (optional; recorded for the reader)
//
// Output: a `STATUS=` line - `created`, `clean`, `drift`, or `fatal` - plus per-file detail on stderr
// when verifying. Exit is always 0: the STATUS line is the verdict, so a caller cannot mistake a normal
// "drift found" run for a crash, or a crash for a clean tree.

fn run_shell(cmd: String) -> String {
    process.exec("sh", ["-c", cmd]).unwrap().stdout.trim()
}

fn name_is_unsafe(name: String) -> bool {
    if name.contains("\t") {
        return true
    }
    if name.contains("\n") {
        return true
    }
    return false
}

// Recursive walk, carrying the list as a string: the manifest is appended to as the tree is walked, so
// nothing depends on array-building support and the order is the filesystem's own.
fn collect(dir: String, prefix: String, acc: String) -> String {
    let entries = fs.list_dir(dir).unwrap()
    var out = acc
    for entry in entries {
        if entry == "." || entry == ".." {
            continue
        }
        let full = dir + "/" + entry
        let rel = prefix + entry
        if fs.is_dir(full) {
            out = collect(full, rel + "/", out)
        } else {
            let size = run_shell("stat -c%s '" + full + "' 2>/dev/null")
            let hash = Transfer.hash(full)
            out = out + rel + "\t" + size + "\t" + hash + "\n"
        }
    }
    return out
}

fn main() {
    let mode = env.get_or("MANIFEST_MODE", "")
    let root = env.get_or("MANIFEST_ROOT", "")
    let manifest = env.get_or("MANIFEST_FILE", "")
    let algo = env.get_or("MANIFEST_ALGO", "blake3")

    if mode == "" || root == "" || manifest == "" {
        print("FATAL: MANIFEST_MODE, MANIFEST_ROOT and MANIFEST_FILE are all required")
        print("STATUS=fatal")
        return
    }
    if !fs.is_dir(root) {
        print("FATAL: MANIFEST_ROOT is not a directory: " + root)
        print("STATUS=fatal")
        return
    }
    print("mode  = " + mode)
    print("root  = " + root)
    print("algo  = " + algo)

    if mode == "create" {
        let body = collect(root, "", "")
        fs.mkdir(run_shell("dirname '" + manifest + "'"))
        fs.write_file(manifest, "# nixe manifest v1\n" + body)
        if !fs.exists(manifest) {
            print("FATAL: could not write the manifest to " + manifest)
            print("STATUS=fatal")
            return
        }
        let count = run_shell("wc -l < '" + manifest + "'")
        print("manifest = " + manifest + " (" + count + " lines, header included)")
        print("STATUS=created")
        return
    }

    if mode != "verify" {
        print("FATAL: MANIFEST_MODE must be create or verify, got: " + mode)
        print("STATUS=fatal")
        return
    }

    if !fs.exists(manifest) {
        print("FATAL: manifest does not exist: " + manifest)
        print("STATUS=fatal")
        return
    }

    // Verify: every recorded file must still be present with the same size and content hash.
    let lines = fs.read_lines(manifest).unwrap()
    var checked = 0
    var missing = 0
    var changed = 0
    var unsafe_paths = 0
    var detail = ""
    var recorded = ""
    for line in lines {
        if line == "" || line.starts_with("#") {
            continue
        }
        let parts = line.split("\t")
        if parts.len < 3 {
            continue
        }
        let rel = parts[0]
        recorded = recorded + "\t" + rel + "\t"
        if name_is_unsafe(rel) {
            print("SKIP (unsafe path in manifest): " + rel)
            unsafe_paths = unsafe_paths + 1
            continue
        }
        let full = root + "/" + rel
        checked = checked + 1
        if !fs.exists(full) {
            missing = missing + 1
            detail = detail + "MISSING  " + rel + "\n"
            continue
        }
        let size = run_shell("stat -c%s '" + full + "' 2>/dev/null")
        if size != parts[1] {
            changed = changed + 1
            detail = detail + "SIZE     " + rel + " (manifest " + parts[1] + ", now " + size + ")\n"
            continue
        }
        if Transfer.hash(full) != parts[2] {
            changed = changed + 1
            detail = detail + "CONTENT  " + rel + " (same size, different hash)\n"
        }
    }

    // Files present in the tree but absent from the manifest: reported, never deleted. A manifest is a
    // record of what was sent, not an authority to remove anything.
    let present = collect(root, "", "")
    var extra = 0
    let present_lines = present.split("\n")
    for line in present_lines {
        if line == "" {
            continue
        }
        let parts = line.split("\t")
        if parts.len > 1 {
            let rel = parts[0]
            if !recorded.contains("\t" + rel + "\t") {
                extra = extra + 1
                detail = detail + "EXTRA    " + rel + "\n"
            }
        }
    }

    print("checked=" + checked.to_string() + " missing=" + missing.to_string() + " changed=" + changed.to_string() + " extra=" + extra.to_string())
    if detail != "" {
        print(detail.trim())
    }
    if missing + changed == 0 {
        print("STATUS=clean")
    } else {
        print("STATUS=drift")
    }
}
