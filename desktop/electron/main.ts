// TurboMC Server's window (Electron). The core (C++, `turbomc-server --serve`) does the work; this shows it.
// Start-up order matters for how fast it feels: the core connection starts before Electron is even ready, the window is shown the moment
// it exists (its static splash is plain HTML, so it paints before any script runs), and the page fills in when the core answers.
import { app, BrowserWindow, dialog, ipcMain, nativeImage, shell, type IpcMainInvokeEvent } from 'electron'
import * as fs from 'node:fs'
import * as path from 'node:path'
import { Core } from './core'
import * as updates from './updates'

const core = new Core({ appPath: app.getAppPath() })
void core.connect() // starts now, alongside Electron's own start-up

// --- small settings file (the theme-drawn title bar, the window's size) -------------------------------------------------
type Settings = { customFrame?: boolean; bounds?: { width: number; height: number; x?: number; y?: number; max?: boolean } }
const settingsFile = () => path.join(app.getPath('userData'), 'desktop.json')
function loadSettings(): Settings {
  try { return JSON.parse(fs.readFileSync(settingsFile(), 'utf8')) as Settings } catch { return {} }
}
function saveSettings(s: Settings) {
  try { fs.mkdirSync(path.dirname(settingsFile()), { recursive: true }); fs.writeFileSync(settingsFile(), JSON.stringify(s, null, 2)) } catch { /* not worth failing over */ }
}

// --- IPC ----------------------------------------------------------------------------------------------------------------
const broadcast = (channel: string, payload: unknown) => {
  for (const w of BrowserWindow.getAllWindows()) if (!w.isDestroyed()) w.webContents.send(channel, payload)
}
core.on('event', (e) => broadcast('core:event', e))
core.on('state', (s) => broadcast('core:state', s))

function handle(channel: string, fn: (e: IpcMainInvokeEvent, ...args: never[]) => unknown) {
  ipcMain.handle(channel, (e, ...args) => fn(e, ...(args as never[])))
}

function registerIpc() {
  handle('core:call', (_e, method: string, params: unknown) => {
    if (typeof method !== 'string' || !/^[a-z][a-zA-Z.]*$/.test(method)) return { ok: false, error: 'bad request' }
    return core.call(method, params)
  })
  handle('core:state', () => core.state)
  handle('core:retry', () => core.connect())

  // a folder picker for "Import a server you already have" (the old window needed the path typed or pasted)
  handle('dialog:folder', async (e, title: string) => {
    const w = BrowserWindow.fromWebContents(e.sender)
    const opts = { title: typeof title === 'string' ? title : 'Choose a folder', properties: ['openDirectory' as const, 'dontAddToRecent' as const] }
    const r = w ? await dialog.showOpenDialog(w, opts) : await dialog.showOpenDialog(opts)
    return r.canceled ? null : r.filePaths[0] ?? null
  })
  // open a server's folder in the file manager (only an existing folder, never a file or a program)
  handle('shell:openFolder', async (_e, p: string) => {
    if (typeof p !== 'string' || !path.isAbsolute(p)) return 'not a folder'
    try { if (!fs.statSync(p).isDirectory()) return 'not a folder' } catch { return 'that folder no longer exists' }
    return shell.openPath(p)
  })
  handle('shell:openExternal', (_e, url: string) => {
    if (typeof url === 'string' && /^https:\/\//.test(url)) void shell.openExternal(url)
  })

  handle('updates:check', () => updates.check())
  handle('updates:run', (e) => updates.update((line) => { if (!e.sender.isDestroyed()) e.sender.send('updates:progress', line) }))
  handle('app:info', () => ({ version: app.getVersion(), electron: process.versions.electron, platform: process.platform, installedIn: updates.appDir() }))

  handle('window:frame', () => ({ custom: !!loadSettings().customFrame, platform: process.platform }))
  handle('window:setCustomFrame', (_e, on: boolean) => { const s = loadSettings(); s.customFrame = on === true; saveSettings(s) })
  handle('window:control', (e, a: string) => {
    const w = BrowserWindow.fromWebContents(e.sender)
    if (!w) return
    if (a === 'minimize') w.minimize()
    else if (a === 'maximize') (w.isMaximized() ? w.unmaximize() : w.maximize())
    else if (a === 'close') w.close()
  })
  handle('window:restart', () => { app.relaunch(); app.exit(0) })
}

// --- the window -----------------------------------------------------------------------------------------------------------
function icon() {
  // packaged: resources/icon.png (electron-builder extraResources); from source: build/icon.png
  for (const p of [path.join(process.resourcesPath ?? '', 'icon.png'), path.join(app.getAppPath(), 'build', 'icon.png')]) {
    if (fs.existsSync(p)) return nativeImage.createFromPath(p)
  }
  return undefined
}

function createWindow() {
  const s = loadSettings()
  const custom = s.customFrame === true
  const b = s.bounds
  const win = new BrowserWindow({
    width: b?.width ?? 1180, height: b?.height ?? 760, x: b?.x, y: b?.y, minWidth: 760, minHeight: 500,
    title: 'TurboMC Server', icon: icon(),
    // shown at once: the background is the splash's colour, and the splash itself is in index.html, so nothing white ever flashes
    show: true, backgroundColor: '#0b0b0e',
    frame: !custom, autoHideMenuBar: true,
    webPreferences: {
      preload: path.join(__dirname, '../preload/preload.cjs'),
      contextIsolation: true, sandbox: true, nodeIntegration: false, spellcheck: false,
      // keep compiled code between starts, so the second start skips most of the JavaScript parsing
      v8CacheOptions: 'bypassHeatCheck',
      backgroundThrottling: false, // the console keeps up while the window is in the background
    },
  })
  if (b?.max) win.maximize()
  win.on('maximize', () => win.webContents.send('window:state', true))
  win.on('unmaximize', () => win.webContents.send('window:state', false))
  const remember = () => {
    if (win.isDestroyed()) return
    const cur = loadSettings()
    const nb = win.getNormalBounds()
    cur.bounds = { width: nb.width, height: nb.height, x: nb.x, y: nb.y, max: win.isMaximized() }
    saveSettings(cur)
  }
  win.on('close', remember)
  // links open in the browser, never inside the app
  win.webContents.setWindowOpenHandler(({ url }) => { if (/^https:\/\//.test(url)) void shell.openExternal(url); return { action: 'deny' } })
  win.webContents.on('will-navigate', (e, url) => { if (!url.startsWith('file://')) e.preventDefault() })
  if (process.env.TURBOMC_DEVTOOLS === '1') win.webContents.openDevTools({ mode: 'detach' })
  void win.loadFile(path.join(__dirname, '../renderer/index.html'))
  return win
}

if (!app.requestSingleInstanceLock()) {
  app.quit()
} else {
  ;(app as unknown as { setDesktopName?(n: string): void }).setDesktopName?.('turbomc-server.desktop')
  app.on('second-instance', () => {
    const w = BrowserWindow.getAllWindows()[0]
    if (w) { if (w.isMinimized()) w.restore(); w.focus() }
  })
  app.whenReady().then(() => {
    registerIpc()
    createWindow()
    app.on('activate', () => { if (BrowserWindow.getAllWindows().length === 0) createWindow() })
  })
  // closing the window never stops a running Minecraft server: the core keeps it running and quits by itself once idle
  app.on('window-all-closed', () => { core.close(); app.quit() })
}
