// The page's view of the core: one small store fed by the core's events, read with useSyncExternalStore.
// Every call goes through the preload bridge (window.turbomc.core.call); nothing here talks to a socket.
import { useSyncExternalStore } from 'react'

export type ServerState = 'stopped' | 'starting' | 'running' | 'stopping'
export interface Server {
  id: string; name: string; software: string; softwareName: string; version: string; state: ServerState
  group: string; path: string; eula: boolean; addons: boolean; imported: boolean
}
export interface Task { task: number; state: 'running' | 'done' | 'failed'; progress?: number; status?: string; error?: string; label?: string }
export interface Line { level: string; text: string }
export interface CoreState { phase: 'connecting' | 'starting' | 'ready' | 'failed'; message: string; dataDir?: string }

/** A failed call: `code` is the core's error text, kept as it came (`eula`, `java:21:...`). */
export class CoreError extends Error { constructor(public code: string) { super(code) } }

export async function call<T = unknown>(method: string, params: Record<string, unknown> = {}): Promise<T> {
  const a = await window.turbomc.core.call(method, params)
  if (!a.ok) throw new CoreError(a.error ?? 'The server manager did not answer.')
  return a.result as T
}

interface State {
  core: CoreState
  servers: Server[]
  loaded: boolean
  tasks: Record<number, Task>
  console: Record<string, Line[]>
  exits: Record<string, { code: number; crashed: boolean } | undefined>
  /** Bumped when the core says mods/plugins changed, so the page can reload them. */
  addonsRev: number
  playit: Record<string, unknown> | null
}

const MAX_LINES = 5000
let state: State = { core: { phase: 'connecting', message: 'Starting…' }, servers: [], loaded: false, tasks: {}, console: {}, exits: {}, addonsRev: 0, playit: null }
const subs = new Set<() => void>()
const set = (patch: Partial<State>) => { state = { ...state, ...patch }; subs.forEach((f) => f()) }
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f) } }

export function useStore<T>(pick: (s: State) => T): T {
  return useSyncExternalStore(subscribe, () => pick(state))
}
export const getState = () => state

export async function refreshServers() {
  try { set({ servers: await call<Server[]>('servers.list'), loaded: true }) } catch { /* the core state shows why */ }
}

/** The saved history followed by whatever arrived live that it does not already end with. */
export function mergeHistory(history: Line[], live: Line[]): Line[] {
  const same = (a: Line, b: Line) => a.level === b.level && a.text === b.text
  let n = Math.min(history.length, live.length)
  while (n > 0 && !live.slice(0, n).every((l, i) => same(l, history[history.length - n + i]))) n--
  return history.concat(live.slice(n))
}

const historyAsked = new Set<string>()
/** Loads a server's saved console once (later lines arrive as events, and some may have before this). */
export async function loadConsole(id: string) {
  if (historyAsked.has(id)) return
  historyAsked.add(id)
  try {
    const history = await call<Line[]>('servers.console', { id, max: MAX_LINES })
    const live = (state.console[id] ?? []).concat(pending[id] ?? [])
    delete pending[id]
    set({ console: { ...state.console, [id]: mergeHistory(history, live).slice(-MAX_LINES) } })
  } catch {
    historyAsked.delete(id)
    set({ console: { ...state.console, [id]: state.console[id] ?? [] } })
  }
}

const taskWaiters = new Map<number, (t: Task) => void>()
/** Resolves when the core reports the task done or failed. */
export function waitTask(task: number, label?: string): Promise<Task> {
  if (label) set({ tasks: { ...state.tasks, [task]: { ...(state.tasks[task] ?? { task, state: 'running' }), label } } })
  const t = state.tasks[task]
  if (t && t.state !== 'running') return Promise.resolve(t)
  return new Promise((res) => taskWaiters.set(task, res))
}

// Console lines come in bursts (a server's startup can print hundreds at once): batch them per frame.
let pending: Record<string, Line[]> = {}
let flushQueued = false
function flushLines() {
  flushQueued = false
  const next = { ...state.console }
  for (const [id, lines] of Object.entries(pending)) {
    const merged = (next[id] ?? []).concat(lines)
    next[id] = merged.length > MAX_LINES ? merged.slice(merged.length - MAX_LINES) : merged
  }
  pending = {}
  set({ console: next })
}

