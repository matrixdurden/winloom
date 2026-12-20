import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [svelte()],
  resolve: { alias: { $lib: new URL("./src/lib", import.meta.url).pathname, $kit: new URL("./src/kit", import.meta.url).pathname } },
  build: { target: 'chrome120', assetsInlineLimit: 0, chunkSizeWarningLimit: 1500 },
  server: { host: '127.0.0.1' },
})
