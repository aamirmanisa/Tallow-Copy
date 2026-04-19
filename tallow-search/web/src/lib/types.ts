// ─── Job ────────────────────────────────────────────────────────────────────
export interface Job {
  id: string;
  name: string;
  status: string;
  config: Record<string, any>;
  total_urls: number;
  completed_urls: number;
  failed_urls: number;
  created_at: string;
  started_at?: string | null;
  completed_at?: string | null;
}

// ─── Scrape Results ─────────────────────────────────────────────────────────
export interface ScrapeResult {
  id: string;
  url: string;
  status_code?: number | null;
  body_hash?: string | null;
  vendor?: string | null;
  extracted?: Record<string, any> | null;
  proxy_used?: string | null;
  latency_ms?: number | null;
  created_at: string;
}

export interface ResultsResponse {
  total: number;
  results: ScrapeResult[];
}

// ─── Search ─────────────────────────────────────────────────────────────────
export interface SearchResultItem {
  id: string;
  job_id: string;
  url: string;
  status_code?: number | null;
  vendor?: string | null;
  extracted?: Record<string, any> | null;
  latency_ms?: number | null;
  created_at: string;
  /** Semantic similarity score from hybrid vector search (0.0-1.0) */
  semantic_score?: number | null;
}

export interface SearchResponse {
  total: number;
  results: SearchResultItem[];
  took_ms?: number | null;
  source?: string | null;
}

// ─── Site Analysis ──────────────────────────────────────────────────────────
export interface StrategySummary {
  min_proxy_tier: string;
  requires_browser: boolean;
}

export interface VendorSummary {
  name: string;
  confidence: number;
  signals: string[];
  strategy: StrategySummary;
}

export interface ImagePriceSummary {
  detected: boolean;
  confidence: number;
  image_count: number;
  signals: string[];
  recommended_action: string;
}

export interface SiteAnalysis {
  url: string;
  status_code: number;
  vendors: VendorSummary[];
  recommended_level: string;
  recommended_level_rank: number;
  image_prices: ImagePriceSummary;
  headers_sampled: Record<string, string>;
}

// ─── Adaptive Analysis ──────────────────────────────────────────────────────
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

export interface DataSource {
  name: string;
  url: string;
  item_count: number;
  fields: string[];
  sample_value: string | null;
  accessible: boolean;
}

export interface LevelPreview {
  level: string;
  level_name: string;
  fields: DetectedField[];
  data_sources: DataSource[];
  total_items: number;
  total_fields_per_item: number;
  example_item: Record<string, any> | null;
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
  discovery_sources: DataSource[];
}

// ─── Export ──────────────────────────────────────────────────────────────────
export interface Export {
  id: string;
  format: string;
  file_size: number;
  file_path: string;
  created_at: string;
}

// ─── Proxies ────────────────────────────────────────────────────────────────
export interface ProxyEntry {
  id: string;
  url: string;
  proxy_type: string;
  is_active: boolean;
  created_at: string;
}

export interface ProxyListResponse {
  proxies: ProxyEntry[];
  default_proxy: string;
}

// ─── Presets ────────────────────────────────────────────────────────────────
export interface PresetSummary {
  domain: string;
  display_name: string;
  brand_color: string;
  default_level: string;
  default_level_rank: number;
}

export interface LevelSummary {
  rank: number;
  name: string;
  description: string;
}

export interface SiteLevelSummary {
  description: string;
  data_fields: string[];
  endpoints: string[];
  requires_auth: boolean;
  estimated_items: string;
  estimated_time: string;
}

export interface PresetLevelDetail {
  rank: number;
  name: string;
  description: string;
  config: Record<string, any>;
  site_data?: SiteLevelSummary | null;
}

export interface PresetDetailResponse {
  domain: string;
  display_name: string;
  brand_color: string;
  default_level: string;
  levels: PresetLevelDetail[];
}

// ─── Auth ───────────────────────────────────────────────────────────────────
export interface AuthResponse {
  token: string;
  user_id: string;
  username: string;
}

// ─── Job Progress (SSE) ────────────────────────────────────────────────────
export interface JobProgress {
  job_id: string;
  status: string;
  total: number;
  completed: number;
  failed: number;
  percent: number;
  current_url?: string;
  vendor?: string | null;
  rate_per_sec: number;
  eta_seconds?: number;
  log_line?: string | null;
}
