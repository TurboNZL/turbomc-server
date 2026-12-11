// The bridge the page uses: `window.turbomc`. Only these calls cross from the page to the main process.
import { contextBridge, ipcRenderer, webUtils } from 'electron'

type Answer = { ok: boolean; result?: unknown; error?: string }
type CoreState = { phase: 'connecting' | 'starting' | 'ready' | 'failed'; message: string; dataDir?: string }

const on = <T>(channel: string, cb: (v: T) => void) => {
  const h = (_e: unknown, v: T) => cb(v)
  ipcRenderer.on(channel, h)
  return () => { ipcRenderer.removeListener(channel, h) }
}

const api = {
  core: {
    call: (method: string, params?: unknown): Promise<Answer> => ipcRenderer.invoke('core:call', method, params ?? {}),
    state: (): Promise<CoreState> => ipcRenderer.invoke('core:state'),
    retry: (): Promise<void> => ipcRenderer.invoke('core:retry'),
    onEvent: (cb: (e: Record<string, unknown>) => void) => on('core:event', cb),
    onState: (cb: (s: CoreState) => void) => on('core:state', cb),
  },
  pickFolder: (title: string): Promise<string | null> => ipcRenderer.invoke('dialog:folder', title),
  /** The real path of a folder dropped onto the window (Electron no longer puts it on File objects). */
  pathOf: (file: File): string => webUtils.getPathForFile(file),
  openFolder: (p: string): Promise<string> => ipcRenderer.invoke('shell:openFolder', p),
  openExternal: (url: string): Promise<void> => ipcRenderer.invoke('shell:openExternal', url),
  updates: {
    check: () => ipcRenderer.invoke('updates:check'),
    run: () => ipcRenderer.invoke('updates:run'),
    onProgress: (cb: (line: string) => void) => on('updates:progress', cb),
  },
  info: (): Promise<{ version: string; electron: string; platform: string; installedIn: string | null }> => ipcRenderer.invoke('app:info'),
  window: {
    frame: (): Promise<{ custom: boolean; platform: string }> => ipcRenderer.invoke('window:frame'),
    setCustomFrame: (on: boolean): Promise<void> => ipcRenderer.invoke('window:setCustomFrame', on),
    control: (a: 'minimize' | 'maximize' | 'close'): Promise<void> => ipcRenderer.invoke('window:control', a),
    onState: (cb: (max: boolean) => void) => on('window:state', cb),
    restart: (): Promise<void> => ipcRenderer.invoke('window:restart'),
  },
}

export type TurboMcApi = typeof api
contextBridge.exposeInMainWorld('turbomc', api)
