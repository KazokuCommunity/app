<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import { publish, staff, targets, when, type Operations, type Release, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  const limit = 128 * 1024 * 1024
  const states = { draft: 'Belum lengkap', validating: 'Sedang diperiksa', ready: 'Siap diterbitkan', withdrawn: 'Ditarik' }
  let releases = $state<Release[]>([])
  let target = $state('windows-x86_64'), version = $state(''), files = $state<FileList>(), percent = $state<number | null>(null)
  let chosen = $state<Release>(), summary = $state(''), body = $state('')
  const file = $derived(files?.[0])

  async function load() {
    const operations: Operations = await tools.api(staff + 'operations')
    releases = (operations.releases ?? []).filter(item => item.kind === 'launcher')
  }
  async function send(id: string, selected: File) {
    percent = 0
    try { await tools.upload(staff + 'releases/' + id + '/artifacts', selected, 'application/octet-stream', value => percent = value) }
    finally { percent = null }
    await tools.api(staff + 'releases/' + id + '/validate', 'POST', {})
    version = ''; files = new DataTransfer().files
    await load()
    tools.notify('Installer terunggah dan sedang diperiksa. Setelah siap, tulis catatan lalu terbitkan.')
  }
  function create() {
    const selected = file, next = version.trim()
    if (!selected) return
    void tools.run(async () => {
      // Unggahan yang pernah gagal dilanjutkan, bukan dibuat dua kali.
      const draft = releases.find(item => item.target === target && item.version === next && item.state === 'draft')
      const id = draft?.id ?? (await tools.api(staff + 'releases', 'POST', { target, version: next, notes: '' })).id
      await send(id, selected)
    })
  }
  function open(release: Release) {
    chosen = chosen?.id === release.id ? undefined : release
    summary = release.summary ?? ''; body = release.body ?? ''
  }
  async function activate() {
    const release = chosen
    if (!release) return
    const reason = await tools.ask({ title: 'Terbitkan launcher ' + targets[release.target] + ' ' + release.version + '?', text: 'Website langsung menawarkan versi ini, dan launcher yang lebih lama menampilkan pembaruan.', confirm: 'Terbitkan', reason: 'Menerbitkan versi ' + release.version })
    if (reason === null) return
    void tools.run(async () => {
      await publish(tools.api, release, { summary, body }, reason)
      chosen = undefined
      await load()
      tools.notify('Launcher ' + release.version + ' terbit.')
    })
  }
  async function withdraw(release: Release) {
    const reason = await tools.ask({ title: 'Tarik launcher ' + targets[release.target] + ' ' + release.version + '?', text: 'Versi ini tidak bisa diterbitkan lagi. ' + (release.stable ? 'Website tidak menawarkan installer sampai versi lain diterbitkan.' : ''), confirm: 'Tarik versi', danger: true, reason: '' })
    if (reason === null) return
    void tools.run(async () => {
      await tools.api(staff + 'releases/' + release.id + '/withdraw', 'POST', { reason })
      await load()
      tools.notify('Versi ' + release.version + ' ditarik.')
    })
  }
  onMount(() => {
    void tools.run(load)
    const timer = setInterval(() => { if (!busy && releases.some(item => item.state === 'validating')) load().catch(() => {}) }, 3000)
    return () => clearInterval(timer)
  })
</script>

<header class="page"><h1>Rilis launcher</h1><button class="plain" disabled={busy} onclick={() => tools.run(load)}><Icon name="refresh" />Muat ulang</button></header>
<div class="columns">
  <section>
    <h2>Unggah installer</h2>
    <form onsubmit={event => { event.preventDefault(); create() }}>
      <label>Sistem<select bind:value={target}><option value="windows-x86_64">Windows (ZokuLauncher-windows-x86_64.exe)</option><option value="linux-x86_64">Linux (ZokuLauncher-linux-x86_64.tar.gz)</option></select></label>
      <label>Versi<input required maxlength="29" placeholder="0.1.0" pattern="[0-9]+[.][0-9]+[.][0-9]+" bind:value={version}></label>
      <label>Berkas installer<input type="file" required accept={target === 'windows-x86_64' ? '.exe' : '.gz'} bind:files></label>
      <p class="muted">Versinya harus sama dengan versi di dalam launcher. Paling besar 128 MB.</p>
      {#if file && file.size > limit}<p class="problem" role="alert">Berkas ini lebih besar dari 128 MB.</p>{/if}
      {#if percent !== null}<progress max="100" value={percent}>{percent}%</progress><p role="status">Mengunggah {percent}%</p>{/if}
      <button disabled={busy || !file?.size || file.size > limit}>Unggah</button>
    </form>
  </section>
  <section>
    <h2>Semua versi</h2>
    <ul class="rows">
      {#each releases as item (item.id)}
        <li>
          <span>{targets[item.target]} {item.version}<small>{item.last_published ? 'Terbit ' + when(item.last_published) : 'Belum pernah terbit'}</small></span>
          <span class="actions">
            <span class={['tag', item.stable ? 'ready' : item.state === 'withdrawn' ? 'failed' : 'pending']}>{item.stable ? 'Terbit' : states[item.state]}</span>
            {#if item.state === 'ready' && !item.stable}<button class="plain" disabled={busy} onclick={() => open(item)}>Terbitkan</button>{/if}
            {#if item.state === 'ready'}<button class="plain" disabled={busy} onclick={() => withdraw(item)}>Tarik</button>{/if}
          </span>
        </li>
        {#if chosen?.id === item.id}
          <li class="inset"><form onsubmit={event => { event.preventDefault(); void activate() }}>
            <label>Ringkasan untuk pemain<input required maxlength="160" bind:value={summary}></label>
            <label>Catatan rilis<textarea required rows="4" maxlength="3000" bind:value={body}></textarea></label>
            <div class="actions"><button disabled={busy}>Terbitkan {item.version}</button><button type="button" class="plain" onclick={() => chosen = undefined}>Batal</button></div>
          </form></li>
        {/if}
      {:else}<li class="muted">Belum ada installer. Unggah yang pertama di sebelah.</li>{/each}
    </ul>
  </section>
</div>
