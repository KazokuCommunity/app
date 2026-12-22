<script lang="ts">
  import { onMount } from 'svelte'
  import IconButton from './IconButton.svelte'
  import Operations from "./Operations.svelte"
  import Accounts from "./Accounts.svelte"
  import Modpack from "./Modpack.svelte"
  import mark from '../kazoku-website/assets/torii.svg'

  const labels = { pending: 'Menunggu', active: 'Aktif', suspended: 'Ditangguhkan' }
  type Member = { id: string; name: string; status: keyof typeof labels; revision: number; reference: string; game_uuid: string | null }
  type EventRow = { action: string; reason: string; created_at: string; actor: string }
  type Profile = { account_id: string; display_name: string; roles: string[] }
  let tab = $state<'modpack' | 'accounts' | 'operations' | 'members'>('modpack')
  let emailEnabled = $state(false)
  let profile = $state<Profile | null>(null)
  let members = $state<Member[]>([]), events = $state<EventRow[]>([])
  let selected = $state<Member>()
  let csrf = '', query = $state(''), name = $state(''), reference = $state(''), game = $state(''), reason = $state('')
  let busy = $state(true), configured = $state(true), adding = $state(false), message = $state(''), error = $state('')
  const issue = new URLSearchParams(location.search).get('auth')
  const path = '/api/v1/staff/'
  const admin = $derived(!!profile?.roles.includes('admin'))
  const allowed = $derived(admin || profile?.roles.includes('moderator'))
  const canUpload = $derived(admin || profile?.roles.includes('release'))

  async function api(url: string, method = 'GET', body?: object, revision?: number) {
    const headers = new Headers()
    const zip = body instanceof Blob
    if (method !== 'GET') {
      headers.set('X-CSRF-Token', csrf)
      headers.set('Idempotency-Key', crypto.randomUUID())
      headers.set('Content-Type', zip ? 'application/zip' : 'application/json')
      if (revision) headers.set('If-Match', '"' + revision + '"')
    }
    const res = await fetch(url, {method, headers, body: zip ? body : JSON.stringify(body), cache: 'no-store', signal: AbortSignal.timeout(zip ? 600000 : 10000)})
    if (res.status === 401 || res.status === 403) {
      profile = null; selected = undefined; members = []; events = []; csrf = ''
      throw Error('Akses ditolak atau sesi berakhir. Masuk kembali dengan akun staf.')
    }
    if (res.status === 412) throw Error('Data sudah berubah. Muat ulang daftar dan periksa revisi terbaru.')
    if (zip && res.status === 409) throw Error('Versi ini sudah pernah diunggah atau diterbitkan.')
    if (zip && res.status === 413) throw Error('ZIP kosong atau melebihi 512 MiB.')
    if (zip && res.status === 422) throw Error('Masukkan versi dalam format x.y.z dan pilih satu file ZIP.')
    if (res.status === 409) throw Error(url.startsWith(path + 'accounts')
      ? 'Perubahan akun bertentangan dengan data saat ini. Periksa status, nama pengguna, email, atau admin aktif terakhir.'
      : 'Nama, UUID atau perubahan status bertentangan dengan data saat ini.')
    if (res.status === 422) throw Error(url.startsWith(path + 'accounts')
      ? 'Periksa isian dan alasan perubahan akun.'
      : 'Periksa nama, UUID, referensi dan alasan.')
    if (res.status === 429) throw Error('Terlalu banyak permintaan. Coba lagi beberapa menit lagi.')
    if (!res.ok) throw Error('Layanan tidak tersedia. Coba lagi.')
    if (res.status === 204) { if (url !== "/auth/logout") return; location.assign(res.headers.get('Location') || '/'); return }
    const result = await res.json()
    return result.data ?? result
  }

  async function run(task: () => Promise<void>) {
    busy = true; error = ''; message = ''
    try { await task() }
    catch (e) { error = e instanceof Error ? e.message : 'Permintaan gagal.' }
    finally { busy = false }
  }
  async function select(row?: Member) {
    selected = row; adding = false; events = []; reason = ''
    if (row && profile?.roles.includes('admin')) events = await api(path + 'audit?target=' + row.id)
  }
  async function load(id?: string) {
    members = await api(path + 'members?q=' + encodeURIComponent(query))
    await select(members.find(m => m.id === id) ?? members[0])
  }
  async function init() {
    const session = await api('/auth/session')
    configured = session.configured !== false
    emailEnabled = session.email_enabled === true
    if (!session.authenticated) return
    csrf = session.csrf_token
    const me: Profile = await api('/api/v1/me')
    profile = me
    tab = me.roles.some(role => role === 'admin' || role === 'release') ? 'modpack' : me.roles.includes('moderator') ? 'members' : 'operations'
    if (tab === 'members') await load()
  }
  function showMembers() {
    tab = 'members'
    void run(() => load(selected?.id))
  }
  async function create() {
    const item = await api(path + 'members', 'POST', {name, reference, game_uuid: game.trim()})
    name = reference = game = query = ''
    await load(item.id)
    message = 'Pengajuan disimpan.'
  }
  async function change() {
    if (!selected) return
    const {id, revision, status} = selected
    await api(path + 'members/' + id, 'PATCH', {status: status === 'active' ? 'suspended' : 'active', reason}, revision)
    await load(id)
    message = 'Status diperbarui.'
  }
  onMount(() => { void run(init) })
