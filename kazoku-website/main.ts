const releases = document.querySelector<HTMLElement>('#rilis')!
const modpack = document.querySelector<HTMLElement>('#modpack')!
const account = document.querySelector<HTMLElement>('#account')!
const server = document.querySelector<HTMLElement>('#server')!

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

async function loadReleases() {
  releases.replaceChildren(element('p', 'Memeriksa installer…'))
  try {
    const result = await read<{data: Installer[]}>('/api/v1/public/launcher-releases?channel=stable')
    if (!result || result.data.length === 0) {
      releases.replaceChildren(element('h3', 'Menunggu rilis perdana'),
        element('p', 'Installer Windows dan Linux 64-bit akan tersedia di sini setelah dirilis.'))
      return
    }
    const list = document.createDocumentFragment()
    for (const file of result.data) {
      const platform = file.target === 'windows-x86_64' ? 'Windows 64-bit'
        : file.target === 'linux-x86_64' ? 'Linux 64-bit' : null
      if (!platform || !file.artifact_id || !file.version || !(file.size_bytes > 0) || !/^[a-f0-9]{64}$/i.test(file.sha256)) continue
      if (file.experimental) list.append(element('h3', 'Rilis percobaan lokal'))
      const link = element('a', (file.experimental ? 'Unduh berkas uji · ' : 'Unduh untuk ') + platform)
      link.className = 'button'
      link.href = '/api/v1/public/downloads/' + encodeURIComponent(file.artifact_id)
      list.append(link, element('p', 'Versi ' + file.version + ' · ' + (file.size_bytes / 1e6).toFixed(1) + ' MB'))
      if (file.notes) list.append(element('p', file.notes))
      const hash = element('details', '')
      hash.append(element('summary', 'Periksa SHA-256'), element('code', file.sha256))
      list.append(hash)
    }
    if (!list.childElementCount) throw new Error('Invalid release')
    releases.replaceChildren(list)
  } catch {
    releases.replaceChildren(element('p', 'Daftar unduhan belum bisa dimuat.'), action('Coba lagi', loadReleases))
  }
}

type Modpack = { version: string, size_bytes: number, sha256: string, minecraft: string, neoforge: string }

async function loadModpack() {
  modpack.replaceChildren(element('p', 'Memeriksa modpack…'))
  try {
    const result = await read<{data: Modpack}>('/api/v1/public/modpack')
    if (!result) {
      modpack.replaceChildren(element('p', 'Modpack belum diterbitkan.'))
      return
    }
    const pack = result.data
    const link = element('a', 'Unduh Modpack (ZIP)')
    link.className = 'button'
    link.href = '/api/v1/public/modpack/download'
    const hash = element('details', '')
    hash.append(element('summary', 'Periksa SHA-256'), element('code', pack.sha256))
    modpack.replaceChildren(link,
      element('p', 'Versi ' + pack.version + ' · ' + (pack.size_bytes / 1e6).toFixed(1) + ' MB'),
      element('p', 'Tanpa launcher: pasang Minecraft ' + pack.minecraft + ' dan NeoForge ' + pack.neoforge + ', lalu ekstrak folder mods dan config ke folder game.'),
      hash)
  } catch {
    modpack.replaceChildren(element('p', 'Modpack belum bisa dimuat.'), action('Coba lagi', loadModpack))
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

async function loadServer() {
  try {
    const result = await read<{data: {status: string, maintenance_message?: string}}>('/api/v1/public/servers/kazoku')
    if (!result) return
    const { status, maintenance_message } = result.data
    const labels: Record<string, string> = {online: 'Server aktif', offline: 'Server tidak aktif', maintenance: 'Pemeliharaan server'}
    server.textContent = [labels[status] ?? 'Status server belum tersedia', maintenance_message].filter(Boolean).join(' · ')
  } catch {
    server.replaceChildren(action('Periksa status server lagi', loadServer))
  }
}

const issue = new URLSearchParams(location.search).get('auth')
const authIssue = issue === 'cancelled' ? 'Login dibatalkan.' : ''
document.querySelector('#akses-akun')!.addEventListener('toggle', event => {
  if ((event as ToggleEvent).newState === 'open') loadAccount()
})
loadReleases()
loadModpack()
loadServer()

if (authIssue) document.querySelector<HTMLElement>('#akses-akun')!.showPopover()
