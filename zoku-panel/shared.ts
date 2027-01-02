import { locale, t } from './i18n'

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
  runUpload: (task: () => Promise<void>) => Promise<void>
  notify: (message: string) => void
  /** Memuat data halaman sekarang, dan lagi saat tombol muat ulang ditekan. */
  refresh: (load: () => Promise<void>) => void
  /** Meminta persetujuan dan alasan; null bila dibatalkan. */
  ask: (question: Question) => Promise<string | null>
}
export type Release = {
  id: string; version: string; target: string; kind: 'launcher' | 'modpack'; stable: boolean
  state: 'draft' | 'validating' | 'ready' | 'withdrawn'; last_published: string | null; summary?: string; body?: string
}
export type Operations = {
  revision: number; maintenance: string; gameAddress: string; discordInvite: string
  s3Available?: boolean; s3?: { configured: boolean; enabled: boolean; endpoint: string; bucket: string; region: string }
  releases: Release[] | null
}
export const storageOptions = [
  { value: 'disk', title: t('Local disk', 'Disk lokal'), text: t('On this server', 'Di server ini') },
  { value: 's3', title: 'S3', text: t('Private bucket', 'Bucket privat') },
]

export type AuditEvent = { id: number; actor: string; action: string; target: string; reason: string; created_at: string }
export const actions: Record<string, string> = {
  'POST /api/v1/staff/releases': t('Installer created', 'Installer dibuat'), 'POST /api/v1/staff/releases/{id}/artifacts': t('Installer uploaded', 'Installer diunggah'),
  'POST /api/v1/staff/releases/{id}/validate': t('Installer checked', 'Installer diperiksa'), 'POST /api/v1/staff/releases/{id}/withdraw': t('Installer withdrawn', 'Installer ditarik'),
  'validation.done': t('Installer passed checks', 'Installer lolos pemeriksaan'), 'validation.failed': t('Installer failed checks', 'Installer gagal diperiksa'),
  'pack.zip.published': t('Modpack published', 'Modpack diterbitkan'), 'operations.notes': t('Release notes saved', 'Catatan rilis disimpan'),
  'operations.promote': t('Version published', 'Versi diterbitkan'), 'operations.rollback': t('Rolled back to an older version', 'Kembali ke versi lama'),
  'operations.maintenance': t('Announcement changed', 'Pengumuman diubah'), 'operations.connections': t('Connections changed', 'Sambungan diubah'),
  'operations.s3_uploads': t('S3 upload setting changed', 'Pengaturan unggahan S3 diubah'),
  'player.password_reset': t('Player password changed', 'Password pemain diganti'), 'game.token_created': t('Server token created', 'Token server dibuat'), 'roles.changed': t('Role changed', 'Peran diubah'),
  'account.invited': t('Account invited', 'Akun diundang'), 'account.updated': t('Account changed', 'Akun diubah'), 'account.deleted': t('Account deleted', 'Akun dihapus'),
  'account.sessions_revoked': t('Sessions ended', 'Sesi dicabut'), 'account.invite_requested': t('Invitation resent', 'Undangan dikirim ulang'),
  'account.reset_requested': t('Password link sent', 'Tautan kata sandi dikirim'), 'account.mfa_setup_requested': t('Authenticator link sent', 'Tautan autentikator dikirim'),
  'account.passkey_added': t('Passkey added', 'Passkey ditambahkan'), 'account.passkey_removed': t('Passkey removed', 'Passkey dihapus'),
  'staff.authenticator_enrolled': t('Authenticator set up', 'Autentikator dipasang'), bootstrap: t('First admin created', 'Admin pertama dibuat'),
}

export const staff = '/api/v1/staff/'
export const launcherTargets = {
  'windows-x86_64': { title: 'Windows', extension: '.exe' },
  'linux-x86_64': { title: 'Linux', extension: '.tar.gz' },
  'linux-deb-x86_64': { title: 'Debian / Ubuntu (.deb)', extension: '.deb' },
}
export const targets: Record<string, string> = {
  ...Object.fromEntries(Object.entries(launcherTargets).map(([target, details]) => [target, details.title])),
  minimal: 'Minimal', regular: 'Regular', highend: 'High End',
}
export const variants = ['minimal', 'regular', 'highend']
export const when = (value?: string | null) => value ? new Date(value).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' }) : t('Never', 'Belum pernah')
/** "3 menit lalu", untuk hal yang baru terjadi. */
export function ago(value: string) {
  const seconds = (new Date(value).getTime() - Date.now()) / 1000
  const format = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' })
  for (const [unit, size] of [['day', 86400], ['hour', 3600], ['minute', 60]] as const) {
    if (Math.abs(seconds) >= size) return format.format(Math.round(seconds / size), unit)
  }
  return t('just now', 'baru saja')
}
export const isVersion = (value: string) => /^(0|[1-9]\d{0,8})(\.(0|[1-9]\d{0,8})){2}$/.test(value.trim())
export const versionProblem = (value: string) => isVersion(value) ? '' : t('Write three numbers with dots, for example 1.2.0.', 'Tulis tiga angka dengan titik, misalnya 1.2.0.')
/** Menaikkan angka ke-`part` dan mengosongkan angka di belakangnya. */
export function bump(version: string | undefined, part: 0 | 1 | 2) {
  if (!version) return '1.0.0'
  const numbers = version.split('.').map(Number)
  return numbers.map((number, index) => index < part ? number : index === part ? number + 1 : 0).join('.')
}
/** base64url, bentuk yang dipakai passkey. */
export const decode = (text: string) => Uint8Array.from(atob(text.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0))
export const encode = (buffer: ArrayBuffer) => btoa(String.fromCharCode(...new Uint8Array(buffer))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
export const megabytes = (size: number) => size < 1e6 ? Math.ceil(size / 1000) + ' KB' : (size / 1e6).toLocaleString(locale, { maximumFractionDigits: 1 }) + ' MB'

const chunk = 24 * 1024 * 1024
/**
 * Mengirim ZIP sepotong demi sepotong, karena Cloudflare menolak unggahan di atas 100 MB.
 * Server menjawab jumlah byte yang sudah diterima, jadi koneksi yang putus dilanjutkan.
 */
export async function uploadPack(tools: Tools, variant: string, version: string, file: File, notes: { summary: string; body: string }, progress: (percent: number) => void, storage = 'disk') {
  const path = staff + 'modpack-zips/uploads'
  const query = new URLSearchParams({ variant, version, size: String(file.size), storage })
  const { id } = await tools.api(path + '?' + query, 'POST', notes)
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
