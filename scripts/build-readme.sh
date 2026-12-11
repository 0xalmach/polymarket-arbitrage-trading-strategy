#!/usr/bin/env bash
# Regenerates README.md from docs/README.template.md using real program output,
# so every log in the README is reproducible with `cargo run` / `cargo test`.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
for n in 1 2 3 4 5; do cargo run -q --release -- "$n" > "$tmp/log$n.txt"; done
cargo test --release -- --test-threads=1 2>&1 \
  | sed -E 's/^ *Running (unittests )?([^ ]+).*/\n# \2/' \
  | grep -E '^(# |test |$)' | grep -vE '^test result: ok. 0 passed' | cat -s > "$tmp/tests.txt"
count=$(cargo test --release 2>&1 | grep -E '^test result' | awk '{s+=$4} END{print s}')
node - "$tmp" "$count" <<'JS'
const fs = require('fs');
const [dir, count] = process.argv.slice(2);
let s = fs.readFileSync('docs/README.template.md', 'utf8');
for (let n = 1; n <= 5; n++) s = s.replace(`{{LOG${n}}}`, fs.readFileSync(`${dir}/log${n}.txt`, 'utf8').trimEnd());
s = s.replace('{{TESTLOG}}', fs.readFileSync(`${dir}/tests.txt`, 'utf8')
  .replace(/\\/g, '/')
  .replace(/# src\/main\.rs\n+/, '')
  .trim());
s = s.replaceAll('{{TEST_COUNT}}', count);
fs.writeFileSync('README.md', s);
JS
rm -rf "$tmp"
echo "README.md regenerated ($count tests)"
