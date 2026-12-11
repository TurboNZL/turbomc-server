import { lazy, Suspense, useEffect, useState } from 'react'
import { WindowFrame } from './components/WindowFrame'
import { Icon } from './components/Icon'
import { startCore, useStore, refreshServers, STATE_TONE, STATE_WORDS, type Server } from './lib/core'
import { ServerView } from './pages/ServerView'
import { ImportDialog } from './dialogs/ImportDialog'
import { NewServerDialog } from './dialogs/NewServerDialog'
import { splashDone } from './lib/splash'

// Rarely opened pages load on first use, so the first screen parses less script.
const LookPage = lazy(() => import('./pages/Look').then((m) => ({ default: m.LookPage })))
const AboutPage = lazy(() => import('./pages/Look').then((m) => ({ default: m.AboutPage })))

type View = { kind: 'server'; id: string; start?: boolean } | { kind: 'look' } | { kind: 'about' } | { kind: 'welcome' }
const LAST = 'turbomc.lastServer'

export function App() {
  useEffect(startCore, [])
  const core = useStore((s) => s.core)
  const servers = useStore((s) => s.servers)
  const loaded = useStore((s) => s.loaded)
  const [view, setView] = useState<View>({ kind: 'welcome' })
  const [dialog, setDialog] = useState<null | { kind: 'import'; path?: string } | { kind: 'new' }>(null)
  const [dragging, setDragging] = useState(false)

  // the splash goes once there is something real to show: the list, or why there is none
  useEffect(() => { if (loaded || core.phase === 'failed') splashDone() }, [loaded, core.phase])
  // a slow first start (the core launching) says so on the splash, then shows the window anyway
  useEffect(() => {
    const say = document.getElementById('splash-say')
    if (say) say.textContent = core.phase === 'starting' ? 'Starting the server manager…' : core.phase === 'connecting' ? 'Starting…' : ''
    const t = setTimeout(splashDone, 4000)
    return () => clearTimeout(t)
  }, [core.phase])

  // open the server used last time, or the first one
  useEffect(() => {
    if (!loaded || view.kind !== 'welcome' || !servers.length) return
    const last = localStorage.getItem(LAST)
    setView({ kind: 'server', id: servers.find((s) => s.id === last)?.id ?? servers[0].id })
  }, [loaded, servers, view.kind])
  useEffect(() => { if (view.kind === 'server') localStorage.setItem(LAST, view.id) }, [view])
  // a deleted server falls back to the list
  useEffect(() => { if (loaded && view.kind === 'server' && !servers.some((s) => s.id === view.id)) setView({ kind: 'welcome' }) }, [servers, loaded, view])

  // a folder dropped anywhere on the window opens the import with that folder
  useEffect(() => {
    let depth = 0
    const has = (e: DragEvent) => Array.from(e.dataTransfer?.types ?? []).includes('Files')
    const enter = (e: DragEvent) => { if (!has(e)) return; e.preventDefault(); depth++; setDragging(true) }
    const leave = (e: DragEvent) => { if (!has(e)) return; depth = Math.max(0, depth - 1); if (!depth) setDragging(false) }
    const over = (e: DragEvent) => { if (has(e)) e.preventDefault() }
    const drop = (e: DragEvent) => {
      if (!has(e)) return
      e.preventDefault(); depth = 0; setDragging(false)
      const f = e.dataTransfer?.files?.[0]
      if (f) setDialog({ kind: 'import', path: window.turbomc.pathOf(f) })
    }
    window.addEventListener('dragenter', enter); window.addEventListener('dragleave', leave); window.addEventListener('dragover', over); window.addEventListener('drop', drop)
    return () => { window.removeEventListener('dragenter', enter); window.removeEventListener('dragleave', leave); window.removeEventListener('dragover', over); window.removeEventListener('drop', drop) }
  }, [])

  const groups = groupServers(servers)
  const current = view.kind === 'server' ? servers.find((s) => s.id === view.id) : undefined

  return (
    <div className="flex h-full flex-col">
      <WindowFrame />
      <div className="flex min-h-0 flex-1">
        <nav className="bt-side bt-shell flex w-60 shrink-0 flex-col gap-1 p-3" aria-label="Servers">
          <div className="flex items-center gap-2 px-2 py-2 font-bold"><img src="./icon.svg" alt="" width={22} height={22} />TurboMC Server</div>
          <div className="flex gap-1.5 px-1 pb-2">
            <button className="btn btn-accent flex flex-1 items-center justify-center gap-1.5 px-2 py-1.5 text-sm" disabled={core.phase !== 'ready'} onClick={() => setDialog({ kind: 'import' })}><Icon name="download" size={15} />Import</button>
            <button className="btn flex flex-1 items-center justify-center gap-1.5 px-2 py-1.5 text-sm" disabled={core.phase !== 'ready'} onClick={() => setDialog({ kind: 'new' })}><Icon name="plus" size={15} />New</button>
          </div>
          <div className="min-h-0 flex-1 space-y-0.5 overflow-y-auto">
            {groups.map(([group, list]) => (
              <div key={group || '-'} className="space-y-0.5">
                {group && <div className="px-3 pb-0.5 pt-2 text-xs font-semibold uppercase tracking-wider text-muted">{group}</div>}
                {list.map((s) => (
                  <button key={s.id} className="bt-nav flex w-full items-center gap-2.5 px-3 py-2 text-left" aria-current={view.kind === 'server' && view.id === s.id ? 'page' : undefined} onClick={() => setView({ kind: 'server', id: s.id })}>
                    <span className={'state-dot ' + (s.state === 'starting' || s.state === 'stopping' ? 'is-busy' : '')} style={{ background: `hsl(${STATE_TONE[s.state]})` }} title={STATE_WORDS[s.state]} />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-sm font-medium">{s.name}</span>
                      <span className="block truncate text-xs text-muted">{s.softwareName} {s.version}</span>
                    </span>
                  </button>
                ))}
              </div>
            ))}
          </div>
          <div className="space-y-0.5 border-t border-line pt-2">
            <button className="bt-nav flex w-full items-center gap-2.5 px-3 py-2 text-left text-sm" aria-current={view.kind === 'look' ? 'page' : undefined} onClick={() => setView({ kind: 'look' })}><Icon name="palette" size={16} />Look</button>
            <button className="bt-nav flex w-full items-center gap-2.5 px-3 py-2 text-left text-sm" aria-current={view.kind === 'about' ? 'page' : undefined} onClick={() => setView({ kind: 'about' })}><Icon name="info" size={16} />About and updates</button>
          </div>
        </nav>
        <main className="min-w-0 flex-1 overflow-hidden">
          {core.phase !== 'ready' && view.kind !== 'look' && view.kind !== 'about' ? <CoreStatus /> :
            current ? <ServerView key={current.id} server={current} autoStart={view.kind === 'server' && !!view.start} /> :
            view.kind === 'look' ? <Suspense fallback={null}><div className="h-full overflow-y-auto"><LookPage /></div></Suspense> :
            view.kind === 'about' ? <Suspense fallback={null}><div className="h-full overflow-y-auto"><AboutPage /></div></Suspense> :
            <Welcome onImport={() => setDialog({ kind: 'import' })} onNew={() => setDialog({ kind: 'new' })} loaded={loaded} />}
        </main>
      </div>
      {dialog?.kind === 'import' && <ImportDialog initialPath={dialog.path} onClose={() => setDialog(null)} onDone={(id, start) => { setDialog(null); if (id) setView({ kind: 'server', id, start }) }} />}
      {dialog?.kind === 'new' && <NewServerDialog onClose={() => setDialog(null)} onDone={(id) => { setDialog(null); if (id) setView({ kind: 'server', id }) }} />}
      {dragging && <div className="drop-cover fade-in"><div className="card flex items-center gap-3 px-6 py-5 text-lg font-semibold"><Icon name="download" size={22} />Drop a server folder to import it</div></div>}
    </div>
  )
}

