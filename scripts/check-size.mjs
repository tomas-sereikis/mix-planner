// No source file may grow past 600 lines: split it instead
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
const MAX = 600;
const files = execFileSync('git', ['ls-files', '-co', '--exclude-standard'], { encoding: 'utf8' })
  .split('\n')
  .filter(f => /\.(rs|js|mjs|css|html)$/.test(f));
const long = files.map(f => [f, readFileSync(f, 'utf8').split('\n').length - 1]).filter(([, n]) => n > MAX);
long.forEach(([f, n]) => console.error(`${f}: ${n} lines, the limit is ${MAX}`));
process.exit(long.length ? 1 : 0);
