# AGENTS.override.md

## Scope

Use this directory for HackTheCart web UI work only: Astro routes, shared layout/shell code, Svelte islands, client-side state, and static assets. Keep changes inside `hackthecart/web/` whenever possible. If the task needs API, schema, or pipeline edits, stop at the frontend boundary instead of reaching into other projects.

## Key Files And Directories

- `package.json`: actual frontend scripts; use these commands instead of inventing alternates.
- `astro.config.mjs`: Astro config, Svelte integration, sitemap, static output, `/api` dev proxy to `http://localhost:8080`, and prefetch defaults.
- `src/layouts/Layout.astro`: global document shell, shared nav/footer, inline global styling, locale toggles, cookie banner, and cross-page client scripts.
- `src/pages/`: route entrypoints. Core user flows live in `index.astro`, `search.astro`, `browse.astro`, `stores.astro`, `store/[chain].astro`, `product/[slug].astro`, `price/[product]/[zip]/index.astro`, and `city/[zip].astro`.
- `src/components/`: shared UI pieces. Most interactive behavior is here, especially Svelte islands for search, filters, charts, scanner, mobile sheets, and product detail flows.
- `src/components/filters/`: filter controls used across search/browse surfaces; keep desktop/mobile behavior aligned.
- `src/lib/`: shared frontend helpers and state such as `api-client.ts`, generated `api-types.ts`, `filterState.ts`, `i18n.ts`, `sse.ts`, `sw-register.ts`, and `store-logos.ts`.
- `src/styles/`: shared stylesheet entrypoints; check here before adding more global CSS elsewhere.
- `public/`: manifest, service worker, translations, audit JSON, dump metadata, and image assets shipped directly by Astro.
- `scripts/gen-client.sh`: regenerates `src/lib/api-types.ts` from the API OpenAPI document.
- `scripts/fetch-logos.mjs`: fetches and caches store logos into `public/img/store-logos/` for build-time use.
- `MAP_ATTRIBUTION_CHECKLIST.md`: consult this before adding map UI or other location surfaces that would need user-visible attribution.

## Preferred Commands

Run from `e:\Nixe\hackthecart\web`:

- `npm run dev`
- `npm run build`
- `npm run check`
- `npm run lint`
- `npm run preview`
- `npm test`
- `npm run ci`

Current script behavior:

- `npm run check` and `npm run lint` both run `astro sync`.
- `npm test` is an alias for `npm run build`.
- `npm run ci` is an alias for `npm run lint`.

If the API contract changed upstream and this directory needs new types, run `bash scripts/gen-client.sh` with the API available at `http://localhost:8080` unless `API_URL` is overridden.

## UI And Accessibility Expectations

- Follow `e:\Nixe\docs\codex\ui-baseline.md`, `e:\Nixe\docs\codex\accessibility.md`, and `e:\Nixe\docs\codex\motion-performance.md` for any UI work.
- Preserve the established HackTheCart visual language in `Layout.astro`: editorial/broadsheet presentation, warm palette, DM Serif Display + Outfit + JetBrains Mono, and intentional asymmetry. Do not flatten it into generic dashboard styling.
- Prefer Astro for route/layout composition and Svelte only where interactivity or local state is needed.
- Every interactive control needs an accessible name, keyboard reachability, and visible focus. Prefer native HTML before adding ARIA.
- Keep loading and empty states obvious. Do not rely on hover-only or color-only communication.
- Restrict motion to `transform` and `opacity` unless there is a clear reason otherwise, respect `prefers-reduced-motion`, and avoid paint-heavy blur/filter animation on large surfaces.
- If map UI is introduced, render visible OpenStreetMap attribution and keep `MAP_ATTRIBUTION_CHECKLIST.md` aligned with the new behavior.

## Done Means

- Relevant frontend verification was run, usually `npm run build` for route/layout/component changes or `npm run check` for lighter wiring/content work, or the reason it was not run is stated explicitly.
- Desktop and mobile variants stay aligned when touching shared search/filter/navigation behavior.
- New or changed interactive UI was checked against keyboard/focus/accessibility expectations.
- Workflow or frontend contract changes update nearby docs or support files when needed, including `MAP_ATTRIBUTION_CHECKLIST.md` or generated API type notes.
- No files outside `hackthecart/web/` were edited for this frontend-only task.
