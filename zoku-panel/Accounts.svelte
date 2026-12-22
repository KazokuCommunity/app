<script lang="ts">
  import { onMount } from 'svelte'
  import IconButton from './IconButton.svelte'

  type Account = {
    id: string; username: string | null; display_name: string; email: string | null
    active: boolean; email_verified: boolean; invite_pending: boolean; mfa_enrolled: boolean
    revision: number; roles: string[]; web_sessions: number; native_sessions: number
    support_active: boolean; support_until: string | null
  }
  type AuditEvent = { id: number; action: string; reason: string; created_at: string; actor: string }
  const paths = { accounts: '/api/v1/staff/accounts', operations: '/api/v1/staff/operations' }
  let { api, run, busy, emailEnabled, currentID }: {
    api: (path: string, method?: string, body?: object, rev?: number) => Promise<any>
    run: (task: () => Promise<void>) => Promise<void>
    busy: boolean; emailEnabled: boolean; currentID: string
  } = $props()

  let accounts = $state<Account[]>([]), events = $state<AuditEvent[]>([])
  let selected = $state<Account>()
  const account = $derived(selected)
  let query = $state(''), message = $state(''), reason = $state(''), adding = $state(false)
  let display = $state(''), active = $state(true), assigned = $state<'admin' | 'user'>('user')
  let username = $state(''), email = $state(''), inviteName = $state(''), inviteReason = $state('')
  let plan = $state('monthly')

  function date(value: string) { return new Date(value).toLocaleString('id-ID') }

  async function select(row?: Account) {
    selected = undefined
    adding = false
    events = []
    reason = ''
    if (!row) return
    const item: Account = await api(paths.accounts + '/' + row.id)
    selected = item
    display = item.display_name
    active = item.active
    assigned = item.roles.includes('admin') ? 'admin' : 'user'
    events = await api('/api/v1/staff/audit?target=' + item.id) ?? []
  }

  async function load(id?: string) {
    accounts = await api(paths.accounts + '?q=' + encodeURIComponent(query.trim())) ?? []
    await select(accounts.find(row => row.id === id) ?? accounts[0])
  }

  function invite() {
    void run(async () => {
      message = ''
      const result = await api(paths.accounts, 'POST', { action: 'invite', username, email, name: inviteName, reason: inviteReason })
      username = email = inviteName = inviteReason = query = ''
      message = result.mail_queued === false
        ? 'Akun dibuat. Pengiriman sedang sibuk. Pilih Kirim ulang undangan.'
        : 'Akun dibuat dan undangan dijadwalkan untuk dikirim.'
      await load(result.id)
    })
  }

  function update(method: string, suffix: string, body: object, feedback: string, endsOwnSession = false) {
    if (!selected || !reason.trim()) return
    const {id, revision} = selected
    void run(async () => {
      message = ''
      const result = await api(paths.accounts + '/' + id + suffix, method, { ...body, reason }, revision)
      if (endsOwnSession && id === currentID) {
        location.assign('/auth/login')
        return
      }
      message = result.mail_queued === false ? 'Pengiriman sedang sibuk. Coba kirim ulang.' : feedback
      await load(id)
    })
  }

  function updateSupport(action: 'grant' | 'revoke') {
    if (!selected || !reason.trim()) return
    const id = selected.id
    if (action === 'revoke' && !confirm('Cabut seluruh hak Support aktif untuk akun ini?')) return
    void run(async () => {
      message = ''
      const snapshot = await api(paths.operations)
      await api(paths.operations, 'POST', {action, id, plan, reason}, snapshot.revision)
      message = action === 'grant' ? 'Support disimpan.' : 'Support dicabut.'
      await load(id)
    })
  }

  onMount(() => { void run(load) })
</script>

