import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

// `npm run dev` proxies to the hxgo exe (or `npm run mock`) on HXGO_TARGET.
const target = process.env.HXGO_TARGET || 'http://127.0.0.1:8788'
const ws = { target, ws: true, changeOrigin: false }
export default defineConfig({
  plugins: [svelte()],
  build: { target: 'es2022', chunkSizeWarningLimit: 900 },
  server: { host: true, proxy: { '/api': target, '/agent': target, '/ws': ws } },
})
