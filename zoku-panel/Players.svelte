<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import Field from './ui/Field.svelte'
  import Modal from './ui/Modal.svelte'
  import Search from './ui/Search.svelte'
  import { ago, staff, when, type Tools } from './shared'
  import { t } from './i18n'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  type Player = { name: string; uuid: string; online: boolean; temporary: boolean; devices: number; first_seen: string; last_seen: string; reset_pending: boolean }
  type Snapshot = { token_ready: boolean; last_sync: string | null; connected: boolean; total: number; players: Player[] }
  let snapshot = $state<Snapshot>(), query = $state('')
  let chosen = $state<string>(), password = $state(''), token = $state('')
  const settings = $derived('alamat=' + location.origin + '\ntoken=' + token)
  const short = (value: string) => value.length < 8 ? t('At least 8 characters.', 'Paling sedikit 8 karakter.') : ''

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
      await tools.api(staff + 'players/' + encodeURIComponent(name) + '/password', 'POST', { password: next, reason: t('Player forgot their password', 'Pemain lupa password') })
      chosen = undefined
      await load()
      tools.notify(t('The temporary password for ', 'Password sementara ') + name + t(' is ', ' adalah ') + next + t('. Send it to the player; it works in about 30 seconds.', '. Kirim ke pemain; berlaku dalam sekitar 30 detik.'))
    })
  }
  async function makeToken() {
    const reason = await tools.ask({
      title: snapshot?.token_ready ? t('Replace the server token?', 'Ganti token server?') : t('Create a server token?', 'Buat token server?'),
      text: snapshot?.token_ready ? t('The old token stops working right away. The Minecraft server stays disconnected from the Panel until it has the new token.', 'Token lama langsung berhenti berlaku. Server Minecraft terputus dari Panel sampai diisi token baru.') : t('The token connects the zokuLoginSystem mod to the Panel and is shown only once.', 'Token menyambungkan mod zokuLoginSystem ke Panel dan hanya ditampilkan sekali.'),
      confirm: snapshot?.token_ready ? t('Replace token', 'Ganti token') : t('Create token', 'Buat token'), danger: snapshot?.token_ready, reason: t('Connecting the Minecraft server', 'Menyambungkan server Minecraft'),
    })
    if (reason === null) return
    void tools.run(async () => {
      token = (await tools.api(staff + 'game-token', 'POST', { reason })).token
      await load()
    })
  }
  async function copy() {
    try { await navigator.clipboard.writeText(settings); tools.notify(t('Settings copied.', 'Setelan disalin.')) }
    catch { tools.notify(t('The browser refused to copy. Select the text and copy it yourself.', 'Browser menolak menyalin. Pilih teksnya lalu salin sendiri.')) }
  }
  onMount(() => {
    tools.refresh(load)
    const timer = setInterval(() => { if (!busy) load().catch(() => {}) }, 15000)
    return () => clearInterval(timer)
  })
</script>

{#if snapshot}
  <section class="line">
    <p><i class={['dot', snapshot.connected ? 'online' : 'offline']}></i><b>{snapshot.connected ? t('Minecraft server connected', 'Server Minecraft tersambung') : snapshot.token_ready ? t('No word from the Minecraft server yet', 'Belum ada kabar dari server Minecraft') : t('Minecraft server not connected yet', 'Server Minecraft belum disambungkan')}</b>
      <span class="muted">{snapshot.last_sync ? t('Synced ', 'Sinkron ') + ago(snapshot.last_sync) : ''}</span></p>
    <button class={{ primary: !snapshot.token_ready }} disabled={busy} onclick={makeToken}>{snapshot.token_ready ? t('Replace token', 'Ganti token') : t('Create token', 'Buat token')}</button>
  </section>
  {#if token}
    <section class="secret">
      <h2>{t('Server token', 'Token server')}</h2>
      <p>{t('Copy these two lines into', 'Salin dua baris ini ke')} <code>zoku-login/panel.properties</code> {t("in the Minecraft server folder, then restart the server. The token isn't shown again after you close this page.", 'di folder server Minecraft, lalu nyalakan ulang servernya. Token tidak ditampilkan lagi setelah halaman ini ditutup.')}</p>
      <pre>{settings}</pre>
      <button onclick={copy}><Icon name="copy" size={16} />{t('Copy', 'Salin')}</button>
    </section>
  {/if}
  <section class="flush">
    <header><h2>{snapshot.total} {t(snapshot.total === 1 ? 'registered player' : 'registered players', 'pemain terdaftar')}</h2><Search label={t('Search player names', 'Cari nama pemain')} bind:value={query} {busy} search={() => tools.run(load)} /></header>
    <div class="scroll"><table>
      <thead><tr><th>{t('Name', 'Nama')}</th><th>{t('Last joined', 'Terakhir masuk')}</th><th>{t('First joined', 'Pertama masuk')}</th><th class="num">{t('Devices', 'Perangkat')}</th><th><span class="sr-only">{t('Action', 'Tindakan')}</span></th></tr></thead>
      <tbody>
        {#each snapshot.players as player (player.name)}
          <tr>
            <th scope="row"><i class={['dot', player.online && 'online']}></i>{player.name}{#if player.reset_pending}<span class="tag pending">{t('Password waiting for server', 'Password menunggu server')}</span>{:else if player.temporary}<span class="tag">{t('The temporary password for', 'Password sementara')}</span>{/if}</th>
            <td>{player.online ? t('Playing now', 'Sedang bermain') : when(player.last_seen)}</td><td class="muted">{when(player.first_seen)}</td><td class="num">{player.devices}</td>
            <td class="act"><button disabled={busy} onclick={() => open(player.name)}>{t('Change password', 'Ganti password')}</button></td>
          </tr>
        {:else}<tr><td colspan="5" class="muted">{query.trim() ? t('No matching names.', 'Tidak ada nama yang cocok.') : t('No players yet. The list appears once the Minecraft server is connected and someone joins.', 'Belum ada pemain. Daftarnya muncul setelah server Minecraft tersambung dan ada yang masuk.')}</td></tr>{/each}
      </tbody>
    </table></div>
  </section>
{/if}
{#if chosen}
  <Modal title={t('Change password for ', 'Ganti password ') + chosen} close={() => chosen = undefined}>
    <form novalidate onsubmit={event => { event.preventDefault(); reset() }}>
      <Field label={t('Temporary password', 'Password sementara')} bind:value={password} max={128} mono check={short} hint={t('The player uses it once, then has to create a new one.', 'Dipakai pemain sekali, lalu ia diminta membuat yang baru.')} />
      <p class="muted">{t('All of their old devices must sign in again.', 'Semua perangkat lamanya harus masuk lagi.')}</p>
      <div class="actions end"><button type="button" onclick={() => password = suggest()}>{t('Generate another', 'Acak lagi')}</button><button class="primary" disabled={busy || !!short(password)}>{t('Change password', 'Ganti password')}</button></div>
    </form>
  </Modal>
{/if}
