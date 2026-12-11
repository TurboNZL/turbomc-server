// The server's pages other than the console. One lazily loaded chunk: none of this is needed for the first screen.
import { useEffect, useState, type ReactNode } from 'react'
import { call, liveCommand, useStore, waitTask, type Server } from '../lib/core'
import { Card, Chip, Dialog, Field, Message, Progress, errText, plural, size } from '../ui'
import { Icon } from '../components/Icon'

type Tab = 'settings' | 'properties' | 'addons' | 'worlds' | 'backups' | 'network' | 'version' | 'disk' | 'notes'

export default function Manage({ tab, server }: { tab: Tab; server: Server }) {
  const page: Record<Tab, ReactNode> = {
    settings: <SettingsPage server={server} />, properties: <PropertiesPage server={server} />, addons: <AddonsPage server={server} />,
    worlds: <WorldsPage server={server} />, backups: <BackupsPage server={server} />, network: <NetworkPage server={server} />,
    version: <VersionPage server={server} />, disk: <DiskPage server={server} />, notes: <NotesPage server={server} />,
  }
  return <div className="mx-auto max-w-3xl space-y-4 p-5 fade-in">{page[tab]}</div>
}

/** Loads something from the core and reloads it on demand; `error` holds why it could not. */
function useLoad<T>(method: string, params: Record<string, unknown>, deps: unknown[]): { data: T | null; error: string; reload: () => void } {
  const [data, setData] = useState<T | null>(null)
  const [error, setError] = useState('')
  const [n, setN] = useState(0)
  useEffect(() => {
    let live = true
    call<T>(method, params).then((d) => { if (live) { setData(d); setError('') } }, (e) => { if (live) setError(errText(e)) })
    return () => { live = false }
  }, [...deps, n])
  return { data, error, reload: () => setN((x) => x + 1) }
}

const StopFirst = ({ server }: { server: Server }) => server.state !== 'stopped' ? <Message tone="warn">Stop the server to change this.</Message> : null

