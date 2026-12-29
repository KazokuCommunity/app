<script lang="ts">
  import { onMount } from 'svelte'
  import Field from './ui/Field.svelte'
  import { staff, type Operations, type Tools } from './shared'
  import { t } from './i18n'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()
  const path = staff + 'operations'
  let saved = $state<Operations>(), message = $state(''), address = $state(''), discord = $state('')
  const addressProblem = (value: string) => !value.trim() || /^[a-z0-9.-]+(:\d{1,5})?$/i.test(value.trim()) ? '' : t('Write it like mc.example.net or mc.example.net:25565.', 'Tulis seperti mc.contoh.net atau mc.contoh.net:25565.')
  const discordProblem = (value: string) => !value.trim() || /^https:\/\/(discord\.gg|discord\.com\/invite)\/[\w-]+$/.test(value.trim()) ? '' : t('Write the full link, for example https://discord.gg/code.', 'Tulis tautan lengkap, misalnya https://discord.gg/kode.')

  async function load() {
    const next: Operations = await tools.api(path)
    saved = next; message = next.maintenance; address = next.gameAddress; discord = next.discordInvite
  }
  function save(action: string, fields: object, reason: string, done: string) {
    const revision = saved?.revision
    void tools.run(async () => {
      await tools.api(path, 'POST', { action, reason, ...fields }, revision)
      await load()
      tools.notify(done)
    })
  }
  onMount(() => tools.refresh(load))
</script>

{#if saved}
  <div class="rows">
    <section class="setting">
      <div><h2>{t('Connections', 'Sambungan')}</h2><p class="muted">{t('Used by the website and launcher for status, player count, and the Discord button.', 'Dipakai website dan launcher untuk status, jumlah pemain, dan tombol Discord.')}</p></div>
      <form novalidate onsubmit={event => { event.preventDefault(); save('connections', { address, discord }, t('Changing server connections', 'Mengubah sambungan server'), t('Connections saved.', 'Sambungan disimpan.')) }}>
        <Field label={t('Minecraft server address', 'Alamat server Minecraft')} bind:value={address} max={253} placeholder={t('mc.example.net:25565', 'mc.contoh.net:25565')} check={addressProblem} hint={t('Leave empty to use the value from the server.', 'Kosongkan untuk memakai nilai dari server.')} />
        <Field label={t('Discord invite', 'Undangan Discord')} bind:value={discord} max={200} mode="url" placeholder={t('https://discord.gg/code', 'https://discord.gg/kode')} check={discordProblem} />
        <button class="primary" disabled={busy || !!addressProblem(address) || !!discordProblem(discord) || (address === saved.gameAddress && discord === saved.discordInvite)}>{t('Save connections', 'Simpan sambungan')}</button>
      </form>
    </section>
    <section class="setting">
      <div><h2>{t('Maintenance', 'Pemeliharaan')}</h2><p class="muted">{t('While there is a message, the website and launcher show the server as under maintenance.', 'Selama pesannya terisi, status server tampil sebagai pemeliharaan di website dan launcher.')}</p></div>
      <form novalidate onsubmit={event => { event.preventDefault(); save('maintenance', { body: message }, message.trim() ? t('Posting an announcement', 'Memasang pengumuman') : t('Ending the announcement', 'Mengakhiri pengumuman'), message.trim() ? t('The announcement is showing on the website and launcher.', 'Pengumuman tampil di website dan launcher.') : t('Announcement removed.', 'Pengumuman dihapus.')) }}>
        <Field label={t('Message for players', 'Pesan untuk pemain')} bind:value={message} max={240} lines={2} placeholder={t('The server is being updated until 21:00', 'Server diperbarui sampai pukul 21.00')} hint={t('Clear it and save to end the maintenance.', 'Kosongkan lalu simpan untuk mengakhiri.')} />
        <button class="primary" disabled={busy || message.trim() === saved.maintenance}>{message.trim() || !saved.maintenance ? t('Post announcement', 'Pasang pengumuman') : t('End announcement', 'Akhiri pengumuman')}</button>
      </form>
    </section>
  </div>
{/if}
