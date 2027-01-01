<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import Choice from './ui/Choice.svelte'
  import Field from './ui/Field.svelte'
  import FileDrop from './ui/FileDrop.svelte'
  import { bump, isVersion, publish, staff, storageOptions, targets, uploadPack, variants, versionProblem, when, type Operations, type Release, type Tools } from './shared'
  import { t } from './i18n'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  type Upload = { variant: string; version: string; state: 'uploading' | 'pending' | 'ready' | 'failed'; detail: string }
  const limit = 512 * 1024 * 1024
  const about: Record<string, string> = { minimal: t('8 GB of RAM or less', 'RAM 8 GB atau kurang'), regular: t('Adds optional mods', 'Ditambah mod opsional'), highend: t('For powerful PCs', 'Untuk PC yang kuat') }
  let active = $state<Record<string, string>>({}), uploads = $state<Upload[]>([]), releases = $state<Release[]>([])
  let variant = $state('regular'), version = $state(''), file = $state<File>(), percent = $state<number | null>(null)
  let summary = $state(''), body = $state('')
  let storage = $state('disk'), s3Available = $state(false)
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
    s3Available = operations.s3Available === true
    releases = (operations.releases ?? []).filter(item => item.kind === 'modpack')
  }
  function send() {
    const selected = file, next = version.trim(), kind = variant, destination = s3Available ? storage : 'disk'
    if (!selected || !ready) return
    void tools.run(async () => {
      percent = 0
      try { await uploadPack(tools, kind, next, selected, { summary: summary.trim(), body: body.trim() }, value => percent = value, destination) }
      finally { percent = null }
      version = summary = body = ''; file = undefined
      await load()
      tools.notify(t('ZIP uploaded. ', 'ZIP terunggah. ') + targets[kind] + ' ' + next + t(' goes live once it passes checks.', ' aktif setelah lolos pemeriksaan.'))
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
      title: t('Activate ', 'Aktifkan ') + targets[release.target] + ' ' + release.version + '?',
      text: t('Players will download this version. You need to match the modpack on the Minecraft server yourself.', 'Pemain akan mengunduh versi ini. Modpack di server Minecraft harus Anda samakan sendiri.'),
      confirm: t('Activate', 'Aktifkan'), reason: t('Back to version ', 'Kembali ke versi ') + release.version,
    })
    if (reason === null) return
    void tools.run(async () => {
      await publish(tools.api, release, { summary: note.summary, body: note.body }, reason, note.evidence)
      chosen = undefined
      await load()
      tools.notify(t('Version ', 'Versi ') + release.version + t(' is live.', ' aktif.'))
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
    <h2>{t('Publish a new version', 'Terbitkan versi baru')}</h2>
    <form novalidate onsubmit={event => { event.preventDefault(); send() }}>
      <Choice label={t('Profile', 'Profil')} bind:value={variant} options={variants.map(value => ({ value, title: targets[value], text: about[value], note: active[value] ? t('Now ', 'Sekarang ') + active[value] : t('Not published yet', 'Belum terbit') }))} />
      <Field label={t('Version number', 'Nomor versi')} bind:value={version} mono max={29} placeholder={bump(active[variant], 2)} check={value => versionProblem(value) || (taken ? t('This version was already published.', 'Versi ini sudah pernah terbit.') : '')} />
      {#if active[variant]}
        <p class="quick">{t('Up from', 'Naik dari')} {active[variant]}:
          <button type="button" class="chip" onclick={() => version = bump(active[variant], 2)}>{bump(active[variant], 2)} {t('fixes', 'perbaikan')}</button>
          <button type="button" class="chip" onclick={() => version = bump(active[variant], 1)}>{bump(active[variant], 1)} {t('new mods', 'mod baru')}</button>
          <button type="button" class="chip" onclick={() => version = bump(active[variant], 0)}>{bump(active[variant], 0)} {t('major change', 'perubahan besar')}</button></p>
      {/if}
      <FileDrop label={t('Modpack contents', 'Isi modpack')} bind:file accept=".zip" {limit} {percent} hint={t('ZIP, up to 512 MB', 'ZIP, paling besar 512 MB')} />
      {#if s3Available}<Choice label={t('Storage', 'Penyimpanan')} bind:value={storage} options={storageOptions} />{/if}
      <Field label={t('Headline', 'Judul perubahan')} bind:value={summary} max={160} placeholder={t('New biomes and bamboo forest fixes', 'Bioma baru dan perbaikan hutan bambu')} hint={t("Shown on the launcher's home page.", 'Tampil di beranda launcher.')} />
      <Field label={t('Changelog', 'Catatan perubahan')} bind:value={body} max={3000} lines={6} placeholder={t('- Mods added\n- What was fixed', '- Mod yang ditambah\n- Yang diperbaiki')} hint={t('One change per line, starting with -.', 'Satu perubahan per baris, diawali tanda -.')} />
      <button class="primary" disabled={busy || !ready}>{percent === null ? t('Upload and publish', 'Unggah dan terbitkan') : t('Uploading…', 'Mengunggah…')}</button>
    </form>
  </section>
  <div>
    {#if waiting || trouble}
      <section>
        <h2>{t('Uploads', 'Unggahan')}</h2>
        {#each uploads.filter(item => item.state !== 'ready').slice(0, 3) as item}
          <p class="job"><span class={['tag', item.state]}>{item.state === 'failed' ? t('Failed', 'Gagal') : item.state === 'pending' ? t('Checking', 'Diperiksa') : t('Uploading', 'Diunggah')}</span><span><b>{targets[item.variant]} {item.version}</b>{#if item.detail}<small class="problem">{item.detail}</small>{/if}</span></p>
        {/each}
      </section>
    {/if}
    <section class="guide">
      <h2>{t('What goes in the ZIP', 'Isi ZIP')}</h2>
      <p>{t('Lay it out like the game folder, with no wrapping folder.', 'Susunannya sama seperti folder game, tanpa folder pembungkus.')}</p>
      <dl>
        <div><dt><code>mods/</code></dt><dd>{t('Required. JARs must sit directly inside it.', 'Wajib. JAR harus langsung di dalamnya.')}</dd></div>
        <div><dt><code>config/</code></dt><dd>{t('Mod settings.', 'Setelan mod.')}</dd></div>
        <div><dt><code>servers.dat</code></dt><dd>{t('The server list, so players can join right away.', 'Daftar server, supaya pemain bisa langsung masuk.')}</dd></div>
        <div><dt><code>options.txt</code></dt><dd>{t('Installed only once, then it belongs to the player.', 'Hanya dipasang sekali, lalu menjadi milik pemain.')}</dd></div>
        <div><dt><code>shaderpacks/</code> <code>resourcepacks/</code></dt><dd>{t('Optional.', 'Boleh ikut.')}</dd></div>
      </dl>
      <p class="muted">{t('Extra mods in Regular and High End must be client-side, so every profile can join the same server.', 'Mod tambahan di Regular dan High End harus mod sisi pemain, supaya semua profil bisa masuk server yang sama.')}</p>
    </section>
  </div>
</div>
<section class="flush">
  <header><h2>{t('Version history', 'Riwayat versi')}</h2></header>
  <table>
    <thead><tr><th>{t('Version', 'Versi')}</th><th>{t('Changes', 'Perubahan')}</th><th>{t('Published', 'Terbit')}</th><th><span class="sr-only">{t('Action', 'Tindakan')}</span></th></tr></thead>
    <tbody>
      {#each releases as item (item.id)}
        <tr class={{ selected: chosen?.id === item.id }}>
          <th scope="row"><span class="nowrap">{targets[item.target]} <span class="version">{item.version}</span></span></th>
          <td>{#if item.summary}<button class="link left" aria-expanded={show === item.id} onclick={() => show = show === item.id ? '' : item.id}>{item.summary}</button>{#if show === item.id}<p class="notes">{item.body}</p>{/if}{:else}<span class="muted">{t('No notes', 'Tanpa catatan')}</span>{/if}</td>
          <td class="muted nowrap">{when(item.last_published)}</td>
          <td class="act">{#if item.stable}<span class="tag ready">{t('Active', 'Aktif')}</span>{:else}<button disabled={busy} onclick={() => open(item)}>{t('Use again', 'Pakai lagi')}</button>{/if}</td>
        </tr>
        {#if chosen?.id === item.id}
          <tr class="inset"><td colspan="4"><form novalidate onsubmit={event => { event.preventDefault(); void activate() }}>
            <Field label={t('Headline', 'Judul perubahan')} bind:value={note.summary} max={160} autofocus />
            <Field label={t('Changelog', 'Catatan perubahan')} bind:value={note.body} max={3000} lines={4} />
            <Field label={t('Verified world backup', 'Cadangan dunia yang sudah diperiksa')} bind:value={note.evidence} max={200} placeholder={t('Backup from 24 Dec 08:00, restore tested', 'Cadangan 24 Des 08.00, sudah dicoba')} />
            <div class="actions"><button class="primary" disabled={busy || !note.summary.trim() || !note.body.trim() || !note.evidence.trim()}>{t('Activate this version', 'Aktifkan versi ini')}</button><button type="button" onclick={() => chosen = undefined}>{t('Cancel', 'Batal')}</button></div>
          </form></td></tr>
        {/if}
      {:else}<tr><td colspan="4" class="muted">{t('No versions published yet.', 'Belum ada versi yang diterbitkan.')}</td></tr>{/each}
    </tbody>
  </table>
</section>
