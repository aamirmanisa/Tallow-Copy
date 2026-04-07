# HackTheCart Web

Astro 5 + Svelte 5 frontend for HackTheCart — real grocery prices, no paid placements.

## Stack

- **Astro 5** — static + SSR hybrid, deployed to Cloudflare
- **Svelte 5** — interactive islands (search, charts)
- **Tailwind v4** — design tokens via `@theme`
- **Cloudflare Pages** — edge runtime via `@astrojs/cloudflare`

## Run

```bash
cd hackthecart/web
npm install
npm run dev          # http://localhost:4321
npm run build        # build to ./dist
npm run preview
```

## Structure

```
src/
  layouts/Layout.astro       # base HTML, meta, fonts, nav, footer
  pages/
    index.astro              # homepage
    search.astro             # SSR search
    product/[slug].astro     # static product pages
    price/[product]/[zip].astro  # programmatic SEO
    city/[zip].astro         # city rankings
  components/
    SearchBox.svelte         # autocomplete island
    PriceChart.svelte        # chart island (uPlot stub)
    PriceCard.astro          # static card
    Nav.astro / Footer.astro
  styles/global.css          # Tailwind v4 + design tokens
public/robots.txt
```

## Design tokens

| Token       | Value     |
|-------------|-----------|
| `--bg`      | `#0a0a0b` |
| `--surface` | `#131316` |
| `--surface-2` | `#1a1a1f` |
| `--border`  | `#26262d` |
| `--text`    | `#e8e8ec` |
| `--text-dim`| `#8b8b95` |
| `--accent`  | `#38bdf8` |

Font: Inter with `cv11`, `ss01`, `ss03` features enabled.
