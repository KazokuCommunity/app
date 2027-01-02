<script lang="ts">
  import { onMount } from 'svelte'
  import Choice from './ui/Choice.svelte'
  import Field from './ui/Field.svelte'
  import FileDrop from './ui/FileDrop.svelte'
  import { isVersion, launcherTargets, publish, staff, storageOptions, targets, versionProblem, when, type Operations, type Release, type Tools } from './shared'
  import { t } from './i18n'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  const limit = 128 * 1024 * 1024
  const states = { draft: t('Incomplete', 'Belum lengkap'), validating: t('Checking', 'Diperiksa'), ready: t('Ready to publish', 'Siap terbit'), withdrawn: t('Withdrawn', 'Ditarik') }
  let releases = $state<Release[]>([])
  let target = $state<keyof typeof launcherTargets>('windows-x86_64')
  let version = $state(''), file = $state<File>(), percent = $state<number | null>(null)
  let chosen = $state<Release>(), summary = $state(''), body = $state('')
  let storage = $state('disk'), s3Available = $state(false)
  const current = (name: string) => releases.find(item => item.target === name && item.stable)?.version
  const used = $derived(releases.some(item => item.target === target && item.version === version.trim() && item.state !== 'draft'))
  const validFile = $derived(file?.name.toLowerCase().endsWith(launcherTargets[target].extension) === true)
  $effect(() => {
    if (file && !validFile) file = undefined
  })

  async function load() {
    const operations: Operations = await tools.api(staff + 'operations')
    s3Available = operations.s3Available === true
    releases = (operations.releases ?? []).filter(item => item.kind === 'launcher')
  }
  function create() {
    const selected = file, next = version.trim(), destination = s3Available ? storage : 'disk'
    if (!selected || !validFile || !isVersion(next) || used) return
    void tools.runUpload(async () => {
      // Unggahan yang pernah gagal dilanjutkan, bukan dibuat dua kali.
      const draft = releases.find(item => item.target === target && item.version === next && item.state === 'draft')
      const id = draft?.id ?? (await tools.api(staff + 'releases', 'POST', { target, version: next, notes: '' })).id
      percent = 0
      try { await tools.upload(staff + 'releases/' + id + '/artifacts?storage=' + destination, selected, 'application/octet-stream', value => percent = value) }
      finally { percent = null }
      await tools.api(staff + 'releases/' + id + '/validate', 'POST', {})
      version = ''; file = undefined
      await load()
      tools.notify(t("Installer uploaded and being checked. When it's ready, write the notes and publish it.", 'Installer terunggah dan sedang diperiksa. Setelah siap, tulis catatan lalu terbitkan.'))
    })
  }
  function open(release: Release) {
    chosen = chosen?.id === release.id ? undefined : release
    summary = release.summary ?? ''; body = release.body ?? ''
  }
  async function activate() {
    const release = chosen
    if (!release) return
    const text = release.target === 'linux-deb-x86_64'
      ? t('The website offers this package right away. Players install it through APT.', 'Website langsung menawarkan paket ini. Pemain memasangnya lewat APT.')
      : t('The website offers this version right away. Older launchers show an update popup.', 'Website langsung menawarkan versi ini. Launcher yang lebih lama menampilkan popup pembaruan.')
    const reason = await tools.ask({ title: t('Publish launcher ', 'Terbitkan launcher ') + release.version + t(' for ', ' untuk ') + targets[release.target] + '?', text, confirm: t('Publish', 'Terbitkan'), reason: t('Publishing version ', 'Menerbitkan versi ') + release.version })
    if (reason === null) return
    void tools.run(async () => {
      await publish(tools.api, release, { summary, body }, reason)
      chosen = undefined
      await load()
      tools.notify('Launcher ' + release.version + t(' published.', ' terbit.'))
    })
  }
  async function withdraw(release: Release) {
    const reason = await tools.ask({ title: t('Withdraw launcher ', 'Tarik launcher ') + release.version + t(' for ', ' untuk ') + targets[release.target] + '?', text: t("This version can't be published again. ", 'Versi ini tidak bisa diterbitkan lagi. ') + (release.stable ? t('The website offers no installer until another version is published.', 'Website tidak menawarkan installer sampai versi lain diterbitkan.') : ''), confirm: t('Withdraw version', 'Tarik versi'), danger: true, reason: '' })
    if (reason === null) return
    void tools.run(async () => {
      await tools.api(staff + 'releases/' + release.id + '/withdraw', 'POST', { reason })
      await load()
      tools.notify(t('Version ', 'Versi ') + release.version + t(' withdrawn.', ' ditarik.'))
    })
  }
  onMount(() => {
    tools.refresh(load)
    const timer = setInterval(() => { if (!busy && releases.some(item => item.state === 'validating')) load().catch(() => {}) }, 3000)
    return () => clearInterval(timer)
  })