function SettingsPage({ server }: { server: Server }) {
  const { data, error } = useLoad<{ minMemory: number; maxMemory: number; jvmArgs: string; javaPath: string }>('servers.settings.get', { id: server.id }, [server.id])
  const javas = useLoad<{ path: string; major: number }[]>('java.list', {}, [])
  const [form, setForm] = useState<{ minMemory: number; maxMemory: number; jvmArgs: string; javaPath: string } | null>(null)
  const [msg, setMsg] = useState<{ tone: 'good' | 'bad'; text: string } | null>(null)
  const [name, setName] = useState(server.name)
  const [confirmDelete, setConfirmDelete] = useState(false)
  useEffect(() => { if (data) setForm(data) }, [data])
  if (error) return <Message tone="bad">{error}</Message>
  if (!form) return null
  const save = async () => {
    try { await call('servers.settings.set', { id: server.id, ...form }); setMsg({ tone: 'good', text: server.state === 'stopped' ? 'Saved.' : 'Saved. It applies the next time the server starts.' }) } catch (e) { setMsg({ tone: 'bad', text: errText(e) }) }
  }
  const gb = (mb: number) => (mb / 1024).toFixed(mb % 1024 ? 1 : 0)
  return (
    <>
      <Card title="Memory">
        <p className="text-sm text-muted">How much of this computer's memory the server may use. Most servers with a few players run well on 2 to 4 GB.</p>
        <div className="grid grid-cols-2 gap-3">
          <Field label={`Starting with ${gb(form.minMemory)} GB`}><input type="range" className="bt-range w-full" min={512} max={16384} step={512} value={form.minMemory} onChange={(e) => setForm({ ...form, minMemory: Number(e.target.value), maxMemory: Math.max(form.maxMemory, Number(e.target.value)) })} /></Field>
          <Field label={`At most ${gb(form.maxMemory)} GB`}><input type="range" className="bt-range w-full" min={512} max={32768} step={512} value={form.maxMemory} onChange={(e) => setForm({ ...form, maxMemory: Number(e.target.value), minMemory: Math.min(form.minMemory, Number(e.target.value)) })} /></Field>
        </div>
      </Card>
      <Card title="Java">
        <Field label="Which Java runs the server" hint="Automatic picks the version this Minecraft needs, from the ones on this computer.">
          <select className="input w-full px-2 py-1.5" value={form.javaPath} onChange={(e) => setForm({ ...form, javaPath: e.target.value })}>
            <option value="">Automatic</option>
            {(javas.data ?? []).map((j) => <option key={j.path} value={j.path}>Java {j.major} ({j.path})</option>)}
            {form.javaPath && !(javas.data ?? []).some((j) => j.path === form.javaPath) && <option value={form.javaPath}>{form.javaPath}</option>}
          </select>
        </Field>
        <Field label="Extra Java options" hint="For people who know they need them, like -XX:+UseG1GC. Leave empty otherwise.">
          <input className="input mono w-full px-2 py-1.5" value={form.jvmArgs} onChange={(e) => setForm({ ...form, jvmArgs: e.target.value })} />
        </Field>
      </Card>
      <div className="flex items-center gap-3"><button className="btn btn-accent px-4 py-1.5" onClick={() => void save()}>Save</button>{msg && <span className="text-sm" style={{ color: `hsl(var(--${msg.tone}))` }}>{msg.text}</span>}</div>
      <Card title="This server">
        <div className="flex gap-2">
          <input className="input flex-1 px-2 py-1.5" value={name} onChange={(e) => setName(e.target.value)} aria-label="Name" />
          <button className="btn px-3 py-1.5" disabled={!name.trim() || name === server.name} onClick={() => void call('servers.rename', { id: server.id, name: name.trim() })}>Rename</button>
        </div>
        <p className="mono text-xs text-muted">{server.path}</p>
        <button className="btn px-3 py-1.5" style={{ color: 'hsl(var(--bad))' }} disabled={server.state !== 'stopped'} onClick={() => setConfirmDelete(true)}><Icon name="trash" size={14} className="mr-1 inline" />Remove from the list…</button>
      </Card>
      {confirmDelete && (
        <Dialog title={`Remove ${server.name}?`} icon="trash" onClose={() => setConfirmDelete(false)} footer={<>
          <button className="btn px-3 py-1.5" onClick={() => setConfirmDelete(false)}>Keep it</button>
          <button className="btn px-3 py-1.5" style={{ color: 'hsl(var(--bad))' }} onClick={() => void call('servers.delete', { id: server.id })}>Remove</button>
        </>}>
          <p className="text-sm">{server.imported ? 'It is only taken off the list. Its folder, world and files stay where they are.' : 'The server is deleted from the disk with its world and backups. This can\'t be undone.'}</p>
        </Dialog>
      )}
    </>
  )
}

