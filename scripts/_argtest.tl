@cra_class(.default)
fn main() {
    let args = cli.args()
    print("ARGC=" + args.len().to_string())
    var i = 0
    while i < args.len() {
        print("ARG[" + i.to_string() + "]=" + args[i])
        i = i + 1
    }
}
