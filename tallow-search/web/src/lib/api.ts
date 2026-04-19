import type {
  AuthResponse,
  Job,
  JobProgress,
  ScrapeResult,
  ResultsResponse,
  SearchResponse,
  SiteAnalysis,
  AdaptiveAnalysis,
  Export,
  ProxyEntry,
  ProxyListResponse,
  PresetSummary,
  PresetDetailResponse,
  LevelSummary,
} from './types';

const BASE = '/api/v1';

function getToken(): string | null {
  if (typeof window === 'undefined') return null;
  return localStorage.getItem('tallow_token');
}

export async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
  const token = getToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...(options.headers as Record<string, string> || {}),
  };
  if (token) {
    headers['Authorization'] = `Bearer ${token}`;
  }

  const res = await fetch(`${BASE}${path}`, {
    ...options,
    headers,
  });

  if (!res.ok) {
    const body = await res.text();
    throw new Error(`${res.status}: ${body}`);
  }

  if (res.status === 204) return undefined as T;
  return res.json();
}

// Auth
export function register(username: string): Promise<AuthResponse> {
  return request('/auth/register', {
    method: 'POST',
    body: JSON.stringify({ username }),
  });
}

export function login(username: string): Promise<AuthResponse> {
  return request('/auth/login', {
    method: 'POST',
    body: JSON.stringify({ username }),
  });
}

// Search
export function search(query: string, options?: { offset?: number; limit?: number; filters?: string }): Promise<SearchResponse> {
  const params = new URLSearchParams({ q: query });
  if (options?.offset) params.set('offset', String(options.offset));
  if (options?.limit) params.set('limit', String(options.limit));
  if (options?.filters) params.set('filters', options.filters);
  return request(`/search?${params}`);
}

// Site analysis
export function analyze(url: string): Promise<SiteAnalysis> {
  return request('/analyze', {
    method: 'POST',
    body: JSON.stringify({ url }),
  });
}

// Adaptive site analysis — HTML-aware, per-site field detection
export function analyzeAdaptive(url: string): Promise<AdaptiveAnalysis> {
  return request('/analyze/adaptive', {
    method: 'POST',
    body: JSON.stringify({ url }),
  });
}

// Jobs
export function listJobs(status?: string): Promise<Job[]> {
  const params = status ? `?status=${status}` : '';
  return request(`/jobs${params}`);
}

