import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
export default defineConfig({ plugins: [svelte()], server: { proxy: { '/pty': { target: 'ws://127.0.0.1:8787', ws: true }, '/echo': { target: 'ws://127.0.0.1:8787', ws: true } } } })
