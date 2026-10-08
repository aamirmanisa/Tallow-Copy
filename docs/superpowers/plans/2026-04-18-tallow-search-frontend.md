# Tallow Search Engine — Frontend Plan (Plan 2 of 3)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the Astro 5 + Svelte 5 frontend for the Tallow Search Engine with V1 Editorial luxury design, dark/light theme toggle, Meilisearch instant search, price history charts, real-time alerts, webhook integrations, and Cmd+K command palette.

**Architecture:** Astro 5 static site at `tallow-search/web/` with Svelte 5 interactive islands. Connects to the Axum API at `/api/v1/`. Meilisearch for instant search (same instance as HackTheCart, different index). lightweight-charts for price history. Web Push for alerts. SSE for real-time job progress. Theme-aware CSS with `prefers-color-scheme` + manual toggle.

**Tech Stack:** Astro 5.0, Svelte 5.0, Tailwind 4.0, lightweight-charts (TradingView), Meilisearch JS client, Web Push API.

**Design:** V1 Editorial — DM Serif Display (headlines), Outfit (body), JetBrains Mono (data). Light: warm cream #FEFDFB. Dark: #111113. Single accent per store (brand color dots). No shadows. Borders at rgba opacity. Frosted glass nav.

---

## File Structure

```
tallow-search/web/
├── package.json
├── astro.config.mjs
├── src/
│   ├── styles/
│   │   └── global.css              # Theme system (light/dark), typography, spacing
│   ├── lib/
│   │   ├── api.ts                  # API client (fetch wrapper, auth token)
│   │   ├── types.ts                # TypeScript interfaces matching API
│   │   ├── search.ts               # Meilisearch client wrapper
│   │   ├── theme.ts                # Dark/light toggle logic
│   │   └── push.ts                 # Web Push subscription
│   ├── layouts/
│   │   └── Layout.astro            # Root layout (nav, theme, fonts)
│   ├── pages/
│   │   ├── index.astro             # Landing (search box)
│   │   ├── search.astro            # Search results page
│   │   ├── analyze.astro           # URL analysis page
│   │   ├── jobs/
│   │   │   ├── index.astro         # Job list
│   │   │   └── [id].astro          # Job detail + live progress
│   │   ├── export.astro            # Export builder
│   │   ├── settings.astro          # Proxy, webhook, alerts config
│   │   └── auth.astro              # Login/register
│   └── components/
│       ├── SearchBox.svelte         # Main search input (Meilisearch instant)
│       ├── SearchResults.svelte     # Result list (editorial cards)
│       ├── SiteAnalysis.svelte      # URL analysis card (dark section)
│       ├── LevelSelector.svelte     # L1-L5 preset chooser
│       ├── PriceChart.svelte        # lightweight-charts price history
│       ├── JobProgress.svelte       # Progress bar + live log (SSE)
│       ├── JobCard.svelte           # Job summary card
│       ├── ExportPanel.svelte       # Format selector + download
│       ├── CommandPalette.svelte    # Cmd+K global command palette
│       ├── ThemeToggle.svelte       # Dark/light switch
│       ├── Toast.svelte             # Toast notification system
│       ├── WebhookConfig.svelte     # Webhook URL config
│       ├── AlertConfig.svelte       # Price alert setup
│       ├── ProxyManager.svelte      # BYOP proxy list
│       └── Nav.astro                # Frosted glass navigation bar
```

---

## Task 1: Project Scaffold + Design System

**Files:**
- Create: `tallow-search/web/package.json`
- Create: `tallow-search/web/astro.config.mjs`
- Create: `tallow-search/web/src/styles/global.css`
- Create: `tallow-search/web/src/lib/theme.ts`

- [ ] **Step 1: Create package.json**

```json
{
  "name": "tallow-search-web",
  "type": "module",
  "version": "0.1.0",
  "scripts": {
    "dev": "astro dev --port 4322",
    "build": "astro build",
    "preview": "astro preview"
  },
  "dependencies": {
    "@astrojs/svelte": "^7.0.0",
    "@tailwindcss/vite": "^4.0.0",
    "astro": "^5.0.0",
    "svelte": "^5.0.0",
    "tailwindcss": "^4.0.0",
    "lightweight-charts": "^4.0.0",
    "meilisearch": "^0.41.0"
  }
}
```

- [ ] **Step 2: Create astro.config.mjs**

```javascript
import { defineConfig } from 'astro/config';
import svelte from '@astrojs/svelte';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  integrations: [svelte()],
  vite: {
    plugins: [tailwindcss()],
    server: {
      proxy: { '/api': 'http://localhost:3001' }
    }
  },
});
```