export function createJob(data: { name: string; config: Record<string, any> }): Promise<Job> {
  return request('/jobs', {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export function getJob(id: string): Promise<Job> {
  return request(`/jobs/${id}`);
}

export function deleteJob(id: string): Promise<void> {
  return request(`/jobs/${id}`, { method: 'DELETE' });
}

export function startJob(id: string): Promise<Job> {
  return request(`/jobs/${id}/start`, { method: 'POST' });
}

export function stopJob(id: string): Promise<Job> {
  return request(`/jobs/${id}/stop`, { method: 'POST' });
}

// Job results
export function jobResults(id: string, options?: { offset?: number; limit?: number }): Promise<ResultsResponse> {
  const params = new URLSearchParams();
  if (options?.offset) params.set('offset', String(options.offset));
  if (options?.limit) params.set('limit', String(options.limit));
  const qs = params.toString();
  return request(`/jobs/${id}/results${qs ? '?' + qs : ''}`);
}

// Exports
export type ExportFormat = 'csv' | 'json' | 'xlsx' | 'pdf' | 'docx' | 'pptx';
export function exportJob(id: string, format: ExportFormat, title?: string): Promise<Export> {
  return request(`/jobs/${id}/export`, {
    method: 'POST',
    body: JSON.stringify({ format, title }),
  });
}

export function downloadExport(exportId: string): string {
  return `${BASE}/exports/${exportId}/download`;
}

// Proxies
export function listProxies(): Promise<ProxyListResponse> {
  return request('/proxies');
}

export function addProxy(data: { url: string; proxy_type?: string }): Promise<ProxyEntry> {
  return request('/proxies', {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export function removeProxy(id: string): Promise<void> {
  return request(`/proxies/${id}`, { method: 'DELETE' });
}

// Presets
export function listPresets(): Promise<PresetSummary[]> {
  return request('/presets');
}

export function getPreset(domain: string): Promise<PresetDetailResponse> {
  return request(`/presets/${encodeURIComponent(domain)}`);
}

// Levels
export function getLevels(): Promise<LevelSummary[]> {
  return request('/presets/levels');
}

// Webhooks
export function getWebhookConfig(): Promise<any> {
  return request('/webhooks');
}

export function saveWebhookConfig(data: { url: string; events: Record<string, boolean> }): Promise<any> {
  return request('/webhooks', {
    method: 'PUT',
    body: JSON.stringify(data),
  });
}

export function testWebhook(url: string): Promise<any> {
  return request('/webhooks/test', {
    method: 'POST',
    body: JSON.stringify({ url }),
  });
}

// Integrations (Discord / Telegram)
export function getIntegrations(): Promise<any> {
  return request('/integrations');
}

export function saveIntegrations(data: { discord_webhook_url: string; telegram_bot_token: string; telegram_chat_id: string }): Promise<any> {
  return request('/integrations', {
    method: 'PUT',
    body: JSON.stringify(data),
  });
}

export function testDiscordWebhook(webhook_url: string): Promise<any> {
  return request('/integrations/discord-test', {
    method: 'POST',
    body: JSON.stringify({ webhook_url }),
  });
}

export function testTelegramWebhook(bot_token: string, chat_id: string): Promise<any> {
  return request('/integrations/telegram-test', {
    method: 'POST',
    body: JSON.stringify({ bot_token, chat_id }),
  });
}

// Alerts
export function listAlerts(): Promise<any[]> {
  return request('/alerts');
}

export function createAlert(data: { name: string; condition: string; threshold: number; enabled: boolean }): Promise<any> {
  return request('/alerts', {
    method: 'POST',
    body: JSON.stringify(data),
  });
}

export function deleteAlert(index: number): Promise<void> {
  return request(`/alerts/${index}`, { method: 'DELETE' });
}

// Price history
export interface PricePoint {
  date: string;
  price: number;
  store: string | null;
}

export interface PriceHistoryResponse {
  url: string;
  points: PricePoint[];
}

export function getPriceHistory(url: string, days: number = 90): Promise<PriceHistoryResponse> {
  const params = new URLSearchParams({ url, days: String(days) });
  return request(`/price-history?${params}`);
}

// Change detection
export interface ChangeEvent {
  id: string;
  url: string;
  change_type: string;
  old_value: string | null;
  new_value: string | null;
  detected_at: string;
}

export function getChanges(url?: string, limit: number = 20): Promise<ChangeEvent[]> {
  const params = new URLSearchParams();
  if (url) params.set('url', url);
  if (limit) params.set('limit', String(limit));
  const qs = params.toString();
  return request(`/changes${qs ? '?' + qs : ''}`);
}

export function getRecentChanges(limit: number = 50): Promise<ChangeEvent[]> {
  const params = new URLSearchParams({ limit: String(limit) });
  return request(`/changes/recent?${params}`);
}

// USDA SNAP nearby stores
export interface NearbyStore {
  name: string;
  address: string;
  city: string;
  state: string;
  zip: string;
  lat: number;
  lng: number;
  store_type: string;
  distance_miles: number | null;
  snap_authorized: boolean;
}

export interface NearbyStoresResponse {
  zip: string;
  radius_miles: number;
  stores: NearbyStore[];
  total: number;
}

export function nearbyStores(zip: string, radius: number = 10): Promise<NearbyStoresResponse> {
  const params = new URLSearchParams({ zip, radius: String(radius) });
  return request(`/api/v1/stores/near?${params}`);
}

// Open Food Facts product by UPC
export interface UpcProduct {
  barcode: string;
  name: string | null;
  brand: string | null;
  categories: string | null;
  image_url: string | null;
  ingredients: string | null;
  nutrition: Record<string, any> | null;
  quantity: string | null;
  nutriscore: string | null;
  nova_group: number | null;
}

export function productByUpc(barcode: string): Promise<UpcProduct> {
  return request(`/api/v1/product/upc/${barcode}`);
}

// SSE progress stream
export function progressStream(jobId: string): EventSource {
  const token = getToken();
  const url = `${BASE}/sse/jobs/${jobId}${token ? '?token=' + encodeURIComponent(token) : ''}`;
  return new EventSource(url);
}
