// Generated from OpenAPI — regenerate with: npm run gen-types
// Placeholder types until openapi-typescript is wired up

export interface Product {
  id: string;
  upc: string | null;
  name: string;
  brand: string | null;
  category: string | null;
  size_value: number | null;
  size_unit: string | null;
  image_url: string | null;
}

export interface ProductSearchResult {
  id: string;
  name: string;
  score: number;
}

export interface Price {
  product_id: string;
  store_id: string;
  price_cents: number;
  sale_price_cents: number | null;
  observed_at: string;
  source: string;
  confidence: number;
}

export interface PriceHistoryPoint {
  date: string;
  price_cents: number;
}

export interface Store {
  id: string;
  chain: string | null;
  name: string;
  city: string | null;
  state: string | null;
  zip: string | null;
  lat: number;
  lng: number;
  distance_miles: number | null;
}

export interface Basket {
  total_cents: number;
  store: string;
  items: BasketItem[];
}

export interface BasketItem {
  ingredient: string;
  product_name: string;
  price_cents: number;
  quantity: number;
}

export interface OptimizedBasket {
  total_cents: number;
  currency: string;
  store_id: string;
  items: BasketItem[];
}

export interface Recipe {
  name: string;
  ingredients: Ingredient[];
  zip: string;
}

export interface Ingredient {
  raw_text: string;
  quantity: number | null;
  unit: string | null;
  item: string;
}

export interface Watchlist {
  id: string;
  user: string;
  product_ids: string[];
}

export interface Alert {
  id: string;
  user: string;
  product_id: string;
  threshold_cents: number;
}

// Legacy compatibility
export type paths = Record<string, unknown>;
