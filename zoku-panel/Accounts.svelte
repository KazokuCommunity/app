<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import Field from './ui/Field.svelte'
  import Modal from './ui/Modal.svelte'
  import Search from './ui/Search.svelte'
  import Switch from './ui/Switch.svelte'
  import { staff, type Tools } from './shared'
  import { t } from './i18n'
  let { tools, busy, emailEnabled, currentID }: { tools: Tools; busy: boolean; emailEnabled: boolean; currentID: string } = $props()

  type Account = {
    id: string; username: string | null; display_name: string; email: string | null; active: boolean; email_verified: boolean
    invite_pending: boolean; mfa_enrolled: boolean; revision: number; roles: string[]; web_sessions: number; native_sessions: number
  }
  const path = staff + 'accounts'
  const admin = (row: Account) => row.roles.includes('admin')
  const standing = (row: Account) => !row.active ? 'failed' : row.invite_pending ? '' : 'ready'
  let accounts = $state<Account[]>([]), query = $state(''), onlyAdmins = $state(false)
  let selected = $state<Account>(), name = $state(''), inviting = $state(false)
  let username = $state(''), email = $state(''), inviteName = $state('')
  const current = $derived(selected)
  const usernameProblem = (value: string) => /^[a-z0-9][a-z0-9_.-]{2,31}$/i.test(value.trim()) ? '' : t('3 to 32 characters: letters, numbers, dots, hyphens, or underscores.', '3 sampai 32 karakter: huruf, angka, titik, strip, atau garis bawah.')
  const emailProblem = (value: string) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value.trim()) ? '' : t('Check the email address.', 'Periksa alamat emailnya.')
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
      tools.notify(result?.mail_queued === false ? t('The email queue is full. Try sending it again.', 'Pengiriman email sedang penuh. Coba kirim lagi.') : done)
    })
  }
  function invite() {
    void tools.run(async () => {
      const result = await tools.api(path, 'POST', { action: 'invite', username, email, name: inviteName, reason: t('Inviting an admin', 'Mengundang admin') })
      username = email = inviteName = query = ''
      inviting = false
      await load(result.id)
      tools.notify(result.mail_queued === false ? t("The account was created, but the email wasn't sent. Choose Resend invitation.", 'Akun dibuat, tetapi email belum terkirim. Pilih Kirim ulang undangan.') : t("Invitation sent. Once it's accepted, give the Admin role here.", 'Undangan dikirim. Setelah diterima, beri peran Admin di sini.'))
    })
  }
  onMount(() => tools.refresh(load))
</script>