function groupServers(list: Server[]): [string, Server[]][] {
  const map = new Map<string, Server[]>()
  for (const s of [...list].sort((a, b) => a.name.localeCompare(b.name))) {
    const g = s.group ?? ''
    if (!map.has(g)) map.set(g, [])
    map.get(g)!.push(s)
  }
  return [...map.entries()].sort((a, b) => (a[0] === '' ? -1 : b[0] === '' ? 1 : a[0].localeCompare(b[0])))
}

function CoreStatus() {
  const core = useStore((s) => s.core)
  return (
    <div className="grid h-full place-items-center p-8">
      <div className="card max-w-lg space-y-3 p-6 text-center fade-in">
        <img src="./icon.svg" alt="" width={56} height={56} className="mx-auto" />
        {core.phase === 'failed' ? (
          <>
            <h1 className="text-lg font-semibold">The server manager did not start</h1>
            <p className="whitespace-pre-wrap text-left text-sm text-muted">{core.message}</p>
            <button className="btn btn-accent px-4 py-1.5" onClick={() => void window.turbomc.core.retry()}>Try again</button>
          </>
        ) : (
          <>
            <h1 className="text-lg font-semibold">{core.phase === 'starting' ? 'Starting the server manager…' : 'Connecting…'}</h1>
            <p className="text-sm text-muted">{core.message}</p>
          </>
        )}
      </div>
    </div>
  )
}

function Welcome({ onImport, onNew, loaded }: { onImport: () => void; onNew: () => void; loaded: boolean }) {
  if (!loaded) return null
  return (
    <div className="grid h-full place-items-center overflow-y-auto p-8">
      <div className="max-w-xl space-y-5 text-center fade-in">
        <img src="./icon.svg" alt="" width={84} height={84} className="mx-auto" />
        <div>
          <h1 className="text-2xl font-bold">Your Minecraft servers, in one place</h1>
          <p className="mt-1 text-muted">Bring in a server folder you already have, or make a new one. Each server keeps its own folder; nothing is copied.</p>
        </div>
        <div className="flex justify-center gap-2">
          <button className="btn btn-accent flex items-center gap-2 px-4 py-2" onClick={onImport}><Icon name="download" size={16} />Import a server folder</button>
          <button className="btn flex items-center gap-2 px-4 py-2" onClick={onNew}><Icon name="plus" size={16} />New server</button>
        </div>
        <p className="text-xs text-muted">You can also drop a server folder onto this window.</p>
        <button className="text-xs text-muted underline" onClick={() => void refreshServers()}>Refresh the list</button>
      </div>
    </div>
  )
}
