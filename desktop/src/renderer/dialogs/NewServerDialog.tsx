import { useEffect, useState } from 'react'
import { call, getState, refreshServers, useStore, waitTask } from '../lib/core'
import { Dialog, Field, Message, Progress, errText } from '../ui'

/** Make a new server: name, software, version. The core downloads it; progress shows here. */
export function NewServerDialog({ onClose, onDone }: { onClose: () => void; onDone: (id?: string) => void }) {
  const [software, setSoftware] = useState<{ key: string; name: string }[]>([])
  const [sw, setSw] = useState('vanilla')
  const [unstable, setUnstable] = useState(false)
  const [versions, setVersions] = useState<{ id: string }[] | null>(null)
  const [version, setVersion] = useState('')
  const [name, setName] = useState('')
  const [group, setGroup] = useState('')
  const [task, setTask] = useState<number | null>(null)
  const [error, setError] = useState('')
  const t = useStore((s) => (task === null ? undefined : s.tasks[task]))

  useEffect(() => { void call<{ key: string; name: string }[]>('software.list').then(setSoftware, (e) => setError(errText(e))) }, [])
  useEffect(() => {
    let live = true
    setVersions(null); setVersion('')
    call<{ id: string }[]>('software.versions', { software: sw, unstable }).then((v) => { if (live) { setVersions(v); setVersion(v[0]?.id ?? '') } }, (e) => { if (live) { setVersions([]); setError(errText(e)) } })
    return () => { live = false }
  }, [sw, unstable])

  const create = async () => {
    setError('')
    try {
      const before = new Set(getState().servers.map((s) => s.id))
      const r = await call<{ task: number }>('servers.create', { name: name.trim(), software: sw, version, group: group.trim() })
      setTask(r.task)
      const done = await waitTask(r.task, `Making ${name}`)
      if (done.state === 'failed') { setTask(null); setError(done.error ?? 'It could not be made.'); return }
      await refreshServers()
      onDone(getState().servers.find((s) => !before.has(s.id))?.id)
    } catch (e) { setTask(null); setError(errText(e)) }
  }
  const busy = task !== null
  return (
    <Dialog title="New server" icon="plus" onClose={onClose} busy={busy} footer={<>
      <button className="btn px-3 py-1.5" disabled={busy} onClick={onClose}>Cancel</button>
      <button className="btn btn-accent px-4 py-1.5" disabled={busy || !name.trim() || !version} onClick={() => void create()}>{busy ? 'Making it…' : 'Make the server'}</button>
    </>}>
      <Field label="Name"><input className="input w-full px-2 py-1.5" value={name} onChange={(e) => setName(e.target.value)} placeholder="Like Survival with friends" autoFocus disabled={busy} /></Field>
      <div className="grid grid-cols-2 gap-3">
        <Field label="Software" hint={sw === 'vanilla' ? 'Plain Minecraft.' : sw === 'fabric' ? 'Takes mods.' : 'Takes plugins, runs faster.'}>
          <select className="input w-full px-2 py-1.5" value={sw} onChange={(e) => setSw(e.target.value)} disabled={busy}>{software.map((s) => <option key={s.key} value={s.key}>{s.name}</option>)}</select>
        </Field>
        <Field label="Minecraft version">
          <select className="input w-full px-2 py-1.5" value={version} onChange={(e) => setVersion(e.target.value)} disabled={busy || !versions}>
            {!versions && <option value="">Loading…</option>}
            {(versions ?? []).map((v) => <option key={v.id} value={v.id}>{v.id}</option>)}
          </select>
        </Field>
      </div>
      <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={unstable} onChange={(e) => setUnstable(e.target.checked)} disabled={busy} />Show test versions too</label>
      <Field label="Group (optional)" hint="Servers with the same group sit together in the list."><input className="input w-full px-2 py-1.5" value={group} onChange={(e) => setGroup(e.target.value)} disabled={busy} /></Field>
      {busy && <Progress value={t?.progress} label={t?.status ?? 'Starting…'} />}
      {error && <Message tone="bad">{error}</Message>}
    </Dialog>
  )
}