<section class="flush">
  <header><div><h2>{t('Staff', 'Pengelola')}</h2><p class="muted">{t('ZokuAccount is only for staff. Manage players on the', 'ZokuAccount hanya untuk pengelola. Pemain diatur di halaman')} <a href="#pemain">{t('Players', 'Pemain')}</a>{t(' page.', '.')}</p></div>
    {#if emailEnabled}<button class="primary" disabled={busy} onclick={() => inviting = true}><Icon name="plus" size={16} />{t('Invite someone', 'Undang orang')}</button>{/if}</header>
  <div class="toolbar"><Search label={t('Search name, email, or ID', 'Cari nama, email, atau ID')} bind:value={query} {busy} search={() => tools.run(load)} /><Switch label={t('Admins only', 'Hanya admin')} bind:checked={onlyAdmins} /></div>
  <div class="scroll"><table>
    <thead><tr><th>{t('Account', 'Akun')}</th><th>Email</th><th>{t('Role', 'Peran')}</th><th>Status</th><th class="num">{t('Sessions', 'Sesi')}</th><th><span class="sr-only">{t('Action', 'Tindakan')}</span></th></tr></thead>
    <tbody>
      {#each visible as row (row.id)}
        <tr class={{ selected: selected?.id === row.id }}>
          <th scope="row">{row.display_name}<small>{row.username ?? ''}</small></th>
          <td class="break">{row.email ?? ''}{#if row.email && !row.email_verified}<small>{t('Not verified', 'Belum diverifikasi')}</small>{/if}</td>
          <td><span class={['tag', admin(row) && 'pending']}>{admin(row) ? 'Admin' : t('No role', 'Tanpa peran')}</span></td>
          <td><span class={['tag', standing(row)]}>{!row.active ? t('Inactive', 'Nonaktif') : row.invite_pending ? t('Invited', 'Diundang') : t('Active', 'Aktif')}</span></td>
          <td class="num">{row.web_sessions + row.native_sessions}</td>
          <td class="act"><button disabled={busy} onclick={() => choose(row)}>{t('Manage', 'Atur')}</button></td>
        </tr>
      {:else}<tr><td colspan="6" class="muted">{t('No matching accounts.', 'Tidak ada akun yang cocok.')}</td></tr>{/each}
    </tbody>
  </table></div>
</section>
{#if inviting}
  <Modal title={t('Invite staff', 'Undang pengelola')} close={() => inviting = false}>
    <form novalidate onsubmit={event => { event.preventDefault(); if (!usernameProblem(username) && !emailProblem(email)) invite() }}>
      <Field label={t('Username', 'Nama pengguna')} bind:value={username} max={32} autofocus check={usernameProblem} />
      <Field label="Email" bind:value={email} max={254} mode="email" check={emailProblem} hint={t('The invitation goes to this address.', 'Undangan dikirim ke alamat ini.')} />
      <Field label={t('Display name (optional)', 'Nama tampilan, boleh kosong')} bind:value={inviteName} max={80} />
      <div class="actions end"><button type="button" onclick={() => inviting = false}>{t('Cancel', 'Batal')}</button><button class="primary" disabled={busy || !!usernameProblem(username) || !!emailProblem(email)}>{t('Send invitation', 'Kirim undangan')}</button></div>
    </form>
  </Modal>
{/if}
{#if current}
  <Modal title={current.display_name} close={() => choose()}>
    <dl>
      <div><dt>{t('Account ID', 'ID akun')}</dt><dd class="break">{current.id}</dd></div>
      <div><dt>{t('Authenticator', 'Autentikator')}</dt><dd>{current.mfa_enrolled ? t('Set up', 'Terpasang') : t('Not set up', 'Belum dipasang')}</dd></div>
      <div><dt>{t('Active sessions', 'Sesi aktif')}</dt><dd>{current.web_sessions} browser, {current.native_sessions} {t('apps', 'aplikasi')}</dd></div>
    </dl>
    <form class="inline" novalidate onsubmit={event => { event.preventDefault(); void change({ title: t('Change the display name?', 'Ganti nama tampilan?'), confirm: t('Save name', 'Simpan nama'), reason: t('Updating the name', 'Memperbarui nama') }, 'PATCH', '', { action: 'edit', name, active: current.active }, t('Name saved.', 'Nama disimpan.')) }}>
      <Field label={t('Display name', 'Nama tampilan')} bind:value={name} max={80} /><button disabled={busy || !name.trim() || name === current.display_name}>{t('Save name', 'Simpan nama')}</button>
    </form>
    <div class="actions stack">
      {#if admin(current)}
        <button disabled={busy} onclick={() => change({ title: t('Remove the Admin role?', 'Cabut peran Admin?'), text: current.display_name + t(" won't be able to open the Panel.", ' tidak bisa membuka Panel lagi.'), confirm: t('Remove role', 'Cabut peran'), danger: true, reason: '' }, 'PUT', '/roles', { roles: [] }, t('Role removed.', 'Peran dicabut.'), true)}>{t('Remove Admin role', 'Cabut peran Admin')}</button>
      {:else}
        <button class="primary" disabled={busy || !current.active} onclick={() => change({ title: t('Make ', 'Jadikan ') + current.display_name + t(' an Admin?', ' Admin?'), text: t('Admins can change everything in this Panel.', 'Admin bisa mengubah semua hal di Panel ini.'), confirm: t('Make Admin', 'Jadikan Admin'), reason: '' }, 'PUT', '/roles', { roles: ['admin'] }, t('Admin role given. Send an authenticator link so this account can sign in to the Panel.', 'Peran Admin diberikan. Kirim tautan autentikator agar akun ini bisa masuk Panel.'))}>{t('Make Admin', 'Jadikan Admin')}</button>
      {/if}
      {#if emailEnabled && current.active && current.invite_pending}<button disabled={busy} onclick={() => change({ title: t('Resend the invitation?', 'Kirim ulang undangan?'), confirm: t('Send', 'Kirim'), reason: t('Invitation not accepted yet', 'Undangan belum diterima') }, 'POST', '/actions', { action: 'send-invite' }, t('Invitation sent.', 'Undangan dikirim.'))}>{t('Resend invitation', 'Kirim ulang undangan')}</button>{/if}
      {#if emailEnabled && current.active && current.email_verified}
        {#if admin(current) && !current.mfa_enrolled}<button disabled={busy} onclick={() => change({ title: t('Send an authenticator link?', 'Kirim tautan autentikator?'), confirm: t('Send', 'Kirim'), reason: t('Setting up the authenticator', 'Memasang autentikator') }, 'POST', '/actions', { action: 'setup-mfa' }, t('Authenticator link sent.', 'Tautan autentikator dikirim.'))}>{t('Send authenticator link', 'Kirim tautan autentikator')}</button>{/if}
        <button disabled={busy} onclick={() => change({ title: t('Send a password reset link?', 'Kirim tautan ganti kata sandi?'), confirm: t('Send', 'Kirim'), reason: t('Forgot password', 'Lupa kata sandi') }, 'POST', '/actions', { action: 'send-reset' }, t('Link sent.', 'Tautan dikirim.'))}>{t('Send password reset link', 'Kirim tautan ganti kata sandi')}</button>
      {/if}
      <button disabled={busy} onclick={() => change({ title: t('Sign out of all devices?', 'Keluarkan dari semua perangkat?'), confirm: t('Sign out', 'Keluarkan'), reason: t('Ending sessions', 'Mencabut sesi') }, 'POST', '/actions', { action: 'revoke-sessions' }, t('All sessions ended.', 'Semua sesi dicabut.'), true)}>{t('Sign out of all devices', 'Keluarkan dari semua perangkat')}</button>
      <button disabled={busy} onclick={() => change(current.active ? { title: t('Deactivate this account?', 'Nonaktifkan akun?'), text: t('All its sessions end. You can activate the account again.', 'Semua sesinya dicabut. Akun bisa diaktifkan lagi.'), confirm: t('Deactivate', 'Nonaktifkan'), danger: true, reason: '' } : { title: t('Activate this account again?', 'Aktifkan akun lagi?'), confirm: t('Activate', 'Aktifkan'), reason: '' }, 'PATCH', '', { action: 'edit', name: current.display_name, active: !current.active }, current.active ? t('Account deactivated.', 'Akun dinonaktifkan.') : t('Account active.', 'Akun aktif.'), current.active)}>{current.active ? t('Deactivate account', 'Nonaktifkan akun') : t('Activate account', 'Aktifkan akun')}</button>
      {#if current.id !== currentID}<button class="danger" disabled={busy} onclick={() => change({ title: t('Delete ', 'Hapus ') + current.display_name + '?', text: t("The account, its password, and its sessions are deleted and can't be restored. The audit log stays.", 'Akun, kata sandi, dan sesinya dihapus dan tidak bisa dikembalikan. Catatan audit tetap ada.'), confirm: t('Delete account', 'Hapus akun'), danger: true, reason: '', word: t('DELETE', 'HAPUS') }, 'POST', '/actions', { action: 'delete', confirm: 'HAPUS' }, t('Account deleted.', 'Akun dihapus.'))}>{t('Delete account', 'Hapus akun')}</button>{/if}
    </div>
  </Modal>
{/if}
