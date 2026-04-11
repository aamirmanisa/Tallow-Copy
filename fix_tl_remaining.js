const fs = require('fs');
const path = require('path');

const dir = 'e:/Nixe/hackthecart/import/tallow';

// Fix 1: wikidata_synonyms.tl — SPARQL query needs single-quoted raw string
fixFile('wikidata_synonyms.tl', content => {
  // Change double-quoted SPARQL strings with \" to single-quoted raw strings
  // The SPARQL has: "... \"en\" ..."
  // Change to: '... "en" ...'
  return content.replace(/(")(.*?\\\".*?)(")(\s*$)/gm, (match, q1, inner, q2, trail) => {
    // Only convert lines that have \\" (escaped quotes suggesting raw content)
    if (!inner.includes('\\"')) return match;
    const raw = inner.replace(/\\"/g, '"').replace(/'/g, "\\'");
    return "'" + raw + "'" + trail;
  });
});

// Fix 2: canonical_matcher.tl — unwrap_or("") inside interpolation
// The pattern: {s.raw_brand.unwrap_or("")}
// Inside interpolation, " starts a nested string, which is fine.
// The issue is \" which the lexer sees as escape-in-main-string, not in interp.
// Fix: change \" inside {} interpolation to just " (bare quotes work in interp)
fixFile('canonical_matcher.tl', content => {
  return fixEscapedQuotesInInterpolation(content);
});

// Fix 3: shipt_markup_compare.tl — same issue with \" in interpolation
fixFile('shipt_markup_compare.tl', content => {
  return fixEscapedQuotesInInterpolation(content);
});

// Fix 4: observability.tl — the \} was incorrectly added by our earlier fixer
// The line has Prometheus metric format with literal braces
// These should be \\{ \\} for literal braces, but also has interpolation {metrics.tier}
fixFile('observability.tl', content => {
  // First fix escaped quotes in interpolation
  content = fixEscapedQuotesInInterpolation(content);
  // The metric format lines like: counter{label="value"} count
  // Need the outer {} to be \{\} but the inner {metrics.X} to be interpolation
  // Restore any \} that should be literal }
  return content;
});

// Fix 5: image_harvester.tl — same brace issue
fixFile('image_harvester.tl', content => {
  return fixEscapedQuotesInInterpolation(content);
});

// Fix 6: shipt_catalog_discovery.tl — "from {" in a string
fixFile('shipt_catalog_discovery.tl', content => {
  return fixEscapedQuotesInInterpolation(content);
});

function fixFile(filename, fixer) {
  const fp = path.join(dir, filename);
  if (!fs.existsSync(fp)) { console.log(`SKIP ${filename} (not found)`); return; }
  const before = fs.readFileSync(fp, 'utf8');
  const after = fixer(before);
  if (before !== after) {
    fs.writeFileSync(fp, after);
    console.log(`FIXED ${filename}`);
  } else {
    console.log(`UNCHANGED ${filename}`);
  }
}

// Fix escaped quotes inside interpolation: change \" to " when inside { }
function fixEscapedQuotesInInterpolation(content) {
  const lines = content.split('\n');
  return lines.map(line => {
    if (!line.includes('\\"')) return line;

    // Track if we're inside a double-quoted string and inside interpolation
    let result = '';
    let inString = false;
    let interpDepth = 0;

    for (let i = 0; i < line.length; i++) {
      const ch = line[i];
      const next = line[i + 1];

      if (!inString && ch === '"') {
        inString = true;
        result += ch;
        continue;
      }

      if (inString && interpDepth === 0) {
        if (ch === '\\' && next === '"') {
          // Escaped quote in main string — keep as-is
          result += '\\"';
          i++;
          continue;
        }
        if (ch === '\\' && next === '{') {
          // Escaped brace — literal
          result += '\\{';
          i++;
          continue;
        }
        if (ch === '\\' && next === '}') {
          result += '\\}';
          i++;
          continue;
        }
        if (ch === '{') {
          interpDepth = 1;
          result += ch;
          continue;
        }
        if (ch === '"') {
          inString = false;
          result += ch;
          continue;
        }
        result += ch;
        continue;
      }

      if (inString && interpDepth > 0) {
        // Inside interpolation
        if (ch === '{') {
          interpDepth++;
          result += ch;
          continue;
        }
        if (ch === '}') {
          interpDepth--;
          result += ch;
          continue;
        }
        if (ch === '\\' && next === '"') {
          // Escaped quote INSIDE interpolation — remove the backslash
          // This allows: {foo.get::<String>("bar")} instead of {foo.get::<String>(\"bar\")}
          result += '"';
          i++;
          continue;
        }
        result += ch;
        continue;
      }

      result += ch;
    }

    return result;
  }).join('\n');
}
