// Thin typed wrapper over the HackTheCart REST API.
//
// Routes mirror the Axum server in `hackthecart/api/src/routes/`. Regenerate
// `api-types.ts` via `scripts/gen-client.sh` whenever the server schema changes.

import type {
  Product,
  ProductSearchResult,
  Price,
  PriceHistoryPoint,
  Store,
  Recipe,
  OptimizedBasket,
  Watchlist,
  Alert,
  paths,
} from './api-types';

export interface HackTheCartApiOptions {
  baseUrl: string;
  apiKey?: string;
  sessionToken?: string;
  fetchImpl?: typeof fetch;
}

export class HackTheCartApi {
  private readonly baseUrl: string;
  private readonly apiKey?: string;
  private readonly sessionToken?: string;
  private readonly fetchImpl: typeof fetch;

  constructor(opts: HackTheCartApiOptions) {
    this.baseUrl = opts.baseUrl.replace(/\/$/, '');
    this.apiKey = opts.apiKey;
    this.sessionToken = opts.sessionToken;
    this.fetchImpl = opts.fetchImpl ?? fetch;
  }

  private headers(extra: Record<string, string> = {}): Record<string, string> {
    const h: Record<string, string> = {
      Accept: 'application/json',
      'Content-Type': 'application/json',
      ...extra,
    };
    if (this.apiKey) h['Authorization'] = `Bearer ${this.apiKey}`;
    if (this.sessionToken) h['X-Session-Token'] = this.sessionToken;
    return h;
  }

  private async request<T>(path: string, init: RequestInit = {}): Promise<T> {
    const res = await this.fetchImpl(`${this.baseUrl}${path}`, {
      ...init,
      headers: this.headers(init.headers as Record<string, string> | undefined),
    });
    if (!res.ok) {
      const body = await res.text().catch(() => '');
      throw new HackTheCartApiError(res.status, res.statusText, body);
    }
    if (res.status === 204) return undefined as T;
    return (await res.json()) as T;
  }

  // ----- products ---------------------------------------------------------
  // GET /api/v1/products/{id}
  getProduct(id: string): Promise<Product> {
    return this.request<Product>(`/api/v1/products/${encodeURIComponent(id)}`);
  }

  // GET /api/v1/products/search?q=&zip=&limit=
  searchProducts(
    q: string,
    opts: { zip?: string; limit?: number } = {},
  ): Promise<ProductSearchResult[]> {
    const u = new URLSearchParams({ q });
    if (opts.zip) u.set('zip', opts.zip);
    if (opts.limit != null) u.set('limit', String(opts.limit));
    return this.request<ProductSearchResult[]>(`/api/v1/products/search?${u}`);
  }

  // ----- prices -----------------------------------------------------------
  // GET /api/v1/products/{id}/prices?zip=
  getCurrentPrices(productId: string, zip: string): Promise<Price[]> {
    const u = new URLSearchParams({ zip });
    return this.request<Price[]>(
      `/api/v1/products/${encodeURIComponent(productId)}/prices?${u}`,
    );
  }

  // GET /api/v1/products/{id}/history?days=
  getPriceHistory(productId: string, days = 90): Promise<PriceHistoryPoint[]> {
    const u = new URLSearchParams({ days: String(days) });
    return this.request<PriceHistoryPoint[]>(
      `/api/v1/products/${encodeURIComponent(productId)}/history?${u}`,
    );
  }

  // ----- basket -----------------------------------------------------------
  // POST /api/v1/basket/optimize  body: Recipe (with `zip` inside)
  optimizeBasket(recipe: Recipe): Promise<OptimizedBasket> {
    return this.request<OptimizedBasket>(`/api/v1/basket/optimize`, {
      method: 'POST',
      body: JSON.stringify(recipe),
    });
  }

  // ----- watchlist --------------------------------------------------------
  // GET /api/v1/watchlists
  listWatchlists(): Promise<Watchlist[]> {
    return this.request<Watchlist[]>(`/api/v1/watchlists`);
  }

  // ----- alerts -----------------------------------------------------------
  // GET /api/v1/alerts
  listAlerts(): Promise<Alert[]> {
    return this.request<Alert[]>(`/api/v1/alerts`);
  }

  // ----- stores -----------------------------------------------------------
  // GET /api/v1/stores/near/{zip}?radius=  (radius in miles)
  storesNear(zip: string, radiusMiles = 15): Promise<Store[]> {
    const u = new URLSearchParams({ radius: String(radiusMiles) });
    return this.request<Store[]>(
      `/api/v1/stores/near/${encodeURIComponent(zip)}?${u}`,
    );
  }

  // ----- gdpr -------------------------------------------------------------
  // POST /api/v1/account/export
  exportAccount(): Promise<{ request_id: string; status: string; eta_days: number }> {
    return this.request(`/api/v1/account/export`, { method: 'POST' });
  }

