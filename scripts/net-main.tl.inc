fn main() {
    let argv = env.args()
    let parsed = parse_args(argv)
    var opts = Options { command: "", src: "", dst: "", verify: true, json: false, resume: false, checksum: false, mirror: false, allow_empty: false, excludes: [], fast_small: false, delta: false, chmod_ok: false, link_ok: false, cdc_ok: false }
    match parsed {
        Ok(o) -> {
            let named: Options = o
            opts = named
        }
        Err(e) -> {
            print("tallowx: " + e)
            usage()
            process.exit(2)
        }
    }
    let outcome = if opts.command == "send" { send_tree(opts) } else { receive_tree(opts) }
    match outcome {
        Ok(n) -> {
            print(opts.command + ": " + n.to_string() + " file(s) transferred and verified")
            process.exit(0)
        }
        Err(e) -> {
            print(opts.command + " error: " + e)
            process.exit(1)
        }
    }
}