function PropertiesPage({ server }: { server: Server }) {
  const { data, error, reload } = useLoad<{ key: string; value: string; description: string }[]>('servers.properties.get', { id: server.id }, [server.id])
  const [edits, setEdits] = useState<Record<string, string>>({})
  const [filter, setFilter] = useState('')
  const [msg, setMsg] = useState<ReactNode>(null)
  if (error) return <Message tone="bad">{error}</Message>
  if (!data) return null
  if (!data.length) return <Message tone="warn">This server has no server.properties yet. Minecraft writes it the first time the server starts.</Message>
  const changed = Object.keys(edits).filter((k) => edits[k] !== data.find((p) => p.key === k)?.value)
  const save = async () => {
    const values = Object.fromEntries(changed.map((k) => [k, edits[k]]))
    try {
      await call('servers.properties.set', { id: server.id, values })
      // what a running server can take at once goes in as a command; the rest waits for a restart
      const live = server.state === 'running' ? changed.map((k) => liveCommand(k, edits[k])).filter((x): x is NonNullable<typeof x> => !!x) : []
      for (const l of live) await call('servers.command', { id: server.id, text: l.command })
      const rest = changed.length - live.length
      setMsg(<Message tone="good">Saved. {live.length ? `Applied now: ${live.map((l) => l.label).join(', ')}. ` : ''}{server.state !== 'stopped' && rest ? `${plural(rest, 'change')} apply the next time the server starts.` : ''}</Message>)
      setEdits({}); reload()
    } catch (e) { setMsg(<Message tone="bad">{errText(e)}</Message>) }
  }
  const q = filter.toLowerCase()
  const rows = data.filter((p) => !q || p.key.includes(q) || p.description.toLowerCase().includes(q))
  return (
    <>
      <div className="flex gap-2">
        <input className="input flex-1 px-3 py-1.5" placeholder="Find a setting" value={filter} onChange={(e) => setFilter(e.target.value)} aria-label="Find a setting" />
        <button className="btn btn-accent px-4 py-1.5" disabled={!changed.length} onClick={() => void save()}>Save {changed.length ? `(${changed.length})` : ''}</button>
      </div>
      {msg}
      <div className="card divide-y divide-line">
        {rows.map((p) => {
          const v = edits[p.key] ?? p.value
          const bool = p.value === 'true' || p.value === 'false'
          return (
            <label key={p.key} className="flex items-center gap-3 px-4 py-2.5">
              <span className="min-w-0 flex-1">
                <span className="mono block text-sm">{p.key}</span>
                {p.description && <span className="block text-xs text-muted">{p.description}</span>}
              </span>
              {bool ? <input type="checkbox" checked={v === 'true'} onChange={(e) => setEdits({ ...edits, [p.key]: String(e.target.checked) })} />
                : <input className="input mono w-56 px-2 py-1 text-sm" value={v} onChange={(e) => setEdits({ ...edits, [p.key]: e.target.value })} />}
            </label>
          )
        })}
      </div>
    </>
  )
}

interface Addon { file: string; title: string; version: string; project: string; size: number; enabled: boolean }
function AddonsPage({ server }: { server: Server }) {
  const rev = useStore((s) => s.addonsRev)
  const { data, error, reload } = useLoad<{ folder: string; items: Addon[] }>('servers.addons.list', { id: server.id }, [server.id, rev])
  const [query, setQuery] = useState('')
  const [results, setResults] = useState<{ total: number; items: { project: string; title: string; author: string; description: string; downloads: number }[] } | null>(null)
  const [busy, setBusy] = useState('')
  const [msg, setMsg] = useState('')
  const kind = data?.folder === 'mods' ? 'mod' : 'plugin'
  const search = async () => { setMsg(''); try { setResults(await call('servers.addons.search', { id: server.id, query, offset: 0 })) } catch (e) { setMsg(errText(e)) } }
  const install = async (project: string, title: string) => {
    setBusy(project); setMsg('')
    try { const { task } = await call<{ task: number }>('servers.addons.install', { id: server.id, project, title }); const t = await waitTask(task, title); if (t.state === 'failed') setMsg(t.error ?? 'It could not be installed.'); reload() } catch (e) { setMsg(errText(e)) } finally { setBusy('') }
  }
  if (error) return <Message tone="bad">{error}</Message>
  return (
    <>
      <StopFirst server={server} />
      <Card title={`Installed ${kind}s`} right={data && <button className="btn px-2 py-1 text-xs" onClick={() => void window.turbomc.openFolder(server.path + '/' + data.folder)}>Open folder</button>}>
        {!data ? null : !data.items.length ? <p className="text-sm text-muted">No {kind}s yet.</p> : (
          <div className="divide-y divide-line">
            {data.items.map((a) => (
              <div key={a.file} className="flex items-center gap-3 py-2">
                <input type="checkbox" checked={a.enabled} disabled={server.state !== 'stopped'} aria-label={`Use ${a.title || a.file}`} onChange={(e) => void call('servers.addons.enable', { id: server.id, file: a.file, enabled: e.target.checked }).then(reload, (er) => setMsg(errText(er)))} />
                <span className="min-w-0 flex-1"><span className="block truncate text-sm font-medium">{a.title || a.file}</span><span className="block truncate text-xs text-muted">{a.version} · {size(a.size)}</span></span>
                <button className="btn px-2 py-1 text-xs" disabled={server.state !== 'stopped'} onClick={() => void call('servers.addons.remove', { id: server.id, file: a.file }).then(reload, (er) => setMsg(errText(er)))}>Remove</button>
              </div>
            ))}
          </div>
        )}
      </Card>
      <Card title={`Find ${kind}s on Modrinth`}>
        <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); void search() }}>
          <input className="input flex-1 px-3 py-1.5" placeholder={kind === 'mod' ? 'Like Lithium or Chunky' : 'Like LuckPerms or EssentialsX'} value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Search" />
          <button className="btn btn-accent px-4 py-1.5">Search</button>
        </form>
        <p className="text-xs text-muted">Only shows what works with {server.softwareName} {server.version}.</p>
        {msg && <Message tone="bad">{msg}</Message>}
        {results && (
          <div className="divide-y divide-line">
            {results.items.map((r) => (
              <div key={r.project} className="flex items-start gap-3 py-2">
                <span className="min-w-0 flex-1"><span className="block text-sm font-medium">{r.title} <span className="text-xs text-muted">by {r.author}</span></span><span className="block text-xs text-muted">{r.description}</span></span>
                <button className="btn px-2 py-1 text-xs" disabled={server.state !== 'stopped' || !!busy} onClick={() => void install(r.project, r.title)}>{busy === r.project ? 'Installing…' : 'Install'}</button>
              </div>
            ))}
          </div>
        )}
      </Card>
    </>
  )
}

