import { useEffect, useState } from 'react'
import { call, getState, refreshServers, waitTask, type Server } from '../lib/core'
import { Dialog, Field, Message, Progress, Chip, errText } from '../ui'
import { Icon } from '../components/Icon'

interface Inspect {
  error: string; name: string; jar: string; software: string; version: string; javaMajor: number
  minMem: number; maxMem: number; jvmArgs: string[] | string; script: string; eula: boolean
}

/**
 * Bring in a server folder that already exists: pick or drop it, see what the app found in it, name it, and (by default) start it once
 * to test it. The folder is linked, never copied or moved.
 */
export function ImportDialog({ initialPath, onClose, onDone }: { initialPath?: string; onClose: () => void; onDone: (id?: string, start?: boolean) => void }) {
  const [path, setPath] = useState(initialPath ?? '')
  const [info, setInfo] = useState<Inspect | null>(null)
  const [looking, setLooking] = useState(false)
  const [name, setName] = useState('')
  const [testRun, setTestRun] = useState(true)
  const [phase, setPhase] = useState<'pick' | 'importing'>('pick')
  const [error, setError] = useState('')
  const [over, setOver] = useState(false)

  const inspect = async (p: string) => {
    const dir = p.trim()
    setPath(dir); setInfo(null); setError('')
    if (!dir) return
    setLooking(true)
    try { const r = await call<Inspect>('servers.import.inspect', { path: dir }); setInfo(r); setName(r.name) } catch (e) { setError(errText(e)) } finally { setLooking(false) }
  }
  useEffect(() => { if (initialPath) void inspect(initialPath) }, [initialPath])

  const pick = async () => { const p = await window.turbomc.pickFolder('Choose the server folder'); if (p) void inspect(p) }

  const run = async () => {
    if (!info) return
    setPhase('importing'); setError('')
    try {
      const before = new Set(getState().servers.map((s) => s.id))
      const { task } = await call<{ task: number }>('servers.import', { path, name: name.trim() || info.name })
      const t = await waitTask(task, `Importing ${name}`)
      if (t.state === 'failed') throw new Error(t.error ?? 'The import did not finish.')
      await refreshServers()
      const added: Server | undefined = getState().servers.find((s) => !before.has(s.id))
      // the server's page starts it, so a question (Minecraft's EULA, a missing Java) is asked there
      onDone(added?.id, testRun)
    } catch (e) { setError(errText(e)); setPhase('pick') }
  }

  const args = info ? (Array.isArray(info.jvmArgs) ? info.jvmArgs.join(' ') : info.jvmArgs) : ''
  const busy = phase === 'importing'
  return (
    <Dialog title="Import a server" icon="download" wide onClose={onClose} busy={busy} footer={<>
      <button className="btn px-3 py-1.5" disabled={busy} onClick={onClose}>Cancel</button>
      <button className="btn btn-accent px-4 py-1.5" disabled={busy || !info || !!info.error} onClick={() => void run()}>{busy ? 'Importing…' : testRun ? 'Import and start' : 'Import'}</button>
    </>}>
      <div className={'dropzone space-y-2 p-4 text-center ' + (over ? 'is-over' : '')}
        onDragOver={(e) => { e.preventDefault(); e.stopPropagation(); setOver(true) }} onDragLeave={() => setOver(false)}
        onDrop={(e) => { e.preventDefault(); e.stopPropagation(); setOver(false); const f = e.dataTransfer.files[0]; if (f) void inspect(window.turbomc.pathOf(f)) }}>
        <Icon name="folder" size={28} className="mx-auto text-muted" />
        <p className="text-sm">Drop the server's folder here, or</p>
        <button className="btn px-3 py-1.5" disabled={busy} onClick={() => void pick()}>Choose a folder…</button>
        <form className="flex gap-2 pt-1" onSubmit={(e) => { e.preventDefault(); void inspect(path) }}>
          <input className="input mono flex-1 px-2 py-1 text-xs" placeholder="or type its path, like /home/me/servers/survival" value={path} onChange={(e) => setPath(e.target.value)} aria-label="Folder path" disabled={busy} />
          <button className="btn px-2 py-1 text-xs" disabled={busy || !path.trim()}>Look</button>
        </form>
      </div>
      {looking && <Progress label="Looking in the folder…" />}
      {info?.error && <Message tone="bad">{info.error}</Message>}
      {info && !info.error && (
        <div className="card space-y-2 p-3 fade-in">
          <div className="flex flex-wrap items-center gap-2 text-sm">
            <span className="font-semibold">Found</span>
            <Chip icon="box">{info.software || 'Minecraft'} {info.version}</Chip>
            {info.javaMajor > 0 && <Chip icon="cpu">Java {info.javaMajor}</Chip>}
            {info.maxMem > 0 && <Chip>{info.minMem ? `${info.minMem}–` : ''}{info.maxMem} MB memory</Chip>}
            {info.eula ? <Chip tone="good" icon="check">EULA agreed</Chip> : <Chip tone="warn">EULA not agreed yet</Chip>}
          </div>
          <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-xs">
            <dt className="text-muted">Jar</dt><dd className="mono">{info.jar}</dd>
            {info.script && <><dt className="text-muted">Read from</dt><dd className="mono">{info.script}</dd></>}
            {args && <><dt className="text-muted">Java options</dt><dd className="mono">{args}</dd></>}
          </dl>
          <p className="text-xs text-muted">The folder stays where it is. The app runs the server from it, the same way your start script did.</p>
        </div>
      )}
      {info && !info.error && (
        <>
          <Field label="Name in the list"><input className="input w-full px-2 py-1.5" value={name} onChange={(e) => setName(e.target.value)} disabled={busy} /></Field>
          <label className="flex items-start gap-2 text-sm">
            <input type="checkbox" className="mt-1" checked={testRun} onChange={(e) => setTestRun(e.target.checked)} disabled={busy} />
            <span>Start it right away to test it<span className="block text-xs text-muted">You see its console; stop it whenever you like.</span></span>
          </label>
        </>
      )}
      {busy && <Progress label="Importing…" />}
      {error && <Message tone="bad">{error}</Message>}
    </Dialog>
  )
}