function onEvent(e: Record<string, unknown>) {
  switch (e.event) {
    case 'console.line': {
      const id = String(e.server)
      ;(pending[id] ??= []).push({ level: String(e.level ?? 'info'), text: String(e.text ?? '') })
      if (!flushQueued) { flushQueued = true; requestAnimationFrame(flushLines) }
      break
    }
    case 'server.state': {
      const id = String(e.server), st = String(e.state) as ServerState
      set({ servers: state.servers.map((s) => s.id === id ? { ...s, state: st } : s), exits: st === 'starting' ? { ...state.exits, [id]: undefined } : state.exits })
      break
    }
    case 'server.exited':
      set({ exits: { ...state.exits, [String(e.server)]: { code: Number(e.code), crashed: Boolean(e.crashed) } } })
      break
    case 'servers.changed':
      void refreshServers()
      break
    case 'addons.changed':
      set({ addonsRev: state.addonsRev + 1 })
      break
    case 'playit.changed': {
      const { event: _drop, ...rest } = e
      set({ playit: rest })
      break
    }
    case 'task': {
      const n = Number(e.task)
      const prev = state.tasks[n]
      const t: Task = { ...prev, task: n, state: e.state as Task['state'], progress: (e.progress as number | undefined) ?? prev?.progress, status: (e.status as string | undefined) ?? prev?.status, error: e.error as string | undefined }
      set({ tasks: { ...state.tasks, [n]: t } })
      if (t.state !== 'running') { taskWaiters.get(n)?.(t); taskWaiters.delete(n) }
      break
    }
  }
}

let started = false
export function startCore() {
  if (started) return
  started = true
  window.turbomc.core.onEvent(onEvent)
  window.turbomc.core.onState((s) => {
    set({ core: s })
    if (s.phase === 'ready') void refreshServers()
  })
  void window.turbomc.core.state().then((s) => { set({ core: s }); if (s.phase === 'ready') void refreshServers() })
}

/** Turns the core's start errors into what the page should ask. */
export type StartProblem = { kind: 'eula' } | { kind: 'java'; major: number; text: string } | { kind: 'other'; text: string }
export function startProblem(err: unknown): StartProblem {
  const code = err instanceof CoreError ? err.code : String((err as Error)?.message ?? err)
  if (code === 'eula') return { kind: 'eula' }
  if (code.startsWith('java:')) {
    const rest = code.slice(5), i = rest.indexOf(':')
    return { kind: 'java', major: Number(i < 0 ? 0 : rest.slice(0, i)) || 0, text: i < 0 ? rest : rest.slice(i + 1) }
  }
  return { kind: 'other', text: code }
}

/** Settings that a running server can take at once by a console command, so a change needs no restart. */
export function liveCommand(key: string, value: string): { label: string; command: string } | null {
  const v = value.trim().toLowerCase()
  switch (key) {
    case 'white-list':
      if (v === 'true' || v === 'false') { const w = v === 'true' ? 'on' : 'off'; return { label: `Whitelist ${w}`, command: `whitelist ${w}` } }
      return null
    case 'enforce-whitelist':
      return v === 'true' ? { label: 'Enforce the whitelist', command: 'whitelist reload' } : null
    case 'difficulty': {
      const name = ({ '0': 'peaceful', '1': 'easy', '2': 'normal', '3': 'hard' } as Record<string, string>)[v] ?? (['peaceful', 'easy', 'normal', 'hard'].includes(v) ? v : null)
      return name ? { label: `Difficulty: ${name}`, command: `difficulty ${name}` } : null
    }
    case 'gamemode': {
      const name = ({ '0': 'survival', '1': 'creative', '2': 'adventure', '3': 'spectator' } as Record<string, string>)[v] ?? (['survival', 'creative', 'adventure', 'spectator'].includes(v) ? v : null)
      return name ? { label: `Default game mode: ${name}`, command: `defaultgamemode ${name}` } : null
    }
  }
  return null
}

export const STATE_WORDS: Record<ServerState, string> = { stopped: 'Stopped', starting: 'Starting', running: 'Running', stopping: 'Stopping' }
export const STATE_TONE: Record<ServerState, string> = { stopped: 'var(--muted)', starting: 'var(--warn)', running: 'var(--good)', stopping: 'var(--warn)' }
