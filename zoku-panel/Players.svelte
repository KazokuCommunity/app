<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import { staff, when, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  type Player = { name: string; uuid: string; online: boolean; temporary: boolean; devices: number; first_seen: string; last_seen: string; reset_pending: boolean }
  type Snapshot = { token_ready: boolean; last_sync: string | null; connected: boolean; total: number; players: Player[] }
  let snapshot = $state<Snapshot>(), query = $state('')
  let chosen = $state<string>(), password = $state(''), token = $state('')
  const settings = $derived('alamat=' + location.origin + '\ntoken=' + token)

  const load = async () => { snapshot = await tools.api(staff + 'players?q=' + encodeURIComponent(query.trim())) }
  /** Tanpa huruf dan angka yang mirip, supaya mudah dibacakan ke pemain. */
  function suggest() {
    const letters = 'abcdefghjkmnpqrstuvwxyz23456789'
    return Array.from(crypto.getRandomValues(new Uint32Array(10)), value => letters[value % letters.length]).join('')
  }
  function open(name: string) { chosen = name; password = suggest() }
  function reset(name: string) {
    const next = password
    void tools.run(async () => {
      await tools.api(staff + 'players/' + encodeURIComponent(name) + '/password', 'POST', { password: next, reason: 'Pemain lupa password' })
      chosen = undefined
      await load()
      tools.notify('Password sementara ' + name + ' adalah ' + next + '. Kirim ke pemain; berlaku dalam sekitar 30 detik.')
    })
  }
  async function makeToken() {
    const reason = await tools.ask({
      title: snapshot?.token_ready ? 'Ganti token server?' : 'Buat token server?',
      text: snapshot?.token_ready ? 'Token lama langsung berhenti berlaku. Server Minecraft terputus dari Panel sampai diisi token baru.' : 'Token menyambungkan mod zokuLoginSystem ke Panel dan hanya ditampilkan sekali.',
      confirm: snapshot?.token_ready ? 'Ganti token' : 'Buat token', danger: snapshot?.token_ready, reason: 'Menyambungkan server Minecraft',
    })
    if (reason === null) return
    void tools.run(async () => {
      token = (await tools.api(staff + 'game-token', 'POST', { reason })).token
      await load()
    })
  }
  async function copy() {
    try { await navigator.clipboard.writeText(settings); tools.notify('Setelan disalin.') }
    catch { tools.notify('Browser menolak menyalin. Pilih teksnya lalu salin sendiri.') }
  }
  onMount(() => {
    void tools.run(load)
    const timer = setInterval(() => { if (!busy) load().catch(() => {}) }, 15000)
    return () => clearInterval(timer)
  })
</script>

<header class="page"><h1>Pemain</h1><button class="plain" disabled={busy} onclick={() => tools.run(load)}><Icon name="refresh" />Muat ulang</button></header>
{#if snapshot}
  <section>
    <div class="bar">
      <div><h2>Sambungan server Minecraft</h2>
        <p><span class={['dot', snapshot.connected ? 'online' : 'offline']}></span>{snapshot.connected ? 'Tersambung' : snapshot.token_ready ? 'Belum ada kabar dari server' : 'Belum disambungkan'}<span class="muted">. Sinkron terakhir: {when(snapshot.last_sync)}</span></p></div>
      <button class={snapshot.token_ready ? 'plain' : ''} disabled={busy} onclick={makeToken}>{snapshot.token_ready ? 'Ganti token' : 'Buat token'}</button>
    </div>
    {#if token}
      <div class="secret">
        <p>Salin dua baris ini ke <code>zoku-login/panel.properties</code> di folder server Minecraft, lalu nyalakan ulang servernya. Token tidak ditampilkan lagi setelah halaman ini ditutup.</p>
        <pre>{settings}</pre>
        <button class="plain" onclick={copy}><Icon name="copy" />Salin</button>
      </div>
    {/if}
  </section>
  <section>
    <div class="bar"><h2>{snapshot.total} pemain terdaftar</h2>
      <form class="search" onsubmit={event => { event.preventDefault(); void tools.run(load) }}><input type="search" aria-label="Cari pemain" placeholder="Cari nama pemain" maxlength="64" bind:value={query}><button class="plain" disabled={busy}>Cari</button></form></div>
    <div class="scroll"><table>
      <thead><tr><th>Nama</th><th>Terakhir masuk</th><th>Pertama masuk</th><th>Perangkat</th><th><span class="sr-only">Tindakan</span></th></tr></thead>
      <tbody>
        {#each snapshot.players as player (player.name)}
          <tr>
            <th scope="row"><span class={['dot', player.online ? 'online' : '']}></span>{player.name}{#if player.reset_pending}<span class="tag pending">Password menunggu server</span>{:else if player.temporary}<span class="tag">Password sementara</span>{/if}</th>
            <td>{player.online ? 'Sedang bermain' : when(player.last_seen)}</td><td>{when(player.first_seen)}</td><td>{player.devices}</td>
            <td class="act"><button class="plain" disabled={busy} onclick={() => open(player.name)}>Ganti password</button></td>
          </tr>
          {#if chosen === player.name}
            <tr><td colspan="5"><form class="inline" onsubmit={event => { event.preventDefault(); reset(player.name) }}>
              <label>Password sementara untuk {player.name}<input required minlength="8" maxlength="128" autocomplete="off" bind:value={password}></label>
              <button disabled={busy}>Ganti password</button><button type="button" class="plain" onclick={() => chosen = undefined}>Batal</button>
              <p class="muted">Pemain memakai password ini sekali, lalu diminta membuat yang baru. Semua perangkat lamanya harus masuk lagi.</p>
            </form></td></tr>
          {/if}
        {:else}<tr><td colspan="5" class="muted">{query.trim() ? 'Tidak ada nama yang cocok.' : 'Belum ada pemain. Daftarnya muncul setelah server Minecraft tersambung dan ada yang masuk.'}</td></tr>{/each}
      </tbody>
    </table></div>
  </section>
{/if}
