<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import Field from './ui/Field.svelte'
  import Modal from './ui/Modal.svelte'
  import Search from './ui/Search.svelte'
  import Switch from './ui/Switch.svelte'
  import { staff, type Tools } from './shared'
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
  const usernameProblem = (value: string) => /^[a-z0-9][a-z0-9_.-]{2,31}$/i.test(value.trim()) ? '' : '3 sampai 32 karakter: huruf, angka, titik, strip, atau garis bawah.'
  const emailProblem = (value: string) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value.trim()) ? '' : 'Periksa alamat emailnya.'
  const visible = $derived(accounts.filter(row => !onlyAdmins || admin(row)))

  async function load(keep: unknown = selected?.id) {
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
  onMount(() => tools.refresh(load))
</script>

<section class="flush">
  <header><div><h2>Pengelola</h2><p class="muted">ZokuAccount hanya untuk pengelola. Pemain diatur di halaman <a href="#pemain">Pemain</a>.</p></div>
    {#if emailEnabled}<button class="primary" disabled={busy} onclick={() => inviting = true}><Icon name="plus" size={16} />Undang orang</button>{/if}</header>
  <div class="toolbar"><Search label="Cari nama, email, atau ID" bind:value={query} {busy} search={() => tools.run(load)} /><Switch label="Hanya admin" bind:checked={onlyAdmins} /></div>
  <div class="scroll"><table>
    <thead><tr><th>Akun</th><th>Email</th><th>Peran</th><th>Status</th><th class="num">Sesi</th><th><span class="sr-only">Tindakan</span></th></tr></thead>
    <tbody>
      {#each visible as row (row.id)}
        <tr class={{ selected: selected?.id === row.id }}>
          <th scope="row">{row.display_name}<small>{row.username ?? ''}</small></th>
          <td class="break">{row.email ?? ''}{#if row.email && !row.email_verified}<small>Belum diverifikasi</small>{/if}</td>
          <td><span class={['tag', admin(row) && 'pending']}>{admin(row) ? 'Admin' : 'Tanpa peran'}</span></td>
          <td><span class={['tag', standing(row) === 'Aktif' ? 'ready' : standing(row) === 'Nonaktif' ? 'failed' : '']}>{standing(row)}</span></td>
          <td class="num">{row.web_sessions + row.native_sessions}</td>
          <td class="act"><button disabled={busy} onclick={() => choose(row)}>Atur</button></td>
        </tr>
      {:else}<tr><td colspan="6" class="muted">Tidak ada akun yang cocok.</td></tr>{/each}
    </tbody>
  </table></div>
</section>
{#if inviting}
  <Modal title="Undang pengelola" close={() => inviting = false}>
    <form novalidate onsubmit={event => { event.preventDefault(); if (!usernameProblem(username) && !emailProblem(email)) invite() }}>
      <Field label="Nama pengguna" bind:value={username} max={32} autofocus check={usernameProblem} />
      <Field label="Email" bind:value={email} max={254} mode="email" check={emailProblem} hint="Undangan dikirim ke alamat ini." />
      <Field label="Nama tampilan, boleh kosong" bind:value={inviteName} max={80} />
      <div class="actions end"><button type="button" onclick={() => inviting = false}>Batal</button><button class="primary" disabled={busy || !!usernameProblem(username) || !!emailProblem(email)}>Kirim undangan</button></div>
    </form>
  </Modal>
{/if}
{#if current}
  <Modal title={current.display_name} close={() => choose()}>
    <dl>
      <div><dt>ID akun</dt><dd class="break">{current.id}</dd></div>
      <div><dt>Autentikator</dt><dd>{current.mfa_enrolled ? 'Terpasang' : 'Belum dipasang'}</dd></div>
      <div><dt>Sesi aktif</dt><dd>{current.web_sessions} browser, {current.native_sessions} aplikasi</dd></div>
    </dl>
    <form class="inline" novalidate onsubmit={event => { event.preventDefault(); void change({ title: 'Ganti nama tampilan?', confirm: 'Simpan nama', reason: 'Memperbarui nama' }, 'PATCH', '', { action: 'edit', name, active: current.active }, 'Nama disimpan.') }}>
      <Field label="Nama tampilan" bind:value={name} max={80} /><button disabled={busy || !name.trim() || name === current.display_name}>Simpan nama</button>
    </form>
    <div class="actions stack">
      {#if admin(current)}
        <button disabled={busy} onclick={() => change({ title: 'Cabut peran Admin?', text: current.display_name + ' tidak bisa membuka Panel lagi.', confirm: 'Cabut peran', danger: true, reason: '' }, 'PUT', '/roles', { roles: [] }, 'Peran dicabut.', true)}>Cabut peran Admin</button>
      {:else}
        <button class="primary" disabled={busy || !current.active} onclick={() => change({ title: 'Jadikan ' + current.display_name + ' Admin?', text: 'Admin bisa mengubah semua hal di Panel ini.', confirm: 'Jadikan Admin', reason: '' }, 'PUT', '/roles', { roles: ['admin'] }, 'Peran Admin diberikan. Kirim tautan autentikator agar akun ini bisa masuk Panel.')}>Jadikan Admin</button>
      {/if}
      {#if emailEnabled && current.active && current.invite_pending}<button disabled={busy} onclick={() => change({ title: 'Kirim ulang undangan?', confirm: 'Kirim', reason: 'Undangan belum diterima' }, 'POST', '/actions', { action: 'send-invite' }, 'Undangan dikirim.')}>Kirim ulang undangan</button>{/if}
      {#if emailEnabled && current.active && current.email_verified}
        {#if admin(current) && !current.mfa_enrolled}<button disabled={busy} onclick={() => change({ title: 'Kirim tautan autentikator?', confirm: 'Kirim', reason: 'Memasang autentikator' }, 'POST', '/actions', { action: 'setup-mfa' }, 'Tautan autentikator dikirim.')}>Kirim tautan autentikator</button>{/if}
        <button disabled={busy} onclick={() => change({ title: 'Kirim tautan ganti kata sandi?', confirm: 'Kirim', reason: 'Lupa kata sandi' }, 'POST', '/actions', { action: 'send-reset' }, 'Tautan dikirim.')}>Kirim tautan ganti kata sandi</button>
      {/if}
      <button disabled={busy} onclick={() => change({ title: 'Keluarkan dari semua perangkat?', confirm: 'Keluarkan', reason: 'Mencabut sesi' }, 'POST', '/actions', { action: 'revoke-sessions' }, 'Semua sesi dicabut.', true)}>Keluarkan dari semua perangkat</button>
      <button disabled={busy} onclick={() => change(current.active ? { title: 'Nonaktifkan akun?', text: 'Semua sesinya dicabut. Akun bisa diaktifkan lagi.', confirm: 'Nonaktifkan', danger: true, reason: '' } : { title: 'Aktifkan akun lagi?', confirm: 'Aktifkan', reason: '' }, 'PATCH', '', { action: 'edit', name: current.display_name, active: !current.active }, current.active ? 'Akun dinonaktifkan.' : 'Akun aktif.', current.active)}>{current.active ? 'Nonaktifkan akun' : 'Aktifkan akun'}</button>
      {#if current.id !== currentID}<button class="danger" disabled={busy} onclick={() => change({ title: 'Hapus ' + current.display_name + '?', text: 'Akun, kata sandi, dan sesinya dihapus dan tidak bisa dikembalikan. Catatan audit tetap ada.', confirm: 'Hapus akun', danger: true, reason: '', word: 'HAPUS' }, 'POST', '/actions', { action: 'delete', confirm: 'HAPUS' }, 'Akun dihapus.')}>Hapus akun</button>{/if}
    </div>
  </Modal>
{/if}