<div class="bar">
  <h1>ZokuAccount</h1>
  {#if emailEnabled}<IconButton icon="invite" label="Undang akun" primary disabled={busy} onclick={() => { adding = true; message = '' }} />{/if}
</div>
{#if !emailEnabled}<p>Undangan dan pemulihan lewat email tersedia setelah SMTP aktif.</p>{/if}
<p role="status">{message}</p>
<div class="grid">
  <section aria-label="Daftar akun">
    <form class="bar" onsubmit={event => { event.preventDefault(); message = ''; void run(load) }}>
      <input aria-label="Cari akun" placeholder="Nama, username, email, atau ID" maxlength="254" bind:value={query}>
      <IconButton icon="search" label="Cari" type="submit" disabled={busy} />
    </form>
    <div class="bar"><small>{accounts.length} hasil · Maks. 100</small><IconButton icon="refresh" label="Muat ulang" disabled={busy} onclick={() => run(() => load(selected?.id))} /></div>
    {#each accounts as row (row.id)}
      <button class="row" disabled={busy} aria-pressed={!adding && selected?.id === row.id} onclick={() => run(() => select(row))}>
        <span class="account-name">{row.display_name}{#if row.username}<small>{row.username}</small>{/if}</span>
        <span class={row.active ? 'active' : 'suspended'}>{!row.active ? 'Nonaktif' : row.invite_pending ? 'Diundang' : 'Aktif'}</span>
      </button>
    {:else}
      {#if !busy}<p>Tidak ada akun yang cocok.</p>{/if}
    {/each}
  </section>
  <section aria-label="Detail akun">
    {#if adding}
      <h2>Undang akun</h2>
      <form onsubmit={event => { event.preventDefault(); invite() }}>
        <label>Nama pengguna<input bind:value={username} required minlength="3" maxlength="32"></label>
        <label>Nama tampilan (opsional)<input bind:value={inviteName} maxlength="80"></label>
        <label>Email<input type="email" bind:value={email} maxlength="254" required></label>
        <label>Alasan untuk audit<input bind:value={inviteReason} maxlength="240" required></label>
        <button disabled={busy || !inviteReason.trim()}>Buat akun dan kirim undangan</button>
        <IconButton icon="close" label="Batal" disabled={busy} onclick={() => adding = false} />
      </form>
    {:else if account}
      <small>Revisi {account.revision}</small>
      <h2>{account.display_name}</h2>
      <dl>
        <dt>ID akun</dt><dd>{account.id}</dd>
        <dt>Email</dt><dd>{account.email ?? 'Belum ditambahkan'}{#if account.email}<small> · {account.email_verified ? 'Terverifikasi' : 'Belum terverifikasi'}</small>{/if}</dd>
        <dt>Autentikator</dt><dd>{account.mfa_enrolled ? 'Terpasang' : 'Belum dipasang'}</dd>
        <dt>Sesi aktif</dt><dd>{account.web_sessions} browser · {account.native_sessions} aplikasi</dd>
      </dl>
      <label>Alasan perubahan untuk audit<input bind:value={reason} maxlength="240" required></label>
      <form class="block" onsubmit={event => {
        event.preventDefault()
        if ((!active && account.active) && !confirm('Nonaktifkan akun dan cabut seluruh sesinya?')) return
        update('PATCH', '', { action: 'edit', name: display, active }, 'Profil akun disimpan.', !active)
      }}>
        <h3>Profil dan akses</h3>
        <label>Nama tampilan<input bind:value={display} maxlength="80" required></label>
        <label class="check"><input type="checkbox" bind:checked={active}> Akun aktif</label>
        <button disabled={busy || !reason.trim() || !display.trim() || (active === account.active && display === account.display_name)}>Simpan profil</button>
      </form>
      <div class="block">
        <h3>Peran akun</h3>
        <label>Akses
          <select bind:value={assigned}>
            <option value="user">User</option>
            <option value="admin">Admin</option>
          </select>
        </label>
        <button disabled={busy || !reason.trim() || !account.active || (assigned === 'admin') === account.roles.includes('admin')} onclick={() => update('PUT', '/roles', {roles: assigned === 'admin' ? ['admin'] : []}, 'Peran diperbarui.', true)}>Simpan peran</button>
      </div>
      <div class="block">
        <h3>Support</h3>
        <p>{account.support_active ? account.support_until ? 'Aktif hingga ' + date(account.support_until) : 'Aktif seumur hidup' : 'Tidak aktif'}</p>
        <label>Durasi<select bind:value={plan}><option value="monthly">Satu bulan</option><option value="lifetime">Seumur hidup</option></select></label>
        <div class="actions">
          <button disabled={busy || !reason.trim() || !account.active} onclick={() => updateSupport('grant')}>Aktifkan / perpanjang</button>
          <button class="plain" disabled={busy || !reason.trim() || !account.support_active} onclick={() => updateSupport('revoke')}>Cabut Support</button>
        </div>
      </div>
      <div class="block">
        <h3>Pemulihan dan sesi</h3>
        <div class="actions">
          <button class="plain" disabled={busy || !reason.trim()} onclick={() => {
            if (confirm('Cabut seluruh sesi akun ini?')) update('POST','/actions',{action:'revoke-sessions'},'Seluruh sesi dicabut.',true)
          }}>Cabut semua sesi</button>
          {#if emailEnabled && account.active && account.invite_pending}
            <button class="plain" disabled={busy || !reason.trim()} onclick={() => update('POST','/actions',{action:'send-invite'},'Undangan dijadwalkan untuk dikirim.')}>Kirim ulang undangan</button>
          {/if}
          {#if emailEnabled && account.active && account.email_verified}
            <button class="plain" disabled={busy || !reason.trim()} onclick={() => update('POST','/actions',{action:'send-reset'},'Tautan reset dijadwalkan untuk dikirim.')}>Kirim tautan reset</button>
            {#if account.roles.includes('admin') && !account.mfa_enrolled}
              <button class="plain" disabled={busy || !reason.trim()} onclick={() => update('POST','/actions',{action:'setup-mfa'},'Tautan pemasangan MFA dijadwalkan untuk dikirim.')}>Kirim tautan pemasangan MFA</button>
            {/if}
          {/if}
        </div>
      </div>
      <div class="block">
        <h3>Riwayat audit</h3>
        {#each events as event (event.id)}
          <article><small>{date(event.created_at)} · {event.action}</small>{#if event.reason}<p>{event.reason}</p>{/if}<small>Oleh {event.actor}</small></article>
        {:else}<p>Belum ada perubahan tercatat.</p>{/each}
      </div>
    {:else}
      <h2>Detail akun</h2>
      <p>Pilih akun untuk melihat detail dan riwayat perubahan.</p>
    {/if}
  </section>
</div>

<style>
  .account-name {color:inherit;font-size:inherit;overflow-wrap:anywhere}
  .account-name small {display:block}
  .block {border-top:1px solid #ded5c4;margin-top:18px;padding-top:12px}
  .block h3 {margin:.4rem 0 .75rem}
  .actions {display:flex;flex-wrap:wrap;gap:8px 14px}
  .check {display:flex;align-items:center;gap:.5rem;margin-bottom:10px}
  .check input {width:20px;min-height:20px;padding:0}
  select {font:inherit;padding:10px;border:1px solid #bdb1a3;border-radius:6px;background:white}
</style>
