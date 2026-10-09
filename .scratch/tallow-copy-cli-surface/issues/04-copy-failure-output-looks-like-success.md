Status: resolved

# `copy` onto an existing file path prints a DONE bar and "Copied: 0 files", then blames the parent

## Repro

```bash
touch /tmp/notadir                       # a FILE where a tree is expected
tallow copy <some-tree> /tmp/notadir     # destination path is an existing file
```

## Observed

A full progress bar runs to 100%, then:

```
  [##############################] 100% | DONE
  Copied: 0 files (0.0 MB) | Skipped: 0 | Time: 0.0s
  phases: plan 0ms | copy 0ms (verify 0ms inside) | workers 0
  ERROR: /tmp/notadir: cannot create parent directory: File exists (os error 17)
```

The exit code is nonzero, so scripts catch it. A human reading the output sees `DONE` and a success
shape. The message also blames the parent directory, which exists and is not the problem - the
destination path is a file.

## Expected

Fail before drawing a progress bar; name the real cause (destination exists and is not a
directory); never print `DONE` on a run that copied nothing.

## Note

Found when a previous aborted benchmark left a 1 GiB file at a path a later run needed as a
directory. The tool was right to refuse; the reporting is what misleads.

## Comments

**Fixed 2026-10-09** (workspace 774300f; the engine half is published separately).

Re-run of the original repro - copying a tree onto a path that is an existing file:

- exit code 5 (nonzero), and no `DONE` bar
- the error reads `destination path exists and is not a directory: <path>`
- a `FAILED - N file(s) could not be copied` banner replaces the bar
- the summary line reports `Failed: N`

Regression check on the success path: a normal copy still prints `DONE` and `Failed: 0`.