</script>

<div class="split form-left">
  <section>
    <h2>{t('Upload an installer', 'Unggah installer')}</h2>
    <form novalidate onsubmit={event => { event.preventDefault(); create() }}>
      <Choice label={t('System', 'Sistem')} bind:value={target} options={(Object.keys(launcherTargets) as (keyof typeof launcherTargets)[]).map(value => ({
        value, title: launcherTargets[value].title, text: launcherTargets[value].extension,
        note: current(value) ? t('Now ', 'Sekarang ') + current(value) : t('Not published yet', 'Belum terbit'),
      }))} />
      <Field label={t('Version number', 'Nomor versi')} bind:value={version} mono max={29} placeholder="0.2.0" hint={t('Must match the version inside the launcher.', 'Harus sama dengan versi di dalam launcher.')} check={value => versionProblem(value) || (used ? t('This version was already uploaded.', 'Versi ini sudah pernah diunggah.') : '')} />
      <FileDrop label="Installer" bind:file accept={launcherTargets[target].extension} {limit} {percent} hint={t('Up to 128 MB', 'Paling besar 128 MB')} />
      {#if s3Available}<Choice label={t('Storage', 'Penyimpanan')} bind:value={storage} options={storageOptions} />{/if}
      <button class="primary" disabled={busy || !validFile || !isVersion(version) || used}>{percent === null ? t('Upload', 'Unggah') : t('Uploading…', 'Mengunggah…')}</button>
    </form>
  </section>
  <section class="flush">
    <header><h2>{t('All versions', 'Semua versi')}</h2></header>
    <table>
      <thead><tr><th>{t('Version', 'Versi')}</th><th>{t('State', 'Keadaan')}</th><th>{t('Published', 'Terbit')}</th><th><span class="sr-only">{t('Action', 'Tindakan')}</span></th></tr></thead>
      <tbody>
        {#each releases as item (item.id)}
          <tr class={{ selected: chosen?.id === item.id }}>
            <th scope="row">{targets[item.target]} <span class="version">{item.version}</span>{#if item.summary}<small>{item.summary}</small>{/if}</th>
            <td><span class={['tag', item.stable ? 'ready' : item.state === 'withdrawn' ? 'failed' : 'pending']}>{item.stable ? t('Published', 'Terbit') : states[item.state]}</span></td>
            <td class="muted nowrap">{when(item.last_published)}</td>
            <td class="act"><span class="actions end">
              {#if item.state === 'ready' && !item.stable}<button class="primary" disabled={busy} onclick={() => open(item)}>{t('Publish', 'Terbitkan')}</button>{/if}
              {#if item.state === 'ready'}<button disabled={busy} onclick={() => withdraw(item)}>{t('Withdraw', 'Tarik')}</button>{/if}
            </span></td>
          </tr>
          {#if chosen?.id === item.id}
            <tr class="inset"><td colspan="4"><form novalidate onsubmit={event => { event.preventDefault(); void activate() }}>
              <Field label={t('Headline', 'Judul perubahan')} bind:value={summary} max={160} autofocus hint={t("Shown in the launcher's update popup.", 'Tampil di popup pembaruan launcher.')} />
              <Field label={t('Changelog', 'Catatan perubahan')} bind:value={body} max={3000} lines={5} placeholder={t("- What's new\n- What was fixed", '- Yang baru\n- Yang diperbaiki')} />
              <div class="actions"><button class="primary" disabled={busy || !summary.trim() || !body.trim()}>{t('Publish', 'Terbitkan')} {item.version}</button><button type="button" onclick={() => chosen = undefined}>{t('Cancel', 'Batal')}</button></div>
            </form></td></tr>
          {/if}
        {:else}<tr><td colspan="4" class="muted">{t('No installers yet. Upload the first one here.', 'Belum ada installer. Unggah yang pertama di sebelah.')}</td></tr>{/each}
      </tbody>
    </table>
  </section>
</div>
