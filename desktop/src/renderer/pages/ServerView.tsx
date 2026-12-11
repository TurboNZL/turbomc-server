import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { call, loadConsole, useStore, STATE_TONE, STATE_WORDS, type Server } from '../lib/core'
import { Icon, type IconName } from '../components/Icon'
import { useStart } from '../components/StartFlow'
import { Chip, Message } from '../ui'

// Everything but the console loads on first use.
const Manage = lazy(() => import('./Manage'))

type Tab = 'console' | 'settings' | 'properties' | 'addons' | 'worlds' | 'backups' | 'network' | 'version' | 'disk' | 'notes'
const TABS: [Tab, string, IconName][] = [
  ['console', 'Console', 'terminal'], ['settings', 'Memory', 'cpu'], ['properties', 'Properties', 'settings'], ['addons', 'Mods and plugins', 'puzzle'],
  ['worlds', 'Worlds', 'map'], ['backups', 'Backups', 'history'], ['network', 'Network', 'globe'], ['version', 'Version', 'layers'],
  ['disk', 'Disk space', 'drive'], ['notes', 'Notes', 'notes'],
]

export function ServerView({ server, autoStart }: { server: Server; autoStart?: boolean }) {
  const [tab, setTab] = useState<Tab>('console')
  const { start, busy, dialog } = useStart(server.id, server.name)
  const exit = useStore((s) => s.exits[server.id])
  const [restarting, setRestarting] = useState(false)
  const running = server.state !== 'stopped'

  // a server just imported to test it starts once, here, so its questions show on its page
  useEffect(() => { if (autoStart && server.state === 'stopped') void start() }, [autoStart])
  // restart = stop, wait for it to stop, start
  useEffect(() => { if (restarting && server.state === 'stopped') { setRestarting(false); void start() } }, [restarting, server.state])

  const tabs = TABS.filter(([t]) => t !== 'addons' || server.addons)
  return (
    <div className="flex h-full flex-col">
      <header className="flex flex-wrap items-center gap-3 border-b border-line px-5 py-3">
        <div className="min-w-0 flex-1">
          <h1 className="flex items-center gap-2 truncate text-xl font-bold">{server.name}</h1>
          <div className="mt-0.5 flex flex-wrap items-center gap-2 text-sm text-muted">
            <span className="inline-flex items-center gap-1.5"><span className={'state-dot ' + (server.state === 'starting' || server.state === 'stopping' ? 'is-busy' : '')} style={{ background: `hsl(${STATE_TONE[server.state]})` }} />{STATE_WORDS[server.state]}</span>
            <Chip>{server.softwareName} {server.version}</Chip>
          </div>
        </div>
        <div className="flex flex-wrap gap-1.5">
          {!running && <button className="btn btn-accent flex items-center gap-1.5 px-3 py-1.5" disabled={busy} onClick={() => { setTab('console'); void start() }}><Icon name="play" size={14} />Start</button>}
          {server.state === 'running' && <button className="btn flex items-center gap-1.5 px-3 py-1.5" onClick={() => { setRestarting(true); void call('servers.stop', { id: server.id }) }}><Icon name="refresh" size={14} />Restart</button>}
          {(server.state === 'running' || server.state === 'starting') && <button className="btn flex items-center gap-1.5 px-3 py-1.5" onClick={() => void call('servers.stop', { id: server.id })}><Icon name="stop" size={14} />Stop</button>}
          {server.state === 'stopping' && <button className="btn flex items-center gap-1.5 px-3 py-1.5" title="Ends the server at once, without saving" onClick={() => void call('servers.kill', { id: server.id })}><Icon name="x" size={14} />Force stop</button>}
          <button className="btn flex items-center gap-1.5 px-3 py-1.5" title="Open the server's folder" onClick={() => void window.turbomc.openFolder(server.path)}><Icon name="folder" size={14} />Folder</button>
        </div>
      </header>
      <div className="no-scrollbar flex gap-1 overflow-x-auto border-b border-line px-3 py-1.5" role="tablist" aria-label="Server">
        {tabs.map(([t, label, icon]) => (
          <button key={t} role="tab" aria-selected={tab === t} className={'bt-nav flex shrink-0 items-center gap-1.5 whitespace-nowrap px-3 py-1.5 text-sm'} aria-current={tab === t ? 'page' : undefined} onClick={() => setTab(t)}>
            <Icon name={icon} size={14} />{label}
          </button>
        ))}
      </div>
      {exit?.crashed && server.state === 'stopped' && tab === 'console' && (
        <div className="px-5 pt-3"><Message tone="bad">The server stopped unexpectedly (exit code {exit.code}). The last lines of the console usually say why.</Message></div>
      )}
      <div className="min-h-0 flex-1">
        {tab === 'console' ? <ConsolePage server={server} /> : (
          <Suspense fallback={null}><div className="h-full overflow-y-auto"><Manage tab={tab} server={server} /></div></Suspense>
        )}
      </div>
      {dialog}
    </div>
  )
}

function ConsolePage({ server }: { server: Server }) {
  useEffect(() => { void loadConsole(server.id) }, [server.id])
  const lines = useStore((s) => s.console[server.id])
  const box = useRef<HTMLDivElement>(null)
  const stick = useRef(true)
  const [text, setText] = useState('')
  const [history, setHistory] = useState<string[]>([])
  const [hpos, setHpos] = useState(-1)
  const running = server.state === 'running' || server.state === 'starting'

  // stay at the bottom while new lines come, unless the person scrolled up to read
  useLayoutEffect(() => { const el = box.current; if (el && stick.current) el.scrollTop = el.scrollHeight }, [lines])
  const send = () => {
    const t = text.trim().replace(/^\//, '')
    if (!t) return
    void call('servers.command', { id: server.id, text: t })
    setHistory((h) => [t, ...h.filter((x) => x !== t)].slice(0, 50)); setHpos(-1); setText('')
  }
  // only the newest lines are drawn: a long log stays fast
  const shown = (lines ?? []).slice(-1500)
  return (
    <div className="flex h-full flex-col">
      <div ref={box} className="console min-h-0 flex-1 overflow-y-auto py-2" onScroll={(e) => { const el = e.currentTarget; stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40 }}
        role="log" aria-live="off" aria-label="Console">
        {shown.length === 0 && <div className="ln text-muted">{lines ? 'Nothing yet. Press Start, and the server\'s output appears here.' : 'Loading…'}</div>}
        {shown.map((l, i) => <div key={i} className={'ln lv-' + l.level.toLowerCase()}>{l.text}</div>)}
      </div>
      <form className="flex gap-2 border-t border-line p-3" onSubmit={(e) => { e.preventDefault(); send() }}>
        <input className="input mono flex-1 px-3 py-1.5" placeholder={running ? 'Type a command, like list or say hello' : 'Start the server to type commands'} disabled={!running} value={text}
          onChange={(e) => setText(e.target.value)} aria-label="Command"
          onKeyDown={(e) => {
            if (e.key === 'ArrowUp' && history.length) { e.preventDefault(); const p = Math.min(history.length - 1, hpos + 1); setHpos(p); setText(history[p]) }
            if (e.key === 'ArrowDown' && hpos >= 0) { e.preventDefault(); const p = hpos - 1; setHpos(p); setText(p < 0 ? '' : history[p]) }
          }} />
        <button className="btn btn-accent px-4 py-1.5" disabled={!running || !text.trim()}>Send</button>
      </form>
    </div>
  )
}
