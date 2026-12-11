// Opt-in update check (ported from the old window's updates.rs). Nothing here runs unless the person presses a button.
// A ready-made install (the one-paste script's folder, or the .deb) has a COMMIT file beside bin/; it is compared with the nightly build's.
import * as fs from 'node:fs'
import * as os from 'node:os'
import * as path from 'node:path'
import { spawn } from 'node:child_process'

const ASSET = process.env.TURBOMC_ASSET || 'https://github.com/TurboNZL/turbomc-server/releases/download/nightly'
const SCRIPT = 'https://raw.githubusercontent.com/TurboNZL/turbomc-server/main/scripts/update.sh'

export type UpdateCheck = { ok: true; current: string; behind: string[]; installed: 'app' | 'deb' } | { ok: false; error: string }

/** The install folder (with COMMIT and bin/) this window runs from, if any: `/opt/turbomc-server` or `~/.local/share/turbomc-app`. */
export function appDir(execPath = process.execPath): string | null {
  let dir = path.dirname(fs.realpathSync(execPath))
  for (let i = 0; i < 4; i++) {
    if (fs.existsSync(path.join(dir, 'COMMIT')) && fs.existsSync(path.join(dir, 'bin'))) return dir
    dir = path.dirname(dir)
  }
  return null
}

async function text(url: string): Promise<string> {
  const r = await fetch(url, { signal: AbortSignal.timeout(30000) })
  if (!r.ok) throw new Error('could not reach GitHub (no ready-made build published yet, or no internet)')
  return (await r.text()).trim()
}

export async function check(): Promise<UpdateCheck> {
  const dir = appDir()
  if (!dir) return { ok: false, error: 'This copy was not installed from a ready-made build, so there is nothing to check.' }
  try {
    const mine = fs.readFileSync(path.join(dir, 'COMMIT'), 'utf8').trim()
    const latest = await text(`${ASSET}/COMMIT`)
    const installed = dir.startsWith('/opt/') ? 'deb' : 'app'
    if (!latest || latest === mine) return { ok: true, current: mine.slice(0, 9), behind: [], installed }
    let behind: string[] = []
    try {
      const r = await fetch(`https://api.github.com/repos/TurboNZL/turbomc-server/compare/${mine}...${latest}`, { signal: AbortSignal.timeout(20000) })
      const v = (await r.json()) as { commits?: { commit: { message: string } }[] }
      behind = (v.commits ?? []).reverse().map((c) => c.commit.message.split('\n')[0])
    } catch { /* the list of changes is a nicety */ }
    return { ok: true, current: mine.slice(0, 9), behind: behind.length ? behind : ['A newer build is available.'], installed }
  } catch (e) {
    return { ok: false, error: (e as Error).message }
  }
}

/** Runs the one-paste updater for a ready-made install in ~/.local/share/turbomc-app. `.deb` installs update with the new .deb instead. */
export async function update(progress: (line: string) => void): Promise<{ ok: boolean; error?: string }> {
  const dir = appDir()
  if (!dir) return { ok: false, error: 'No ready-made install found.' }
  if (dir.startsWith('/opt/')) return { ok: false, error: 'This copy was installed from the .deb: download the new .deb from the Nightly release and install it.' }
  const copy = path.join(os.tmpdir(), 'turbomc-update.sh')
  try { fs.writeFileSync(copy, await text(SCRIPT)) } catch (e) { return { ok: false, error: `could not fetch the updater: ${(e as Error).message}` } }
  return new Promise((resolve) => {
    const child = spawn('bash', [copy], { env: { ...process.env, TURBOMC_APP: dir, TURBOMC_NO_DEPS: '1' }, stdio: ['ignore', 'pipe', 'pipe'] })
    let last = ''
    const each = (d: Buffer) => { for (const l of d.toString().split('\n')) { const c = l.replace(/\x1b\[[0-9;]*m/g, '').trim(); if (c) { last = c; progress(c) } } }
    child.stdout.on('data', each)
    child.stderr.on('data', each)
    child.on('error', (e) => resolve({ ok: false, error: `could not start the updater: ${e.message}` }))
    child.on('exit', (code) => resolve(code === 0 ? { ok: true } : { ok: false, error: last || `the updater stopped with code ${code}` }))
  })
}
