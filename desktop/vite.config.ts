import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import * as fs from 'node:fs'
import * as path from 'node:path'

// The splash in index.html carries the app's logo inline (branding/icon.svg, made by scripts/gen-icons.mjs), so it paints before any script loads.
const logo = () => ({
  name: 'inline-logo',
  transformIndexHtml: (html: string) => html.replace('<!--LOGO-->', fs.readFileSync(path.resolve(import.meta.dirname, '../branding/icon.svg'), 'utf8').replace(/<svg /, '<svg class="splash-logo" ')),
})

export default defineConfig({
  plugins: [react(), logo()],
  root: path.resolve(import.meta.dirname, 'src/renderer'),
  base: './',
  build: { outDir: path.resolve(import.meta.dirname, 'out/renderer'), emptyOutDir: true, target: 'chrome140', modulePreload: { polyfill: false } },
})
