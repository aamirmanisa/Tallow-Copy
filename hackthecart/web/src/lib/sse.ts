// Real-time price updates over Server-Sent Events.
//
// EventSource handles reconnection automatically, but we expose `start`/`stop`
// so callers can wire it into component lifecycles.

export interface PriceUpdate {
  canonical_product_id: number;
  store_id: number;
  old_price_cents: number;
  new_price_cents: number;
  observed_at: number;
  source: string;
}

export class PriceStream {
  private es: EventSource | null = null;

  constructor(
    private readonly productId: number,
    private readonly onUpdate: (u: PriceUpdate) => void,
  ) {}

  start(): void {
    if (this.es) return;
    this.es = new EventSource(`/api/v1/sse/product/${this.productId}`);
    this.es.addEventListener("price_update", (e: MessageEvent) => {
      try {
        this.onUpdate(JSON.parse(e.data) as PriceUpdate);
      } catch (err) {
        console.error("price_update parse error", err);
      }
    });
    this.es.addEventListener("error", (e) => {
      console.error("SSE error", e);
      // Browser EventSource auto-reconnects with exponential backoff.
    });
  }

  stop(): void {
    this.es?.close();
    this.es = null;
  }
}

export class WatchlistStream {
  private es: EventSource | null = null;

  constructor(private readonly onUpdate: (u: PriceUpdate) => void) {}

  start(): void {
    if (this.es) return;
    this.es = new EventSource(`/api/v1/sse/watchlist`, { withCredentials: true });
    this.es.addEventListener("price_update", (e: MessageEvent) => {
      try {
        this.onUpdate(JSON.parse(e.data) as PriceUpdate);
      } catch (err) {
        console.error("price_update parse error", err);
      }
    });
    this.es.addEventListener("error", (e) => {
      console.error("SSE error", e);
    });
  }

  stop(): void {
    this.es?.close();
    this.es = null;
  }
}
