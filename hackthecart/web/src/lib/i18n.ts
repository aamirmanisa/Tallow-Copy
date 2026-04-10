// i18n (en / es) — W4-T9 locale toggle for HackTheCart SERP.
//
// Minimal translation dictionary for the strings visible on the search
// results page. Locale is persisted in localStorage under `htc.locale`
// and in the URL query param `?lang=es`. New UI strings get a key in
// both `en` and `es` blocks below — never a fallback string literal.
//
// If a key is missing for a locale, `t()` falls back to English and
// logs a console warning in dev. Production bundles strip the warning
// via the Astro build (import.meta.env.DEV).

export type Locale = 'en' | 'es';

export const SUPPORTED_LOCALES: readonly Locale[] = ['en', 'es'] as const;

export const DEFAULT_LOCALE: Locale = 'en';

export const LOCALE_STORAGE_KEY = 'htc.locale';

type Translations = Record<string, string>;

const en: Translations = {
  // header
  'search.placeholder': 'Search 12 Houston stores…',
  'search.placeholder.voice': 'Try "cheapest chicken breast"',
  'search.placeholder.paste_recipe': 'Or paste a recipe URL',
  'locale.toggle': 'Language',
  'locale.en': 'English',
  'locale.es': 'Spanish',

  // sort menu (SmartSortMenu / SortDropdown)
  'sort.label': 'Sort',
  'sort.cheapest': 'Cheapest',
  'sort.per_unit': 'Price per unit',
  'sort.per_g_protein': 'Price per gram protein',
  'sort.per_g_fiber': 'Price per gram fiber',
  'sort.closest': 'Closest store',
  'sort.on_sale': 'On sale',
  'sort.private_label_first': 'Private label first',
  'sort.relevance': 'Relevance',

  // filter sidebar — health
  'filters.health': 'Health',
  'filters.glp1_friendly': 'GLP-1 friendly',
  'filters.high_protein_10': 'High protein (≥10g)',
  'filters.high_protein_20': 'High protein (≥20g)',
  'filters.high_protein_30': 'High protein (≥30g)',
  'filters.high_fiber': 'High fiber (≥5g)',
  'filters.halal': 'Halal certified',
  'filters.kosher': 'Kosher certified',
  'filters.gluten_free': 'Gluten-free',
  'filters.vegan': 'Vegan',
  'filters.organic': 'Organic',
  'filters.no_seed_oils': 'No seed oils',
  'filters.no_synthetic_dyes': 'No synthetic dyes',
  'filters.not_ultra_processed': 'Not ultra-processed',

  // filter sidebar — allergens (Big 9)
  'filters.exclude_allergens': 'Exclude allergens',
  'allergen.peanut': 'Peanut',
  'allergen.tree_nut': 'Tree nut',
  'allergen.milk': 'Milk',
  'allergen.egg': 'Egg',
  'allergen.wheat': 'Wheat',
  'allergen.soy': 'Soy',
  'allergen.fish': 'Fish',
  'allergen.shellfish': 'Shellfish',
  'allergen.sesame': 'Sesame',

  // filter sidebar — value
  'filters.value': 'Value',
  'filters.on_sale': 'On sale',
  'filters.has_coupon': 'Has coupon',
  'filters.multi_buy_deal': 'Multi-buy deal',
  'filters.private_label_only': 'Private label only',
  'filters.snap_eligible_only': 'SNAP EBT eligible only',

  // filter sidebar — store
  'filters.store': 'Store',

  // equivalence group card
  'card.brands': 'brands',
  'card.cheapest_at': 'Cheapest at',
  'card.per_unit': '/ unit',
  'card.per_egg': '/ egg',
  'card.per_oz': '/ oz',
  'card.per_lb': '/ lb',
  'card.per_g_protein': '/ g protein',
  'card.snap': 'SNAP',
  'card.snap_restricted_tx': 'Not EBT in TX',
  'card.snap_sb379_tooltip': 'Texas SB 379: candy and sweetened drinks are not EBT-eligible effective April 1, 2026',
  'card.sale': 'SALE',
  'card.trending_down': 'Price down',
  'card.trending_up': 'Price up',
  'card.prime_this': 'Prime this',
  'card.updated_just_now': 'Updated just now',
  'card.updated_minutes_ago': 'Updated {n} min ago',
  'card.updated_hours_ago': 'Updated {n}h ago',
  'card.updated_days_ago': 'Updated {n}d ago',
  'card.aisle_location': 'In {aisle} · {note}',

  // honesty strip
  'honesty.text': 'We never personalize prices. Every user sees the same results.',
  'honesty.link': 'Verify the audit log →',

  // voice input
  'voice.start': 'Voice search',
  'voice.listening': 'Listening…',
  'voice.denied': 'Microphone access denied',
  'voice.unsupported': 'Voice search not supported in this browser',

  // camera / barcode
  'camera.start': 'Scan barcode',
  'camera.denied': 'Camera access denied',
  'camera.unsupported': 'Barcode scanner not supported here',

  // errors
  'error.generic': 'Something went wrong. Please try again.',
  'error.no_results': 'No results found.',
  'error.network': 'Network error — check your connection.',
};

