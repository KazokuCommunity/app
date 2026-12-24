const find = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector)!
const releases = find('#rilis')
const account = find('#account')
const server = find('#server')

function element<K extends keyof HTMLElementTagNameMap>(tag: K, text: string) {
  const node = document.createElement(tag)
  node.textContent = text
  return node
}

function action(label: string, run: () => void) {
  const button = element('button', label)
  button.className = 'button'
  button.onclick = run
  return button
}

async function read<T>(path: string): Promise<T | null> {
  const response = await fetch(path, {
    headers: { Accept: 'application/json' },
    cache: 'no-store',
    signal: AbortSignal.timeout(8000),
  })
  // A static preview may return index.html for an unconfigured service.
  if (response.status === 404 || (response.ok && response.headers.get('content-type')?.includes('text/html'))) return null
  if (!response.ok) throw new Error(String(response.status))
  return response.json()
}

type Installer = {
  target: string
  version: string
  artifact_id: string
  size_bytes: number
  sha256: string
  notes?: string
  experimental?: boolean
}
const platforms: Record<string, string> = { 'windows-x86_64': 'Windows', 'linux-x86_64': 'Linux' }
const megabytes = (size: number) => (size / 1e6).toLocaleString('id-ID', { maximumFractionDigits: 1 }) + ' MB'

function checksum(value: string) {
  const box = element('details', '')
  box.className = 'sum'
  box.append(element('summary', 'Periksa SHA-256'), element('code', value))
  return box
}
function download(label: string, href: string) {
  const link = element('a', label)
  link.className = 'button'
  link.href = href
  return link
}

/** Tombol utama langsung mengunduh installer yang cocok dengan komputer pengunjung. */
function featureInstaller(files: Installer[]) {
  const agent = navigator.userAgent
  const target = /Windows/.test(agent) ? 'windows-x86_64' : /Linux/.test(agent) && !/Android/.test(agent) ? 'linux-x86_64' : ''
  const file = files.find(item => item.target === target)
  if (!file) return
  const button = find<HTMLAnchorElement>('#utama-unduh')
  button.textContent = 'Unduh untuk ' + platforms[target]
  button.href = '/api/v1/public/downloads/' + encodeURIComponent(file.artifact_id)
  find('#utama-info').textContent = 'ZokuLauncher ' + file.version + ', ' + megabytes(file.size_bytes)
}

async function loadReleases() {
  releases.replaceChildren(element('p', 'Memeriksa installer…'))
  try {
    const result = await read<{data: Installer[]}>('/api/v1/public/launcher-releases?channel=stable')
    const files = (result?.data ?? []).filter(file => platforms[file.target] && file.artifact_id && file.version
      && file.size_bytes > 0 && /^[a-f0-9]{64}$/i.test(file.sha256))
      .sort((a, b) => b.target.localeCompare(a.target))
    if (!files.length) {
      releases.replaceChildren(element('p', 'Installer belum dirilis. Sementara ini, modpack bisa dipakai dengan launcher lain.'))
      return
    }
    featureInstaller(files)
    releases.replaceChildren(...files.map(file => {
      const row = element('article', '')
      row.className = 'file'
      const info = element('p', 'Versi ' + file.version + ', ' + megabytes(file.size_bytes) + (file.experimental ? ' (uji lokal)' : ''))
      info.className = 'quiet'
      row.append(element('h3', platforms[file.target] + ' 64-bit'), info,
        download('Unduh', '/api/v1/public/downloads/' + encodeURIComponent(file.artifact_id)), checksum(file.sha256))
      return row
    }))
  } catch {
    releases.replaceChildren(element('p', 'Daftar installer gagal dimuat. Periksa koneksi Anda.'), action('Muat lagi', loadReleases))
  }
}

type Modpack = { variant: string, version: string, size_bytes: number, sha256: string, minecraft: string, neoforge: string }

async function loadModpacks() {
  const cards = document.querySelectorAll<HTMLElement>('.pack')
  const fill = (card: HTMLElement, ...nodes: Node[]) => card.querySelector('.slot')!.replaceChildren(...nodes)
  try {
    const packs = (await read<{data: Modpack[]}>('/api/v1/public/modpacks'))?.data ?? []
    for (const card of cards) {
      const pack = packs.find(item => item.variant === card.dataset.variant)
      if (!pack) {
        fill(card, element('p', 'Belum diterbitkan.'))
        continue
      }
      fill(card, download('Unduh ZIP', '/api/v1/public/modpack/download?variant=' + pack.variant),
        element('p', 'Versi ' + pack.version + ', ' + megabytes(pack.size_bytes)), checksum(pack.sha256))
    }
    const manual = find('#manual')
    manual.hidden = !packs.length
    if (packs[0]) manual.textContent = 'ZIP hanya diperlukan tanpa ZokuLauncher. Pakai Minecraft ' + packs[0].minecraft + ' dan NeoForge ' + packs[0].neoforge + '.'
  } catch {
    for (const card of cards) fill(card, element('p', 'Modpack gagal dimuat.'), action('Muat lagi', loadModpacks))
  }
}

