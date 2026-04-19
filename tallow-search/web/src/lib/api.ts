import type {
  AuthResponse,
  Job,
  JobProgress,
  ScrapeResult,
  SiteAnalysis,
  AdaptiveAnalysis,
  Export,
  ProxyEntry,
  Preset,
  LevelConfig,
} from './types';

const BASE = '/api/v1';

function getToken(): string | null {
  if (typeof window === 'undefined') return null;
  return localStorage.getItem('tallow_token');
}

async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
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
export function search(query: string, options?: { offset?: number; limit?: number; filters?: string }): Promise<{ results: ScrapeResult[]; total: number }> {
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

export function createJob(data: { name: string; urls: string[]; preset_id?: string; [key: string]: any }): Promise<Job> {
  const { name, urls, ...rest } = data;
  return request('/jobs', {
    method: 'POST',
    body: JSON.stringify({ name, config: { urls, ...rest } }),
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

export function jobResults(id: string, options?: { offset?: number; limit?: number }): Promise<{ results: ScrapeResult[]; total: number }> {
  const params = new URLSearchParams();
  if (options?.offset) params.set('offset', String(options.offset));
  if (options?.limit) params.set('limit', String(options.limit));
  const qs = params.toString();
  return request(`/jobs/${id}/results${qs ? '?' + qs : ''}`);
}

// Exports
export function exportJob(id: string, format: 'json' | 'csv' | 'jsonl' | 'parquet'): Promise<Export> {
  return request(`/jobs/${id}/export`, {
    method: 'POST',
    body: JSON.stringify({ format }),
  });
}

export function downloadExport(exportId: string): string {
  return `${BASE}/exports/${exportId}/download`;
}

// Proxies
export function listProxies(): Promise<ProxyEntry[]> {
  return request('/proxies');
}

export function addProxy(proxy: Omit<ProxyEntry, 'id' | 'alive' | 'last_checked' | 'latency_ms'>): Promise<ProxyEntry> {
  return request('/proxies', {
    method: 'POST',
    body: JSON.stringify(proxy),
  });
}

export function removeProxy(id: string): Promise<void> {
  return request(`/proxies/${id}`, { method: 'DELETE' });
}

// Presets
export function listPresets(): Promise<Preset[]> {
  return request('/presets');
}

export function getPreset(id: string): Promise<Preset> {
  return request(`/presets/${id}`);
}

// Levels
export function getLevels(): Promise<LevelConfig[]> {
  return request('/presets/levels');
}

// SSE progress stream
export function progressStream(jobId: string): EventSource {
  const token = getToken();
  const url = `/api/v1/sse/jobs/${jobId}${token ? '?token=' + encodeURIComponent(token) : ''}`;
  return new EventSource(url);
}
