import type { TurboMcApi } from '../../electron/preload'

declare global {
  interface Window { turbomc: TurboMcApi }
}
export {}
