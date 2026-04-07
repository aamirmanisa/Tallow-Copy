// Programmatic SEO page generator for HackTheCart.
//
// Each generator returns a `SeoPage` with unique long-form content, schema.org
// structured data, and metadata. Pages with too few data points are flagged
// noindex to avoid Google's thin-content penalty.

export interface SeoPage {
  slug: string;
  title: string;
  description: string;
  h1: string;
  body: string;
  schemaOrgJson: object;
  lastModified: string;
  canonical: string;
  noindex: boolean;
}

const SITE = "https://hackthecart.deals";
const TODAY = () => new Date().toISOString().slice(0, 10);

function fmtUsd(cents: number): string {
  return `$${(cents / 100).toFixed(2)}`;
}

function median(nums: number[]): number {
  if (nums.length === 0) return 0;
  const s = [...nums].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 ? s[m] : Math.round((s[m - 1] + s[m]) / 2);
}

function pctChange(from: number, to: number): number {
  if (from === 0) return 0;
  return Math.round(((to - from) / from) * 1000) / 10;
}

// ---------- Product x City ----------

export function generateProductCityPage(
  product: { name: string; brand: string; image: string },
  city: { name: string; zip: string; state: string },
  prices: { store: string; price_cents: number; distance_mi: number }[]
): SeoPage {
  const sorted = [...prices].sort((a, b) => a.price_cents - b.price_cents);
  const cheapest = sorted[0];
  const dearest = sorted[sorted.length - 1];
  const med = median(sorted.map((p) => p.price_cents));
  const slug = `/price/${slugify(product.name)}/${city.zip}`;
  const noindex = sorted.length < 3;

  const comparisons = sorted
    .slice(1, 4)
    .map(
      (p) =>
        `${p.store} sells it for ${fmtUsd(p.price_cents)} (${p.distance_mi.toFixed(1)} mi away)`
    )
    .join(", ");

  const savings = dearest && cheapest
    ? Math.round(((dearest.price_cents - cheapest.price_cents) / dearest.price_cents) * 100)
    : 0;

  const body = `Looking for the cheapest ${product.name} in ${city.name}, ${city.state}? HackTheCart tracks ${sorted.length} stores within driving distance of ${city.zip} and updates prices daily.

The lowest current price for ${product.brand} ${product.name} in ${city.name} is ${fmtUsd(cheapest?.price_cents ?? 0)} at ${cheapest?.store ?? "—"}, just ${cheapest?.distance_mi.toFixed(1) ?? "?"} miles from the city center. The median price across all tracked stores is ${fmtUsd(med)}, and the highest is ${fmtUsd(dearest?.price_cents ?? 0)} at ${dearest?.store ?? "—"}. Shopping at the cheapest store instead of the most expensive saves you about ${savings}% on every purchase — money that adds up fast on staples you buy weekly.

For comparison, ${comparisons}. Prices in ${city.name} for ${product.name} have stayed broadly in line with the regional average for ${city.state}, though specific stores run promotions on different weeks. HackTheCart flags loyalty-program prices separately so you can see the real shelf cost, not the membership-only teaser.

We collect this data from public store pages, weekly ad circulars, and validated user receipts. Every price links to the store's own listing so you can verify it before driving over. If you want price-drop alerts for ${product.name} in ${city.zip}, subscribe (free) and we'll email you when any tracked store cuts the price by more than 5%.`;

  const schemaOrgJson = {
    "@context": "https://schema.org",
    "@type": "Product",
    name: `${product.brand} ${product.name}`,
    image: product.image,
    offers: {
      "@type": "AggregateOffer",
      priceCurrency: "USD",
      lowPrice: ((cheapest?.price_cents ?? 0) / 100).toFixed(2),
      highPrice: ((dearest?.price_cents ?? 0) / 100).toFixed(2),
      offerCount: sorted.length,
      offers: sorted.map((p) => ({
        "@type": "Offer",
        price: (p.price_cents / 100).toFixed(2),
        priceCurrency: "USD",
        seller: { "@type": "Organization", name: p.store },
        areaServed: { "@type": "City", name: city.name },
      })),
    },
  };

  return {
    slug,
    title: `${product.name} prices in ${city.name}, ${city.state} (${city.zip}) — HackTheCart`,
    description: `Compare ${product.name} prices at ${sorted.length} stores near ${city.zip}. Cheapest: ${fmtUsd(cheapest?.price_cents ?? 0)} at ${cheapest?.store ?? "—"}.`,
    h1: `${product.name} prices near ${city.name}, ${city.state}`,
    body,
    schemaOrgJson,
    lastModified: TODAY(),
    canonical: `${SITE}${slug}`,
    noindex,
  };
}

// ---------- Price History ----------