</script>

<header><div class="wrap bar">
  <strong><img src={mark} width="34" height="34" alt=""> ZokuPanel</strong>
  {#if profile}<span>{profile.display_name}</span><IconButton icon="logout" label="Keluar" disabled={busy} onclick={() => run(() => api('/auth/logout','POST'))} />{/if}
</div></header>
<main class="wrap">
  <div role="status">{busy ? 'Memuat…' : message}</div>
  {#if error}<p role="alert">{error}</p>{/if}
  {#if profile && (admin || profile.roles.includes("operator") || profile.roles.includes("release"))}
    <nav aria-label="Panel">
      {#if canUpload}<button class={tab === 'modpack' ? '' : 'plain'} aria-pressed={tab === 'modpack'} disabled={busy} onclick={() => tab='modpack'}>Modpack</button>{/if}
      {#if admin}<button class={tab === 'accounts' ? '' : 'plain'} aria-pressed={tab === 'accounts'} disabled={busy} onclick={() => tab='accounts'}>Manajemen User</button>{/if}
      {#if allowed}<button class={tab === 'members' ? '' : 'plain'} aria-pressed={tab === 'members'} disabled={busy} onclick={showMembers}>Anggota</button>{/if}
      <button class="plain" aria-pressed={tab === 'operations'} disabled={busy} onclick={() => tab='operations'}>Rilis launcher & server</button>
    </nav>
  {/if}
  {#if !profile}
    <section class="intro">
      <small>Kazoku Community</small>
      <h1>Akses staf</h1>
      {#if !busy}
        {#if !configured}<p>Layanan ZokuAccount belum tersedia.</p>
        {:else}
          {#if issue === 'denied'}<p>Akun ini belum memiliki peran staf.</p>{/if}
          <a class="button" href="/auth/login">Masuk dengan ZokuAccount</a>
        {/if}
        {#if error}<IconButton icon="refresh" label="Coba lagi" onclick={() => run(init)} />{/if}
      {/if}
    </section>
  {:else if tab === 'modpack' && canUpload}
    <Modpack {api} {run} {busy}/>
  {:else if tab === 'accounts' && admin}
    <Accounts {api} {run} {busy} {emailEnabled} currentID={profile.account_id}/>
  {:else if tab === 'operations'}
    <Operations roles={profile.roles} {api} {run} {busy}/>
  {:else if !allowed}<h1>Keanggotaan</h1><p>Peran Anda tidak memiliki izin mengelola anggota.</p>
  {:else}
    <div class="bar"><h1>Anggota</h1><IconButton icon="plus" label="Pengajuan baru" primary disabled={busy} onclick={() => {adding = true; error = ''; message = ''}} /></div>
    <div class="grid">
      <section>
        <form class="bar" onsubmit={e => {e.preventDefault(); run(() => load())}}>
          <input aria-label="Nama, ID atau UUID" placeholder="Nama, ID atau UUID" bind:value={query}>
          <IconButton icon="search" label="Cari" type="submit" disabled={busy} />
        </form>
        <div class="bar"><small>{members.length} hasil · maks. 100</small><IconButton icon="refresh" label="Muat ulang" disabled={busy} onclick={() => run(() => load(selected?.id))} /></div>
        {#each members as m (m.id)}
          <button class="row" disabled={busy} aria-pressed={!adding && selected?.id === m.id} onclick={() => run(() => select(m))}>
            {m.name}<span class={m.status}>{labels[m.status]}</span>
          </button>
        {:else}<p>Belum ada anggota yang cocok.</p>{/each}
      </section>
      <section>
        {#if adding}
          <h2>Pengajuan baru</h2>
          <form onsubmit={e => {e.preventDefault(); run(create)}}>
            <label>Nama pemain<input bind:value={name} required pattern={"[a-zA-Z0-9_]{3,16}"} maxlength="16"></label>
            <label>UUID resmi (opsional)<input bind:value={game}></label>
            <label>Referensi pengajuan<input bind:value={reference} maxlength="240" required></label>
            <button disabled={busy}>Simpan pengajuan</button>
            <IconButton icon="close" label="Batal" disabled={busy} onclick={() => adding = false} />
          </form>
        {:else if selected}
          <small>Revisi {selected.revision} · {labels[selected.status]}</small>
          <h2>{selected.name}</h2>
          <dl><dt>ID anggota</dt><dd>{selected.id}</dd><dt>UUID game</dt><dd>{selected.game_uuid ?? 'Tidak dicantumkan'}</dd><dt>Referensi</dt><dd>{selected.reference}</dd></dl>
          <form onsubmit={e => {e.preventDefault(); run(change)}}>
            <label>Alasan perubahan<input bind:value={reason} required maxlength="240"></label>
            <button disabled={busy || !reason.trim()}>{selected.status === 'active' ? 'Tangguhkan' : selected.status === 'suspended' ? 'Pulihkan' : 'Aktifkan'}</button>
          </form>
          {#if admin}<h3>Riwayat perubahan</h3>
            {#each events as event}
              <article><small>{new Date(event.created_at).toLocaleString('id-ID')} · {event.action}</small><p>{event.reason}</p><small>Oleh {event.actor}</small></article>
            {/each}
          {/if}
        {:else}<h2>Detail anggota</h2><p>Pilih anggota atau buat pengajuan baru.</p>{/if}
      </section>
    </div>
  {/if}
</main>
