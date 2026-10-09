# TallowCopy Research Packet

This packet materializes the 10-agent research run so the project can start from repo-local documents instead of ephemeral chat/cache output.

## Completion status

- Agent 1: Existing tools / competitive analysis — completed.
- Agent 2: Academic / research review — replacement run completed after first child session lacked usable web/search access.
- Agent 3: Performance architecture — completed.
- Agent 4: Verification and integrity — completed.
- Agent 5: Novel transfer technique / innovation — completed.
- Agent 6: CLI and user experience — completed.
- Agent 7: Cross-platform systems engineering — completed.
- Agent 8: Network protocol and peer-to-peer design — completed.
- Agent 9: Implementation stack and Tallow/Rust integration — completed.
- Agent 10: Product strategy / synthesis prep — completed.

Full raw result cache for the first 10-agent batch:
`C:/Users/Aamir/AppData/Local/hermes/cache/terminal/hermes-results/call_ig47CXxYmwVhw2VutZ9FcT8o.txt`

## Consensus decision

Use a hybrid architecture:

- Tallow = brain: declarative plans, policies, transfer graphs, verification modes, scheduling rules, sync/mirror semantics, retry/recovery policy, and advanced user automation.
- Rust = muscle: filesystem scanning, byte copying, hashing, compression/encryption, networking, SQLite/journal, platform APIs, async/blocking IO, and benchmark harness.

Do not put byte-copy loops, hashing loops, packet loops, compression/encryption hot paths, or high-frequency scheduler ticks in pure Tallow unless benchmarks show native-level overhead within roughly 5-10% of Rust.

## MVP anchor

Build `copyx`/TallowCopy as a CLI-first Rust engine with a Tallow policy layer:

1. Local/NAS mounted-path copy/sync/mirror.
2. Plan/dry-run mode.
3. Durable SQLite journal and crash-safe resume.
4. BLAKE3 verification with adaptive/chunked modes.
5. Separate small-file and large-file lanes.
6. Indexed small-file pack stream design for daemon/peer mode.
7. Benchmark harness before any public speed claims.
8. Tallow policy execution as opt-in once sandbox/boundary is safe.

## Core product thesis

A transfer is not a single copy loop; it is an adaptive graph of scan, classify, plan, mkdir, read, hash, pack, send, write, verify, commit, retry, repair, and report tasks. Tallow defines this graph and policy; Rust executes it at native speed.
