<script lang="ts">
  import { onMount, tick } from 'svelte'
  import Icon, { type IconName } from './Icon.svelte'
  import Overview from './Overview.svelte'
  import Modpack from './Modpack.svelte'
  import Players from './Players.svelte'
  import Releases from './Releases.svelte'
  import Server from './Server.svelte'
  import Accounts from './Accounts.svelte'
  import Audit from './Audit.svelte'
  import { Temporary, type Question, type Tools } from './shared'
  import mark from '../kazoku-website/assets/torii.svg'

  type Profile = { account_id: string; display_name: string; roles: string[] }
  const pages: { id: string; label: string; icon: IconName }[] = [
    { id: 'ringkasan', label: 'Ringkasan', icon: 'home' },
    { id: 'modpack', label: 'Modpack', icon: 'cube' },
    { id: 'pemain', label: 'Pemain', icon: 'players' },
    { id: 'rilis', label: 'Rilis launcher', icon: 'rocket' },
    { id: 'server', label: 'Server', icon: 'server' },
    { id: 'akun', label: 'Akun admin', icon: 'key' },
    { id: 'audit', label: 'Catatan audit', icon: 'list' },
  ]
  let page = $state('ringkasan')
  let emailEnabled = $state(false)
  let profile = $state<Profile | null>(null)
  let csrf = ''
  let working = $state(0), loading = $state(true), configured = $state(true)
  let notice = $state<{ text: string; bad: boolean; link?: string } | null>(null)
  const busy = $derived(working > 0)
  const issue = new URLSearchParams(location.search).get('auth')

  class Failure extends Error {
    link?: string
    constructor(message: string, link?: string) { super(message); this.link = link }
  }

  function explain(status: number, code: string, path: string) {
    const account = path.includes('/accounts')
    if (status === 401) { profile = null; csrf = ''; return new Failure('Sesi berakhir. Masuk lagi untuk melanjutkan.', '/auth/login') }
    if (code === 'reauth_required') return new Failure('Mengubah akun perlu login yang masih baru (5 menit).', '/auth/login')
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

  let dialog: HTMLDialogElement
  let question = $state<Question | null>(null), reason = $state(''), typed = $state('')
  let answer: ((value: string | null) => void) | undefined
  const ask: Tools['ask'] = async next => {
    question = next; reason = next.reason; typed = ''
    await tick()
    dialog.showModal()
    return new Promise(resolve => { answer = resolve })
  }
  function settle(value: string | null) {
    answer?.(value); answer = undefined
    if (dialog.open) dialog.close()
  }
  const tools: Tools = { api, upload, run, notify, ask }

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
    notice = null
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
    <aside>
      <a class="brand" href="#ringkasan"><img src={mark} width="28" height="28" alt="">ZokuPanel</a>
      <nav aria-label="Halaman panel">
        {#each pages as item (item.id)}
          <a href={'#' + item.id} aria-current={page === item.id ? 'page' : undefined}><Icon name={item.icon} /><span>{item.label}</span></a>
        {/each}
      </nav>
      <div class="who">
        <span>{profile.display_name}</span>
        <button class="icon plain" aria-label="Keluar" title="Keluar" disabled={busy} onclick={() => run(logout)}><Icon name="logout" /></button>
      </div>
    </aside>
    <main aria-busy={busy}>
      <div class={['progress', busy && 'on']} aria-hidden="true"></div>
      {#if notice}
        <p class={['notice', notice.bad && 'bad']} role={notice.bad ? 'alert' : 'status'}>
          <span>{notice.text}</span>
          {#if notice.link}<a href={notice.link}>Masuk lagi</a>{/if}
          <button class="icon plain" aria-label="Tutup pesan" onclick={() => notice = null}><Icon name="close" /></button>
        </p>
      {/if}
      {#key page}
        {#if page === 'ringkasan'}<Overview {tools} {busy} />
        {:else if page === 'modpack'}<Modpack {tools} {busy} />
        {:else if page === 'pemain'}<Players {tools} {busy} />
        {:else if page === 'rilis'}<Releases {tools} {busy} />
        {:else if page === 'server'}<Server {tools} {busy} />
        {:else if page === 'akun'}<Accounts {tools} {busy} {emailEnabled} currentID={profile.account_id} />
        {:else}<Audit {tools} {busy} />{/if}
      {/key}
    </main>
  </div>
{:else}
  <main class="gate">
    <img src={mark} width="56" height="56" alt="">
    <h1>ZokuPanel</h1>
    {#if loading}<p role="status">Memeriksa sesi…</p>
    {:else}
      {#if !configured}<p>Layanan ZokuAccount belum tersedia.</p>
      {:else}
        <p>{issue === 'denied' ? 'Akun ini belum berperan Admin. Masuk dengan akun lain.' : 'Kelola modpack, pemain, dan server Kazoku.'}</p>
        <a class="button" href="/auth/login">Masuk</a>
      {/if}
      {#if notice}<p class="problem" role="alert">{notice.text}</p><button class="plain" onclick={() => run(init)}>Periksa lagi</button>{/if}
    {/if}
  </main>
{/if}

<dialog bind:this={dialog} aria-labelledby="dialog-title" onclose={() => settle(null)}>
  {#if question}
    <form onsubmit={event => { event.preventDefault(); settle(reason.trim()) }}>
      <h2 id="dialog-title">{question.title}</h2>
      {#if question.text}<p>{question.text}</p>{/if}
      <label>Alasan, untuk catatan audit<input bind:value={reason} maxlength="240" required></label>
      {#if question.word}<label>Ketik {question.word} untuk melanjutkan<input bind:value={typed} autocomplete="off" required></label>{/if}
      <div class="actions end">
        <button type="button" class="plain" onclick={() => settle(null)}>Batal</button>
        <button class={question.danger ? 'danger' : ''} disabled={!reason.trim() || (!!question.word && typed !== question.word)}>{question.confirm}</button>
      </div>
    </form>
  {/if}
</dialog>
