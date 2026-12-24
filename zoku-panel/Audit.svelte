<script lang="ts">
  import { onMount } from 'svelte'
  import { staff, when, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()
  type Event = { id: number; actor: string; action: string; target: string; reason: string; created_at: string }
  const actions: Record<string, string> = {
    'POST /api/v1/staff/releases': 'Installer dibuat', 'POST /api/v1/staff/releases/{id}/artifacts': 'Installer diunggah',
    'POST /api/v1/staff/releases/{id}/validate': 'Installer diperiksa', 'POST /api/v1/staff/releases/{id}/withdraw': 'Installer ditarik',
    'validation.done': 'Installer lolos pemeriksaan', 'validation.failed': 'Installer gagal diperiksa',
    'pack.zip.published': 'Modpack diterbitkan', 'operations.notes': 'Catatan rilis disimpan',
    'operations.promote': 'Versi diterbitkan', 'operations.rollback': 'Kembali ke versi lama',
    'operations.maintenance': 'Pengumuman diubah', 'operations.connections': 'Sambungan diubah',
    'player.password_reset': 'Password pemain diganti', 'game.token_created': 'Token server dibuat', 'roles.changed': 'Peran diubah',
    'account.invited': 'Akun diundang', 'account.updated': 'Akun diubah', 'account.deleted': 'Akun dihapus',
    'account.sessions_revoked': 'Sesi dicabut', 'account.invite_requested': 'Undangan dikirim ulang',
    'account.reset_requested': 'Tautan kata sandi dikirim', 'account.mfa_setup_requested': 'Tautan autentikator dikirim', bootstrap: 'Admin pertama dibuat',
  }
  let events = $state<Event[]>([]), names = $state<Record<string, string>>({})
  let target = $state(''), action = $state(''), from = $state(''), until = $state('')

  async function load() {
    const query = new URLSearchParams({ target: target.trim(), action: action.trim() })
    if (from) query.set('from', new Date(from + 'T00:00').toISOString())
    if (until) query.set('until', new Date(new Date(until + 'T00:00').getTime() + 86400000).toISOString())
    const [list, accounts] = await Promise.all([tools.api(staff + 'audit?' + query), tools.api(staff + 'accounts')])
    events = list
    names = Object.fromEntries(accounts.map((row: { id: string; display_name: string }) => [row.id, row.display_name]))
  }
  onMount(() => { void tools.run(load) })
</script>

<header class="page"><h1>Catatan audit</h1></header>
<section>
  <form class="filters" onsubmit={event => { event.preventDefault(); void tools.run(load) }}>
    <label>Objek<input maxlength="80" placeholder="Nama pemain atau ID" bind:value={target}></label>
    <label>Tindakan<select bind:value={action}><option value="">Semua</option>{#each Object.entries(actions) as [value, label]}<option {value}>{label}</option>{/each}</select></label>
    <label>Dari<input type="date" bind:value={from}></label>
    <label>Sampai<input type="date" bind:value={until}></label>
    <button disabled={busy}>Tampilkan</button>
  </form>
  <div class="scroll"><table>
    <thead><tr><th>Waktu</th><th>Oleh</th><th>Tindakan</th><th>Objek</th><th>Alasan</th></tr></thead>
    <tbody>
      {#each events as event (event.id)}
        <tr><td class="nowrap">{when(event.created_at)}</td><td>{names[event.actor] ?? event.actor}</td><td>{actions[event.action] ?? event.action}</td><td class="break">{names[event.target] ?? event.target}</td><td>{event.reason || '-'}</td></tr>
      {:else}<tr><td colspan="5" class="muted">Tidak ada catatan yang cocok.</td></tr>{/each}
    </tbody>
  </table></div>
  {#if events.length === 100}<p class="muted">Menampilkan 100 catatan terbaru. Persempit dengan filter di atas.</p>{/if}
</section>
