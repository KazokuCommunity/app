export type Fields = Record<string, unknown>
export type Api = (path: string, method?: string, body?: object, revision?: number) => Promise<any>
export type Upload = (path: string, file: File, type: string, progress: (percent: number) => void) => Promise<any>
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
export const targets: Record<string, string> = { 'windows-x86_64': 'Windows', 'linux-x86_64': 'Linux', minimal: 'Minimal', regular: 'Regular' }
export const when = (value?: string | null) => value ? new Date(value).toLocaleString('id-ID', { dateStyle: 'medium', timeStyle: 'short' }) : 'Belum pernah'
export const megabytes = (size: number) => (size / 1e6).toLocaleString('id-ID', { maximumFractionDigits: 1 }) + ' MB'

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
