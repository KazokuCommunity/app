<script lang="ts">
  import { onMount } from 'svelte'
  import { t } from './i18n'
  import { staff, type Tools } from './shared'

  let { tools, busy }: { tools: Tools; busy: boolean } = $props()
  type Update = { current: string; latest: string; state: string }
  let update = $state<Update>()
  let loading = false
  const path = staff + 'server-update'
  const labels: Record<string, string> = {
    disabled: t('Host updater is offline or has not been enabled.', 'Updater host sedang offline atau belum diaktifkan.'),
    unavailable: t('The host could not check for a release.', 'Host belum bisa memeriksa rilis.'),
    available: t('An update is available.', 'Pembaruan tersedia.'),
    current: t('The server is up to date.', 'Server sudah versi terbaru.'),
    queued: t('Waiting for the host to start the update.', 'Menunggu host memulai pembaruan.'),
    running: t('Updating. The Panel may briefly disconnect.', 'Sedang memperbarui. Panel mungkin terputus sebentar.'),
    failed: t('The update failed. Check the updater log on the host.', 'Pembaruan gagal. Periksa log updater di host.'),
  }
  async function load() {
    if (loading) return
    loading = true
    try { update = await tools.api(path) }
    finally { loading = false }
  }
  async function apply() {
    const selected = update?.latest
    if (!selected || update?.state !== 'available') return
    const reason = await tools.ask({
      title: t('Update to ', 'Perbarui ke ') + selected + '?',
      text: t('The host will restart Panel and API services during the update.', 'Host akan memulai ulang layanan Panel dan API saat memperbarui.'),
      confirm: t('Queue update', 'Jadwalkan pembaruan'),
      reason: t('Install ', 'Pasang ') + selected,
    })
    if (reason === null) return
    await tools.run(async () => {
      await tools.api(path, 'POST', { version: selected, reason })
      if (update?.latest === selected && update.state === 'available') {
        update = { ...update, state: 'queued' }
      }
      await load()
    })
  }
  onMount(() => {
    tools.refresh(load)
    const timer = setInterval(() => {
      if (!document.hidden) load().catch(() => {})
    }, 15000)
    return () => clearInterval(timer)
  })
</script>

<section>
  <h2>{t('Server package', 'Paket server')}</h2>
  {#if update}
    <dl>
      {#if update.current}<dt>{t('Installed version', 'Versi terpasang')}</dt><dd><code>{update.current}</code></dd>{/if}
      {#if update.latest}<dt>{t('Latest version', 'Versi terbaru')}</dt><dd><code>{update.latest}</code></dd>{/if}
    </dl>
    <p aria-live="polite">{labels[update.state]}</p>
    {#if update.state === 'available'}
      <button class="primary" disabled={busy} onclick={apply}>{t('Update Panel and API', 'Perbarui Panel dan API')}</button>
    {:else if update.state === 'disabled' || update.state === 'failed'}
      <a href="https://github.com/KazokuCommunity/app/blob/main/docs/ALUR-UTAMA.md#update-server-dari-panel" target="_blank" rel="noopener noreferrer">{t('Host updater setup', 'Panduan updater host')}</a>
    {/if}
  {:else}
    <p>{t('Checking the host updater…', 'Memeriksa updater host…')}</p>
  {/if}
</section>
