<script lang="ts">
  import { onMount } from 'svelte'
  import DateField from './ui/DateField.svelte'
  import Field from './ui/Field.svelte'
  import Select from './ui/Select.svelte'
  import { actions, staff, when, type AuditEvent, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()
  const choices = [{ value: '', label: 'Semua tindakan' }, ...Object.entries(actions).map(([value, label]) => ({ value, label })).sort((a, b) => a.label.localeCompare(b.label))]
  let events = $state<AuditEvent[]>(), names = $state<Record<string, string>>({})
  let target = $state(''), action = $state(''), from = $state(''), until = $state('')
  const filtered = $derived(!!(target.trim() || action || from || until))

  async function load() {
    const query = new URLSearchParams({ target: target.trim(), action })
    if (from) query.set('from', new Date(from + 'T00:00').toISOString())
    if (until) query.set('until', new Date(new Date(until + 'T00:00').getTime() + 86400000).toISOString())
    const [list, accounts] = await Promise.all([tools.api(staff + 'audit?' + query), tools.api(staff + 'accounts')])
    events = list
    names = Object.fromEntries(accounts.map((row: { id: string; display_name: string }) => [row.id, row.display_name]))
  }
  function clear() { target = action = from = until = ''; void tools.run(load) }
  onMount(() => tools.refresh(load))
</script>

<section class="flush">
  <form class="filters" novalidate onsubmit={event => { event.preventDefault(); void tools.run(load) }}>
    <Field label="Objek" bind:value={target} max={80} placeholder="Nama pemain atau ID" />
    <Select label="Tindakan" bind:value={action} options={choices} />
    <DateField label="Dari" bind:value={from} />
    <DateField label="Sampai" bind:value={until} />
    <div class="actions"><button class="primary" disabled={busy}>Tampilkan</button>{#if filtered}<button type="button" disabled={busy} onclick={clear}>Bersihkan</button>{/if}</div>
  </form>
  {#if events}
    <div class="scroll"><table>
      <thead><tr><th>Waktu</th><th>Tindakan</th><th>Objek</th><th>Oleh</th><th>Alasan</th></tr></thead>
      <tbody>
        {#each events as event (event.id)}
          <tr><td class="nowrap muted">{when(event.created_at)}</td><th scope="row">{actions[event.action] ?? event.action}</th><td class="break">{names[event.target] ?? event.target}</td><td>{names[event.actor] ?? event.actor}</td><td class="muted">{event.reason || ''}</td></tr>
        {:else}<tr><td colspan="5" class="muted">Tidak ada catatan yang cocok.</td></tr>{/each}
      </tbody>
    </table></div>
    {#if events.length === 100}<p class="muted foot">Menampilkan 100 catatan terbaru. Persempit dengan filter di atas.</p>{/if}
  {/if}
</section>
