# Atlas — four surfaces redesigned · login · register · admin · security

**Date:** 2026-11-01 · **Status:** mockup for approval — production untouched
**Files:** `pages/{login,register,admin,profile}.html` · `assets/atlas-auth.css` · `assets/atlas-admin-preview.js`
**Reference:** the live surface itself, screenshotted through the QA cookie before anything was drawn.

## What was actually wrong (observed, not assumed)

Screenshots of the live pages at 1440 and 390, plus computed-style reads:

| Surface | Observed defect |
|---|---|
| `/login`, `/register` | 400 px card floating in a full field of empty paper; a stranded `ATLAS / HQ` chip pinned at the bottom of the viewport with no relationship to anything; no labels, only placeholders; 2FA and recovery fields hidden with no visual affordance that they exist. |
| `/admin` | Two-thirds of the viewport empty; KPI numbers set in body type; create-user form was an unstyled vertical stack; tables had no numeric alignment; status colours were olive-on-black at roughly 3:1. |
| `/account` (Security) | One card: a TOTP blurb and a button. The 2FA secret and recovery codes were emitted as unboxed body text. No sign-in history, no session list, no layout beyond a single column. |
| All four | Forms inherited the shell's controls and fought each other; nothing shared the locked design's editorial voice. |

## The departure

The lock said *wiring only, behind the design*. You lifted it for these four surfaces. The departure is
**composition**, not palette:

- Palette, type family, radii and spacing steps are the locked tokens, unchanged — `--muted #6E6151`
  and `--clay #AC4126` are the AA values shipped sitewide on 2026-11-01.
- Login and Register become **editorial splits**: a night panel carries identity and provenance
  (the watermark, the proof line), the paper side carries the single task.
- Admin becomes a **work surface**: 238 px night rail (the locked nav grammar), an operations header
  with live counts, KPI tiles in display type, tables with right-aligned numerics and share bars.
- Security becomes a **two-column account page**: facts strip, 2FA block with the secret and recovery
  codes in a night well, sign-in log, and quiet right-hand cards for password and sessions.

Lime appears only on night surfaces (14.99:1 on `--night`; 1.15:1 on card — never used as text on paper).

## Verification (measured, not eyeballed)

- **Contrast:** 0 AA failures across all four pages and every admin tab, at 1440 **and** 390. Negative
  control run: injecting the pre-fix paper-on-paper button makes the sweep report `Sign in 1.06` — the
  sweep can fail, so the zero is real.
- **Overflow:** 0 document overflow on every page/tab at both widths. The accounts table carries three
  action buttons per row and overflows its own panel by 108 px at 390; the panel now scrolls internally
  instead of dragging the page sideways.
- **Touch targets:** 0 controls under 44 px, both widths.
- **Fonts:** self-hosted woff2 actually loading — proved by comparing rendered text width against the
  Georgia fallback (160.0 vs 148.3 px). `document.fonts.check()` returns true even when a font never loaded.
- **Data:** the admin mockup renders the production payloads read on 2026-11-01. Forms are inert and say
  so on submit rather than pretending.

## Defects the measuring caught that the screenshots did not

1. `.btn` collided with a shell class → the primary button rendered **paper-on-paper, invisible**. Only
   computed styles showed it; the screenshot read as "faint". Component renamed `.atlas-btn`.
2. `const DATA` in an inline `<script>` is script-scoped, so the renderer read `undefined` and the whole
   admin tab rendered as a loading skeleton — **while the contrast sweep still returned 0 fails**, because
   there was almost no text to test. Now `window.DATA`, and the sweep has a negative control.
3. `.panel` collided with the button modifier `.block` the same way the first collision happened. Renamed
   before it could bite.
4. The mobile rule hiding auth-panel bullets also hid the Security page's "what this account can reach"
   card (0×0). Scoped to `.auth-panel .auth-list`.
5. Sign-in log shredded its dates across three lines at 390 px. Rows now stack into label/value pairs.
6. Night panel ate the first phone screen on login (258 px). Bullets and proof line are desktop-only.

## Notable content decisions to sanity-check

- The login panel claims *"2,481 counters · 585 cities · read 31 October 2026"* — from the stored
  denominators. A dated anchor, not a live number.
- Admin create-user now offers Role up front (the live form sends `viewer` only).
- Admin nav is renamed Overview / Accounts / Invitations / Traffic / System health, and the page title is
  "Operations" rather than "Administration" — say the word if the old labels should stay.
- Security shows a 2FA **not enabled** state because that is the account's real state; it is worth
  turning on for the owner account regardless of this design.

## Not done

- Nothing in `/opt/atlas/` was modified. Deployment would mean porting this CSS and the four templates to
  the live app, where the auth pages are rendered server-side and `admin.js` owns the tab logic.
- The empty "Member since" fact is a data gap (the API does not expose it), not a design choice.