const es: Translations = {
  // header
  'search.placeholder': 'Busca en 12 tiendas de Houston…',
  'search.placeholder.voice': 'Intenta "pechuga de pollo más barata"',
  'search.placeholder.paste_recipe': 'O pega la URL de una receta',
  'locale.toggle': 'Idioma',
  'locale.en': 'Inglés',
  'locale.es': 'Español',

  // sort menu
  'sort.label': 'Ordenar',
  'sort.cheapest': 'Más barato',
  'sort.per_unit': 'Precio por unidad',
  'sort.per_g_protein': 'Precio por gramo de proteína',
  'sort.per_g_fiber': 'Precio por gramo de fibra',
  'sort.closest': 'Tienda más cercana',
  'sort.on_sale': 'En oferta',
  'sort.private_label_first': 'Marca blanca primero',
  'sort.relevance': 'Relevancia',

  // filter sidebar — health
  'filters.health': 'Salud',
  'filters.glp1_friendly': 'Compatible con GLP-1',
  'filters.high_protein_10': 'Alta en proteína (≥10g)',
  'filters.high_protein_20': 'Alta en proteína (≥20g)',
  'filters.high_protein_30': 'Alta en proteína (≥30g)',
  'filters.high_fiber': 'Alta en fibra (≥5g)',
  'filters.halal': 'Halal certificado',
  'filters.kosher': 'Kosher certificado',
  'filters.gluten_free': 'Sin gluten',
  'filters.vegan': 'Vegano',
  'filters.organic': 'Orgánico',
  'filters.no_seed_oils': 'Sin aceites de semillas',
  'filters.no_synthetic_dyes': 'Sin colorantes sintéticos',
  'filters.not_ultra_processed': 'No ultraprocesado',

  // filter sidebar — allergens
  'filters.exclude_allergens': 'Excluir alérgenos',
  'allergen.peanut': 'Cacahuate',
  'allergen.tree_nut': 'Nuez',
  'allergen.milk': 'Leche',
  'allergen.egg': 'Huevo',
  'allergen.wheat': 'Trigo',
  'allergen.soy': 'Soya',
  'allergen.fish': 'Pescado',
  'allergen.shellfish': 'Mariscos',
  'allergen.sesame': 'Ajonjolí',

  // filter sidebar — value
  'filters.value': 'Valor',
  'filters.on_sale': 'En oferta',
  'filters.has_coupon': 'Con cupón',
  'filters.multi_buy_deal': 'Oferta por volumen',
  'filters.private_label_only': 'Solo marca blanca',
  'filters.snap_eligible_only': 'Solo elegible SNAP EBT',

  // filter sidebar — store
  'filters.store': 'Tienda',

  // equivalence group card
  'card.brands': 'marcas',
  'card.cheapest_at': 'Más barato en',
  'card.per_unit': '/ unidad',
  'card.per_egg': '/ huevo',
  'card.per_oz': '/ onza',
  'card.per_lb': '/ lb',
  'card.per_g_protein': '/ g proteína',
  'card.snap': 'SNAP',
  'card.snap_restricted_tx': 'No EBT en TX',
  'card.snap_sb379_tooltip': 'SB 379 de Texas: dulces y bebidas azucaradas no son elegibles con EBT desde el 1 de abril de 2026',
  'card.sale': 'OFERTA',
  'card.trending_down': 'Precio bajando',
  'card.trending_up': 'Precio subiendo',
  'card.prime_this': 'Actualizar ya',
  'card.updated_just_now': 'Actualizado ahora',
  'card.updated_minutes_ago': 'Actualizado hace {n} min',
  'card.updated_hours_ago': 'Actualizado hace {n}h',
  'card.updated_days_ago': 'Actualizado hace {n}d',
  'card.aisle_location': 'En {aisle} · {note}',

  // honesty strip
  'honesty.text': 'Nunca personalizamos precios. Todos los usuarios ven los mismos resultados.',
  'honesty.link': 'Verifica el registro de auditoría →',

  // voice input
  'voice.start': 'Búsqueda por voz',
  'voice.listening': 'Escuchando…',
  'voice.denied': 'Acceso al micrófono denegado',
  'voice.unsupported': 'Búsqueda por voz no disponible en este navegador',

  // camera / barcode
  'camera.start': 'Escanear código',
  'camera.denied': 'Acceso a la cámara denegado',
  'camera.unsupported': 'Escáner de códigos no disponible aquí',

  // errors
  'error.generic': 'Algo salió mal. Inténtalo de nuevo.',
  'error.no_results': 'No se encontraron resultados.',
  'error.network': 'Error de red — revisa tu conexión.',
};

