<script lang="ts">
  import { onMount } from 'svelte'
  import { staff, when, type Tools } from './shared'
  let { tools, busy, emailEnabled, currentID }: { tools: Tools; busy: boolean; emailEnabled: boolean; currentID: string } = $props()

  type Account = {
    id: string; username: string | null; display_name: string; email: string | null; active: boolean; email_verified: boolean
    invite_pending: boolean; mfa_enrolled: boolean; revision: number; roles: string[]; web_sessions: number; native_sessions: number
  }
  const path = staff + 'accounts'
  const admin = (row: Account) => row.roles.includes('admin')
  const standing = (row: Account) => !row.active ? 'Nonaktif' : row.invite_pending ? 'Diundang' : 'Aktif'
  let accounts = $state<Account[]>([]), query = $state(''), onlyAdmins = $state(false)
  let selected = $state<Account>(), name = $state(''), inviting = $state(false)
  let username = $state(''), email = $state(''), inviteName = $state('')
  const current = $derived(selected)
  const visible = $derived(accounts.filter(row => !onlyAdmins || admin(row)))

  async function load(keep = selected?.id) {
    accounts = await tools.api(path + '?q=' + encodeURIComponent(query.trim()))
    choose(accounts.find(row => row.id === keep))
  }
  function choose(row?: Account) { selected = row; name = row?.display_name ?? ''; if (row) inviting = false }

  async function change(question: { title: string; text?: string; confirm: string; danger?: boolean; reason: string; word?: string }, method: string, suffix: string, body: object, done: string, endsSession = false) {
    const row = selected
    if (!row) return
    const reason = await tools.ask(question)
    if (reason === null) return
    void tools.run(async () => {
      const result = await tools.api(path + '/' + row.id + suffix, method, { ...body, reason }, row.revision)
      if (endsSession && row.id === currentID) { location.assign('/auth/login'); return }
      await load(row.id)
      tools.notify(result?.mail_queued === false ? 'Pengiriman email sedang penuh. Coba kirim lagi.' : done)
    })
  }
  function invite() {
    void tools.run(async () => {
      const result = await tools.api(path, 'POST', { action: 'invite', username, email, name: inviteName, reason: 'Mengundang admin' })
      username = email = inviteName = query = ''
      inviting = false
      await load(result.id)
      tools.notify(result.mail_queued === false ? 'Akun dibuat, tetapi email belum terkirim. Pilih Kirim ulang undangan.' : 'Undangan dikirim. Setelah diterima, beri peran Admin di sini.')
    })
  }
  onMount(() => { void tools.run(load) })
</script>

