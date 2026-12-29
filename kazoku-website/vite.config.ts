import { readFileSync } from 'node:fs'
import { defineConfig, type Plugin } from 'vite'

const api = { target: process.env.ZOKU_DEV_API_ORIGIN ?? 'http://127.0.0.1:8080', changeOrigin: false }

/** Naskah di legal/*.md juga dibaca ZokuLauncher, jadi hanya ada satu sumber. */
function render(markdown: string) {
  const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;')
  const inline = (text: string) => escape(text)
    .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
    .replace(/\[(.+?)\]\((https:\/\/[^)\s]+)\)/g, '<a href="$2" rel="noopener">$1</a>')
  return markdown.replace(/\r/g, '').trim().split(/\n{2,}/).map(block => {
    const heading = /^(#{1,2}) (.+)$/.exec(block)
    if (heading) return `<h${heading[1].length}>${inline(heading[2])}</h${heading[1].length}>`
    if (block.startsWith('- ')) return `<ul>${block.split('\n').map(line => `<li>${inline(line.slice(2))}</li>`).join('')}</ul>`
    return `<p>${inline(block)}</p>`
  }).join('\n')
}
const legal: Plugin = {
  name: 'zoku-legal',
  transformIndexHtml: html => html.replace(/<!-- isi:(\w+) -->/, (_, name) => render(readFileSync(new URL(`legal/${name}.md`, import.meta.url), 'utf8'))),
}

export default defineConfig({
  plugins: [legal],
  build: { rollupOptions: { input: ['index.html', 'ketentuan/index.html', 'privasi/index.html'] } },
  server: {
    host: "localhost", port: 5173, strictPort: true,
    proxy: {
      "/auth/": api,
      "/api/v1/me": api,
      '/api/v1/public/': api,
    },
  },
})
