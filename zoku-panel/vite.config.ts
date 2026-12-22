import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

const api = { target: 'http://127.0.0.1:8080', changeOrigin: false }

export default defineConfig({
  plugins: [svelte()],
  server: {
    host: '127.0.0.1', port: 5174, strictPort: true,
    proxy: { '/auth/': api, '/api/': api },
  },
})