- [ ] **Step 3: Create global.css (theme-aware design system)**

The full V1 Editorial design system with CSS custom properties for light/dark themes. Every color, font size, spacing value, and animation curve. Both themes defined in `:root` and `[data-theme="dark"]`.

Light theme: warm cream #FEFDFB, ink #1D1D1F, gray #86868B.
Dark theme: #111113, text rgba(255,255,255,0.88), surface #18181B.

Typography: DM Serif Display (headlines), Outfit (body 300-600), JetBrains Mono (data).
Spacing: 4px grid. Border-radius: 16px panels, 10px inputs, 4px tags.
Animations: cubic-bezier(0.25, 0.1, 0.25, 1.0), 0.5s+ for luxury feel.

- [ ] **Step 4: Create theme.ts**

```typescript
export function getTheme(): 'light' | 'dark' {
  if (typeof window === 'undefined') return 'light';
  return (localStorage.getItem('theme') as 'light' | 'dark') ||
    (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
}

export function setTheme(theme: 'light' | 'dark') {
  document.documentElement.setAttribute('data-theme', theme);
  localStorage.setItem('theme', theme);
}

export function toggleTheme() {
  const current = getTheme();
  setTheme(current === 'light' ? 'dark' : 'light');
}
```

- [ ] **Step 5: npm install + commit**

---

## Task 2: API Client + Types + Meilisearch

**Files:**
- Create: `tallow-search/web/src/lib/api.ts`
- Create: `tallow-search/web/src/lib/types.ts`
- Create: `tallow-search/web/src/lib/search.ts`

- [ ] **Step 1: Create types.ts** — TypeScript interfaces for Job, ScrapeResult, SiteAnalysis, JobProgress, Export, ProxyEntry, Preset, LevelConfig, WebhookConfig, AlertConfig.

- [ ] **Step 2: Create api.ts** — Fetch wrapper with auth token from localStorage. Methods: register, login, listJobs, createJob, getJob, deleteJob, startJob, stopJob, jobResults, analyze, exportJob, downloadExport, listProxies, addProxy, removeProxy, listPresets, getPreset, getLevels, progressStream (SSE).

- [ ] **Step 3: Create search.ts** — Meilisearch client wrapper.

```typescript
import { MeiliSearch } from 'meilisearch';

const client = new MeiliSearch({
  host: import.meta.env.PUBLIC_MEILI_URL || 'http://localhost:7700',
  apiKey: import.meta.env.PUBLIC_MEILI_KEY || '',
});

export async function instantSearch(query: string, options?: {
  limit?: number;
  offset?: number;
  filter?: string;
  sort?: string[];
}) {
  const index = client.index('scrape_results');
  return index.search(query, {
    limit: options?.limit || 20,
    offset: options?.offset || 0,
    filter: options?.filter,
    sort: options?.sort,
    attributesToHighlight: ['url', 'extracted'],
  });
}
```

- [ ] **Step 4: Commit**

---

## Task 3: Layout + Nav + Theme Toggle

**Files:**
- Create: `tallow-search/web/src/layouts/Layout.astro`
- Create: `tallow-search/web/src/components/Nav.astro`
- Create: `tallow-search/web/src/components/ThemeToggle.svelte`

- [ ] **Step 1: Create Layout.astro** — Root layout with Google Fonts (DM Serif Display, Outfit, JetBrains Mono), global.css import, theme initialization script, Nav component, slot for page content. Fully responsive viewport meta.

- [ ] **Step 2: Create Nav.astro** — Frosted glass navigation bar. Left: serif "Tallow" wordmark. Center: search input (compact, appears after leaving landing). Right: theme toggle + auth status. `backdrop-filter: saturate(180%) blur(20px)`. Sticky top.

- [ ] **Step 3: Create ThemeToggle.svelte** — Sun/moon icon toggle. Saves to localStorage. Applies `data-theme` attribute to `<html>`. Smooth transition between themes.

- [ ] **Step 4: Commit**

---

## Task 4: Landing Page + Search Box

**Files:**
- Create: `tallow-search/web/src/pages/index.astro`
- Create: `tallow-search/web/src/components/SearchBox.svelte`

- [ ] **Step 1: Create index.astro** — The landing page. Centered vertically. Serif "Tallow" wordmark with fade-in animation. SearchBox component. Hint text for keyboard shortcuts. Store suggestion pills. Footer with engine stats. V1 Editorial luxury aesthetic.

- [ ] **Step 2: Create SearchBox.svelte** — The main search input.