function WorldsPage({ server }: { server: Server }) {
  const { data, error, reload } = useLoad<{ name: string; size: number; active: boolean }[]>('servers.worlds.list', { id: server.id }, [server.id])
  const [doomed, setDoomed] = useState<string | null>(null)
  const [msg, setMsg] = useState('')
  if (error) return <Message tone="bad">{error}</Message>
  if (!data) return null
  return (
    <>
      <StopFirst server={server} />
      {msg && <Message tone="bad">{msg}</Message>}
      <Card title="Worlds">
        {!data.length ? <p className="text-sm text-muted">No world yet. Minecraft makes one the first time the server starts.</p> : (
          <div className="divide-y divide-line">
            {data.map((w) => (
              <div key={w.name} className="flex items-center gap-3 py-2">
                <Icon name="map" size={16} className="text-muted" />
                <span className="min-w-0 flex-1"><span className="block text-sm font-medium">{w.name} {w.active && <Chip tone="good">In use</Chip>}</span><span className="block text-xs text-muted">{size(w.size)}</span></span>
                {!w.active && <button className="btn px-2 py-1 text-xs" disabled={server.state !== 'stopped'} onClick={() => void call('servers.worlds.setActive', { id: server.id, name: w.name }).then(reload, (e) => setMsg(errText(e)))}>Use this world</button>}
                <button className="btn px-2 py-1 text-xs" style={{ color: 'hsl(var(--bad))' }} disabled={server.state !== 'stopped'} onClick={() => setDoomed(w.name)}>Delete…</button>
              </div>
            ))}
          </div>
        )}
      </Card>
      {doomed && (
        <Dialog title={`Delete the world ${doomed}?`} icon="trash" onClose={() => setDoomed(null)} footer={<>
          <button className="btn px-3 py-1.5" onClick={() => setDoomed(null)}>Keep it</button>
          <button className="btn px-3 py-1.5" style={{ color: 'hsl(var(--bad))' }} onClick={() => { const n = doomed; setDoomed(null); void call('servers.worlds.delete', { id: server.id, name: n }).then(reload, (e) => setMsg(errText(e))) }}>Delete for good</button>
        </>}>
          <p className="text-sm">The world, its Nether and its End are deleted from the disk. Backups are kept. This can't be undone.</p>
        </Dialog>
      )}
    </>
  )
}