  // POST /api/v1/account/delete
  deleteAccount(): Promise<{ request_id: string; status: string; eta_days: number }> {
    return this.request(`/api/v1/account/delete`, { method: 'POST' });
  }

  // POST /api/v1/account/rectify
  rectifyAccount(payload: {
    display_name?: string;
    email?: string;
    home_zip?: string;
    locale?: string;
  }): Promise<{ request_id: string; status: string; eta_days: number }> {
    return this.request(`/api/v1/account/rectify`, {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  }

  // POST /api/v1/consent
  recordConsent(payload: {
    consent_type: string;
    consent_version: string;
    granted: boolean;
    user_agent?: string;
    ip_address?: string;
  }): Promise<{ recorded: boolean; consent_id: string }> {
    return this.request(`/api/v1/consent`, {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  }

  // ----- billing ----------------------------------------------------------
  // POST /api/v1/billing/checkout
  createCheckout(payload: {
    plan: string;
    success_url?: string;
    cancel_url?: string;
  }): Promise<{ session_id: string; session_url: string }> {
    return this.request(`/api/v1/billing/checkout`, {
      method: 'POST',
      body: JSON.stringify(payload),
    });
  }

  // POST /api/v1/billing/portal
  createPortal(): Promise<{ portal_url: string }> {
    return this.request(`/api/v1/billing/portal`, { method: 'POST' });
  }

  // ----- receipts ---------------------------------------------------------
  // POST /api/v1/receipts (multipart)
  async uploadReceipt(
    imageBlob: Blob,
    storeHint?: string,
  ): Promise<{ receipt_id: string; status: string; message: string }> {
    const formData = new FormData();
    formData.append('image', imageBlob);
    if (storeHint) formData.append('store_hint', storeHint);

    const headers: Record<string, string> = { Accept: 'application/json' };
    if (this.apiKey) headers['Authorization'] = `Bearer ${this.apiKey}`;
    if (this.sessionToken) headers['X-Session-Token'] = this.sessionToken;

    const res = await this.fetchImpl(`${this.baseUrl}/api/v1/receipts`, {
      method: 'POST',
      body: formData,
      headers,
      credentials: 'include',
    });
    if (!res.ok) {
      const body = await res.text().catch(() => '');
      throw new HackTheCartApiError(res.status, res.statusText, body);
    }
    return res.json();
  }

  // GET /api/v1/receipts/{id}
  getReceipt(id: string): Promise<{
    id: string;
    store_name: string | null;
    transaction_date: string | null;
    total_cents: number;
    processed: boolean;
    items: { name: string; price_cents: number; canonical_product_id: number | null }[];
  }> {
    return this.request(`/api/v1/receipts/${encodeURIComponent(id)}`);
  }

  // GET /api/v1/receipts
  listReceipts(): Promise<
    {
      id: string;
      store_name: string | null;
      transaction_date: string | null;
      total_cents: number;
      uploaded_at: string;
    }[]
  > {
    return this.request(`/api/v1/receipts`);
  }

  // ----- flipp (weekly deals) ----------------------------------------------
  // GET /api/v1/flipp/search?q=&postal_code=
  flippSearch(
    q: string,
    postalCode?: string,
  ): Promise<{
    query: string;
    postal_code: string;
    total_deals: number;
    deals: FlippDeal[];
    source: string;
  }> {
    const u = new URLSearchParams({ q });
    if (postalCode) u.set('postal_code', postalCode);
    return this.request(`/api/v1/flipp/search?${u}`);
  }

  // ----- auth -------------------------------------------------------------
  // POST /auth/magic-link/request
  requestMagicLink(email: string): Promise<{ sent: boolean }> {
    return this.request(`/auth/magic-link/request`, {
      method: 'POST',
      body: JSON.stringify({ email }),
    });
  }

  // POST /auth/logout
  async logout(): Promise<void> {
    const headers: Record<string, string> = {};
    if (this.sessionToken) headers['X-Session-Token'] = this.sessionToken;
    await this.fetchImpl(`${this.baseUrl}/auth/logout`, {
      method: 'POST',
      headers,
      credentials: 'include',
    });
  }

  // GET /auth/me
  async me(): Promise<{ id: string; email: string } | null> {
    try {
      return await this.request(`/auth/me`);
    } catch {
      return null;
    }
  }
}

export class HackTheCartApiError extends Error {
  constructor(
    public readonly status: number,
    public readonly statusText: string,
    public readonly body: string,
  ) {
    super(`HackTheCart API ${status} ${statusText}: ${body}`);
  }
}

// Re-export the generated path types for callers who want fully-typed `fetch`.
export type { paths };

/** Flipp weekly circular deal. */
export interface FlippDeal {
  store: string;
  product: string;
  sale_price: string | null;
  original_price: string | null;
  discount: string | null;
  valid_from: string | null;
  valid_to: string | null;
  image_url: string | null;
  flyer_name: string | null;
  description: string | null;
}
