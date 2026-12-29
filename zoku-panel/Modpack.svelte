<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import Choice from './ui/Choice.svelte'
  import Field from './ui/Field.svelte'
  import FileDrop from './ui/FileDrop.svelte'
  import { bump, isVersion, publish, staff, targets, uploadPack, variants, versionProblem, when, type Operations, type Release, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  type Upload = { variant: string; version: string; state: 'uploading' | 'pending' | 'ready' | 'failed'; detail: string }
  const limit = 512 * 1024 * 1024
  const about: Record<string, string> = { minimal: 'RAM 8 GB atau kurang', regular: 'Ditambah mod opsional', highend: 'Untuk PC yang kuat' }
  let active = $state<Record<string, string>>({}), uploads = $state<Upload[]>([]), releases = $state<Release[]>([])
  let variant = $state('regular'), version = $state(''), file = $state<File>(), percent = $state<number | null>(null)
  let summary = $state(''), body = $state('')
  let chosen = $state<Release>(), note = $state({ summary: '', body: '', evidence: '' })
  let show = $state('')
  const taken = $derived(releases.some(item => item.target === variant && item.version === version.trim()))
  const waiting = $derived(uploads.some(item => item.state === 'pending' || item.state === 'uploading'))
  const ready = $derived(!!file && isVersion(version) && !taken && !!summary.trim() && !!body.trim())
  const trouble = $derived(uploads.find(item => item.state === 'failed' && item === uploads[0]))

  async function load() {
    const [zips, operations]: [{ active: Record<string, string>; uploads: Upload[] }, Operations] =
      await Promise.all([tools.api(staff + 'modpack-zips'), tools.api(staff + 'operations')])
    active = zips.active; uploads = zips.uploads
    releases = (operations.releases ?? []).filter(item => item.kind === 'modpack')
  }
  function send() {
    const selected = file, next = version.trim(), kind = variant
    if (!selected || !ready) return
    void tools.run(async () => {
      percent = 0
      try { await uploadPack(tools, kind, next, selected, { summary: summary.trim(), body: body.trim() }, value => percent = value) }
      finally { percent = null }
      version = summary = body = ''; file = undefined
      await load()
      tools.notify('ZIP terunggah. ' + targets[kind] + ' ' + next + ' aktif setelah lolos pemeriksaan.')
    })
  }
  function open(release: Release) {
    chosen = chosen?.id === release.id ? undefined : release
    note = { summary: release.summary ?? '', body: release.body ?? '', evidence: '' }
  }
  async function activate() {
    const release = chosen
    if (!release) return
    const reason = await tools.ask({
      title: 'Aktifkan ' + targets[release.target] + ' ' + release.version + '?',
      text: 'Pemain akan mengunduh versi ini. Modpack di server Minecraft harus Anda samakan sendiri.',
      confirm: 'Aktifkan', reason: 'Kembali ke versi ' + release.version,
    })
    if (reason === null) return
    void tools.run(async () => {
      await publish(tools.api, release, { summary: note.summary, body: note.body }, reason, note.evidence)
      chosen = undefined
      await load()
      tools.notify('Versi ' + release.version + ' aktif.')
    })
  }
  onMount(() => {
    tools.refresh(load)
    // Pemeriksaan latar tidak mengunci tombol atau menghapus pesan.
    const timer = setInterval(() => { if (waiting && !busy) load().catch(() => {}) }, 3000)
    return () => clearInterval(timer)
  })
</script>

<div class="split wide">
  <section>
    <h2>Terbitkan versi baru</h2>
    <form novalidate onsubmit={event => { event.preventDefault(); send() }}>
      <Choice label="Profil" bind:value={variant} options={variants.map(value => ({ value, title: targets[value], text: about[value], note: active[value] ? 'Sekarang ' + active[value] : 'Belum terbit' }))} />
      <Field label="Nomor versi" bind:value={version} mono max={29} placeholder={bump(active[variant], 2)} check={value => versionProblem(value) || (taken ? 'Versi ini sudah pernah terbit.' : '')} />
      {#if active[variant]}
        <p class="quick">Naik dari {active[variant]}:
          <button type="button" class="chip" onclick={() => version = bump(active[variant], 2)}>{bump(active[variant], 2)} perbaikan</button>
          <button type="button" class="chip" onclick={() => version = bump(active[variant], 1)}>{bump(active[variant], 1)} mod baru</button>
          <button type="button" class="chip" onclick={() => version = bump(active[variant], 0)}>{bump(active[variant], 0)} perubahan besar</button></p>
      {/if}
      <FileDrop label="Isi modpack" bind:file accept=".zip" {limit} {percent} hint="ZIP, paling besar 512 MB" />
      <Field label="Judul perubahan" bind:value={summary} max={160} placeholder="Bioma baru dan perbaikan hutan bambu" hint="Tampil di beranda launcher." />
      <Field label="Catatan perubahan" bind:value={body} max={3000} lines={6} placeholder={'- Mod yang ditambah\n- Yang diperbaiki'} hint="Satu perubahan per baris, diawali tanda -." />
      <button class="primary" disabled={busy || !ready}>{percent === null ? 'Unggah dan terbitkan' : 'Mengunggah…'}</button>
    </form>
  </section>
  <div>
    {#if waiting || trouble}
      <section>
        <h2>Unggahan</h2>
        {#each uploads.filter(item => item.state !== 'ready').slice(0, 3) as item}
          <p class="job"><span class={['tag', item.state]}>{item.state === 'failed' ? 'Gagal' : item.state === 'pending' ? 'Diperiksa' : 'Diunggah'}</span><span><b>{targets[item.variant]} {item.version}</b>{#if item.detail}<small class="problem">{item.detail}</small>{/if}</span></p>
        {/each}
      </section>
    {/if}
    <section class="guide">
      <h2>Isi ZIP</h2>
      <p>Susunannya sama seperti folder game, tanpa folder pembungkus.</p>
      <dl>
        <div><dt><code>mods/</code></dt><dd>Wajib. JAR harus langsung di dalamnya.</dd></div>
        <div><dt><code>config/</code></dt><dd>Setelan mod.</dd></div>
        <div><dt><code>servers.dat</code></dt><dd>Daftar server, supaya pemain bisa langsung masuk.</dd></div>
        <div><dt><code>options.txt</code></dt><dd>Hanya dipasang sekali, lalu menjadi milik pemain.</dd></div>
        <div><dt><code>shaderpacks/</code> <code>resourcepacks/</code></dt><dd>Boleh ikut.</dd></div>
      </dl>
      <p class="muted">Mod tambahan di Regular dan High End harus mod sisi pemain, supaya semua profil bisa masuk server yang sama.</p>
    </section>
  </div>
</div>
<section class="flush">
  <header><h2>Riwayat versi</h2></header>
  <table>
    <thead><tr><th>Versi</th><th>Perubahan</th><th>Terbit</th><th><span class="sr-only">Tindakan</span></th></tr></thead>
    <tbody>
      {#each releases as item (item.id)}
        <tr class={{ selected: chosen?.id === item.id }}>
          <th scope="row"><span class="nowrap">{targets[item.target]} <span class="version">{item.version}</span></span></th>
          <td>{#if item.summary}<button class="link left" aria-expanded={show === item.id} onclick={() => show = show === item.id ? '' : item.id}>{item.summary}</button>{#if show === item.id}<p class="notes">{item.body}</p>{/if}{:else}<span class="muted">Tanpa catatan</span>{/if}</td>
          <td class="muted nowrap">{when(item.last_published)}</td>
          <td class="act">{#if item.stable}<span class="tag ready">Aktif</span>{:else}<button disabled={busy} onclick={() => open(item)}>Pakai lagi</button>{/if}</td>
        </tr>
        {#if chosen?.id === item.id}
          <tr class="inset"><td colspan="4"><form novalidate onsubmit={event => { event.preventDefault(); void activate() }}>
            <Field label="Judul perubahan" bind:value={note.summary} max={160} autofocus />
            <Field label="Catatan perubahan" bind:value={note.body} max={3000} lines={4} />
            <Field label="Cadangan dunia yang sudah diperiksa" bind:value={note.evidence} max={200} placeholder="Cadangan 24 Des 08.00, sudah dicoba" />
            <div class="actions"><button class="primary" disabled={busy || !note.summary.trim() || !note.body.trim() || !note.evidence.trim()}>Aktifkan versi ini</button><button type="button" onclick={() => chosen = undefined}>Batal</button></div>
          </form></td></tr>
        {/if}
      {:else}<tr><td colspan="4" class="muted">Belum ada versi yang diterbitkan.</td></tr>{/each}
    </tbody>
  </table>
</section>
