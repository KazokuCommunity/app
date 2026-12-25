<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import { staff, targets, variants, type Operations, type Tools } from './shared'
  let { tools, busy }: { tools: Tools; busy: boolean } = $props()

  type Status = { status: string; maintenance_message: string; players: { online: number; max: number } | null; discord_invite: string }
  type Link = { token_ready: boolean; connected: boolean; total: number; players: { name: string; online: boolean }[] }
  let status = $state<Status>(), packs = $state<Record<string, string>>({}), link = $state<Link>(), operations = $state<Operations>()
  const labels: Record<string, string> = { online: 'Menyala', offline: 'Mati', maintenance: 'Pemeliharaan', unknown: 'Alamat belum diisi' }
  const installers = $derived((operations?.releases ?? []).filter(item => item.kind === 'launcher' && item.stable))
  const online = $derived(link?.players.filter(player => player.online) ?? [])
  const todo = $derived(!operations || !link ? [] : [
    { done: variants.some(variant => packs[variant]), text: 'Unggah modpack', page: 'modpack' },
    { done: installers.length > 0, text: 'Terbitkan installer launcher', page: 'rilis' },
    { done: status?.status !== 'unknown', text: 'Isi alamat server Minecraft', page: 'server' },
    { done: link.token_ready, text: 'Sambungkan server Minecraft ke Panel', page: 'pemain' },
  ])
  const load = async () => {
    const [a, b, c, d] = await Promise.all([
      tools.api('/api/v1/public/servers/kazoku'), tools.api(staff + 'modpack-zips'),
      tools.api(staff + 'players'), tools.api(staff + 'operations'),
    ])
    status = a; packs = b.active; link = c; operations = d
  }
  onMount(() => { void tools.run(load) })
</script>

<header class="page"><h1>Ringkasan</h1><button class="plain" disabled={busy} onclick={() => tools.run(load)}><Icon name="refresh" />Muat ulang</button></header>
{#if status && link && operations}
  {#if todo.some(item => !item.done)}
    <section>
      <h2>Yang masih perlu disiapkan</h2>
      <ul class="todo">
        {#each todo as item (item.text)}
          <li class={item.done ? 'done' : ''}><span class="tick">{#if item.done}<Icon name="check" />{/if}</span>
            {#if item.done}{item.text}{:else}<a href={'#' + item.page}>{item.text}</a>{/if}</li>
        {/each}
      </ul>
    </section>
  {/if}
  <div class="columns">
    <section>
      <h2>Server Minecraft</h2>
      <p class="figure"><span class={['dot', status.status]}></span>{labels[status.status] ?? status.status}</p>
      {#if status.players}<p>{status.players.online} dari {status.players.max} pemain sedang bermain.</p>{/if}
      {#if status.maintenance_message}<p>{status.maintenance_message}</p>{/if}
      {#if online.length}<p class="names">{#each online as player (player.name)}<span class="tag">{player.name}</span>{/each}</p>{/if}
      <p class="muted">{link.total} pemain terdaftar. {link.connected ? 'Mod login tersambung ke Panel.' : 'Mod login belum tersambung ke Panel.'}</p>
    </section>
    <section>
      <h2>Yang diunduh pemain</h2>
      <dl>
        {#each variants as variant (variant)}<div><dt>Modpack {targets[variant]}</dt><dd>{packs[variant] ?? 'Belum ada'}</dd></div>{/each}
        {#each ['windows-x86_64', 'linux-x86_64'] as target (target)}
          <div><dt>Launcher {targets[target]}</dt><dd>{installers.find(item => item.target === target)?.version ?? 'Belum ada'}</dd></div>
        {/each}
      </dl>
    </section>
  </div>
{/if}
