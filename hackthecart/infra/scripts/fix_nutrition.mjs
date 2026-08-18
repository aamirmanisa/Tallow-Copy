/**
 * FIX NUTRITION DATA: Convert per-100g values to per-serving
 *
 * Problem: All nutrition values are stored per 100g but labeled with serving size.
 * Fix: multiply each value by (serving_size_g / 100) to get per-serving values.
 */
import { readFileSync, writeFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');

const NUTRITION_STORES = [
  'Aldi', 'Central_Market', 'Costco', 'Fiesta_Mart', 'H-E-B',
  'H_Mart', 'Sams_Club', 'Sprouts', 'Target', 'Trader_Joes',
  'Walmart', 'Whole_Foods'
];

const NUTRITION_FIELDS = ['Calories', 'Fat (g)', 'Carbs (g)', 'Protein (g)', 'Sugar (g)', 'Sodium (mg)', 'Fiber (g)'];

function parseServingGrams(servingSize) {
  if (!servingSize) return null;
  const s = servingSize.trim().toLowerCase();
  // "30 g", "30g", "30 ml", "30ml", "60 GRM", "28 MG" (likely means g)
  const match = s.match(/^([\d.]+)\s*(g|ml|grm|gram|grams|milliliters?|mg)?$/i);
  if (match) {
    const val = parseFloat(match[1]);
    const unit = (match[2] || '').toLowerCase();
    // "28 MG" in serving context almost certainly means grams (mg serving sizes don't exist)
    // bare number with no unit: treat as grams if reasonable (5-500g range)
    if (unit === 'mg') return val; // likely mislabeled grams
    if (!unit && val >= 5 && val <= 500) return val; // bare number = grams
    if (unit === 'g' || unit === 'grm' || unit === 'gram' || unit === 'grams' || unit === 'ml' || unit.startsWith('milliliter')) return val;
    return val >= 5 && val <= 500 ? val : null;
  }
  // "1 cup (240g)" pattern
  const paren = s.match(/\(([\d.]+)\s*(g|ml)\)/i);
  if (paren) return parseFloat(paren[1]);
  return null;
}

let totalFixed = 0;
let totalSkipped = 0;
let totalAlreadyCorrect = 0;

for (const store of NUTRITION_STORES) {
  const file = path.join(DATA_DIR, `${store}.csv`);
  if (!existsSync(file)) { console.log(`SKIP: ${store}.csv not found`); continue; }

  const raw = readFileSync(file, 'utf8');
  const rows = parse(raw, { columns: true, skip_empty_lines: true, relax_quotes: true, relax_column_count: true });

  let fixed = 0, skipped = 0, alreadyOk = 0;

  for (const row of rows) {
    const servingG = parseServingGrams(row['Serving Size']);
    const cal = parseFloat(row['Calories']);

    if (!servingG || servingG <= 0 || isNaN(cal) || cal === 0) {
      skipped++;
      continue;
    }

    // Heuristic: if calories per 100g is way higher than expected per serving, it's per-100g
    // A serving of 30g with 600cal is clearly per-100g (would be 180 per serving)
    // A serving of 100g with 200cal could be either — but 100g serving = same value
    if (servingG >= 95 && servingG <= 105) {
      // ~100g serving — values are already correct either way
      alreadyOk++;
      continue;
    }

    const factor = servingG / 100;

    // Sanity check: if factor would make calories < 1, something is wrong
    if (cal * factor < 0.5 && cal > 0) {
      skipped++;
      continue;
    }

    for (const field of NUTRITION_FIELDS) {
      const val = parseFloat(row[field]);
      if (!isNaN(val) && val !== 0) {
        row[field] = String(Math.round(val * factor * 100) / 100);
      }
    }
    fixed++;
  }

  // Write back
  if (fixed > 0) {
    const columns = Object.keys(rows[0]);
    const header = columns.join(',');
    const lines = rows.map(row => {
      return columns.map(col => {
        const val = row[col] || '';
        // Quote if contains comma, quotes, or newline
        if (val.includes(',') || val.includes('"') || val.includes('\n')) {
          return `"${val.replace(/"/g, '""')}"`;
        }
        return val;
      }).join(',');
    });
    writeFileSync(file, [header, ...lines].join('\n') + '\n');
  }

  console.log(`${store}: fixed=${fixed}, skipped=${skipped}, already_ok=${alreadyOk}`);
  totalFixed += fixed;
  totalSkipped += skipped;
  totalAlreadyCorrect += alreadyOk;
}

console.log(`\n=== TOTAL: fixed=${totalFixed}, skipped=${totalSkipped}, already_ok=${totalAlreadyCorrect} ===`);