function BackupsPage({ server }: { server: Server }) {
  const { data, error, reload } = useLoad<{ path: string; name: string; time: string; size: number }[]>('servers.backups.list', { id: server.id }, [server.id])
  const [busy, setBusy] = useState('')
  const [msg, setMsg] = useState<ReactNode>(null)
  const [restore, setRestore] = useState<string | null>(null)
  const run = async (what: string, f: () => Promise<unknown>, done: string) => {
    setBusy(what); setMsg(null)
    try { await f(); setMsg(<Message tone="good">{done}</Message>); reload() } catch (e) { setMsg(<Message tone="bad">{errText(e)}</Message>) } finally { setBusy('') }
  }
  if (error) return <Message tone="bad">{error}</Message>
  return (
    <>
      <Card title="Backups" right={<button className="btn btn-accent px-3 py-1 text-sm" disabled={!!busy} onClick={() => void run('create', () => call('servers.backups.create', { id: server.id, label: '' }), 'Backed up.')}>{busy === 'create' ? 'Backing up…' : 'Back up now'}</button>}>
        <p className="text-sm text-muted">A backup is a zip of the world. It is kept beside the server, outside its folder.</p>
        {busy === 'create' && <Progress label="Backing up the world…" />}
        {msg}
        {data && (!data.length ? <p className="text-sm text-muted">No backups yet.</p> : (
          <div className="divide-y divide-line">
            {data.map((b) => (
              <div key={b.path} className="flex items-center gap-3 py-2">
                <span className="min-w-0 flex-1"><span className="block truncate text-sm font-medium">{b.name}</span><span className="block text-xs text-muted">{new Date(b.time).toLocaleString()} · {size(b.size)}</span></span>
                <button className="btn px-2 py-1 text-xs" disabled={!!busy || server.state !== 'stopped'} title={server.state !== 'stopped' ? 'Stop the server first' : undefined} onClick={() => setRestore(b.path)}>Restore…</button>
                <button className="btn px-2 py-1 text-xs" disabled={!!busy} onClick={() => void run('del', () => call('servers.backups.delete', { id: server.id, path: b.path }), 'Backup deleted.')}>Delete</button>
              </div>
            ))}
          </div>
        ))}
      </Card>
      {restore && (
        <Dialog title="Restore this backup?" icon="history" onClose={() => setRestore(null)} footer={<>
          <button className="btn px-3 py-1.5" onClick={() => setRestore(null)}>Cancel</button>
          <button className="btn btn-accent px-3 py-1.5" onClick={() => { const p = restore; setRestore(null); void run('restore', () => call('servers.backups.restore', { id: server.id, path: p }), 'Restored. The world from before is in the list as a backup.') }}>Restore</button>
        </>}>
          <p className="text-sm">The world goes back to this backup. The current world is backed up first, so nothing is lost.</p>
        </Dialog>
      )}
    </>
  )
}