<header class="page"><h1>Akun admin</h1>{#if emailEnabled}<button disabled={busy} onclick={() => { selected = undefined; inviting = !inviting }}>Undang orang</button>{/if}</header>
<p class="lead">ZokuAccount hanya untuk pengelola. Pemain diatur di halaman <a href="#pemain">Pemain</a>.</p>
{#if inviting}
  <section>
    <h2>Undang pengelola</h2>
    <form class="filters" onsubmit={event => { event.preventDefault(); invite() }}>
      <label>Nama pengguna<input required minlength="3" maxlength="32" bind:value={username}></label>
      <label>Email<input type="email" required maxlength="254" bind:value={email}></label>
      <label>Nama tampilan, boleh kosong<input maxlength="80" bind:value={inviteName}></label>
      <button disabled={busy}>Kirim undangan</button>
    </form>
  </section>
{/if}
<section>
  <div class="bar">
    <form class="search" onsubmit={event => { event.preventDefault(); void tools.run(load) }}><input type="search" aria-label="Cari akun" placeholder="Nama, email, atau ID" maxlength="254" bind:value={query}><button class="plain" disabled={busy}>Cari</button></form>
    <label class="check"><input type="checkbox" bind:checked={onlyAdmins}>Hanya admin</label>
  </div>
  <div class="scroll"><table>
    <thead><tr><th>Akun</th><th>Email</th><th>Peran</th><th>Status</th><th>Sesi</th></tr></thead>
    <tbody>
      {#each visible as row (row.id)}
        <tr class={selected?.id === row.id ? 'selected' : ''}>
          <th scope="row"><button class="link" disabled={busy} aria-pressed={selected?.id === row.id} onclick={() => choose(selected?.id === row.id ? undefined : row)}>{row.display_name}</button><small>{row.username ?? ''}</small></th>
          <td class="break">{row.email ?? '-'}{#if row.email && !row.email_verified}<small>Belum diverifikasi</small>{/if}</td>
          <td><span class={['tag', admin(row) ? 'pending' : '']}>{admin(row) ? 'Admin' : 'Tanpa peran'}</span></td>
          <td><span class={['tag', standing(row) === 'Aktif' ? 'ready' : standing(row) === 'Nonaktif' ? 'failed' : '']}>{standing(row)}</span></td>
          <td>{row.web_sessions + row.native_sessions}</td>
        </tr>
      {:else}<tr><td colspan="5" class="muted">Tidak ada akun yang cocok.</td></tr>{/each}
    </tbody>
  </table></div>
</section>
{#if current}
  <section>
    <h2>{current.display_name}</h2>
    <dl>
      <div><dt>ID akun</dt><dd class="break">{current.id}</dd></div>
      <div><dt>Autentikator</dt><dd>{current.mfa_enrolled ? 'Terpasang' : 'Belum dipasang'}</dd></div>
      <div><dt>Sesi aktif</dt><dd>{current.web_sessions} browser, {current.native_sessions} aplikasi</dd></div>
    </dl>
    <form class="inline" onsubmit={event => { event.preventDefault(); void change({ title: 'Ganti nama tampilan?', confirm: 'Simpan nama', reason: 'Memperbarui nama' }, 'PATCH', '', { action: 'edit', name, active: current.active }, 'Nama disimpan.') }}>
      <label>Nama tampilan<input required maxlength="80" bind:value={name}></label><button class="plain" disabled={busy || !name.trim() || name === current.display_name}>Simpan nama</button>
    </form>
    <div class="actions">
      {#if admin(current)}
        <button class="plain" disabled={busy} onclick={() => change({ title: 'Cabut peran Admin?', text: current.display_name + ' tidak bisa membuka Panel lagi.', confirm: 'Cabut peran', danger: true, reason: '' }, 'PUT', '/roles', { roles: [] }, 'Peran dicabut.', true)}>Cabut peran Admin</button>
      {:else}
        <button disabled={busy || !current.active} onclick={() => change({ title: 'Jadikan ' + current.display_name + ' Admin?', text: 'Admin bisa mengubah semua hal di Panel ini.', confirm: 'Jadikan Admin', reason: '' }, 'PUT', '/roles', { roles: ['admin'] }, 'Peran Admin diberikan. Kirim tautan autentikator agar akun ini bisa masuk Panel.')}>Jadikan Admin</button>
      {/if}
      {#if emailEnabled && current.active && current.invite_pending}<button class="plain" disabled={busy} onclick={() => change({ title: 'Kirim ulang undangan?', confirm: 'Kirim', reason: 'Undangan belum diterima' }, 'POST', '/actions', { action: 'send-invite' }, 'Undangan dikirim.')}>Kirim ulang undangan</button>{/if}
      {#if emailEnabled && current.active && current.email_verified}
        {#if admin(current) && !current.mfa_enrolled}<button class="plain" disabled={busy} onclick={() => change({ title: 'Kirim tautan autentikator?', confirm: 'Kirim', reason: 'Memasang autentikator' }, 'POST', '/actions', { action: 'setup-mfa' }, 'Tautan autentikator dikirim.')}>Kirim tautan autentikator</button>{/if}
        <button class="plain" disabled={busy} onclick={() => change({ title: 'Kirim tautan ganti kata sandi?', confirm: 'Kirim', reason: 'Lupa kata sandi' }, 'POST', '/actions', { action: 'send-reset' }, 'Tautan dikirim.')}>Kirim tautan ganti kata sandi</button>
      {/if}
      <button class="plain" disabled={busy} onclick={() => change({ title: 'Keluarkan dari semua perangkat?', confirm: 'Keluarkan', reason: 'Mencabut sesi' }, 'POST', '/actions', { action: 'revoke-sessions' }, 'Semua sesi dicabut.', true)}>Keluarkan dari semua perangkat</button>
      <button class="plain" disabled={busy} onclick={() => change(current.active ? { title: 'Nonaktifkan akun?', text: 'Semua sesinya dicabut. Akun bisa diaktifkan lagi.', confirm: 'Nonaktifkan', danger: true, reason: '' } : { title: 'Aktifkan akun lagi?', confirm: 'Aktifkan', reason: '' }, 'PATCH', '', { action: 'edit', name: current.display_name, active: !current.active }, current.active ? 'Akun dinonaktifkan.' : 'Akun aktif.', current.active)}>{current.active ? 'Nonaktifkan akun' : 'Aktifkan akun'}</button>
      {#if current.id !== currentID}<button class="danger" disabled={busy} onclick={() => change({ title: 'Hapus ' + current.display_name + '?', text: 'Akun, kata sandi, dan sesinya dihapus dan tidak bisa dikembalikan. Catatan audit tetap ada.', confirm: 'Hapus akun', danger: true, reason: '', word: 'HAPUS' }, 'POST', '/actions', { action: 'delete', confirm: 'HAPUS' }, 'Akun dihapus.')}>Hapus akun</button>{/if}
    </div>
  </section>
{/if}
