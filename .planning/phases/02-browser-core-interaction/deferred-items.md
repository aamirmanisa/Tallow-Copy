# Deferred Items - Phase 02

## Pre-existing Issues (Not caused by Phase 02 changes)

1. **interp::tests::power_function stack overflow** - The `power_function` test in src/interp.rs causes a stack overflow (STATUS_STACK_OVERFLOW) which crashes the entire test runner. This appears to be a pre-existing recursion depth issue in the interpreter. Not related to any browser module changes.