async function loadAccount() {
  const intro = element('p', 'ZokuAccount saat ini hanya dipakai pengelola.')
  account.replaceChildren(intro, element('p', 'Memeriksa layanan akun…'))
  try {
    type Session = { authenticated: boolean, configured?: boolean, email_enabled?: boolean, csrf_token: string }
    const response = await read<Session | {data: Session}>('/auth/session')
    if (!response) {
      account.replaceChildren(intro, element('p', 'Login dan pendaftaran belum tersedia.'))
      return
    }
    const session = 'data' in response ? response.data : response
    if (session.configured === false) {
      account.replaceChildren(intro, element('p', 'Layanan ZokuAccount belum tersedia.'))
      return
    }
    if (!session.authenticated) {
      const login = element('a', 'Masuk')
      login.className = 'button'
      login.href = '/auth/login'
      const register = element('a', 'Buat akun')
      register.href = '/auth/register'
      account.replaceChildren(intro, login, register)
      if (session.email_enabled) {
        const recover = element('a', 'Lupa kata sandi?')
        recover.href = '/auth/recover'
        account.append(recover)
      }
      if (authIssue) account.append(element('p', authIssue))
      return
    }
    const me = await read<{data: {display_name: string, account_id: string}}>('/api/v1/me')
    if (!me || !session.csrf_token) throw new Error('Incomplete session')
    const logout = action('Keluar', async () => {
      logout.disabled = true
      try {
        const exit = await fetch('/auth/logout', {
          method: 'POST', headers: { 'X-CSRF-Token': session.csrf_token },
          signal: AbortSignal.timeout(8000)
        })
        if (!exit.ok) throw new Error('Logout failed')
        const location = exit.headers.get('Location')
        if (location) window.location.assign(location)
        else await Promise.all([loadAccount(),loadReleases()])
      } catch {
        account.replaceChildren(element('p', 'Belum berhasil keluar.'), action('Periksa sesi', loadAccount))
      }
    })
    account.replaceChildren(element('p', 'Masuk sebagai ' + me.data.display_name), element('p', 'ID akun ' + me.data.account_id), logout)
    if (session.email_enabled) {
      const email = element('a', 'Verifikasi email')
      email.href = '/auth/email'
      account.append(email)
    }
  } catch {
    account.replaceChildren(element('p', 'Sesi belum bisa diperiksa.'), action('Coba lagi', loadAccount))
  }
}

type Status = { status: string, maintenance_message?: string, players?: {online: number, max: number} | null, discord_invite?: string }

async function loadServer() {
  const text = server.lastElementChild!
  try {
    const status = (await read<{data: Status}>('/api/v1/public/servers/kazoku'))?.data
    const labels: Record<string, string> = { online: 'Server menyala', offline: 'Server sedang mati', maintenance: 'Server dalam pemeliharaan' }
    server.dataset.state = status?.status ?? ''
    text.textContent = [labels[status?.status ?? ''] ?? 'Status server belum tersedia',
      status?.maintenance_message || (status?.players ? status.players.online + ' dari ' + status.players.max + ' pemain' : '')].filter(Boolean).join(', ')
    const invite = status?.discord_invite ?? ''
    const discord = find<HTMLAnchorElement>('#discord')
    discord.hidden = !/^https:\/\/discord\.(gg|com)\//.test(invite)
    if (!discord.hidden) discord.href = invite
  } catch {
    text.textContent = 'Status server belum tersedia'
  }
}

const issue = new URLSearchParams(location.search).get('auth')
const authIssue = issue === 'cancelled' ? 'Login dibatalkan.' : ''
document.querySelector('#akses-akun')!.addEventListener('toggle', event => {
  if ((event as ToggleEvent).newState === 'open') loadAccount()
})
loadReleases()
loadModpacks()
loadServer()

if (authIssue) document.querySelector<HTMLElement>('#akses-akun')!.showPopover()
