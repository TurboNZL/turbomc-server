// The connection to the core (`turbomc-server --serve`): one JSON object per line over a local socket (docs/development/API.md).
// It lives in the main process so the page never waits for it: the window opens at once and this connects alongside.
import { EventEmitter } from 'node:events'
import * as net from 'node:net'
import * as fs from 'node:fs'
import * as os from 'node:os'
import * as path from 'node:path'
import { spawn } from 'node:child_process'

export type CoreState = { phase: 'connecting' | 'starting' | 'ready' | 'failed'; message: string; dataDir?: string }
export type Answer = { ok: boolean; result?: unknown; error?: string }

/** Where the core listens: `$TURBOMC_SOCKET`, else `$XDG_RUNTIME_DIR/turbomc-server.sock`, else `/tmp/turbomc-server-<uid>.sock`. */
export function socketPath(env = process.env): string {
  if (env.TURBOMC_SOCKET) return env.TURBOMC_SOCKET
  if (env.XDG_RUNTIME_DIR) return path.join(env.XDG_RUNTIME_DIR, 'turbomc-server.sock')
  return `/tmp/turbomc-server-${os.userInfo().uid}.sock`
}

/**
 * The core program: `$TURBOMC_CORE`, the packaged layout (`/opt/turbomc-server/window/<electron>` next to `turbomc-server.sh`),
 * a source build (`build/turbomc-server` beside `desktop/`), then the old Qt window's command on the PATH (it takes `--serve` too).
 * Never plain `turbomc-server` from the PATH: in the package that name opens this window.
 */
export function findCore(env = process.env, execPath = process.execPath, appPath = ''): string | null {
  if (env.TURBOMC_CORE) return env.TURBOMC_CORE
  const candidates = [
    path.join(path.dirname(execPath), '..', 'turbomc-server.sh'),
    appPath && path.join(appPath, '..', 'build', 'turbomc-server'),
  ].filter(Boolean) as string[]
  for (const c of candidates) if (isFile(c)) return path.resolve(c)
  for (const dir of (env.PATH ?? '').split(path.delimiter)) {
    const p = path.join(dir, 'turbomc-server-classic')
    if (dir && isFile(p)) return p
  }
  return null
}

function isFile(p: string): boolean {
  try { return fs.statSync(p).isFile() } catch { return false }
}

/** Splits a stream of bytes into lines (a JSON object can arrive in pieces, or several in one chunk). */
export function lineSplitter(onLine: (line: string) => void): (chunk: Buffer | string) => void {
  let rest = ''
  return (chunk) => {
    rest += chunk.toString()
    let i: number
    while ((i = rest.indexOf('\n')) >= 0) {
      const line = rest.slice(0, i).trim()
      rest = rest.slice(i + 1)
      if (line) onLine(line)
    }
  }
}

export class Core extends EventEmitter {
  private sock: net.Socket | null = null
  private nextId = 0
  private pending = new Map<number, (a: Answer) => void>()
  state: CoreState = { phase: 'connecting', message: 'Connecting to the server manager…' }
  private starting: Promise<void> | null = null
  private stderrTail = ''

  constructor(private readonly opts: { appPath?: string } = {}) { super() }

  private setState(s: CoreState) { this.state = s; this.emit('state', s) }

  /** Connects, starting the core first when nothing is listening. Safe to call again after a failure. */
  connect(): Promise<void> {
    if (this.starting) return this.starting
    this.starting = this.doConnect().finally(() => { this.starting = null })
    return this.starting
  }

  private async doConnect(): Promise<void> {
    const where = socketPath()
    this.setState({ phase: 'connecting', message: 'Connecting to the server manager…' })
    let s = await tryConnect(where)
    if (!s) {
      const core = findCore(process.env, process.execPath, this.opts.appPath)
      if (!core) {
        this.setState({ phase: 'failed', message: 'Could not find the TurboMC Server core program. Set TURBOMC_CORE to its path, or reinstall.' })
        return
      }
      this.setState({ phase: 'starting', message: 'Starting the server manager…' })
      let exited: string | null = null
      this.stderrTail = ''
      const child = spawn(core, ['--serve', '--exit-when-idle', ...(process.env.TURBOMC_DATA ? ['-d', process.env.TURBOMC_DATA] : [])], { detached: true, stdio: ['ignore', 'ignore', 'pipe'] })
      child.stderr?.on('data', (d: Buffer) => { this.stderrTail = (this.stderrTail + d.toString()).slice(-4000) })
      child.on('error', (e) => { exited = e.message })
      child.on('exit', (code) => { exited ??= `it stopped with code ${code}` })
      child.unref()
      const deadline = Date.now() + 30000
      while (!s && Date.now() < deadline && !exited) {
        await sleep(120)
        s = await tryConnect(where)
      }
      if (!s) {
        const last = this.stderrTail.split('\n').map((l) => l.trim()).filter((l) => l && !l.startsWith('Picked up')).slice(-3).join('\n')
        this.setState({ phase: 'failed', message: `The server manager did not start${exited ? ` (${exited})` : ' in time'}.${last ? `\n${last}` : ''}` })
        return
      }
      child.stderr?.destroy()
    }
    this.attach(s)
    const hello = await this.call('hello', {})
    const dataDir = hello.ok ? String((hello.result as { dataDir?: string })?.dataDir ?? '') : undefined
    this.setState({ phase: 'ready', message: '', dataDir })
  }

  private attach(s: net.Socket) {
    this.sock = s
    s.on('data', lineSplitter((line) => {
      let v: Record<string, unknown>
      try { v = JSON.parse(line) } catch { return }
      if (typeof v.id === 'number') {
        const done = this.pending.get(v.id)
        this.pending.delete(v.id)
        done?.({ ok: v.ok === true, result: v.result, error: typeof v.error === 'string' ? v.error : '' })
      } else {
        this.emit('event', v)
      }
    }))
    s.on('close', () => {
      if (this.sock !== s) return
      this.sock = null
      for (const done of this.pending.values()) done({ ok: false, error: 'The connection to the server manager was lost.' })
      this.pending.clear()
      this.setState({ phase: 'connecting', message: 'Reconnecting to the server manager…' })
      // the core never quits while a window is connected, so this is a crash or a restart: start it again
      setTimeout(() => { void this.connect() }, 600)
    })
    s.on('error', () => { /* 'close' follows */ })
  }

  /** Sends one request. Answers `{ ok: false }` when there is no connection instead of throwing. */
  call(method: string, params: unknown): Promise<Answer> {
    const s = this.sock
    if (!s) return Promise.resolve({ ok: false, error: this.state.message || 'Not connected to the server manager yet.' })
    const id = ++this.nextId
    return new Promise((resolve) => {
      this.pending.set(id, resolve)
      s.write(JSON.stringify({ id, method, params: params ?? {} }) + '\n')
    })
  }

  close() { this.sock?.destroy(); this.sock = null }
}

function tryConnect(where: string): Promise<net.Socket | null> {
  return new Promise((resolve) => {
    const s = net.createConnection(where)
    s.once('connect', () => { s.removeAllListeners('error'); resolve(s) })
    s.once('error', () => { s.destroy(); resolve(null) })
  })
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))
