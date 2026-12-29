<script lang="ts">
  import { onMount } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import Overview from './Overview.svelte'
  import Modpack from './Modpack.svelte'
  import Players from './Players.svelte'
  import Releases from './Releases.svelte'
  import Server from './Server.svelte'
  import Accounts from './Accounts.svelte'
  import Security from './Security.svelte'
  import Audit from './Audit.svelte'
  import Field from './ui/Field.svelte'
  import Modal from './ui/Modal.svelte'
  import { Temporary, type Question, type Tools } from './shared'
  import mark from '../kazoku-website/assets/torii.svg'

  type Profile = { account_id: string; display_name: string; roles: string[] }
  const pages: { id: string; label: string; icon: IconName; group: string }[] = [
    { id: 'ringkasan', label: 'Ringkasan', icon: 'home', group: '' },
    { id: 'pemain', label: 'Pemain', icon: 'players', group: 'Server' },
    { id: 'server', label: 'Sambungan', icon: 'server', group: 'Server' },
    { id: 'modpack', label: 'Modpack', icon: 'cube', group: 'Rilis' },
    { id: 'rilis', label: 'Launcher', icon: 'rocket', group: 'Rilis' },
    { id: 'akun', label: 'Akun admin', icon: 'key', group: 'Panel' },
    { id: 'keamanan', label: 'Keamanan', icon: 'shield', group: 'Panel' },
    { id: 'audit', label: 'Catatan audit', icon: 'list', group: 'Panel' },
  ]
  const groups = [...new Set(pages.map(item => item.group))]
  let page = $state('ringkasan')
  let emailEnabled = $state(false)
  let profile = $state<Profile | null>(null)
  let csrf = ''
  let working = $state(0), loading = $state(true), configured = $state(true)
  let notice = $state<{ text: string; bad: boolean; link?: string } | null>(null)
  const busy = $derived(working > 0)
  const here = $derived(pages.find(item => item.id === page)!)
  let menu = $state(false)
  const issue = new URLSearchParams(location.search).get('auth')

  class Failure extends Error {
    link?: string
    constructor(message: string, link?: string) { super(message); this.link = link }
  }

  function explain(status: number, code: string, path: string) {
    const account = path.includes('/accounts')
    if (status === 401) { profile = null; csrf = ''; return new Failure('Sesi berakhir. Masuk lagi untuk melanjutkan.', '/auth/login') }
    if (code === 'reauth_required') return new Failure('Tindakan ini perlu login yang masih baru (5 menit).', '/auth/login')
    if (code === 'passkey_limit') return new Failure('Paling banyak 10 passkey per akun. Hapus yang tidak dipakai.')
    if (path.endsWith('/passkeys') && status === 404) return new Failure('Passkey ditolak atau waktunya habis. Coba tambahkan lagi.')
    return new Failure(({
      403: 'Akses ditolak. Akun ini tidak lagi berperan Admin atau halaman perlu dimuat ulang.',
      404: 'Data tidak ditemukan. Muat ulang halaman ini.',
      409: account ? 'Bertentangan dengan data sekarang. Periksa nama pengguna, email, dan bahwa masih ada admin aktif lain.' : 'Sudah ada, atau keadaannya berubah. Muat ulang lalu periksa lagi.',
      412: 'Data baru saja diubah orang lain. Muat ulang lalu coba lagi.',
      413: 'Berkas kosong atau terlalu besar.',
      422: 'Ada isian yang tidak sesuai. Periksa format dan panjangnya.',
      429: 'Terlalu banyak permintaan. Coba lagi beberapa menit lagi.',
    } as Record<number, string>)[status] ?? 'Layanan tidak menjawab dengan benar (HTTP ' + status + '). Coba lagi.')
  }
  function guarded(revision?: number) {
    const headers: Record<string, string> = { 'X-CSRF-Token': csrf, 'Idempotency-Key': crypto.randomUUID() }
    if (revision !== undefined) headers['If-Match'] = '"' + revision + '"'
    return headers
  }
  const api: Tools['api'] = async (path, method = 'GET', body, revision) => {
    const headers = method === 'GET' ? undefined : { ...guarded(revision), 'Content-Type': 'application/json' }
    let response: Response
    try {
      response = await fetch(path, { method, headers, body: body && JSON.stringify(body), cache: 'no-store', signal: AbortSignal.timeout(20000) })
    } catch { throw new Failure('Server tidak terjangkau. Periksa koneksi lalu coba lagi.') }
    if (response.status === 204) return
    const result = await response.json().catch(() => null)
    if (!response.ok) throw explain(response.status, result?.code ?? '', path)
    return result?.data ?? result
  }
  // XMLHttpRequest dipakai karena fetch tidak melaporkan kemajuan unggahan.
  const upload: Tools['upload'] = (path, file, type, progress, method = 'POST') => new Promise((resolve, reject) => {
    const request = new XMLHttpRequest()
    request.open(method, path)
    request.timeout = 600000
    for (const [name, value] of Object.entries({ ...guarded(), 'Content-Type': type })) request.setRequestHeader(name, value)
    request.upload.onprogress = event => progress(event.lengthComputable ? Math.round(event.loaded / event.total * 100) : 0)
    request.ontimeout = request.onerror = () => reject(new Temporary('Unggahan terputus. Periksa koneksi lalu unggah lagi.'))
    request.onload = () => {
      let result: any = null
      try { result = JSON.parse(request.responseText) } catch { /* Balasan proxy bukan JSON. */ }
      if (request.status < 300) resolve(result?.data)
      // Kode 5xx dari proxy atau layanan yang sedang dimulai ulang layak dicoba lagi.
      else if (request.status >= 500) reject(new Temporary('Server tidak menerima unggahan (HTTP ' + request.status + '). Coba lagi.'))
      else reject(explain(request.status, result?.code ?? '', path))
    }
    request.send(file)
  })
  const run: Tools['run'] = async task => {
    working++; notice = null
    try { await task() }
    catch (e) { notice = { text: e instanceof Error ? e.message : 'Permintaan gagal.', bad: true, link: e instanceof Failure ? e.link : undefined } }
    finally { working-- }
  }
  const notify = (text: string) => { notice = { text, bad: false } }

  let reload = $state<(() => Promise<void>) | undefined>()
  const refresh: Tools['refresh'] = load => { reload = load; void run(load) }

  let question = $state<Question | null>(null), reason = $state(''), typed = $state('')
  let answer: ((value: string | null) => void) | undefined
  const ask: Tools['ask'] = next => {
    question = next; reason = next.reason; typed = ''
    return new Promise(resolve => { answer = resolve })
  }
  function settle(value: string | null) { question = null; answer?.(value); answer = undefined }
  const allowed = $derived(!!reason.trim() && (!question?.word || typed === question.word))
  const tools: Tools = { api, upload, run, notify, refresh, ask }

  async function init() {
    try {
      const session = await api('/auth/session')
      configured = session.configured !== false
      emailEnabled = session.email_enabled === true
      if (!session.authenticated) return
      csrf = session.csrf_token
      const me: Profile = await api('/api/v1/me')
      if (!me.roles.includes('admin')) throw Error('ZokuPanel memerlukan peran Admin.')
      profile = me
    } finally { loading = false }
  }
  async function logout() {
    await api('/auth/logout', 'POST')
    location.assign('/')
  }
  function route() {
    const next = location.hash.slice(1)
    page = pages.some(item => item.id === next) ? next : 'ringkasan'
    notice = null; menu = false; reload = undefined
    document.title = pages.find(item => item.id === page)!.label + ' · ZokuPanel'
  }
  onMount(() => {
    route()
    void run(init)
    addEventListener('hashchange', route)
    return () => removeEventListener('hashchange', route)
  })
