<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import { publish, staff, uploadPack, targets, variants, when, type Operations, type Release, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  type Upload = { variant: string; version: string; state: 'uploading' | 'pending' | 'ready' | 'failed'; detail: string }
  const limit = 512 * 1024 * 1024
  const states = { uploading: 'Sedang diunggah', pending: 'Sedang diperiksa', ready: 'Diterbitkan', failed: 'Gagal' }
  let active = $state<Record<string, string>>({}), uploads = $state<Upload[]>([]), releases = $state<Release[]>([])
  let variant = $state('regular'), version = $state(''), files = $state<FileList>(), percent = $state<number | null>(null)
  let chosen = $state<Release>(), summary = $state(''), body = $state(''), evidence = $state('')
  const file = $derived(files?.[0])
  const waiting = $derived(uploads.some(item => item.state === 'pending' || item.state === 'uploading'))

  async function load() {
    const [zips, operations]: [{ active: Record<string, string>; uploads: Upload[] }, Operations] =
      await Promise.all([tools.api(staff + 'modpack-zips'), tools.api(staff + 'operations')])
    active = zips.active; uploads = zips.uploads
    releases = (operations.releases ?? []).filter(item => item.kind === 'modpack')
  }
  function send() {
    const selected = file, next = version.trim(), kind = variant
    if (!selected) return
    void tools.run(async () => {
      percent = 0
      try {
        await uploadPack(tools, kind, next, selected, value => percent = value)
      } finally { percent = null }
      version = ''; files = new DataTransfer().files
      await load()
      tools.notify('ZIP terunggah. Versi ' + next + ' langsung aktif setelah lolos pemeriksaan.')
    })
  }
  function open(release: Release) {
    chosen = release; summary = release.summary ?? ''; body = release.body ?? ''; evidence = ''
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
      await publish(tools.api, release, { summary, body }, reason, evidence)
      chosen = undefined
      await load()
      tools.notify('Versi ' + release.version + ' aktif.')
    })
  }
  onMount(() => {
    void tools.run(load)
    // Pemeriksaan latar tidak mengunci tombol atau menghapus pesan.
    const timer = setInterval(() => { if (waiting && !busy) load().catch(() => {}) }, 3000)
    return () => clearInterval(timer)
  })
</script>

<header class="page"><h1>Modpack</h1><button class="plain" disabled={busy} onclick={() => tools.run(load)}><Icon name="refresh" />Muat ulang</button></header>
<div class="columns">
  <section>
    <h2>Unggah versi baru</h2>
    <form onsubmit={event => { event.preventDefault(); send() }}>
      <fieldset class="choice"><legend>Untuk siapa</legend>
        <label><input type="radio" value="minimal" bind:group={variant}><span><b>Minimal</b>RAM 8 GB atau kurang. Hanya mod yang diperlukan.</span></label>
        <label><input type="radio" value="regular" bind:group={variant}><span><b>Regular</b>Mod minimal ditambah mod opsional.</span></label>
        <label><input type="radio" value="highend" bind:group={variant}><span><b>High End</b>Untuk PC kuat. Tampilan paling lengkap.</span></label>
      </fieldset>
      <label>Versi<input required maxlength="29" placeholder="1.2.0" pattern="[0-9]+[.][0-9]+[.][0-9]+" bind:value={version}></label>
      <label>Berkas ZIP<input type="file" required accept=".zip,application/zip" bind:files></label>
      <p class="muted">Isi ZIP sama seperti isi folder game: <code>mods/</code>, <code>config/</code>, <code>options.txt</code>, <code>servers.dat</code>, dan lainnya boleh ikut. <code>mods/</code> wajib ada langsung di akarnya, dan JAR di dalam subfoldernya tidak dimuat NeoForge. Paling besar 512 MB.</p>
      <p class="muted">Mod tambahan di Regular dan High End harus mod sisi pemain, supaya semua versi bisa masuk server yang sama.</p>
      {#if file && file.size > limit}<p class="problem" role="alert">ZIP ini lebih besar dari 512 MB.</p>{/if}
      {#if percent !== null}<progress max="100" value={percent}>{percent}%</progress><p role="status">{percent < 100 ? 'Mengunggah ' + percent + '%' : 'Menyimpan di server…'}</p>{/if}
      <button disabled={busy || !file?.size || file.size > limit}>Unggah dan terbitkan</button>
    </form>
  </section>
  <section>
    <h2>Sedang dipakai pemain</h2>
    <dl>{#each variants as item (item)}<div><dt>{targets[item]}</dt><dd>{active[item] ?? 'Belum ada'}</dd></div>{/each}</dl>
    <h3>Unggahan terakhir</h3>
    <ul class="rows">
      {#each uploads.slice(0, 8) as item}
        <li><span>{targets[item.variant]} {item.version}{#if item.detail}<small class="problem">{item.detail}</small>{/if}</span><span class={['tag', item.state]}>{states[item.state]}</span></li>
      {:else}<li class="muted">Belum ada unggahan.</li>{/each}
    </ul>
  </section>
</div>
<section>
  <h2>Riwayat versi</h2>
  <ul class="rows">
    {#each releases as item (item.id)}
      <li>
        <span>{targets[item.target]} {item.version}<small>Terbit {when(item.last_published)}</small></span>
        {#if item.stable}<span class="tag ready">Aktif</span>{:else}<button class="plain" disabled={busy} onclick={() => open(item)}>Pakai lagi</button>{/if}
      </li>
      {#if chosen?.id === item.id}
        <li class="inset"><form onsubmit={event => { event.preventDefault(); void activate() }}>
          <label>Ringkasan untuk pemain<input required maxlength="160" bind:value={summary}></label>
          <label>Catatan rilis<textarea required rows="3" maxlength="3000" bind:value={body}></textarea></label>
          <label>Cadangan dunia yang sudah diperiksa<input required maxlength="200" placeholder="Misalnya: cadangan 24 Des 08.00, sudah dicoba" bind:value={evidence}></label>
          <div class="actions"><button disabled={busy}>Aktifkan versi ini</button><button type="button" class="plain" onclick={() => chosen = undefined}>Batal</button></div>
        </form></li>
      {/if}
    {:else}<li class="muted">Belum ada versi yang diterbitkan.</li>{/each}
  </ul>
</section>
