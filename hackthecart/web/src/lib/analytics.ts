// Privacy-respecting analytics. Plausible is the source of truth (self-hosted,
// GDPR-friendly, no cookies). PostHog is opt-in for product analytics on
// authenticated routes only.

import Plausible from "plausible-tracker";
import posthog from "posthog-js";

const plausible = Plausible({
  domain: "hackthecart.app",
  apiHost: "https://plausible.hackthecart.app",
  trackLocalhost: false,
});

let posthogReady = false;

export function initPostHog(apiKey: string, host = "https://posthog.hackthecart.app"): void {
  if (typeof window === "undefined" || posthogReady) return;
  posthog.init(apiKey, {
    api_host: host,
    capture_pageview: false,
    persistence: "localStorage",
    autocapture: false,
  });
  posthogReady = true;
}

export function trackPageview(path?: string): void {
  if (typeof window === "undefined") return;
  plausible.trackPageview(
    path ? { url: `https://hackthecart.app${path}` } : undefined,
  );
  if (posthogReady) posthog.capture("$pageview", { path });
}

export function trackEvent(
  name: string,
  props?: Record<string, unknown>,
): void {
  if (typeof window === "undefined") return;
  plausible.trackEvent(name, { props: props as Record<string, string | number | boolean> });
  if (posthogReady) posthog.capture(name, props);
}

// Identify only users who have explicitly signed up.
export function identify(userId: string, traits?: Record<string, unknown>): void {
  if (!posthogReady) return;
  posthog.identify(userId, traits);
}

export function reset(): void {
  if (posthogReady) posthog.reset();
}

// Canonical event taxonomy. Anything tracked outside this object should be
// considered ad-hoc and reviewed in PR.
export const events = {
  search: (query: string) => trackEvent("search", { query }),
  product_view: (id: number) => trackEvent("product_view", { id }),
  basket_start: () => trackEvent("basket_start"),
  basket_complete: (total_cents: number, store_count: number) =>
    trackEvent("basket_complete", { total_cents, store_count }),
  watchlist_add: (id: number) => trackEvent("watchlist_add", { id }),
  watchlist_remove: (id: number) => trackEvent("watchlist_remove", { id }),
  price_alert_click: (id: number) => trackEvent("price_alert_click", { id }),
  affiliate_click: (retailer: string, id: number) =>
    trackEvent("affiliate_click", { retailer, id }),
  signup: (method: string) => trackEvent("signup", { method }),
  subscribe: (plan: string, price_cents: number) =>
    trackEvent("subscribe", { plan, price_cents }),
  receipt_upload: (items: number) => trackEvent("receipt_upload", { items }),
  shrinkflation_view: (id: number) => trackEvent("shrinkflation_view", { id }),
};
