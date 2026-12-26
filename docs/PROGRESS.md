# Tallow-Copy progress

Reviewed 2026-12-26 · [Roadmap](ROADMAP.md) · [Issue register](ISSUE_REGISTER.md)

## Phases 00–03

- **00 · Baseline remains open.** Preserve the [original snapshot](phases/PHASE-00.md). The source pin supersedes the historical 1.7.3 reference. The historical comparison on disposable storage and throughput measurements remain unverified.
- **01 · Test runners.** [PR #5](https://github.com/aamirmanisa/Tallow-Copy/pull/5) made the native CI build mandatory. The [workflow](../.github/workflows/ci.yml) sets TALLOW_REQUIRE_NATIVE=1 so a refused build fails the job. This closes TX-04 for the required build.
- **02 · Repository synchronization complete for this revision.** [tallowsphere d00faf3](https://github.com/aamirmanisa/tallowsphere/commit/d00faf323f32616e7f6484cfe4a1d8b0aa22b8de), [Tallow-Language a8c23b0](https://github.com/aamirmanisa/Tallow-Language/commit/a8c23b012db4f83e33f6ad8fdee38b02ba144624), [Tallow-Copy 53750c4](https://github.com/aamirmanisa/Tallow-Copy/commit/53750c4ee8c91a2556f0fb3ea4addcec50b0c921). Both consumers pin engine source 1.8.0 at d00faf3.
- **03 · Specification.** [Language CI](https://github.com/aamirmanisa/Tallow-Language/actions/runs/51997224142) verified reproducible generation and agreement with engine main. This covers generated content. Manual specification review remains open.

## Verification

[PR #7](https://github.com/aamirmanisa/Tallow-Copy/pull/7) passed at [2a7acef](https://github.com/aamirmanisa/Tallow-Copy/commit/2a7acef5131bef950221ac4db327cf3b098fe299) and merged as [53750c4](https://github.com/aamirmanisa/Tallow-Copy/commit/53750c4ee8c91a2556f0fb3ea4addcec50b0c921).

- [ci](https://github.com/aamirmanisa/Tallow-Copy/actions/runs/51997197676) — 7 passed, zero skipped jobs

All seven jobs passed. The source build fed the native and interpreter tests. Windows, macOS and Linux smoke jobs exercised published 1.8.0 binaries separately. The Arch recipe passed. [TCP streaming tests](https://github.com/aamirmanisa/Tallow-Copy/actions/runs/51970578922) cover interrupted pack reception. They do not establish safe unpacking, safe move deletion or two-device QUIC behavior.

## Next verification

Verify destination contents before replacement and source deletion. Require explicit plaintext consent and test QUIC on two devices.
