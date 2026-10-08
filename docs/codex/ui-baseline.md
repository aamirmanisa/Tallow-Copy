# UI Baseline

- Preserve the existing design system and component primitives when they exist.
- Use accessible primitives for keyboard/focus-heavy UI instead of hand-rolled behavior.
- Use `h-dvh` instead of `h-screen`.
- Add `aria-label` to icon-only buttons.
- Prefer one accent color per view; avoid gradients and glow-heavy affordances unless explicitly requested.
- Animate only `transform` and `opacity` unless there is a clear reason not to.
- Keep loading states structural and obvious.
- Keep empty states actionable.
