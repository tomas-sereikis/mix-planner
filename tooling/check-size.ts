// No source file may grow past 600 lines: split it instead
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'

const MAX = 600
const files = execFileSync('git', ['ls-files', '-co', '--exclude-standard'], { encoding: 'utf8' })
  .split('\n')
  .filter((f) => existsSync(f) && /\.(rs|ts|css|html)$/.test(f))
const long = files
  .map((file) => ({ file, lines: readFileSync(file, 'utf8').split('\n').length - 1 }))
  .filter(({ lines }) => lines > MAX)
for (const { file, lines } of long) console.error(`${file}: ${lines} lines, the limit is ${MAX}`)
process.exit(long.length ? 1 : 0)
