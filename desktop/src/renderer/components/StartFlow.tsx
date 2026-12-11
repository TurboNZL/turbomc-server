import { useState, type ReactNode } from 'react'
import { call, startProblem, waitTask, type StartProblem } from '../lib/core'
import { errText } from '../ui'
import { Dialog, Message, Progress } from '../ui'
import { Icon } from './Icon'

/**
 * Starting a server, with the two questions the core can come back with: Minecraft's EULA (the person agrees, the app never does it for
 * them) and a missing Java (offered as a download, only on request). Returns `start` and the dialog to render.
 */
export function useStart(id: string, name: string): { start: () => Promise<boolean>; busy: boolean; dialog: ReactNode } {
  const [problem, setProblem] = useState<StartProblem | null>(null)
  const [busy, setBusy] = useState(false)
  const [java, setJava] = useState<{ status: string; progress?: number; error?: string } | null>(null)

  const start = async (): Promise<boolean> => {
    setBusy(true)
    try { await call('servers.start', { id }); setProblem(null); return true } catch (e) { setProblem(startProblem(e)); return false } finally { setBusy(false) }
  }
  const close = () => { setProblem(null); setJava(null) }

  let dialog: ReactNode = null
  if (problem?.kind === 'eula') {
    dialog = (
      <Dialog title="Minecraft's EULA" icon="shield" onClose={close} footer={<>
        <button className="btn px-3 py-1.5" onClick={close}>Not now</button>
        <button className="btn btn-accent px-3 py-1.5" onClick={async () => { await call('servers.acceptEula', { id }); close(); await start() }}>I agree, start {name}</button>
      </>}>
        <p className="text-sm">Every Minecraft server has to agree to Mojang's End User License Agreement before it runs the first time.</p>
        <p className="text-sm">
          Read it at{' '}
          <button className="underline" onClick={() => void window.turbomc.openExternal('https://aka.ms/MinecraftEULA')}>aka.ms/MinecraftEULA</button>.
          Agreeing writes <span className="mono">eula=true</span> into this server's folder.
        </p>
      </Dialog>
    )
  } else if (problem?.kind === 'java') {
    const install = async () => {
      setJava({ status: 'Starting the download…' })
      try {
        const { task } = await call<{ task: number }>('java.install', { major: problem.major })
        const done = await waitTask(task, `Java ${problem.major}`)
        if (done.state === 'failed') { setJava({ status: '', error: done.error ?? 'The download failed.' }); return }
        close(); await start()
      } catch (e) { setJava({ status: '', error: errText(e) }) }
    }
    dialog = (
      <Dialog title={`${name} needs Java ${problem.major || ''}`.trim()} icon="cpu" onClose={close} busy={!!java && !java.error} footer={<>
        <button className="btn px-3 py-1.5" disabled={!!java && !java.error} onClick={close}>Not now</button>
        {problem.major > 0 && <button className="btn btn-accent px-3 py-1.5" disabled={!!java && !java.error} onClick={() => void install()}><Icon name="download" size={14} className="mr-1 inline" />Download Java {problem.major}</button>}
      </>}>
        <p className="text-sm">{problem.text}</p>
        {problem.major > 0 && <p className="text-sm text-muted">The download is Eclipse Temurin {problem.major}, a free build of Java. It goes in this app's own folder and changes nothing else on the computer.</p>}
        {java && !java.error && <JavaProgress />}
        {java?.error && <Message tone="bad">{java.error}</Message>}
      </Dialog>
    )
  } else if (problem?.kind === 'other') {
    dialog = (
      <Dialog title={`${name} did not start`} icon="alert" onClose={close} footer={<button className="btn btn-accent px-3 py-1.5" onClick={close}>OK</button>}>
        <p className="whitespace-pre-wrap text-sm">{problem.text}</p>
      </Dialog>
    )
  }
  return { start, busy, dialog }
}

function JavaProgress() {
  return <Progress label="Downloading Java…" />
}
