const fs = require('fs');
const path = require('path');
const dir = 'e:/Nixe/hackthecart/import/tallow';

// Fix all remaining string brace/escape issues across .tl files
const files = fs.readdirSync(dir).filter(f => f.endsWith('.tl'));
let totalFixes = 0;

for (const file of files) {
  const fp = path.join(dir, file);
  const content = fs.readFileSync(fp, 'utf8');
  let result = '';
  let fixes = 0;

  // Process character by character
  let inDoubleString = false;
  let interpDepth = 0;
  let i = 0;

  while (i < content.length) {
    const ch = content[i];
    const next = i + 1 < content.length ? content[i + 1] : '';
    const prev = i > 0 ? content[i - 1] : '';

    // Track string state
    if (!inDoubleString && ch === '"' && prev !== '\\') {
      inDoubleString = true;
      interpDepth = 0;
      result += ch;
      i++;
      continue;
    }

    if (inDoubleString && interpDepth === 0) {
      // Inside string, not in interpolation
      if (ch === '\\' && next === '"') {
        // Escaped quote — keep
        result += '\\"';
        i += 2;
        continue;
      }
      if (ch === '\\' && next === '{') {
        // Already escaped brace — keep
        result += '\\{';
        i += 2;
        continue;
      }
      if (ch === '\\' && next === '}') {
        result += '\\}';
        i += 2;
        continue;
      }
      if (ch === '\\' && (next === 'n' || next === 't' || next === 'r' || next === '\\' || next === '0')) {
        result += ch + next;
        i += 2;
        continue;
      }
      if (ch === '"') {
        // End of string
        inDoubleString = false;
        result += ch;
        i++;
        continue;
      }
      if (ch === '{') {
        // Check if this looks like interpolation (followed by valid identifier start)
        // vs literal brace (followed by \" or other non-ident chars)
        if (next === '\\' || next === '"' || next === "'" || next === '\n' || next === '\r') {
          // Literal brace — escape it
          result += '\\{';
          fixes++;
          i++;
          continue;
        }
        // Check if this is a struct literal or JSON inside a log string
        // Look ahead: if we see `key:` or `key=` pattern, it might be a struct/JSON literal
        // that should be interpolation. Let it be interpolation.
        interpDepth = 1;
        result += ch;
        i++;
        continue;
      }
      if (ch === '}') {
        // Unexpected } outside interpolation — escape it
        result += '\\}';
        fixes++;
        i++;
        continue;
      }
      result += ch;
      i++;
      continue;
    }

    if (inDoubleString && interpDepth > 0) {
      // Inside interpolation
      if (ch === '{') {
        interpDepth++;
        result += ch;
        i++;
        continue;
      }
      if (ch === '}') {
        interpDepth--;
        result += ch;
        i++;
        continue;
      }
      if (ch === '\\' && next === '"') {
        // \" inside interpolation — remove backslash, let " be a string delimiter
        result += '"';
        fixes++;
        i += 2;
        continue;
      }
      if (ch === '"') {
        // Start of nested string inside interpolation — track it
        // Scan ahead to find the closing quote
        result += ch;
        i++;
        // Scan the nested string
        while (i < content.length) {
          const nc = content[i];
          if (nc === '\\' && i + 1 < content.length) {
            result += nc + content[i + 1];
            i += 2;
            continue;
          }
          if (nc === '"') {
            result += nc;
            i++;
            break;
          }
          result += nc;
          i++;
        }
        continue;
      }
      result += ch;
      i++;
      continue;
    }

    // Outside any string
    if (ch === '\\' && next === '"') {
      // Stray escaped quote outside string — this is likely a raw string that should use single quotes
      // Convert to single-quoted string
      // Actually, just leave it and let the lexer handle it
      result += ch;
      i++;
      continue;
    }

    result += ch;
    i++;
  }

  if (fixes > 0) {
    fs.writeFileSync(fp, result);
    console.log(`${file}: ${fixes} fixes`);
    totalFixes += fixes;
  }
}

console.log(`\nTotal: ${totalFixes} fixes across ${files.length} files`);