const dictionaries: Record<Locale, Translations> = { en, es };

/**
 * Translate a key for the given locale. Supports `{placeholder}` interpolation.
 * Falls back to English if the key is missing, and warns in dev builds.
 */
export function t(
  key: string,
  locale: Locale = DEFAULT_LOCALE,
  vars?: Record<string, string | number>,
): string {
  let raw = dictionaries[locale]?.[key];
  if (raw === undefined) {
    raw = dictionaries[DEFAULT_LOCALE][key];
    if (raw === undefined) {
      if (import.meta.env && (import.meta.env as { DEV?: boolean }).DEV) {
        console.warn(`[i18n] missing key: ${key} (locale=${locale})`);
      }
      return key;
    }
  }
  if (vars) {
    for (const [k, v] of Object.entries(vars)) {
      raw = raw.replace(`{${k}}`, String(v));
    }
  }
  return raw;
}

/**
 * Resolve the current locale at runtime from URL query param, localStorage,
 * or the browser's preferred language, in that order.
 */
export function detectLocale(): Locale {
  if (typeof window === 'undefined') return DEFAULT_LOCALE;
  const urlLocale = new URLSearchParams(window.location.search).get('lang');
  if (urlLocale === 'en' || urlLocale === 'es') return urlLocale;
  const stored = window.localStorage.getItem(LOCALE_STORAGE_KEY);
  if (stored === 'en' || stored === 'es') return stored;
  const browser = window.navigator.language.slice(0, 2).toLowerCase();
  if (browser === 'es') return 'es';
  return DEFAULT_LOCALE;
}

/**
 * Persist the locale choice and update the URL without reloading.
 */
export function setLocale(locale: Locale): void {
  if (typeof window === 'undefined') return;
  window.localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  const url = new URL(window.location.href);
  url.searchParams.set('lang', locale);
  window.history.replaceState({}, '', url.toString());
}

/** Lookup a bucket of card.updated_* keys by minute delta. */
export function formatRelativeTime(minutesAgo: number, locale: Locale): string {
  if (minutesAgo < 2) return t('card.updated_just_now', locale);
  if (minutesAgo < 60) return t('card.updated_minutes_ago', locale, { n: minutesAgo });
  if (minutesAgo < 60 * 24) {
    return t('card.updated_hours_ago', locale, { n: Math.floor(minutesAgo / 60) });
  }
  return t('card.updated_days_ago', locale, { n: Math.floor(minutesAgo / (60 * 24)) });
}
