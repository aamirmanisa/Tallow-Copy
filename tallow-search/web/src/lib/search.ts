import { MeiliSearch } from 'meilisearch';
import type { ScrapeResult } from './types';

const MEILI_HOST = import.meta.env.PUBLIC_MEILI_HOST || 'http://localhost:7700';
// NOTE: Use a read-only search-only API key here, not the master key
const MEILI_KEY = import.meta.env.PUBLIC_MEILI_KEY || '';

const client = new MeiliSearch({
  host: MEILI_HOST,
  apiKey: MEILI_KEY,
});

export interface SearchOptions {
  index?: string;
  offset?: number;
  limit?: number;
  filter?: string | string[];
  sort?: string[];
  facets?: string[];
  attributesToHighlight?: string[];
  attributesToCrop?: string[];
  cropLength?: number;
}

export interface SearchResult<T> {
  hits: T[];
  query: string;
  processing_time_ms: number;
  estimated_total_hits: number;
  offset: number;
  limit: number;
}

export async function instantSearch(
  query: string,
  options: SearchOptions = {}
): Promise<SearchResult<ScrapeResult>> {
  const {
    index = 'scrape_results',
    offset = 0,
    limit = 20,
    filter,
    sort,
    facets,
    attributesToHighlight,
    attributesToCrop,
    cropLength,
  } = options;

  const idx = client.index(index);

  const result = await idx.search(query, {
    offset,
    limit,
    filter,
    sort,
    facets,
    attributesToHighlight,
    attributesToCrop,
    cropLength,
  });

  return {
    hits: result.hits as ScrapeResult[],
    query: result.query,
    processing_time_ms: result.processingTimeMs,
    estimated_total_hits: result.estimatedTotalHits ?? result.hits.length,
    offset,
    limit,
  };
}

export { client as meiliClient };
