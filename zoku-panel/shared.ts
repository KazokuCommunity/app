export type Fields = Record<string, unknown>
export type Api = (path: string, method?: string, body?: object, revision?: number) => Promise<any>
export type Upload = (path: string, file: Blob, type: string, progress: (percent: number) => void, method?: 'POST' | 'PUT') => Promise<any>
/** Galat yang mungkin hilang bila dicoba lagi, misalnya koneksi terputus. */
export class Temporary extends Error {}
export type Question = {
  title: string
  text?: string
  confirm: string
  danger?: boolean
  /** Alasan yang sudah terisi; masuk ke catatan audit. */
  reason: string
  /** Kata yang harus diketik untuk tindakan yang tidak bisa dibatalkan. */
  word?: string
}
export type Tools = {
  api: Api
  upload: Upload
  /** Menjalankan pekerjaan, menampilkan galat, dan mengunci tombol selama berjalan. */
  run: (task: () => Promise<void>) => Promise<void>
  notify: (message: string) => void
  /** Meminta persetujuan dan alasan; null bila dibatalkan. */
  ask: (question: Question) => Promise<string | null>
}
export type Release = {
  id: string; version: string; target: string; kind: 'launcher' | 'modpack'; stable: boolean
  state: 'draft' | 'validating' | 'ready' | 'withdrawn'; last_published: string | null; summary?: string; body?: string
}
export type Operations = { revision: number; maintenance: string; gameAddress: string; discordInvite: string; releases: Release[] | null }

export const staff = '/api/v1/staff/'
export const targets: Record<string, string> = { 'windows-x86_64': 'Windows', 'linux-x86_64': 'Linux', minimal: 'Minimal', regular: 'Regular', highend: 'High End' }
export const variants = ['minimal', 'regular', 'highend']
export const when = (value?: string | null) => value ? new Date(value).toLocaleString('id-ID', { dateStyle: 'medium', timeStyle: 'short' }) : 'Belum pernah'
export const megabytes = (size: number) => (size / 1e6).toLocaleString('id-ID', { maximumFractionDigits: 1 }) + ' MB'

const chunk = 24 * 1024 * 1024
/**
 * Mengirim ZIP sepotong demi sepotong, karena Cloudflare menolak unggahan di atas 100 MB.
 * Server menjawab jumlah byte yang sudah diterima, jadi koneksi yang putus dilanjutkan.
 */
export async function uploadPack(tools: Tools, variant: string, version: string, file: File, progress: (percent: number) => void) {
  const path = staff + 'modpack-zips/uploads'
  const query = new URLSearchParams({ variant, version, size: String(file.size) })
  const { id } = await tools.api(path + '?' + query, 'POST', {})
  let sent = 0, failures = 0
  for (let state = 'uploading'; state === 'uploading';) {
    const part = file.slice(sent, sent + chunk)
    try {
      const reply = await tools.upload(path + '/' + id + '?offset=' + sent, part, 'application/octet-stream',
        percent => progress(Math.floor((sent + part.size * percent / 100) / file.size * 100)), 'PUT')
      sent = reply.received
      state = reply.state
      failures = 0
    } catch (error) {
      if (!(error instanceof Temporary) || ++failures > 5) throw error
      await new Promise(resolve => setTimeout(resolve, failures * 2000))
    }
  }
}

/** Menyimpan catatan rilis bila perlu, lalu menjadikannya aktif. */
export async function publish(api: Api, release: Release, notes: { summary: string; body: string }, reason: string, evidence = '') {
  const path = staff + 'operations'
  if (notes.summary !== release.summary || notes.body !== release.body) {
    const { revision } = await api(path) as Operations
    await api(path, 'POST', { action: 'notes', id: release.id, reason, ...notes }, revision)
  }
  const { revision } = await api(path) as Operations
  await api(path, 'POST', { action: release.last_published ? 'rollback' : 'promote', id: release.id, reason, evidence }, revision)
}
