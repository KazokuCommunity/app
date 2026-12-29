<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import Field from './ui/Field.svelte'
  import Modal from './ui/Modal.svelte'
  import Search from './ui/Search.svelte'
  import { ago, staff, when, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  type Player = { name: string; uuid: string; online: boolean; temporary: boolean; devices: number; first_seen: string; last_seen: string; reset_pending: boolean }
  type Snapshot = { token_ready: boolean; last_sync: string | null; connected: boolean; total: number; players: Player[] }
  let snapshot = $state<Snapshot>(), query = $state('')
  let chosen = $state<string>(), password = $state(''), token = $state('')
  const settings = $derived('alamat=' + location.origin + '\ntoken=' + token)
  const short = (value: string) => value.length < 8 ? 'Paling sedikit 8 karakter.' : ''

  const load = async () => { snapshot = await tools.api(staff + 'players?q=' + encodeURIComponent(query.trim())) }
  /** Tanpa huruf dan angka yang mirip, supaya mudah dibacakan ke pemain. */
  function suggest() {
    const letters = 'abcdefghjkmnpqrstuvwxyz23456789'
    return Array.from(crypto.getRandomValues(new Uint32Array(10)), value => letters[value % letters.length]).join('')
  }
  function open(name: string) { chosen = name; password = suggest() }
  function reset() {
    const name = chosen, next = password
    if (!name || short(next)) return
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
    tools.refresh(load)
    const timer = setInterval(() => { if (!busy) load().catch(() => {}) }, 15000)
    return () => clearInterval(timer)
  })
</script>

{#if snapshot}
  <section class="line">
    <p><i class={['dot', snapshot.connected ? 'online' : 'offline']}></i><b>{snapshot.connected ? 'Server Minecraft tersambung' : snapshot.token_ready ? 'Belum ada kabar dari server Minecraft' : 'Server Minecraft belum disambungkan'}</b>
      <span class="muted">{snapshot.last_sync ? 'Sinkron ' + ago(snapshot.last_sync) : ''}</span></p>
    <button class={{ primary: !snapshot.token_ready }} disabled={busy} onclick={makeToken}>{snapshot.token_ready ? 'Ganti token' : 'Buat token'}</button>
  </section>
  {#if token}
    <section class="secret">
      <h2>Token server</h2>
      <p>Salin dua baris ini ke <code>zoku-login/panel.properties</code> di folder server Minecraft, lalu nyalakan ulang servernya. Token tidak ditampilkan lagi setelah halaman ini ditutup.</p>
      <pre>{settings}</pre>
      <button onclick={copy}><Icon name="copy" size={16} />Salin</button>
    </section>
  {/if}
  <section class="flush">
    <header><h2>{snapshot.total} pemain terdaftar</h2><Search label="Cari nama pemain" bind:value={query} {busy} search={() => tools.run(load)} /></header>
    <div class="scroll"><table>
      <thead><tr><th>Nama</th><th>Terakhir masuk</th><th>Pertama masuk</th><th class="num">Perangkat</th><th><span class="sr-only">Tindakan</span></th></tr></thead>
      <tbody>
        {#each snapshot.players as player (player.name)}
          <tr>
            <th scope="row"><i class={['dot', player.online && 'online']}></i>{player.name}{#if player.reset_pending}<span class="tag pending">Password menunggu server</span>{:else if player.temporary}<span class="tag">Password sementara</span>{/if}</th>
            <td>{player.online ? 'Sedang bermain' : when(player.last_seen)}</td><td class="muted">{when(player.first_seen)}</td><td class="num">{player.devices}</td>
            <td class="act"><button disabled={busy} onclick={() => open(player.name)}>Ganti password</button></td>
          </tr>
        {:else}<tr><td colspan="5" class="muted">{query.trim() ? 'Tidak ada nama yang cocok.' : 'Belum ada pemain. Daftarnya muncul setelah server Minecraft tersambung dan ada yang masuk.'}</td></tr>{/each}
      </tbody>
    </table></div>
  </section>
{/if}
{#if chosen}
  <Modal title={'Ganti password ' + chosen} close={() => chosen = undefined}>
    <form novalidate onsubmit={event => { event.preventDefault(); reset() }}>
      <Field label="Password sementara" bind:value={password} max={128} mono check={short} hint="Dipakai pemain sekali, lalu ia diminta membuat yang baru." />
      <p class="muted">Semua perangkat lamanya harus masuk lagi.</p>
      <div class="actions end"><button type="button" onclick={() => password = suggest()}>Acak lagi</button><button class="primary" disabled={busy || !!short(password)}>Ganti password</button></div>
    </form>
  </Modal>
{/if}
