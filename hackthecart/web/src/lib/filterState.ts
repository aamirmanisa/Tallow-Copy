/**
 * HackTheCart filter state — URL-as-source-of-truth pattern.
 *
 * State lives in window.location.search. Components read via useFilterState(),
 * update via setFilterState(). Changes use history.pushState so the back button works.
 *
 * localStorage holds defaults only (last ZIP, default radius, saved dietary prefs).
 */

export interface FilterState {
  q: string;
  stores: string[];
  brands: string[];
  categories: string[];
  min_price: number | null;
  max_price: number | null;
  on_sale: boolean;
  in_stock: boolean;
  radius_mi: number;
  zip: string;

  // Dietary
  vegan: boolean;
  vegetarian: boolean;
  gluten_free: boolean;
  dairy_free: boolean;
  kosher: boolean;
  halal: boolean;
  organic: boolean;
  non_gmo: boolean;

  exclude_allergens: string[];
  pack_type: 'all' | 'single' | 'multi' | 'bulk';

  // Programs
  snap: boolean;
  wic: boolean;

  // Nutrition
  max_calories: number | null;
  min_protein_g: number | null;
  max_sugar_g: number | null;
  max_sodium_mg: number | null;
  nutri_score: string | null;
  max_nova: number | null;

  // Novel
  is_store_brand: boolean;
  is_below_avg: boolean;

  // Pagination + sort
  sort: string;
  page: number;
  per_page: number;
}

export const DEFAULT_STATE: FilterState = {
  q: '',
  stores: [],
  brands: [],
  categories: [],
  min_price: null,
  max_price: null,
  on_sale: false,
  in_stock: true,
  radius_mi: 10,
  zip: '',
  vegan: false,
  vegetarian: false,
  gluten_free: false,
  dairy_free: false,
  kosher: false,
  halal: false,
  organic: false,
  non_gmo: false,
  exclude_allergens: [],
  pack_type: 'all',
  snap: false,
  wic: false,
  max_calories: null,
  min_protein_g: null,
  max_sugar_g: null,
  max_sodium_mg: null,
  nutri_score: null,
  max_nova: null,
  is_store_brand: false,
  is_below_avg: false,
  sort: 'best_value',
  page: 1,
  per_page: 24,
};

const LOCAL_STORAGE_KEY = 'hackthecart:filterDefaults';

interface Defaults {
  zip?: string;
  radius_mi?: number;
  dietary?: Record<string, boolean>;
  exclude_allergens?: string[];
}

export function loadDefaults(): Defaults {
  if (typeof localStorage === 'undefined') return {};
  try {
    return JSON.parse(localStorage.getItem(LOCAL_STORAGE_KEY) ?? '{}');
  } catch {
    return {};
  }
}

export function saveDefaults(defaults: Defaults): void {
  if (typeof localStorage === 'undefined') return;
  localStorage.setItem(LOCAL_STORAGE_KEY, JSON.stringify(defaults));
}

export function parseFilterState(url: URL): FilterState {
  const defaults = loadDefaults();
  const p = url.searchParams;

  const getList = (key: string): string[] => {
    const v = p.get(key);
    return v ? v.split(',').filter(Boolean) : [];
  };

  const getNum = (key: string): number | null => {
    const v = p.get(key);
    return v ? Number(v) : null;
  };

  const getBool = (key: string, def = false): boolean => {
    const v = p.get(key);
    if (v === '1' || v === 'true') return true;
    if (v === '0' || v === 'false') return false;
    return def;
  };

  return {
    q: p.get('q') ?? '',
    stores: getList('store'),
    brands: getList('brand'),
    categories: getList('cat'),
    min_price: getNum('min_price'),
    max_price: getNum('max_price'),
    on_sale: getBool('sale'),
    in_stock: getBool('stock', true),
    radius_mi: getNum('radius') ?? defaults.radius_mi ?? 10,
    zip: p.get('zip') ?? defaults.zip ?? '',
    vegan: getBool('vegan') || defaults.dietary?.vegan === true,
    vegetarian: getBool('vegetarian') || defaults.dietary?.vegetarian === true,
    gluten_free: getBool('gf') || defaults.dietary?.gluten_free === true,
    dairy_free: getBool('df') || defaults.dietary?.dairy_free === true,
    kosher: getBool('kosher') || defaults.dietary?.kosher === true,
    halal: getBool('halal') || defaults.dietary?.halal === true,
    organic: getBool('organic') || defaults.dietary?.organic === true,
    non_gmo: getBool('non_gmo') || defaults.dietary?.non_gmo === true,
    exclude_allergens: getList('exclude').concat(defaults.exclude_allergens ?? [])
      .filter((v, i, a) => a.indexOf(v) === i),
    pack_type: (p.get('pack') as FilterState['pack_type']) ?? 'all',
    snap: getBool('snap'),
    wic: getBool('wic'),
    max_calories: getNum('max_cal'),
    min_protein_g: getNum('min_protein'),
    max_sugar_g: getNum('max_sugar'),
    max_sodium_mg: getNum('max_sodium'),
    nutri_score: p.get('nutri_score'),
    max_nova: getNum('max_nova'),
    is_store_brand: getBool('store_brand'),
    is_below_avg: getBool('below_avg'),
    sort: p.get('sort') ?? 'best_value',
    page: getNum('page') ?? 1,
    per_page: getNum('per_page') ?? 24,
  };
}

