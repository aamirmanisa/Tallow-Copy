# Agent 2: Academic and Research Review

Status: completed via replacement run after first child session lacked usable web/search access.

Scope: high-performance file transfer/synchronization research for TallowCopy/copyx: local/NAS/LAN/P2P transfer of 100k+ files, resume, verification, 1 GiB/s+ where hardware allows, with Tallow as planning/policy layer and Rust as execution engine.

## Practical synthesis

- Use Tallow for policy: include/exclude rules, conflict/delete semantics, metadata preservation, symlink/hardlink behavior, trust/encryption policy, verification level, bandwidth/IO budgets, and strategy selection.
- Use Rust for execution: bounded concurrency, filesystem backends, TCP/QUIC transports, BLAKE3 hashing, manifests/journals, crash-safe writes, resumable chunk/file transfer.
- For 100k+ files, metadata and open/stat round trips dominate. Design around manifest comparison, directory creation batching, stat batching/cache, FD limits, per-device queues, and indexed small-file pack streams.
- Use whole-file or fixed-chunk transfer by default for local/NAS/LAN.
- Enable rsync-style delta or content-defined chunking only when destination has a prior basis, bandwidth is the bottleneck, CPU cost is acceptable, and repeated sync/dedupe is expected.
- Use Merkle manifests with BLAKE3: chunk hash -> file hash -> directory hash -> transfer root. This supports resume, partial verification, subtree skip, dedupe lookup, and untrusted relay verification.
- For LAN/P2P daemon mode: QUIC is a strong secure default; TCP multistream may be faster on trusted LAN; small files should be packed into indexed streams; large files should transfer as parallel chunks/ranges.
- For 1 GiB/s+: avoid excessive user-space copies, use large buffers, pipeline read/hash/write/network, use platform fast-copy APIs, consider io_uring on Linux, and keep portable fallbacks.

## Annotated bibliography

1. Rsync algorithm — Tridgell and Mackerras, “The rsync algorithm,” 1996. https://rsync.samba.org/tech_report/tech_report.html
   - Useful optional mode when destination has similar data and bandwidth is scarce. Poor default for initial local/NAS high-bandwidth copies.

2. librsync — https://librsync.github.io/
   - Useful API model for signature/delta/patch separation.

3. GridFTP / Globus — https://www.globus.org/toolkit/docs/6.0/gridftp/
   - Borrow control/data plane separation, parallel data channels, restart markers, checksums, and third-party orchestration. Do not copy FTP itself.

4. bbcp — http://www.slac.stanford.edu/~abh/bbcp/
   - Multiple streams, large buffers, checkpoint/restart, recursive copy. Good inspiration for high-BDP/high-throughput expert knobs.

5. UDT — Gu and Grossman, “UDT: UDP-based Data Transfer for High-Speed Wide Area Networks,” DOI 10.1016/j.comnet.2006.11.009, https://udt.sourceforge.io/
   - Historically important; today QUIC is usually preferable.

6. QUIC — RFC 9000/9001/9002: https://www.rfc-editor.org/rfc/rfc9000.html
   - Strong default for secure daemon/P2P mode. Avoid one stream per tiny file; use indexed pack streams.

7. LBFS / content-defined chunking — Muthitacharoen, Chen, Mazieres, “A Low-bandwidth Network File System,” SOSP 2001. https://pdos.csail.mit.edu/archive/lbfs/lbfs.pdf
   - Useful for repeated sync, low-bandwidth P2P, backup-like stores, VM/images, dedupe-heavy workloads. Keep optional.

8. FastCDC — Xia et al., “FastCDC: a Fast and Efficient Content-Defined Chunking Approach for Data Deduplication,” USENIX ATC 2016. https://www.usenix.org/system/files/conference/atc16/atc16-paper-xia.pdf
   - Practical baseline if CDC is implemented.

9. Venti content-addressed storage — Quinlan and Dorward, FAST 2002. https://www.usenix.org/legacy/events/fast02/quinlan/quinlan.pdf
   - Supports internal CAS chunks for resume, corruption detection, optional dedupe cache, and transfer cache.

10. Merkle trees — Merkle, CRYPTO 1987, DOI 10.1007/3-540-48184-2_32; practical RFC example: https://www.rfc-editor.org/rfc/rfc6962
   - Perfect for transfer manifests, partial verification, resumable transfer, subtree skip, remote comparison, untrusted relay validation.

11. BLAKE3 — https://github.com/BLAKE3-team/BLAKE3-specs and https://crates.io/crates/blake3
   - Recommended default strong hash: fast, parallel, tree-based, Rust-ready.

12. io_uring — https://docs.kernel.org/io_uring/ and https://kernel.dk/io_uring.pdf
   - Optional Linux backend for high-concurrency local/NAS workloads. Maintain Windows/macOS/fallback paths.

13. Linux zero-copy/in-kernel copy APIs — sendfile/copy_file_range/splice manpages: https://man7.org/linux/man-pages/man2/copy_file_range.2.html
   - Use fast paths where available, but verification may require hashing reads or post-copy verification.

14. Small-file transfer optimization — tiny-file transfer is dominated by metadata operations, syscalls, opens, and protocol round trips.
   - Implement indexed pack streams with path, metadata, length, hash, payload, segment ID, and checkpoints to get tar-like throughput while preserving per-file resume/verification.

## Candidate novel technique: adaptive Merkle-pack transfer

Classify files by size, path locality, destination basis availability, measured source/destination speed, hash throughput, and network conditions. Build a Merkle manifest whose leaves are either small-file records inside pack segments or chunks of large files. Transfer small files as indexed pack segments over persistent streams; transfer large files concurrently as range/chunk streams. Receiver acknowledges segment/chunk completion and reconstructs the tree atomically. Scheduler dynamically adjusts pack size, stream count, chunk size, IO depth, and hash thread count.
