const fs = require('fs');

// Restore from git first
require('child_process').execSync('cd e:/Nixe && git checkout -- hackthecart/import/tallow/store_sources.tl');

const content = fs.readFileSync('e:/Nixe/hackthecart/import/tallow/store_sources.tl', 'utf8');
const lines = content.split('\n');

const fixed = lines.map(line => {
  if (!line.includes('selector_chain:')) return line;

  // Match: selector_chain:  "...",
  const idx1 = line.indexOf('"');
  const idx2 = line.lastIndexOf('"');
  if (idx1 === -1 || idx1 === idx2) return line;

  const prefix = line.substring(0, idx1 + 1);
  const inner = line.substring(idx1 + 1, idx2);
  const suffix = line.substring(idx2);

  // Replace unescaped { with \{ and unescaped } with \}
  let result = '';
  for (let i = 0; i < inner.length; i++) {
    const ch = inner[i];
    const prev = i > 0 ? inner[i-1] : '';
    if (ch === '{' && prev !== '\\') {
      result += '\\{';
    } else if (ch === '}' && prev !== '\\') {
      result += '\\}';
    } else {
      result += ch;
    }
  }

  return prefix + result + suffix;
});

fs.writeFileSync('e:/Nixe/hackthecart/import/tallow/store_sources.tl', fixed.join('\n'));

// Verify
const check = fs.readFileSync('e:/Nixe/hackthecart/import/tallow/store_sources.tl', 'utf8');
const sample = check.split('\n').find(l => l.includes('selector_chain'));
console.log('Fixed:', sample.trim().substring(0, 100));

// Check hex of the braces
const si = check.indexOf('\\{');
if (si !== -1) {
  console.log('Found \\{ at position', si, '- bytes:',
    check.charCodeAt(si).toString(16), check.charCodeAt(si+1).toString(16));
}
