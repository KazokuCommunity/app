<script lang="ts">
  import { onMount } from 'svelte'
  import IconButton from './IconButton.svelte'
  type Upload = {version:string; state:'uploading'|'pending'|'ready'|'failed'; detail:string; active:boolean}
  type Snapshot = {active_version:string|null; uploads:Upload[]}
  let { api, run, busy, visible }: {
    api:(path:string,method?:string,body?:object)=>Promise<any>
    run:(task:()=>Promise<void>)=>Promise<void>
    busy:boolean; visible:boolean
  } = $props()
  const endpoint = '/api/v1/staff/modpack-zips'
  const status = {uploading:'Sedang diunggah', pending:'Diproses worker', ready:'Tersedia', failed:'Gagal'}
  let snapshot = $state<Snapshot>()
  let version = $state(''), file = $state<File>()
  let fileInput:HTMLInputElement

  async function load() { snapshot = await api(endpoint) }
  function upload() {
    const selected = file
    if (!selected) return
    const next = version.trim()
    if (!confirm('Terbitkan versi ' + next + ' setelah ZIP lolos pemeriksaan?')) return
    void run(async () => {
      await api(endpoint+'?version='+encodeURIComponent(next),'POST',selected)
      version = ''
      file = undefined
      fileInput.value = ''
      await load()
    })
  }
  onMount(() => {
    void run(load)
    const timer = window.setInterval(() => {
      if (visible && !busy && snapshot?.uploads?.some(item=>item.state==='pending'||item.state==='uploading')) void run(load)
    }, 4000)
    return () => clearInterval(timer)
  })
</script>

<div class="bar page-heading"><h1>Modpack</h1><IconButton icon="refresh" label="Muat ulang" disabled={busy} onclick={() => run(load)} /></div>
<div class="grid">
  <section>
    <h2>Unggah instance</h2>
    <form onsubmit={event=>{event.preventDefault();upload()}}>
      <label>Versi<input required maxlength="29" placeholder="1.2.0" pattern="[0-9]+[.][0-9]+[.][0-9]+" bind:value={version}/></label>
      <label>File ZIP<input type="file" required accept=".zip,application/zip" bind:this={fileInput} onchange={event=>file=event.currentTarget.files?.[0]}/></label>
      <p>Letakkan <code>mods/</code> dan <code>config/</code> di akar ZIP. Maksimum 512 MiB.</p>
      {#if file && file.size>536870912}<p role="alert">ZIP melebihi 512 MiB.</p>{/if}
      <button disabled={busy || !file || !file.size || file.size>536870912}>Unggah dan terbitkan</button>
    </form>
  </section>
  <section>
    <h2>Versi aktif</h2>
    {#if snapshot}<p>{snapshot.active_version ?? 'Belum ada instance untuk diunduh.'}</p>{/if}
    {#each snapshot?.uploads ?? [] as item}
      <article><b>{item.version}</b> · {item.active ? 'Aktif' : status[item.state]}
        {#if item.detail}<p>{item.detail}</p>{/if}
      </article>
    {/each}
  </section>
</div>
