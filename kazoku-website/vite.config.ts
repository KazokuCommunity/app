import { readFileSync } from 'node:fs'
import { defineConfig, type Plugin } from 'vite'
import { releaseNotes, renderNotes } from '../release-notes'

const api = { target: process.env.ZOKU_DEV_API_ORIGIN ?? 'http://127.0.0.1:8080', changeOrigin: false }

const read = (name: string) => readFileSync(new URL(name, import.meta.url), 'utf8')
const descriptions: Record<string, string> = {
  terms: "[[Terms for using Kazoku's website, launcher, modpacks, and Minecraft server.||Ketentuan memakai website, launcher, modpack, dan server Minecraft Kazoku.]]",
  privacy: '[[What data Kazoku uses, why, and where it is kept.||Data yang dipakai Kazoku, untuk apa, dan di mana disimpan.]]',
}
/**
 * Tiap halaman punya versi Inggris di akar dan versi Indonesia di /id/. Keduanya dari templat
 * yang sama; [[Inggris||Indonesia]] memilih teksnya.
 */
const pages: Plugin = {
  name: 'zoku-pages',
  transformIndexHtml: {
    order: 'pre',
    handler: (_, { path }) => {
      const indonesian = path.startsWith('/id/')
      const page = /(terms|privacy|changelog)\/index\.html$/.exec(path)?.[1]
      let html = read('index.html')
      if (page === 'changelog') {
        const changes = releaseNotes(read('../CHANGELOG.md'), 'launcher')
        const title = '[[Launcher changelog||Catatan perubahan launcher]]'
        const fill: Record<string, string> = {
          page,
          title,
          description: '[[Release notes for ZokuLauncher.||Catatan rilis ZokuLauncher.]]',
          body: '<h1>' + title + '</h1>'
            + (indonesian ? '' : '<p>Release notes are written in Indonesian.</p>')
            + renderNotes(changes),
        }
        html = read('legal/page.html').replace(/\{\{(\w+)\}\}/g, (_, name) => fill[name])
      } else if (page) {
        const text = read(`legal/${page}.${indonesian ? 'id' : 'en'}.md`)
        const fill: Record<string, string> = { page, description: descriptions[page], title: /^# (.+)$/m.exec(text)![1].trim(), body: renderNotes(text) }
        html = read('legal/page.html').replace(/\{\{(\w+)\}\}/g, (_, name) => fill[name])
      }
      return html.replace(/\[\[(.*?)\|\|(.*?)\]\]/g, (_, english, other) => indonesian ? other : english)
    },
  },
}

export default defineConfig({
  plugins: [pages],
  build: { rollupOptions: { input: ['', 'terms/', 'privacy/', 'changelog/', 'id/', 'id/terms/', 'id/privacy/', 'id/changelog/'].map(folder => folder + 'index.html') } },
  server: {
    host: "localhost", port: 5173, strictPort: true,
    proxy: {
      "/auth/": api,
      "/api/v1/me": api,
      '/api/v1/public/': api,
    },
  },
})