function NetworkPage({ server }: { server: Server }) {
  const { data, error, reload } = useLoad<{ port: number; addresses: { name: string; ip: string }[]; running: boolean; portFree: boolean; upnpOpen: boolean; upnpPort: number; externalIp: string }>('servers.network.get', { id: server.id }, [server.id, server.state])
  const [busy, setBusy] = useState(false)
  const [msg, setMsg] = useState('')
  if (error) return <Message tone="bad">{error}</Message>
  if (!data) return null
  const toggle = async () => {
    setBusy(true); setMsg('')
    try { await call(data.upnpOpen ? 'servers.network.close' : 'servers.network.open', { id: server.id }); reload() } catch (e) { setMsg(errText(e)) } finally { setBusy(false) }
  }
  return (
    <>
      <Card title="On this network">
        <p className="text-sm text-muted">People on the same Wi-Fi or network join with one of these addresses.</p>
        {data.addresses.map((a) => <div key={a.ip + a.name} className="flex items-center gap-3 text-sm"><span className="mono">{a.ip}:{data.port}</span><span className="text-xs text-muted">{a.name}</span></div>)}
        {!data.running && !data.portFree && <Message tone="warn">Port {data.port} is already used by another program, so this server can't start on it. Change server-port in Properties.</Message>}
      </Card>
      <Card title="Over the internet">
        <p className="text-sm text-muted">Asks your router to let players from outside reach port {data.port} (UPnP). Only works if the router allows it. Turn it off when you no longer need it.</p>
        {data.upnpOpen && <p className="text-sm">Open{data.externalIp ? <>: friends join with <span className="mono">{data.externalIp}:{data.upnpPort}</span></> : ''}.</p>}
        <button className="btn px-3 py-1.5" disabled={busy} onClick={() => void toggle()}>{busy ? 'Asking the router…' : data.upnpOpen ? 'Close the port' : 'Open the port on my router'}</button>
        {msg && <Message tone="bad">{msg}</Message>}
      </Card>
      <PlayitCard server={server} />
    </>
  )
}

interface Playit { installed: boolean; linked: boolean; state: string; message: string; claimUrl: string; tunnelUrl: string }
/** playit.gg: a free tunnel, so friends can join without touching the router. Runs only while this server runs, only if turned on. */
function PlayitCard({ server }: { server: Server }) {
  const live = useStore((s) => s.playit) as Playit | null
  const first = useLoad<Playit>('playit.status', {}, [])
  const mine = useLoad<{ enabled: boolean; address: string }>('servers.playit.get', { id: server.id }, [server.id, server.state, live?.state])
  const p = live ?? first.data
  const [busy, setBusy] = useState(false)
  const [msg, setMsg] = useState('')
  const act = async (f: () => Promise<unknown>) => { setBusy(true); setMsg(''); try { await f() } catch (e) { setMsg(errText(e)) } finally { setBusy(false); first.reload(); mine.reload() } }
  const https = (u: string) => u.startsWith('https://')
  if (!p) return null
  return (
    <Card title="Let friends join from anywhere (playit.gg)">
      <p className="text-sm text-muted">No router settings needed. The playit program runs only while this server runs, and only if you turn it on.</p>
      {!p.installed ? (
        <div className="flex flex-wrap items-center gap-3"><button className="btn px-3 py-1.5" disabled={busy} onClick={() => void act(() => call('playit.install'))}>{busy ? 'Downloading…' : 'Install playit'}</button><span className="text-xs text-muted">Downloads the official program from playit-cloud on GitHub.</span></div>
      ) : !p.linked ? (
        <div className="space-y-2">
          <div className="flex flex-wrap items-center gap-3">
            <button className="btn px-3 py-1.5" disabled={busy || p.state === 'linking'} onClick={() => void act(async () => { const r = await call<{ url: string }>('playit.link'); if (https(r.url)) void window.turbomc.openExternal(r.url) })}>Link your playit account</button>
            <span className="text-xs text-muted">{p.state === 'linking' ? 'Waiting for you to approve it on playit.gg.' : 'Opens playit.gg in your browser.'}</span>
          </div>
          {p.state === 'linking' && https(p.claimUrl) && <button className="text-xs underline" onClick={() => void window.turbomc.openExternal(p.claimUrl)}>Open the approval page again</button>}
        </div>
      ) : (
        <div className="space-y-2">
          <div className="flex flex-wrap items-center gap-3">
            <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={!!mine.data?.enabled} disabled={busy} onChange={(e) => void act(() => call('servers.playit.set', { id: server.id, enabled: e.target.checked }))} />Open this server to the internet with playit</label>
            <span className="flex-1" />
            <button className="btn px-2 py-1 text-xs" disabled={busy} onClick={() => void act(() => call('playit.unlink'))}>Unlink account</button>
          </div>
          {https(p.tunnelUrl) && <button className="btn btn-accent px-3 py-1.5" onClick={() => void window.turbomc.openExternal(p.tunnelUrl)}>Create a tunnel on playit.gg</button>}
          <p className="text-sm" style={{ color: p.state === 'error' ? 'hsl(var(--bad))' : undefined }}>
            {p.state === 'running' && mine.data?.address ? <>Players join with <span className="mono">{mine.data.address}</span></> : p.message || (mine.data?.address ? <>Players join with <span className="mono">{mine.data.address}</span></> : 'The address appears here once the server starts.')}
          </p>
        </div>
      )}
      {msg && <Message tone="bad">{msg}</Message>}
    </Card>
  )
}

function VersionPage({ server }: { server: Server }) {
  const software = useLoad<{ key: string; name: string }[]>('software.list', {}, [])
  const [sw, setSw] = useState(server.software)
  const [unstable, setUnstable] = useState(false)
  const versions = useLoad<{ id: string; stable: boolean }[]>('software.versions', { software: sw, unstable }, [sw, unstable])
  const [version, setVersion] = useState('')
  const [task, setTask] = useState<number | null>(null)
  const t = useStore((s) => (task === null ? undefined : s.tasks[task]))
  const [msg, setMsg] = useState('')
  useEffect(() => { setVersion(versions.data?.[0]?.id ?? '') }, [versions.data])
  const go = async () => {
    setMsg('')
    try { const r = await call<{ task: number }>('servers.version.change', { id: server.id, software: sw, version, backup: true }); setTask(r.task); const d = await waitTask(r.task); if (d.state === 'failed') setMsg(d.error ?? 'It did not work.'); setTask(null) } catch (e) { setMsg(errText(e)) }
  }
  return (
    <Card title="Server software and version">
      <p className="text-sm">Now: <span className="font-medium">{server.softwareName} {server.version}</span></p>
      {server.imported ? <p className="text-sm text-muted">This server was imported from your own folder, so its software stays yours to update, in that folder, the way you did before.</p> : <>
      <StopFirst server={server} />
      <div className="grid grid-cols-2 gap-3">
        <Field label="Software"><select className="input w-full px-2 py-1.5" value={sw} onChange={(e) => setSw(e.target.value)}>{(software.data ?? []).map((s) => <option key={s.key} value={s.key}>{s.name}</option>)}</select></Field>
        <Field label="Version"><select className="input w-full px-2 py-1.5" value={version} onChange={(e) => setVersion(e.target.value)} disabled={!versions.data}>{(versions.data ?? []).map((v) => <option key={v.id} value={v.id}>{v.id}</option>)}</select></Field>
      </div>
      <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={unstable} onChange={(e) => setUnstable(e.target.checked)} />Show test versions too</label>
      {versions.error && <Message tone="bad">{versions.error}</Message>}
      <p className="text-xs text-muted">The world is backed up first. Going to an older version can damage a world, so keep that backup.</p>
      <button className="btn btn-accent px-4 py-1.5" disabled={server.state !== 'stopped' || !version || task !== null} onClick={() => void go()}>Change to {version || '…'}</button>
      {task !== null && <Progress value={t?.progress} label={t?.status ?? 'Working…'} />}
      {msg && <Message tone="bad">{msg}</Message>}
      </>}
    </Card>
  )
}

function DiskPage({ server }: { server: Server }) {
  const { data, error } = useLoad<{ total: number; entries: { name: string; size: number }[] }>('servers.disk.get', { id: server.id }, [server.id])
  if (error) return <Message tone="bad">{error}</Message>
  if (!data) return <Progress label="Adding up the folder…" />
  const max = data.entries[0]?.size || 1
  return (
    <Card title={`${size(data.total)} in all`}>
      <div className="space-y-2">
        {data.entries.map((e) => (
          <div key={e.name} className="space-y-1">
            <div className="flex justify-between gap-3 text-sm"><span className="mono truncate">{e.name}</span><span className="shrink-0 text-muted">{size(e.size)}</span></div>
            <div className="bar"><span style={{ transform: `scaleX(${e.size / max})` }} /></div>
          </div>
        ))}
      </div>
    </Card>
  )
}

function NotesPage({ server }: { server: Server }) {
  const { data } = useLoad<{ text: string }>('servers.notes.get', { id: server.id }, [server.id])
  const [text, setText] = useState<string | null>(null)
  const [saved, setSaved] = useState(true)
  useEffect(() => { if (data) setText(data.text) }, [data])
  // saves a moment after typing stops
  useEffect(() => {
    if (saved || text === null) return
    const t = setTimeout(() => { void call('servers.notes.set', { id: server.id, text }).then(() => setSaved(true)) }, 600)
    return () => clearTimeout(t)
  }, [text, saved])
  if (text === null) return null
  return (
    <Card title="Notes" right={<span className="text-xs text-muted">{saved ? 'Saved' : 'Saving…'}</span>}>
      <textarea className="input min-h-[18rem] w-full p-3 text-sm" value={text} placeholder="Anything worth remembering about this server: who plays, what is installed and why, what to fix next…" onChange={(e) => { setText(e.target.value); setSaved(false) }} aria-label="Notes" />
    </Card>
  )
}
