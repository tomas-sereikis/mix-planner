import { type ChildProcess, spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const SERVER = join(import.meta.dirname, '../../../src-tauri/target/debug/dev-server')

/** The app's own backend over HTTP, with an empty data folder of its own */
export class Backend {
  readonly url: string
  readonly #data = mkdtempSync(join(tmpdir(), 'mix-qa-'))
  readonly #process: ChildProcess

  constructor(port: number) {
    this.url = `http://127.0.0.1:${port}/`
    this.#process = spawn(SERVER, [String(port)], {
      env: { ...process.env, MIXPLANNER_DATA: this.#data },
      stdio: ['ignore', 'pipe', 'inherit'],
    })
  }
  ready(): Promise<void> {
    return new Promise((resolve, reject) => {
      this.#process.stdout?.once('data', () => resolve())
      this.#process.once('exit', (code) => reject(new Error(`the server stopped: ${code}`)))
    })
  }
  async stop(): Promise<void> {
    // It may still be writing
    const gone = once(this.#process, 'exit')
    this.#process.kill()
    await gone
    rmSync(this.#data, { recursive: true, force: true })
  }
  /** Names of the files in one of its folders */
  files(folder: string): string[] {
    return readdirSync(join(this.#data, folder)).filter((f) => f.endsWith('.json'))
  }
}
