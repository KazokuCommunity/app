<script lang="ts">
  import { onMount } from 'svelte'
  import IconButton from './IconButton.svelte'
  import Operations from "./Operations.svelte"
  import Accounts from "./Accounts.svelte"
  import Modpack from "./Modpack.svelte"
  import mark from '../kazoku-website/assets/torii.svg'

  type Profile = { account_id: string; display_name: string; roles: string[] }
  const tabs = [
    { id: 'modpack', label: 'Modpack' },
    { id: 'accounts', label: 'Manajemen User' },
    { id: 'operations', label: 'Rilis launcher & server' },
  ] as const
  type Tab = (typeof tabs)[number]['id']
  let tab = $state<Tab>('modpack')
  let visited = $state<Record<Tab, boolean>>({ modpack: true, accounts: false, operations: false })
  let emailEnabled = $state(false)
  let profile = $state<Profile | null>(null)
  let csrf = ''
  let busy = $state(true), configured = $state(true), message = $state(''), error = $state('')
  const issue = new URLSearchParams(location.search).get('auth')
  const path = '/api/v1/staff/'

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
      profile = null; csrf = ''
      throw Error('Akses ditolak atau sesi berakhir. Masuk kembali dengan akun staf.')
    }
    if (res.status === 412) throw Error('Data sudah berubah. Muat ulang daftar dan periksa revisi terbaru.')
    if (zip && res.status === 409) throw Error('Versi ini sudah pernah diunggah atau diterbitkan.')
    if (zip && res.status === 413) throw Error('ZIP kosong atau melebihi 512 MiB.')
    if (zip && res.status === 422) throw Error('Masukkan versi dalam format x.y.z dan pilih satu file ZIP.')
    if (res.status === 409 && body && 'action' in body && body.action === 'delete') {
      throw Error('Akun yang sedang dipakai tidak dapat dihapus.')
    }
    if (res.status === 409) throw Error(url.startsWith(path + 'accounts')
      ? 'Perubahan akun bertentangan dengan data saat ini. Periksa status, nama pengguna, email, atau admin aktif terakhir.'
      : 'Perubahan bertentangan dengan data saat ini.')
    if (res.status === 422) throw Error(url.startsWith(path + 'accounts')
      ? 'Periksa isian dan alasan perubahan akun.'
      : 'Periksa isian dan alasan.')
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
  async function init() {
    const session = await api('/auth/session')
    configured = session.configured !== false
    emailEnabled = session.email_enabled === true
    if (!session.authenticated) return
    csrf = session.csrf_token
    const me: Profile = await api('/api/v1/me')
    if (!me.roles.includes('admin')) throw Error('ZokuPanel memerlukan peran Admin.')
    profile = me
  }
  function openTab(next: Tab) {
    tab = next
    error = ''; message = ''
    visited[next] = true
  }
  onMount(() => { void run(init) })
</script>

<div class={['panel-shell', profile && 'signed-in']}>
  {#if profile}
    <aside class="panel-sidebar" aria-label="ZokuPanel">
      <div class="panel-brand"><img src={mark} width="32" height="32" alt=""><span>ZokuPanel<small>Kazoku Community</small></span></div>
      <nav class="panel-tabs" aria-label="Panel">
        {#each tabs as item (item.id)}
          <button aria-current={tab === item.id ? 'page' : undefined} disabled={busy} onclick={() => openTab(item.id)}>{item.label}</button>
        {/each}
      </nav>
    </aside>
  {/if}
  <header><div class="bar panel-header">
    {#if profile}
      <div class="panel-path"><span>Panel</span><span aria-hidden="true">/</span><b>{tabs.find(item => item.id === tab)?.label}</b></div>
    {:else}
      <strong><img src={mark} width="30" height="30" alt=""> ZokuPanel</strong>
    {/if}
    <span class={['panel-spinner', busy && 'working']} aria-hidden="true"></span>
    {#if profile}<span class="panel-identity">{profile.display_name}</span><IconButton icon="logout" label="Keluar" disabled={busy} onclick={() => run(() => api('/auth/logout','POST'))} />{/if}
  </div></header>
<main>
  <div class="sr-only" role="status">{busy ? 'Memproses' : ''}</div>
  {#if error || message}
    <p class="panel-feedback" role={error ? 'alert' : 'status'}>{error || message}</p>
  {/if}
  {#if !profile}
    <section class="intro">
      <small>Kazoku Community</small>
      <h1>Akses admin</h1>
      {#if !busy}
        {#if !configured}<p>Layanan ZokuAccount belum tersedia.</p>
        {:else}
          {#if issue === 'denied'}<p>Akun ini belum memiliki peran Admin.</p>{/if}
          <a class="button" href="/auth/login">Masuk dengan ZokuAccount</a>
        {/if}
        {#if error}<IconButton icon="refresh" label="Coba lagi" onclick={() => run(init)} />{/if}
      {/if}
    </section>
  {:else}
    <div hidden={tab !== 'modpack'}><Modpack {api} {run} {busy} visible={tab === 'modpack'}/></div>
    {#if visited.accounts}
      <div hidden={tab !== 'accounts'}><Accounts {api} {run} {busy} {emailEnabled} currentID={profile.account_id}/></div>
    {/if}
    {#if visited.operations}
      <div hidden={tab !== 'operations'}><Operations {api} {run} {busy}/></div>
    {/if}
  {/if}
</main>
</div>
