// ── send / receive ──────────────────────────────────────────────────────
//
// LAN-direct transfer, Blip-shaped: the receiver states what it already
// has (its manifest), the sender packs only the files whose chunk tree
// root differs, streams the pack, and the receiver unpacks with full
// verification. The wire leg is scripts/tallowx-net.rs (Rust, std only) because the
// engine exposes no working socket primitive yet (finding 19); every
// decision above the wire is here. No encryption: trusted LAN only,
// same shape as LocalSend with encryption off.

fn net_helper() -> Result<String> {
    let home = env.get_or("TALLOWX_HOME", "")
    if home == "" {
        bail "send/receive need the tallowx launcher (it sets TALLOWX_HOME)"
    }
    Ok(home + "/build/tallowx-net")
}

fn split_host_port(addr: String) -> Result<[]String> {
    let parts = addr.split(":")
    if parts.len() != 2 {
        bail "expected HOST:PORT, got: " + addr
    }
    Ok(parts)
}

/// tallowx send SRC HOST:PORT
fn send_tree(opts: Options) -> Result<i64> {
    let helper = net_helper()?
    let hp = split_host_port(opts.dst)?
    let plan: Plan = enumerate(opts.src)?
    let tmp_manifest = opts.src + ".tallowx-peer-manifest"
    let tmp_pack = opts.src + ".tallowx-send.pack"
    for f in [tmp_manifest, tmp_pack, tmp_pack + ".ready"] {
        if fs.exists(f) {
            fs.delete(f)
        }
    }
    let child = process.spawn(helper, ["connect", hp[0], hp[1], tmp_manifest, tmp_pack])
    var waited: i64 = 0
    while !fs.exists(tmp_manifest) && waited < 30000 {
        time.sleep(50)
        waited = waited + 50
    }
    if !fs.exists(tmp_manifest) {
        child.kill()
        bail "no manifest from receiver at " + opts.dst
    }
    // Delta selection: pack only files the receiver does not already hold
    // byte-identical, proven by chunk tree root.
    var want: []String = plan.files
    let peer_text = fs.read_file(tmp_manifest)
    if peer_text.len() > 0 {
        let peer: Manifest = read_manifest(tmp_manifest)?
        want = []
        for rel in plan.files {
            let full = plan.root + "/" + rel
            var have = false
            var i = 0
            while i < peer.rels.len() {
                if peer.rels[i] == rel {
                    if peer.version == 2 {
                        // v2 root is the whole-file hash.
                        if Transfer.hash(full) == peer.roots[i] {
                            have = true
                        }
                    } else {
                        let chunks: []ChunkInfo = Transfer.chunk(full, CHUNK_SIZE)
                        if Transfer.tree_hash(chunks) == peer.roots[i] {
                            have = true
                        }
                    }
                }
                i = i + 1
            }
            if !have {
                want = want.push(rel)
            }
        }
    }
    print("sending " + want.len().to_string() + " of " + plan.files.len().to_string() + " file(s) to " + opts.dst)
    let n: i64 = pack_files(plan, want, tmp_pack)?
    fs.write_file(tmp_pack + ".ready", "ready")?
    let out = child.wait()
    fs.delete(tmp_manifest)
    fs.delete(tmp_pack)
    fs.delete(tmp_pack + ".ready")
    if out.exit_code != 0 {
        bail "transport failed: " + out.stderr
    }
    Ok(n)
}

/// tallowx receive DST PORT
fn receive_tree(opts: Options) -> Result<i64> {
    let helper = net_helper()?
    let tmp_manifest = opts.src + ".tallowx-manifest"
    let tmp_pack = opts.src + ".tallowx-recv.pack"
    if fs.is_dir(opts.src) {
        let m = Options { command: "manifest", src: opts.src, dst: tmp_manifest, verify: true, json: false, resume: false, checksum: false, mirror: false, allow_empty: false, excludes: [], fast_small: false, delta: false, chmod_ok: opts.chmod_ok, link_ok: opts.link_ok, cdc_ok: opts.cdc_ok }
        let written: i64 = write_manifest(m)?
        print("advertising " + written.to_string() + " existing file(s)")
    } else {
        fs.write_file(tmp_manifest, "")?
        mkdir_p(opts.src)?
    }
    print("listening on port " + opts.dst + " (trusted LAN only, no encryption)")
    let out = process.exec(helper, ["serve", opts.dst, tmp_manifest, tmp_pack])
    if out.exit_code != 0 {
        bail "transport failed: " + out.stderr
    }
    let u = Options { command: "unpack", src: tmp_pack, dst: opts.src, verify: true, json: false, resume: false, checksum: false, mirror: false, allow_empty: false, excludes: [], fast_small: false, delta: false, chmod_ok: false, link_ok: false, cdc_ok: false }
    let n: i64 = unpack_tree(u)?
    fs.delete(tmp_manifest)
    fs.delete(tmp_pack)
    Ok(n)
}