</script>

{#if profile}
  <div class="shell">
    <aside class={{ open: menu }}>
      <a class="brand" href="#ringkasan"><img src={mark} width="26" height="26" alt="">ZokuPanel</a>
      <button class="icon menu" aria-label="Menu" aria-expanded={menu} onclick={() => menu = !menu}><Icon name={menu ? 'close' : 'menu'} /></button>
      <nav aria-label="Halaman panel">
        {#each groups as group}
          <div>{#if group}<p>{group}</p>{/if}
            {#each pages.filter(item => item.group === group) as item (item.id)}
              <a href={'#' + item.id} aria-current={page === item.id ? 'page' : undefined}><Icon name={item.icon} /><span>{item.label}</span></a>
            {/each}</div>
        {/each}
      </nav>
      <div class="who">
        <span class="avatar" aria-hidden="true">{profile.display_name.slice(0, 1).toUpperCase()}</span>
        <span class="grow"><b>{profile.display_name}</b><small>Admin</small></span>
        <button class="icon" aria-label="Keluar" data-tip="Keluar" disabled={busy} onclick={() => run(logout)}><Icon name="logout" /></button>
      </div>
    </aside>
    <main aria-busy={busy}>
      <header class="top">
        <h1>{here.label}</h1>
        <button class={['icon', busy && 'spin']} aria-label="Muat ulang" data-tip="Muat ulang" disabled={busy || !reload} onclick={() => reload && run(reload)}><Icon name="refresh" /></button>
      </header>
      {#if notice}
        <p class={['notice', notice.bad && 'bad']} role={notice.bad ? 'alert' : 'status'}>
          <span>{notice.text}</span>
          {#if notice.link}<a href={notice.link}>Masuk lagi</a>{/if}
          <button class="icon" aria-label="Tutup pesan" onclick={() => notice = null}><Icon name="close" size={16} /></button>
        </p>
      {/if}
      {#key page}
        {#if page === 'ringkasan'}<Overview {tools} />
        {:else if page === 'modpack'}<Modpack {tools} {busy} />
        {:else if page === 'pemain'}<Players {tools} {busy} />
        {:else if page === 'rilis'}<Releases {tools} {busy} />
        {:else if page === 'server'}<Server {tools} {busy} />
        {:else if page === 'akun'}<Accounts {tools} {busy} {emailEnabled} currentID={profile.account_id} />
        {:else if page === 'keamanan'}<Security {tools} {busy} />
        {:else}<Audit {tools} {busy} />{/if}
      {/key}
    </main>
  </div>
{:else}
  <main class="gate">
    <img src={mark} width="52" height="52" alt="">
    <h1>ZokuPanel</h1>
    {#if loading}<p role="status">Memeriksa sesi…</p>
    {:else}
      {#if !configured}<p>Layanan ZokuAccount belum tersedia.</p>
      {:else}
        <p>{issue === 'denied' ? 'Akun ini belum berperan Admin. Masuk dengan akun lain.' : 'Kelola modpack, pemain, dan server Kazoku.'}</p>
        <a class="button primary" href="/auth/login">Masuk</a>
      {/if}
      {#if notice}<p class="problem" role="alert">{notice.text}</p><button onclick={() => run(init)}>Periksa lagi</button>{/if}
    {/if}
  </main>
{/if}

{#if question}
  <Modal title={question.title} close={() => settle(null)}>
    <form novalidate onsubmit={event => { event.preventDefault(); if (allowed) settle(reason.trim()) }}>
      {#if question.text}<p>{question.text}</p>{/if}
      <Field label="Alasan, untuk catatan audit" bind:value={reason} max={240} />
      {#if question.word}<Field label={'Ketik ' + question.word + ' untuk melanjutkan'} bind:value={typed} />{/if}
      <div class="actions end">
        <button type="button" onclick={() => settle(null)}>Batal</button>
        <button class={question.danger ? 'danger' : 'primary'} disabled={!allowed}>{question.confirm}</button>
      </div>
    </form>
  </Modal>
{/if}
