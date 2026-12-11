import { useEffect, useState } from 'react'
import { Card, Message, Page, Progress } from '../ui'
import { AppearancePicker } from '../components/AppearancePicker'
import { useStore } from '../lib/core'

function FrameCard() {
  const [custom, setCustom] = useState(false)
  const [changed, setChanged] = useState(false)
  useEffect(() => { void window.turbomc.window.frame().then((f) => setCustom(f.custom)) }, [])
  return (
    <Card title="Window">
      <label className="flex items-center gap-2 text-sm">
        <input type="checkbox" checked={custom} onChange={async (e) => { setCustom(e.target.checked); setChanged(true); await window.turbomc.window.setCustomFrame(e.target.checked) }} />
        Draw the window's title bar with the look (instead of the system's)
      </label>
      {changed && (
        <Message tone="warn">
          This applies the next time the app starts.
          <div className="mt-2"><button className="btn btn-accent px-3 py-1" onClick={() => void window.turbomc.window.restart()}>Restart now</button></div>
        </Message>
      )}
    </Card>
  )
}

export function LookPage() {
  return (
    <Page wide icon="palette" title="Look" intro="Colours and window style. New looks arrive on their own; they never need an app update.">
      <AppearancePicker />
      <FrameCard />
    </Page>
  )
}

type Check = { ok: true; current: string; behind: string[]; installed: 'app' | 'deb' } | { ok: false; error: string }

export function AboutPage() {
  const [info, setInfo] = useState<{ version: string; electron: string; platform: string; installedIn: string | null } | null>(null)
  const [check, setCheck] = useState<Check | null>(null)
  const [checking, setChecking] = useState(false)
  const [log, setLog] = useState<string[]>([])
  const [updating, setUpdating] = useState(false)
  const [result, setResult] = useState<{ ok: boolean; error?: string } | null>(null)
  const core = useStore((s) => s.core)
  useEffect(() => { void window.turbomc.info().then(setInfo) }, [])
  useEffect(() => window.turbomc.updates.onProgress((l) => setLog((x) => [...x.slice(-200), l])), [])
  const doCheck = async () => { setChecking(true); try { setCheck(await window.turbomc.updates.check() as Check) } finally { setChecking(false) } }
  useEffect(() => { void doCheck() }, [])
  return (
    <Page icon="info" title="About TurboMC Server">
      <Card>
        <div className="flex items-center gap-4">
          <img src="./icon.svg" alt="" width={64} height={64} />
          <div className="text-sm">
            <div className="text-lg font-semibold">TurboMC Server</div>
            <div className="text-muted">Runs Minecraft servers on this computer. Built on Prism Launcher's code, with a window made from turboengine.</div>
            {info && <div className="mono mt-1 text-xs text-muted">window {info.version} · Electron {info.electron}{core.dataDir ? ` · data in ${core.dataDir}` : ''}</div>}
          </div>
        </div>
      </Card>
      <Card title="Updates" right={<button className="btn px-3 py-1 text-sm" disabled={checking || updating} onClick={() => void doCheck()}>Check again</button>}>
        {checking && <Progress label="Checking…" />}
        {check && !check.ok && <p className="text-sm text-muted">{check.error}</p>}
        {check?.ok && !check.behind.length && <p className="text-sm">Up to date (build <span className="mono">{check.current}</span>).</p>}
        {check?.ok && check.behind.length > 0 && (
          <>
            <p className="text-sm">A newer build is out. What changed:</p>
            <ul className="list-disc space-y-0.5 pl-5 text-sm">{check.behind.slice(0, 12).map((b, i) => <li key={i}>{b}</li>)}</ul>
            {check.installed === 'deb'
              ? <p className="text-sm text-muted">This copy was installed from the .deb: get the new .deb from the Nightly release and open it.</p>
              : <button className="btn btn-accent px-4 py-1.5" disabled={updating} onClick={async () => { setUpdating(true); setLog([]); setResult(await window.turbomc.updates.run()); setUpdating(false) }}>{updating ? 'Updating…' : 'Update now'}</button>}
          </>
        )}
        {log.length > 0 && <pre className="mono max-h-48 overflow-y-auto rounded-theme bg-raised/60 p-2 text-xs">{log.join('\n')}</pre>}
        {result?.ok && <Message tone="good">Updated. <button className="underline" onClick={() => void window.turbomc.window.restart()}>Restart the app</button> to use it. Running servers keep running.</Message>}
        {result && !result.ok && <Message tone="bad">{result.error}</Message>}
      </Card>
    </Page>
  )
}

declare module 'react' {
  // eslint-disable-next-line @typescript-eslint/no-namespace
  namespace JSX {
    interface IntrinsicElements { 'turbo-themes-picker': React.DetailedHTMLProps<React.HTMLAttributes<HTMLElement>, HTMLElement> }
  }
}
