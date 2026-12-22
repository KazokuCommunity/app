import { defineConfig } from 'vite'

const api = { target: process.env.ZOKU_DEV_API_ORIGIN ?? 'http://127.0.0.1:8080', changeOrigin: false }

export default defineConfig({
  server: {
    host: "localhost", port: 5173, strictPort: true,
    proxy: {
      "/auth/": api,
      "/api/v1/me": api,
      '/api/v1/public/': api,
    },
  },
})