export function generatePriceHistoryPage(
  product: { name: string; brand: string },
  history: { date: string; price_cents: number }[]
): SeoPage {
  const sorted = [...history].sort((a, b) => a.date.localeCompare(b.date));
  const prices = sorted.map((h) => h.price_cents);
  const min = Math.min(...prices);
  const max = Math.max(...prices);
  const med = median(prices);
  const first = sorted[0]?.price_cents ?? 0;
  const last = sorted[sorted.length - 1]?.price_cents ?? 0;
  const trend = pctChange(first, last);
  const direction = trend > 0 ? "up" : trend < 0 ? "down" : "flat";
  const slug = `/history/${slugify(product.name)}`;
  const noindex = sorted.length < 3;

  const minDate = sorted.find((h) => h.price_cents === min)?.date ?? "";
  const maxDate = sorted.find((h) => h.price_cents === max)?.date ?? "";

  const body = `HackTheCart has tracked ${sorted.length} price observations for ${product.brand} ${product.name} since ${sorted[0]?.date ?? "—"}. Over that window the price has moved ${direction} by ${Math.abs(trend)}%, ending at ${fmtUsd(last)} as of ${sorted[sorted.length - 1]?.date ?? "—"}.

The all-time low we've recorded is ${fmtUsd(min)} on ${minDate}, and the all-time high is ${fmtUsd(max)} on ${maxDate}. The median price across the full history is ${fmtUsd(med)}, which is the number to beat if you want to know whether today's deal is actually a deal. A simple rule of thumb: if the current price is below the median, it's a buy; if it's above, wait a week and check again — most grocery and household items cycle on a 7–14 day promotional rhythm.

The biggest price swing in the dataset happened between ${minDate} and ${maxDate}, a gap of ${fmtUsd(max - min)} per unit. Movements that large usually correspond to a vendor switch, a promo cycle ending, or an inflation pass-through from the manufacturer.

This page updates daily as new prices land. The chart above is generated from the same dataset we use for alerts, so what you see is what we'll trigger on. Want a notification the next time ${product.name} drops below ${fmtUsd(med)}? Sign up — it's free and we don't email you anything else.`;

  const schemaOrgJson = {
    "@context": "https://schema.org",
    "@type": "Dataset",
    name: `${product.brand} ${product.name} price history`,
    description: `Daily price observations for ${product.name}.`,
    creator: { "@type": "Organization", name: "HackTheCart" },
    distribution: {
      "@type": "DataDownload",
      encodingFormat: "application/json",
      contentUrl: `${SITE}/api/v1/products/${slugify(product.name)}/history`,
    },
    variableMeasured: "price_cents",
    temporalCoverage: `${sorted[0]?.date}/${sorted[sorted.length - 1]?.date}`,
  };

  return {
    slug,
    title: `${product.name} price history ${new Date().getFullYear()} — HackTheCart`,
    description: `${sorted.length} price points for ${product.name}. Low ${fmtUsd(min)}, high ${fmtUsd(max)}, median ${fmtUsd(med)}.`,
    h1: `${product.name} price history`,
    body,
    schemaOrgJson,
    lastModified: TODAY(),
    canonical: `${SITE}${slug}`,
    noindex,
  };
}

// ---------- Store x City ----------

export function generateStoreCityPage(
  store: { name: string; chain: string },
  city: { name: string; zip: string }
): SeoPage {
  const slug = `/store/${slugify(store.chain)}/${city.zip}`;
  const body = `${store.name} is one of the most-shopped grocery destinations in ${city.name} (${city.zip}), and HackTheCart tracks its everyday and promotional pricing every single day. We monitor staples like milk, eggs, bread, chicken, and produce so you can compare ${store.name}'s shelf prices against neighboring competitors without driving across town.

Our coverage of ${store.name} in ${city.name} includes weekly ad rotations, loyalty-card prices, and confirmed receipts uploaded by shoppers. Receipt validation is important: scraped prices sometimes lag the in-store reality by 24–48 hours, and the only way to catch that drift is to cross-check against what real customers actually paid. When we detect a discrepancy, we mark the affected listing and re-fetch.

If you typically split your shopping between ${store.name} and another nearby store, our basket-comparison tool lets you build a list once and see exactly how much each store would charge for the same items today. The savings on a 30-item list usually run between $4 and $18 — small per trip, real money over a year.

Browse the full ${store.name} price list below, sorted by category, and click any item for its full price history at this location.`;

  const schemaOrgJson = {
    "@context": "https://schema.org",
    "@type": "GroceryStore",
    name: store.name,
    address: {
      "@type": "PostalAddress",
      addressLocality: city.name,
      postalCode: city.zip,
      addressCountry: "US",
    },
    parentOrganization: { "@type": "Organization", name: store.chain },
  };

  return {
    slug,
    title: `${store.name} prices in ${city.name} (${city.zip}) — HackTheCart`,
    description: `Daily-updated ${store.name} prices for ${city.name}. Compare against nearby stores.`,
    h1: `${store.name} prices in ${city.name}`,
    body,
    schemaOrgJson,
    lastModified: TODAY(),
    canonical: `${SITE}${slug}`,
    noindex: false,
  };
}

