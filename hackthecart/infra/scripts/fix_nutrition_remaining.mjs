/**
 * Fix remaining products that still have per-100g values.
 * These have serving sizes like "28 GRM", "60 GRM", "28 MG" etc.
 * that the first fix pass didn't handle.
 */
import { readFileSync, writeFileSync, existsSync } from 'fs';
import { parse } from 'csv-parse/sync';
import path from 'path';

const DATA_DIR = path.resolve(import.meta.dirname, '../../data/csv');

const STORES = [
  'Aldi', 'Central_Market', 'Costco', 'Fiesta_Mart', 'H-E-B',
  'H_Mart', 'Sams_Club', 'Sprouts', 'Target', 'Trader_Joes',
  'Walmart', 'Whole_Foods'
];

const NUTRITION_FIELDS = ['Calories', 'Fat (g)', 'Carbs (g)', 'Protein (g)', 'Sugar (g)', 'Sodium (mg)', 'Fiber (g)'];

function parseServingGrams(s) {
  if (!s) return null;
  s = s.trim();
  // "28 GRM", "60 GRM", "28 MG" (in serving context = grams)
  const m = s.match(/^([\d.]+)\s*(GRM|MG|grm|mg)$/i);
  if (m) return parseFloat(m[1]);
  // bare number
  const bare = s.match(/^([\d.]+)$/);
  if (bare) { const v = parseFloat(bare[1]); return (v >= 5 && v <= 500) ? v : null; }
  return null;
}

// Heuristic to detect per-100g: if cal/100g ratio is suspiciously round
function looksLikePer100g(cal, servG) {
  if (!servG || servG <= 0 || servG >= 95) return false;
  // If calories seem too high for the serving size
  // e.g., 500 cal for 28g serving is 17.8 cal/g — very high, likely per 100g
  const calPerG = cal / servG;
  const calPer100g = cal; // if it IS per 100g
  const calPerServing = cal * servG / 100; // what it should be if per-serving
  // If cal/g > 5 and serving < 50g, almost certainly per-100g
  if (calPerG > 5 && servG < 60) return true;
  // If the value divided by (100/servG) gives a reasonable per-serving cal
  if (calPerServing > 5 && calPerServing < 800) return true;
  return false;
}

let totalFixed = 0;

for (const store of STORES) {
  const file = path.join(DATA_DIR, `${store}.csv`);
  if (!existsSync(file)) continue;

  const raw = readFileSync(file, 'utf8');
  const rows = parse(raw, { columns: true, skip_empty_lines: true, relax_quotes: true, relax_column_count: true });
  let fixed = 0;

  for (const row of rows) {
    const servStr = (row['Serving Size'] || '').trim();
    const cal = parseFloat(row['Calories']);
    if (!servStr || isNaN(cal) || cal === 0) continue;

    const servG = parseServingGrams(servStr);
    if (!servG || servG <= 0) continue;
    if (servG >= 95 && servG <= 105) continue; // 100g serving = already correct

    // Only fix if it looks like per-100g data
    if (!looksLikePer100g(cal, servG)) continue;

    const factor = servG / 100;
    for (const field of NUTRITION_FIELDS) {
      const val = parseFloat(row[field]);
      if (!isNaN(val) && val !== 0) {
        row[field] = String(Math.round(val * factor * 100) / 100);
      }
    }
    fixed++;
  }

  if (fixed > 0) {
    const columns = Object.keys(rows[0]);
    const header = columns.join(',');
    const lines = rows.map(row => {
      return columns.map(col => {
        const val = row[col] || '';
        if (val.includes(',') || val.includes('"') || val.includes('\n')) {
          return `"${val.replace(/"/g, '""')}"`;
        }
        return val;
      }).join(',');
    });
    writeFileSync(file, [header, ...lines].join('\n') + '\n');
  }

  if (fixed > 0) console.log(`${store}: fixed ${fixed} remaining per-100g products`);
  totalFixed += fixed;
}

console.log(`\nTotal additional fixes: ${totalFixed}`);
