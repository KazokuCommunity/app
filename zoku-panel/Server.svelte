<script lang="ts">
  import { onMount } from 'svelte'
  import Field from './ui/Field.svelte'
  import { staff, type Operations, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()
  const path = staff + 'operations'
  let saved = $state<Operations>(), message = $state(''), address = $state(''), discord = $state('')
  const addressProblem = (value: string) => !value.trim() || /^[a-z0-9.-]+(:\d{1,5})?$/i.test(value.trim()) ? '' : 'Tulis seperti mc.contoh.net atau mc.contoh.net:25565.'
  const discordProblem = (value: string) => !value.trim() || /^https:\/\/(discord\.gg|discord\.com\/invite)\/[\w-]+$/.test(value.trim()) ? '' : 'Tulis tautan lengkap, misalnya https://discord.gg/kode.'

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
      <div><h2>Sambungan</h2><p class="muted">Dipakai website dan launcher untuk status, jumlah pemain, dan tombol Discord.</p></div>
      <form novalidate onsubmit={event => { event.preventDefault(); save('connections', { address, discord }, 'Mengubah sambungan server', 'Sambungan disimpan.') }}>
        <Field label="Alamat server Minecraft" bind:value={address} max={253} placeholder="mc.contoh.net:25565" check={addressProblem} hint="Kosongkan untuk memakai nilai dari server." />
        <Field label="Undangan Discord" bind:value={discord} max={200} mode="url" placeholder="https://discord.gg/kode" check={discordProblem} />
        <button class="primary" disabled={busy || !!addressProblem(address) || !!discordProblem(discord) || (address === saved.gameAddress && discord === saved.discordInvite)}>Simpan sambungan</button>
      </form>
    </section>
    <section class="setting">
      <div><h2>Pemeliharaan</h2><p class="muted">Selama pesannya terisi, status server tampil sebagai pemeliharaan di website dan launcher.</p></div>
      <form novalidate onsubmit={event => { event.preventDefault(); save('maintenance', { body: message }, message.trim() ? 'Memasang pengumuman' : 'Mengakhiri pengumuman', message.trim() ? 'Pengumuman tampil di website dan launcher.' : 'Pengumuman dihapus.') }}>
        <Field label="Pesan untuk pemain" bind:value={message} max={240} lines={2} placeholder="Server diperbarui sampai pukul 21.00" hint="Kosongkan lalu simpan untuk mengakhiri." />
        <button class="primary" disabled={busy || message.trim() === saved.maintenance}>{message.trim() || !saved.maintenance ? 'Pasang pengumuman' : 'Akhiri pengumuman'}</button>
      </form>
    </section>
  </div>
{/if}
