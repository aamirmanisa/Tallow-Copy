# Map Attribution Coverage Checklist (Web)

Last updated: 2026-04-28

## Scope

- Directory: `hackthecart/web`
- Goal: ensure OpenStreetMap attribution exists where map UI renders.

## Coverage Results

- [x] Audited user-facing pages and components for rendered map UI.
- [x] Verified no interactive map widgets are currently rendered in web UI.
- [x] Added a user-visible fallback note for location-centric pages where users may expect a map.
- [x] Kept legal/billing/security checklist files unchanged.

## No-Map Fallback Notes Added

- [x] `/search`
- [x] `/city/[zip]`
- [x] `/stores`
- [x] `/store/[chain]`

All notes are rendered via `NoMapFallbackNote.astro` and marked with `data-testid="no-map-fallback-note"` for verification.

## Rationale

No page in `hackthecart/web` currently renders an embedded map (Leaflet/Mapbox/MapLibre/Google Maps iframe).
Because there is no live map canvas, OpenStreetMap attribution is not tied to an active map widget yet.
The fallback notes make current behavior explicit and specify that OpenStreetMap attribution to OpenStreetMap contributors is required when a map view is introduced.

## Verification Commands

```bash
rg -n "leaflet|mapbox|maplibre|google\\.com/maps|maps\\.google|<iframe" hackthecart/web/src
rg -n "NoMapFallbackNote|no-map-fallback-note" hackthecart/web/src/pages hackthecart/web/src/components
```