// ---------- Compare A vs B ----------

export function generateComparePage(
  productA: { name: string },
  productB: { name: string },
  prices: {
    a: { store: string; price_cents: number }[];
    b: { store: string; price_cents: number }[];
  }
): SeoPage {
  const aMed = median(prices.a.map((p) => p.price_cents));
  const bMed = median(prices.b.map((p) => p.price_cents));
  const cheaper = aMed < bMed ? productA.name : productB.name;
  const diff = Math.abs(aMed - bMed);
  const diffPct = aMed && bMed ? Math.round((diff / Math.max(aMed, bMed)) * 100) : 0;
  const slug = `/compare/${slugify(productA.name)}-vs-${slugify(productB.name)}`;
  const noindex = prices.a.length + prices.b.length < 6;

  const body = `Trying to decide between ${productA.name} and ${productB.name}? HackTheCart compares both products across ${prices.a.length + prices.b.length} stores so you can see which one actually saves you money this week.

The median price for ${productA.name} is currently ${fmtUsd(aMed)}, while ${productB.name} sits at ${fmtUsd(bMed)}. That makes ${cheaper} the cheaper pick by about ${fmtUsd(diff)} per unit, or roughly ${diffPct}% off the more expensive option. Over a year of weekly purchases, that's the difference between a small treat and a meaningful chunk of grocery budget.

Price isn't the only factor of course — pack size, ingredient quality, and store availability all matter. But when two products are close substitutes, the per-unit shelf price is usually the tiebreaker. We update this comparison daily, so the recommendation can flip when one brand runs a promo. Bookmark this page if you buy either of these regularly; we'll keep the numbers fresh.

Below you'll find the full store-by-store breakdown for both products, including which locations stock each one, current shelf price, and the date of our most recent confirmation.`;

  const schemaOrgJson = {
    "@context": "https://schema.org",
    "@type": "ItemList",
    name: `${productA.name} vs ${productB.name} price comparison`,
    itemListElement: [
      {
        "@type": "Product",
        name: productA.name,
        offers: { "@type": "AggregateOffer", priceCurrency: "USD", lowPrice: (aMed / 100).toFixed(2) },
      },
      {
        "@type": "Product",
        name: productB.name,
        offers: { "@type": "AggregateOffer", priceCurrency: "USD", lowPrice: (bMed / 100).toFixed(2) },
      },
    ],
  };

  return {
    slug,
    title: `${productA.name} vs ${productB.name} price comparison — HackTheCart`,
    description: `Compare ${productA.name} (${fmtUsd(aMed)}) and ${productB.name} (${fmtUsd(bMed)}) at ${prices.a.length + prices.b.length} stores.`,
    h1: `${productA.name} vs ${productB.name}`,
    body,
    schemaOrgJson,
    lastModified: TODAY(),
    canonical: `${SITE}${slug}`,
    noindex,
  };
}

// ---------- Sitemap ----------

export function generateSitemapIndex(pages: SeoPage[]): string {
  const indexed = pages.filter((p) => !p.noindex);
  const urls = indexed
    .map(
      (p) =>
        `  <url><loc>${SITE}${p.slug}</loc><lastmod>${p.lastModified}</lastmod><changefreq>daily</changefreq></url>`
    )
    .join("\n");
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls}\n</urlset>`;
}

export function splitIntoSitemaps(pages: SeoPage[], perFile: number): string[] {
  const indexed = pages.filter((p) => !p.noindex);
  const out: string[] = [];
  for (let i = 0; i < indexed.length; i += perFile) {
    out.push(generateSitemapIndex(indexed.slice(i, i + perFile)));
  }
  return out;
}

function slugify(s: string): string {
  return s
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}

// ---------- Sample data (verifies the module compiles end-to-end) ----------

export const SAMPLE_PAGE: SeoPage = generateProductCityPage(
  { name: "Eggs (Dozen, Large)", brand: "Vital Farms", image: "/img/eggs.jpg" },
  { name: "Houston", zip: "77002", state: "TX" },
  [
    { store: "H-E-B", price_cents: 341, distance_mi: 1.2 },
    { store: "Kroger", price_cents: 389, distance_mi: 2.1 },
    { store: "Walmart", price_cents: 355, distance_mi: 3.4 },
    { store: "Target", price_cents: 399, distance_mi: 4.0 },
  ]
);
