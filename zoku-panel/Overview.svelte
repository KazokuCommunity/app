<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import { actions, ago, launcherTargets, staff, targets, variants, when, type AuditEvent, type Operations, type Tools } from './shared'
  import { t } from './i18n'
  let { tools }: { tools: Tools } = $props()

  type Status = { status: string; maintenance_message: string; players: { online: number; max: number } | null; discord_invite: string }
  type Link = { token_ready: boolean; connected: boolean; last_sync: string | null; total: number; players: { name: string; online: boolean }[] }
  let status = $state<Status>(), link = $state<Link>(), operations = $state<Operations>()
  let events = $state<AuditEvent[]>([]), names = $state<Record<string, string>>({})
  let updating = false
  const labels: Record<string, string> = { online: t('Online', 'Menyala'), offline: t('Offline', 'Mati'), maintenance: t('Maintenance', 'Pemeliharaan'), unknown: t('Not set up', 'Belum diatur') }
  const live = $derived((operations?.releases ?? []).filter(item => item.stable))
  const online = $derived(link?.players.filter(player => player.online) ?? [])
  const rows = $derived([
    ...variants.map(target => ({ target, name: 'Modpack ' + targets[target], page: 'modpack', release: live.find(item => item.kind === 'modpack' && item.target === target) })),
    ...Object.keys(launcherTargets).map(target => ({ target, name: 'Launcher ' + targets[target], page: 'rilis', release: live.find(item => item.kind === 'launcher' && item.target === target) })),
  ])
  const todo = $derived(!operations || !link ? [] : [
    { done: rows.some(row => row.page === 'modpack' && row.release), text: t('Upload a modpack', 'Unggah modpack'), page: 'modpack' },
    { done: rows.some(row => row.page === 'rilis' && row.release), text: t('Publish a launcher installer', 'Terbitkan installer launcher'), page: 'rilis' },
    { done: status?.status !== 'unknown', text: t('Enter the Minecraft server address', 'Isi alamat server Minecraft'), page: 'server' },
    { done: link.token_ready, text: t('Connect the Minecraft server to the Panel', 'Sambungkan server Minecraft ke Panel'), page: 'pemain' },
  ])
  const loadLive = async () => {
    if (updating) return
    updating = true
    try {
      const results = await Promise.allSettled([
        tools.api('/api/v1/public/servers/kazoku').then(value => status = value),
        tools.api(staff + 'players').then(value => link = value),
      ])
      const failure = results.find(result => result.status === 'rejected')
      if (failure?.status === 'rejected') throw failure.reason
    } finally { updating = false }
  }
  const load = async () => {
    const results = await Promise.allSettled([
      loadLive(),
      tools.api(staff + 'operations').then(value => operations = value),
      tools.api(staff + 'audit').then(value => events = value.slice(0, 7)),
      tools.api(staff + 'accounts').then(value => {
        names = Object.fromEntries(value.map((row: { id: string; display_name: string }) => [row.id, row.display_name]))
      }),
    ])
    const failure = results.find(result => result.status === 'rejected')
    if (failure?.status === 'rejected') throw failure.reason
  }
  onMount(() => {
    tools.refresh(load)
    const timer = setInterval(() => {
      if (!document.hidden) loadLive().catch(() => {})
    }, 30000)
    return () => clearInterval(timer)
  })
</script>

{#if status || link || operations}
  {#if todo.some(item => !item.done)}
    <section class="setup">
      <h2>{t('Finish setting up', 'Selesaikan penyiapan')}</h2>
      <ol>
        {#each todo as item (item.text)}
          <li class={{ done: item.done }}><span class="tick">{#if item.done}<Icon name="check" size={14} />{/if}</span>{#if item.done}{item.text}{:else}<a href={'#' + item.page}>{item.text}</a>{/if}</li>
        {/each}
      </ol>
    </section>
  {/if}
  <div class="board">
    {#if status}<a href="#server"><span class="dim">{t('Minecraft server', 'Server Minecraft')}</span><b><i class={['dot', status.status]}></i>{labels[status.status] ?? status.status}</b>
      <small>{status.maintenance_message || (status.players?.max ? status.players.online + t(' of ', ' dari ') + status.players.max + t(' players', ' pemain') : t('Player count not available', 'Jumlah pemain belum terbaca'))}</small></a>{/if}
    {#if link}<a href="#pemain"><span class="dim">{t('Login mod', 'Mod login')}</span><b><i class={['dot', link.connected ? 'online' : link.token_ready ? 'offline' : '']}></i>{link.connected ? t('Connected', 'Tersambung') : link.token_ready ? t('Disconnected', 'Terputus') : t('Not connected', 'Belum disambungkan')}</b>
      <small>{link.last_sync ? t('Synced ', 'Sinkron ') + ago(link.last_sync) : t('Never synced', 'Belum pernah sinkron')}</small></a>
    <a href="#pemain"><span class="dim">{t('Registered players', 'Pemain terdaftar')}</span><b>{link.total}</b><small>{online.length ? online.length + t(' playing now', ' sedang bermain') : t('Nobody is playing', 'Tidak ada yang bermain')}</small></a>{/if}
  </div>
  <div class="split">
    {#if operations}<section class="flush">
      <header><h2>{t('What players download', 'Yang diunduh pemain')}</h2></header>
      <table>
        <thead><tr><th>{t('Package', 'Paket')}</th><th>{t('Version', 'Versi')}</th><th>{t('Published', 'Terbit')}</th><th><span class="sr-only">{t('Action', 'Tindakan')}</span></th></tr></thead>
        <tbody>
          {#each rows as row (row.target)}
            <tr><th scope="row">{row.name}{#if row.release?.summary}<small>{row.release.summary}</small>{/if}</th>
              <td>{#if row.release}<span class="version">{row.release.version}</span>{:else}<span class="muted">{t('None yet', 'Belum ada')}</span>{/if}</td>
              <td class="muted">{row.release ? when(row.release.last_published) : ''}</td>
              <td class="act"><a href={'#' + row.page}>{row.release ? t('Update', 'Perbarui') : t('Publish', 'Terbitkan')}</a></td></tr>
          {/each}
        </tbody>
      </table>
    </section>{/if}
    <div>
      {#if online.length}
        <section><h2>{t('Playing now', 'Sedang bermain')}</h2><p class="names">{#each online as player (player.name)}<span class="tag ready">{player.name}</span>{/each}</p></section>
      {/if}
      <section>
        <header><h2>{t('Recent activity', 'Aktivitas terakhir')}</h2><a href="#audit">{t('View all', 'Lihat semua')}</a></header>
        <ul class="feed">
          {#each events as event (event.id)}
            <li><b>{actions[event.action] ?? event.action}</b><small>{names[event.actor] ?? (event.actor === 'worker' ? t('Automatic checker', 'Pemeriksa otomatis') : event.actor)}, {ago(event.created_at)}</small></li>
          {:else}<li class="muted">{t('No activity yet.', 'Belum ada aktivitas.')}</li>{/each}
        </ul>
      </section>
    </div>
  </div>
{/if}
