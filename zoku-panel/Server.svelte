<script lang="ts">
  import { onMount } from 'svelte'
  import { staff, type Operations, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()
  const path = staff + 'operations'
  let saved = $state<Operations>(), message = $state(''), address = $state(''), discord = $state('')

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
  onMount(() => { void tools.run(load) })
</script>

<header class="page"><h1>Server</h1></header>
{#if saved}
  <div class="columns">
    <section>
      <h2>Sambungan</h2>
      <form onsubmit={event => { event.preventDefault(); save('connections', { address, discord }, 'Mengubah sambungan server', 'Sambungan disimpan.') }}>
        <label>Alamat server Minecraft<input maxlength="253" placeholder="mc.example.net:25565" bind:value={address}></label>
        <label>Undangan Discord<input maxlength="200" inputmode="url" placeholder="https://discord.gg/kode" bind:value={discord}></label>
        <p class="muted">Dipakai website dan launcher untuk status, jumlah pemain, dan tombol Discord. Kolom kosong memakai nilai dari api.env di server.</p>
        <button disabled={busy || (address === saved.gameAddress && discord === saved.discordInvite)}>Simpan sambungan</button>
      </form>
    </section>
    <section>
      <h2>Pengumuman pemeliharaan</h2>
      <form onsubmit={event => { event.preventDefault(); save('maintenance', { body: message }, message.trim() ? 'Memasang pengumuman' : 'Mengakhiri pengumuman', message.trim() ? 'Pengumuman tampil di website dan launcher.' : 'Pengumuman dihapus.') }}>
        <label>Pesan untuk pemain<input maxlength="240" placeholder="Server diperbarui sampai pukul 21.00" bind:value={message}></label>
        <p class="muted">Selama terisi, status server tampil sebagai pemeliharaan. Kosongkan untuk mengakhiri.</p>
        <button disabled={busy || message.trim() === saved.maintenance}>{message.trim() || !saved.maintenance ? 'Pasang pengumuman' : 'Akhiri pengumuman'}</button>
      </form>
    </section>
  </div>
{/if}