Behavior:
- Connects to Meilisearch for instant results (search-as-you-type, debounced 150ms)
- Detects URL input (starts with http:// or contains .com/.org/.net) → switches to analysis mode (amber border glow)
- Regular text → instant search results dropdown
- Press Enter → navigate to /search?q=... or /analyze?url=...
- Press `/` from anywhere to focus
- Keyboard navigation: arrow keys + Enter to select
- Shows recent searches from localStorage

Style: 54px height, 560px max-width, 16px border-radius, serif placeholder, frosted glass on dark theme.

- [ ] **Step 3: Commit**

---

## Task 5: Search Results Page

**Files:**
- Create: `tallow-search/web/src/pages/search.astro`
- Create: `tallow-search/web/src/components/SearchResults.svelte`

- [ ] **Step 1: Create search.astro** — Layout with compact nav (search bar in nav), SearchResults component with query from URL params.

- [ ] **Step 2: Create SearchResults.svelte** — V1 Editorial result list.

Each result:
- Store color dot (7px) + store name (11px uppercase)
- Serif product title (22px DM Serif Display)
- Sans description (14px Outfit 300, max 50ch)
- Price right-aligned (28px JetBrains Mono, tabular-nums)
- Tags: Best Price (green), SNAP (gray), vendor name (amber/blue)
- Lock icon + "5-layer" (encrypted badge)
- Border-bottom at rgba(0,0,0,0.04)

Features:
- Instant results from Meilisearch (no page reload)
- Filter pills: store, category, price range, SNAP, organic
- Sort: price asc/desc, relevance, freshness
- Pagination (load more on scroll)
- Results meta: "2,847 results · 8 stores · 38ms · encrypted"

Both light and dark theme versions.

- [ ] **Step 3: Commit**

---

## Task 6: URL Analysis Page + Level Selector

**Files:**
- Create: `tallow-search/web/src/pages/analyze.astro`
- Create: `tallow-search/web/src/components/SiteAnalysis.svelte`
- Create: `tallow-search/web/src/components/LevelSelector.svelte`

- [ ] **Step 1: Create analyze.astro** — Page that takes `?url=` param, calls API `/analyze`, shows SiteAnalysis + LevelSelector.

- [ ] **Step 2: Create SiteAnalysis.svelte** — Dark section (Apple.com style). Big serif domain name. Metric grid: vendor, difficulty dots, confidence, TLS profile, rate limit, cookie TTL. Crypto pipeline (5 colored dots). Recommendation text + "Start" button.

- [ ] **Step 3: Create LevelSelector.svelte** — Apple product configurator style. Horizontal 5-dot rail (L1-L5). Selected level shows data fields checklist. Fields included = black with checkmark. Higher-level fields = grayed. Estimated items + time.

- [ ] **Step 4: Commit**

---

## Task 7: Price History Charts

**Files:**
- Create: `tallow-search/web/src/components/PriceChart.svelte`

- [ ] **Step 1: Create PriceChart.svelte**

Uses `lightweight-charts` (TradingView's MIT library):
- Line chart showing price over time
- Multiple series (one per store, each with store brand color)
- Tooltip with date + price + store
- Responsive (fills container width)
- Theme-aware (light/dark chart backgrounds)
- Time range selector: 7d, 30d, 90d, 1y
- Shows price delta ("+$0.50 vs 30d ago" in red/green)

Props: `productId: string`, fetches history from API.

```svelte
<script>
  import { createChart, LineSeries } from 'lightweight-charts';
  import { onMount } from 'svelte';
  import { api } from '../lib/api';

  let { productId } = $props();
  let chartEl;

  onMount(async () => {
    const history = await api.priceHistory(productId);
    const chart = createChart(chartEl, {
      width: chartEl.clientWidth,
      height: 200,
      layout: { background: { type: 'solid', color: 'transparent' } },
      grid: { vertLines: { visible: false }, horzLines: { color: 'rgba(0,0,0,0.04)' } },
      timeScale: { borderVisible: false },
      rightPriceScale: { borderVisible: false },
    });
    // Add series per store...
  });
</script>

<div bind:this={chartEl}></div>
```

- [ ] **Step 2: Commit**

---

## Task 8: Job Pages (List + Detail + Live Progress)

**Files:**
- Create: `tallow-search/web/src/pages/jobs/index.astro`
- Create: `tallow-search/web/src/pages/jobs/[id].astro`
- Create: `tallow-search/web/src/components/JobCard.svelte`
- Create: `tallow-search/web/src/components/JobProgress.svelte`

- [ ] **Step 1: Create jobs/index.astro + JobCard.svelte** — List of user's jobs. Each card: name, status pill (running/completed/failed with colored dot), progress percentage, store dots, duration, result count. Create/delete actions.

- [ ] **Step 2: Create jobs/[id].astro + JobProgress.svelte** — Job detail page.

JobProgress features:
- Progress bar (thin, accent colored, animated width)
- Percentage + ETA
- Expandable live log (monospace, auto-scroll, color-coded: green=200, amber=429, red=403/500)
- SSE connection to `/sse/jobs/:id`
- Vendor detection badges as they're discovered
- Stop button

Below progress: paginated results table from `/jobs/:id/results`.
Export buttons row.

- [ ] **Step 3: Commit**

---

## Task 9: Export + Settings Pages

**Files:**
- Create: `tallow-search/web/src/pages/export.astro`
- Create: `tallow-search/web/src/components/ExportPanel.svelte`
- Create: `tallow-search/web/src/pages/settings.astro`
- Create: `tallow-search/web/src/components/ProxyManager.svelte`
- Create: `tallow-search/web/src/components/WebhookConfig.svelte`
- Create: `tallow-search/web/src/components/AlertConfig.svelte`

- [ ] **Step 1: Create ExportPanel.svelte** — Select job, choose format (CSV/XLSX/PDF/DOCX/PPTX/JSON as buttons), optional title, click Export. Shows download link when ready. Schedule toggle → cron expression input.

- [ ] **Step 2: Create ProxyManager.svelte** — List of user's proxies with add/remove. Shows default proxy (Tor). URL input with auto-type detection. Active/inactive toggle.

- [ ] **Step 3: Create WebhookConfig.svelte** — URL input for webhook endpoint. Test button (sends sample payload). Event selection: on_job_complete, on_price_change, on_export_ready. Shows recent delivery status.

- [ ] **Step 4: Create AlertConfig.svelte** — Set price alerts: product search + target price + direction (below/above) + notification method (web push / webhook). List of active alerts with delete.

- [ ] **Step 5: Commit**

---

## Task 10: Command Palette + Toast + Auth

**Files:**
- Create: `tallow-search/web/src/components/CommandPalette.svelte`
- Create: `tallow-search/web/src/components/Toast.svelte`
- Create: `tallow-search/web/src/pages/auth.astro`

- [ ] **Step 1: Create CommandPalette.svelte** — Cmd+K (Mac) / Ctrl+K (Windows) opens centered modal.

Features:
- Search input at top (auto-focused)
- Sections: Actions (New Search, New Scrape, Export, Analyze URL), Navigate (Jobs, Settings, Export), Recent (last 5 searches)
- Keyboard navigation: arrow keys, Enter to select, Esc to close
- Fuzzy matching on command names
- Single-key shortcuts shown (S, C, E, A)
- Frosted glass background on dark theme

Style: 520px wide, theme-aware, serif section headers, mono shortcut keys.

- [ ] **Step 2: Create Toast.svelte** — Toast notification system. Appears bottom-right. Auto-dismiss after 5s. Types: success (green), error (red), info (blue), warning (amber). Stack up to 3. Slide-in animation.

- [ ] **Step 3: Create auth.astro** — Simple login/register page. Username input + "Get Started" button. Stores token in localStorage. Redirects to home.

- [ ] **Step 4: Commit**

---

## Task 11: Responsive + Final Polish

- [ ] **Step 1: Test all pages at 375px, 768px, 1024px, 1440px widths**
- [ ] **Step 2: Ensure dark/light themes work on ALL components**
- [ ] **Step 3: Add page transitions (View Transitions API)**
- [ ] **Step 4: Test Cmd+K from every page**
- [ ] **Step 5: Verify SSE works for job progress**
- [ ] **Step 6: Final commit**

---

## Summary

| Task | Pages/Components | What It Builds |
|------|-----------------|----------------|
| 1 | Design system | Theme-aware CSS, fonts, spacing |
| 2 | API client | TypeScript API wrapper + Meilisearch |
| 3 | Layout + Nav | Frosted glass nav, theme toggle |
| 4 | Landing | Search box with URL detection |
| 5 | Results | Editorial result list with filters |
| 6 | Analysis | Dark section + level selector |
| 7 | Charts | Price history (lightweight-charts) |
| 8 | Jobs | Job list + detail + live SSE progress |
| 9 | Export + Settings | Export panel + proxy + webhook + alerts |
| 10 | Command palette | Cmd+K + toast + auth |
| 11 | Polish | Responsive + themes + transitions |

**Total: 11 tasks, ~25 files, full V1 Editorial design with Meilisearch, price charts, alerts, webhooks.**
