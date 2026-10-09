Status: wontfix

# `verify-transfer` exits 0 while reporting a real difference

## Repro

```bash
tallow copy src dst              # make an identical copy
printf 'tamper' >> dst/f1.bin    # now deliberately wrong
tallow verify-transfer --source src --target dst --verify hash; echo "rc=$?"
```

## Observed

```
result: 1 difference(s) (nothing was written)
rc=0
```

A one-byte-class mismatch is reported and **still exits 0**. In a separate run, a destination that
was 400 files out of date exited **9**. `--help` documents neither case; the exit-code rule could
not be pinned from the outside.

## Expected

A verification command that cannot fail a script is not a gate. Exit nonzero on any difference
(or provide a documented `--fail-on-diff`), and document what each code means.

## Impact

Verification is the reason to use this tool. As it stands, `tallow verify-transfer ... && proceed`
proceeds on a mismatched tree, and a CI step would go green.

## Comments

**Retracted 2026-10-09 - not a defect.** The exit code was already correct. Measured with the
value read directly (no pipe): identical trees -> 0, one differing file -> 9
(`VERIFY_MISMATCH`), one missing file -> 9. The original report read `$?` after piping the
command into `tail`, so it captured the pipe's last command rather than the tool's own code.
The only real gap is documentation: `--help` does not say that 9 means "differences found".
