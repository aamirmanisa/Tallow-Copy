# Tallow Interpreter Stack-Overflow Fix — Concrete Implementation Plan

> **Status:** NOT implemented inline (correctly deferred). This is the concrete, ready-to-execute
> plan for the **explicit-stack trampoline** that fixes the recursive-interpreter stack overflow
> (`recursive_test.tl` → `thread has overflowed its stack`; each Tallow frame ≈300KB Rust stack).
>
> **Why deferred:** `src/interp.rs::eval_expr` (line ~1572) is a single **~13,700-line recursive
> function** — the entire interpreter. A trampoline conversion is a large, high-risk refactor that
> must be done as an isolated task with the full interpreter test suite as the gate, not inline
> while building other work. Executing it half-way would corrupt a working 2MB interpreter.

---

## 1. Root cause

`eval_expr(&mut self, expr, env) -> Result<Value, RuntimeError>` is recursively self-referential:
every nested expression (binary operands, call arguments, if/loop bodies, match arms, method
receivers, indexing) recurses into `eval_expr`. Each Rust stack frame is ~300KB (the `Interpreter`
holds large `Rc<RefCell<...>>` state captured in the call stack). Deeply nested Tallow code
(recursive functions, deeply nested expressions) exhausts the Rust thread stack → ICE/overflow.

The existing 128MB thread stack in `main.rs` is a mitigation, not a fix.

## 2. Fix design — explicit-stack (trampoline / event-loop) evaluation

Convert the recursion into an explicit heap-allocated work stack:

### 2.1 The work-stack machine
```rust
// A pending evaluation unit.
enum EvalWork<'a> {
    EvalExpr(&'a Expr),                       // evaluate an expression
    ComputeBinop { op: BinOp, left: Value, right: Value },  // combine when both sides ready
    ApplyCall { callee: Value, args: Vec<Value> },
    BindLet { name: &'a str, value: Value, body: &'a Expr },
    // ... one variant per recursive construct in eval_expr
}
```
- `eval_expr` becomes a **loop**: push the initial `EvalWork::EvalExpr(root)`, then pop/push until
  the stack is empty, returning the final `Value`.
- When a construct needs a sub-expression's value, push a continuation work item (e.g.
  `ComputeBinop` records the op + already-computed left, and the child evaluation pushes its
  result back). This is the classic **continuation-passing trampoline**.

### 2.2 The hard part: `self` borrow + environment mutation
- `eval_expr(&mut self, env: &mut Env)` both mutates the interpreter (variables, call frames) and
  reads the AST. The trampoline must hold `&mut self` across the loop — fine in a single function,
  but every `EvalWork` borrowed from the AST must not outlive the loop iteration that needs it.
  **Borrow the `Expr` nodes as `&'a` from the top-level `&Program`** and store only `&'a Expr`
  in work items; store computed `Value`s by ownership (Value is not borrowed from self).
- The `Env` (variable scope) is passed through as `&mut Env` — the loop owns it and threads it
  through each work step. Call frames push/pop a scope stack, same as today.

### 2.3 Incremental conversion strategy (de-risk)
Do NOT rewrite all 13,700 lines at once. **Convert in slices, keeping the recursive form for
unconverted constructs:**
1. **Phase A — extract the hot recursion points** into work items first: binary ops, call args,
   if/else, block/`let`, loop bodies. These are where deep nesting actually overflows.
2. **Phase B — keep `eval_expr` as a thin dispatcher** that handles leaf/trivial exprs
   (literals, idents, field access) by returning immediately, and **defers only the recursive
   constructs** to the trampoline loop.
3. **Phase C — parity harness:** the existing `tests/interp_codegen_parity.rs` and the recursive
   tests (`recursive_factorial`, `e2e_recursive_tree_depth`, `fibonacci_recursive`, etc.) are the
   gate. Every slice must keep all existing tests green **before** the next slice.

### 2.4 Alternative if the trampoline is too invasive
- **Spawn recursive evaluation on a dedicated thread with a large stack** (`std::thread::Builder::stack_size(...)`) for the interpreter run, and `join()`. This is a **small, safe, effective fix**:
  instead of relying on `main.rs`'s 128MB stack, give the interpreter its own thread with a
  configurable (e.g. 512MB–1GB) stack. It does NOT fix the algorithmic recursion depth, but it
  removes the crash for realistic Tallow programs.
- **Recommendation:** ship the thread-stack fix first (low risk, unblocks deep recursion today),
  then pursue the trampoline as a separate performance/correctness upgrade.

## 3. Files to touch
- `src/interp.rs` — the trampoline loop + `EvalWork` enum; refactor `eval_expr` (line ~1572).
- `src/main.rs` — already has a large thread stack; verify/adjust if the thread-stack route is taken.
- `tests/interp_codegen_parity.rs` — keep as the parity gate.

## 4. Verification
1. `cargo check --lib` — no new errors (baseline established first per tallow-codebase skill).
2. Run the recursive test battery: `cargo test --lib -- recursive` and the e2e recursive tree/fib/fact tests.
3. `recursive_test.tl` no longer crashes (the original repro).
4. `tests/interp_codegen_parity.rs` stays green (interpreter and codegen agree).
5. Full `cargo test --lib` before/after to confirm no regression from the slice-based refactor.

## 5. Effort / risk
- **Thread-stack route:** small (~30 min), low risk, unblocks today.
- **Full trampoline:** large (1–3 focused sessions), high risk, must be slice-by-slice with the
  parity harness gating each slice. Schedule as its own isolated task.

---

*Authoritative current state: `docs/mega/tallow-p0-audit-actual-state-2026-08-18.md`.*
