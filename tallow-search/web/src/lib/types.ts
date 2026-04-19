export interface Job {
  id: string;
  name: string;
  status: 'pending' | 'running' | 'paused' | 'completed' | 'failed' | 'cancelled';
  preset_id?: string;
  urls: string[];
  created_at: string;
  started_at?: string;
  completed_at?: string;
  total_urls: number;
  processed_urls: number;
  failed_urls: number;
  error?: string;
}

export interface ScrapeResult {
  id: string;
  job_id: string;
  url: string;
  status_code: number;
  title?: string;
  body_text?: string;
  html?: string;
  markdown?: string;
  links: string[];
  images: string[];
  metadata: Record<string, string>;
  scraped_at: string;
  duration_ms: number;
  byte_size: number;
}

export interface SiteAnalysis {
  url: string;
  title: string;
  description?: string;
  technologies: string[];
  headers: Record<string, string>;
  robots_txt?: string;
  sitemap_urls: string[];
  page_count_estimate: number;
  has_api: boolean;
  anti_bot: string[];
  recommended_preset?: string;
}

export interface DetectedField {
  name: string;
  selector: string;
  sample_value: string;
  count: number;
  min_level: string;
}

export interface SiteStats {
  page_type: string;
  total_links: number;
  internal_links: number;
  external_links: number;
  image_count: number;
  has_sitemap: boolean;
  sitemap_url_count: number | null;
  has_pagination: boolean;
  estimated_pages: number;
  estimated_items: number;
  has_search: boolean;
  has_login: boolean;
  frameworks_detected: string[];
  structured_data_types: string[];
}

export interface LevelPreview {
  level: string;
  level_name: string;
  fields: DetectedField[];
  estimated_items: number;
  estimated_time: string;
  method: string;
  description: string;
}

export interface AdaptiveAnalysis {
  url: string;
  domain: string;
  page_type: string;
  vendor: string | null;
  vendor_confidence: number;
  difficulty: string;
  stats: SiteStats;
  levels: LevelPreview[];
  recommended_level: string;
  crypto_layers: number;
}

export interface JobProgress {
  job_id: string;
  status: Job['status'];
  total: number;
  completed: number;
  failed: number;
  rate_per_second: number;
  eta_seconds?: number;
  current_url?: string;
}

export interface Export {
  id: string;
  job_id: string;
  format: 'json' | 'csv' | 'jsonl' | 'parquet';
  status: 'pending' | 'ready' | 'expired';
  url?: string;
  size_bytes?: number;
  created_at: string;
  expires_at?: string;
}

export interface ProxyEntry {
  id: string;
  protocol: 'http' | 'https' | 'socks5';
  host: string;
  port: number;
  username?: string;
  password?: string;
  country?: string;
  latency_ms?: number;
  alive: boolean;
  last_checked?: string;
}

export interface Preset {
  id: string;
  name: string;
  description?: string;
  config: {
    concurrency: number;
    delay_ms: number;
    timeout_ms: number;
    max_retries: number;
    rotate_ip: boolean;
    render_js: boolean;
    respect_robots: boolean;
    user_agent?: string;
    headers?: Record<string, string>;
    selectors?: Record<string, string>;
  };
  builtin: boolean;
}

export interface LevelConfig {
  name: string;
  max_concurrent_jobs: number;
  max_urls_per_job: number;
  max_requests_per_minute: number;
  storage_limit_mb: number;
  proxy_access: boolean;
  js_rendering: boolean;
}

export interface WebhookConfig {
  id: string;
  url: string;
  events: string[];
  secret?: string;
  active: boolean;
}

export interface AlertConfig {
  id: string;
  type: 'job_complete' | 'job_failed' | 'rate_limit' | 'proxy_down';
  channel: 'webhook' | 'push' | 'email';
  enabled: boolean;
}

export interface AuthResponse {
  token: string;
  user: {
    id: string;
    email: string;
    level: string;
  };
}

export interface SearchResult<T = ScrapeResult> {
  hits: T[];
  query: string;
  processing_time_ms: number;
  estimated_total_hits: number;
  offset: number;
  limit: number;
}