export function serializeFilterState(state: FilterState): string {
  const params = new URLSearchParams();

  if (state.q) params.set('q', state.q);
  if (state.stores.length) params.set('store', state.stores.join(','));
  if (state.brands.length) params.set('brand', state.brands.join(','));
  if (state.categories.length) params.set('cat', state.categories.join(','));
  if (state.min_price != null) params.set('min_price', String(state.min_price));
  if (state.max_price != null) params.set('max_price', String(state.max_price));
  if (state.on_sale) params.set('sale', '1');
  if (!state.in_stock) params.set('stock', '0');
  if (state.radius_mi !== 10) params.set('radius', String(state.radius_mi));
  if (state.zip) params.set('zip', state.zip);

  if (state.vegan) params.set('vegan', '1');
  if (state.vegetarian) params.set('vegetarian', '1');
  if (state.gluten_free) params.set('gf', '1');
  if (state.dairy_free) params.set('df', '1');
  if (state.kosher) params.set('kosher', '1');
  if (state.halal) params.set('halal', '1');
  if (state.organic) params.set('organic', '1');
  if (state.non_gmo) params.set('non_gmo', '1');

  if (state.exclude_allergens.length) params.set('exclude', state.exclude_allergens.join(','));
  if (state.pack_type !== 'all') params.set('pack', state.pack_type);

  if (state.snap) params.set('snap', '1');
  if (state.wic) params.set('wic', '1');

  if (state.max_calories != null) params.set('max_cal', String(state.max_calories));
  if (state.min_protein_g != null) params.set('min_protein', String(state.min_protein_g));
  if (state.max_sugar_g != null) params.set('max_sugar', String(state.max_sugar_g));
  if (state.max_sodium_mg != null) params.set('max_sodium', String(state.max_sodium_mg));
  if (state.nutri_score) params.set('nutri_score', state.nutri_score);
  if (state.max_nova != null) params.set('max_nova', String(state.max_nova));

  if (state.is_store_brand) params.set('store_brand', '1');
  if (state.is_below_avg) params.set('below_avg', '1');

  if (state.sort !== 'best_value') params.set('sort', state.sort);
  if (state.page !== 1) params.set('page', String(state.page));
  if (state.per_page !== 24) params.set('per_page', String(state.per_page));

  return params.toString();
}

export function pushFilterState(state: FilterState): void {
  const qs = serializeFilterState(state);
  const url = qs ? `${window.location.pathname}?${qs}` : window.location.pathname;
  window.history.pushState({}, '', url);
}

export function replaceFilterState(state: FilterState): void {
  const qs = serializeFilterState(state);
  const url = qs ? `${window.location.pathname}?${qs}` : window.location.pathname;
  window.history.replaceState({}, '', url);
}

export function activeFilterCount(state: FilterState): number {
  let count = 0;
  if (state.stores.length) count++;
  if (state.brands.length) count++;
  if (state.categories.length) count++;
  if (state.min_price != null || state.max_price != null) count++;
  if (state.on_sale) count++;
  if (state.vegan || state.vegetarian || state.gluten_free || state.dairy_free ||
      state.kosher || state.halal || state.organic || state.non_gmo) count++;
  if (state.exclude_allergens.length) count++;
  if (state.pack_type !== 'all') count++;
  if (state.snap || state.wic) count++;
  if (state.max_calories != null || state.min_protein_g != null ||
      state.max_sugar_g != null || state.max_sodium_mg != null ||
      state.nutri_score || state.max_nova != null) count++;
  if (state.is_store_brand) count++;
  if (state.is_below_avg) count++;
  return count;
}

export function filterPills(state: FilterState): Array<{ key: string; label: string; remove: (s: FilterState) => FilterState }> {
  const pills: Array<{ key: string; label: string; remove: (s: FilterState) => FilterState }> = [];

  if (state.on_sale) pills.push({
    key: 'sale',
    label: 'On Sale',
    remove: (s) => ({ ...s, on_sale: false })
  });
  if (state.vegan) pills.push({
    key: 'vegan',
    label: 'Vegan',
    remove: (s) => ({ ...s, vegan: false })
  });
  if (state.gluten_free) pills.push({
    key: 'gf',
    label: 'Gluten Free',
    remove: (s) => ({ ...s, gluten_free: false })
  });
  if (state.organic) pills.push({
    key: 'organic',
    label: 'Organic',
    remove: (s) => ({ ...s, organic: false })
  });
  if (state.snap) pills.push({
    key: 'snap',
    label: 'SNAP Eligible',
    remove: (s) => ({ ...s, snap: false })
  });
  for (const store of state.stores) {
    pills.push({
      key: `store:${store}`,
      label: store,
      remove: (s) => ({ ...s, stores: s.stores.filter(x => x !== store) })
    });
  }
  for (const brand of state.brands) {
    pills.push({
      key: `brand:${brand}`,
      label: brand,
      remove: (s) => ({ ...s, brands: s.brands.filter(x => x !== brand) })
    });
  }
  for (const allergen of state.exclude_allergens) {
    pills.push({
      key: `ex:${allergen}`,
      label: `No ${allergen}`,
      remove: (s) => ({ ...s, exclude_allergens: s.exclude_allergens.filter(x => x !== allergen) })
    });
  }
  if (state.min_price != null || state.max_price != null) {
    const min = state.min_price != null ? `$${(state.min_price/100).toFixed(2)}` : '$0';
    const max = state.max_price != null ? `$${(state.max_price/100).toFixed(2)}` : '\u221E';
    pills.push({
      key: 'price',
      label: `${min} \u2013 ${max}`,
      remove: (s) => ({ ...s, min_price: null, max_price: null })
    });
  }
  if (state.radius_mi !== 10) {
    pills.push({
      key: 'radius',
      label: `Within ${state.radius_mi} mi`,
      remove: (s) => ({ ...s, radius_mi: 10 })
    });
  }

  return pills;
}
