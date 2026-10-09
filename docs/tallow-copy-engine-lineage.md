# Tallow Copy engine: the two lineages

There are **two copies of the `tallow-copy-engine` crate** in this repository, and knowing which is
which matters before changing either.

| | live tree | captured copy |
|---|---|---|
| path | `crates/tallow-copy-engine/` | `artifacts/tallow/website-deepdive-2026-09-19/mirror/language/crates/tallow-copy-engine/` |
| status | **canonical** - the crate the workspace builds | historical capture, reference only |
| tests | `app_smoke.rs`, `policy_behavior.rs` | `app_smoke.rs`, `policy_behavior.rs` |
| version | 0.1.0 | 0.1.0 |

The captured copy came out of a website deep-dive on 2026-09-19. It is *not* an older snapshot: it
carried policy implementations and a test suite the live tree had lost or never had, which is why it
was worth reconciling rather than deleting.

## What each side had that the other did not

**Only the captured copy had:** `VerifyPolicy::Size` / `SampledHash` actually implemented,
`LinkPolicy::Preserve` / `Follow` / `Skip` actually implemented (with a symlink loop guard),
`MetadataPolicy::Security` / `Owner` refused instead of ignored, `validate_policies` (so `plan()` and
`execute()` agree, and a hand-built `CopyPlan` cannot bypass a refused policy), `copy_reason`
(plans advertise the verification execution performs), `effective_verify_policy`
(`CopyMode::Verify` with `VerifyPolicy::None` verifies by full hash), and the 15-test
`tests/policy_behavior.rs`.

**Only the live tree had:** sparse-file handling (`SEEK_DATA`/`SEEK_HOLE`), fully working
`CopyMode::Resume` (deterministic partial sibling, tail-only transfer), atomic destination writes
(temp + rename with an RAII cleanup guard), per-file buffer sizing, streamed source hashing so
verification never re-reads the source, and the public `copy_file` helper.

## Reconciliation (2026-10-08)

Everything valuable in the captured copy was ported into the live tree, adapted where this tree had
moved on (the ported verification reuses the streamed hash; the ported symlink work sits alongside
resume and atomic writes):

- `b35a486` - real `VerifyPolicy::Size` / `SampledHash`, real `LinkPolicy::Preserve` / `Follow` / `Skip`,
  symlink loop guard, link-target verification.
- `2275051` - an unchanged destination plans a `Verify` (not a `Skip`) for every policy.
- `0fda74c` - the 15-test `policy_behavior.rs` ported (passing as it stood), `MetadataPolicy::Security` /
  `Owner` refused via `validate_policies` called from `plan()` and `execute()`.
- the `copy_reason` / `effective_verify_policy` port - plans advertise the verification that runs, and
  `CopyMode::Verify` with the default `None` policy verifies instead of silently doing nothing.

At that point the live tree is a strict superset of the captured one, and `policy_behavior.rs` passes
**unmodified** in the live tree - including the assertion that copy actions advertise their
verification.

## Decision

1. **`crates/tallow-copy-engine/` is canonical.** All feature work, fixes and tests land there.
2. **The captured copy is read-only reference.** Do not edit it, and do not treat it as a second
   source of truth; if a future divergence is suspected, diff the two and port in this direction.
3. **It is not deleted.** It is dated evidence of what the crate looked like outside this repo and of
   where the ported policies came from; removing it is a call for the repo owner, not a cleanup step.

If a third copy ever appears, add it to this table rather than editing the table's assumptions.
