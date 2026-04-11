const fs = require('fs');
const path = require('path');

const dir = 'e:/Nixe/hackthecart/import/tallow';
const files = fs.readdirSync(dir).filter(f => f.endsWith('.tl'));

let totalFixed = 0;

for (const file of files) {
  const fp = path.join(dir, file);
  const content = fs.readFileSync(fp, 'utf8');

  // Process character by character to fix unescaped braces inside double-quoted strings
  let result = '';
  let inDoubleString = false;
  let escaped = false;
  let changes = 0;

  for (let i = 0; i < content.length; i++) {
    const ch = content[i];

    if (escaped) {
      result += ch;
      escaped = false;
      continue;
    }

    if (ch === '\\') {
      if (inDoubleString) {
        result += ch;
        escaped = true;
        continue;
      }
      result += ch;
      continue;
    }

    if (ch === '"' && !escaped) {
      inDoubleString = !inDoubleString;
      result += ch;
      continue;
    }

    if (inDoubleString && ch === '{') {
      // Check if this looks like Tallow interpolation (followed by identifier)
      // vs JSON brace (followed by \ or ")
      const next = content[i + 1];
      if (next === '\\' || next === '"' || next === "'") {
        // This is a JSON brace, not interpolation - escape it
        result += '\\{';
        changes++;
        continue;
      }
    }

    if (inDoubleString && ch === '}') {
      // Check if previous content suggests this closes a JSON brace (not interpolation)
      const prev = content[i - 1];
      if (prev === '\\' || prev === '"' || prev === "'") {
        result += '\\}';
        changes++;
        continue;
      }
    }

    result += ch;
  }

  if (changes > 0) {
    fs.writeFileSync(fp, result);
    console.log(`${file}: fixed ${changes} braces`);
    totalFixed += changes;
  }
}

console.log(`\nTotal: ${totalFixed} brace escapes fixed across ${files.length} files`);
