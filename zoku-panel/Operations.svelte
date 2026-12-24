<script lang="ts">
  import {onMount} from 'svelte'
  import IconButton from './IconButton.svelte'
  type Release = {id:string;version:string;target:string;kind:string;stable:boolean;last_published:string|null;state:string;summary?:string;body?:string}
  type Snapshot = {
    revision:number; maintenance:string; gameAddress:string; discordInvite:string
    releases:Release[] | null
    jobs:{id:string;release_id:string;state:string}[] | null
  }
  let {api,run,busy}:{
    busy:boolean
    api:(path:string,method?:string,body?:object,rev?:number)=>Promise<any>
    run:(task:()=>Promise<void>)=>Promise<void>
  }=$props()
  const path='/api/v1/staff/operations'
  let snapshot=$state<Snapshot>()
  let selected=$state<Release>()
  let summary=$state(''), body=$state(''), reason=$state(''), evidence=$state('')
  let maintenance=$state(''), address=$state(''), discord=$state(''), result=$state('')
  async function load(){
    const next:Snapshot=await api(path)
    snapshot=next
    maintenance=next.maintenance
    address=next.gameAddress
    discord=next.discordInvite
    selected=undefined
    evidence=reason=''
  }
  function save(action:string,fields:Record<string,string>={}){
    if (!snapshot || !reason.trim()) return
    const revision=snapshot.revision
    result=''
    run(async()=>{
      await api(path,'POST',{action,reason,...fields},revision)
      result='Perubahan tersimpan.'
      await load()
    })
  }
  onMount(()=>{void run(load)})
</script>

<div class="bar page-heading"><h1>Operasi</h1><IconButton icon="refresh" label="Muat ulang" disabled={busy} onclick={()=>run(load)} /></div>
{#if result}<p class="panel-feedback" role="status">{result}</p>{/if}
{#if snapshot}
  <section>
    <label>Alasan perubahan untuk audit<input maxlength="240" bind:value={reason} placeholder="Isi sebelum menyimpan perubahan"></label>
  </section>
  <div class="grid">
    {#if snapshot.releases}
      <section>
        <h2>Rilis</h2>
        {#each snapshot.releases as r}
          <button class="row" disabled={busy} aria-pressed={selected?.id===r.id} onclick={()=>{selected=r; summary=r.summary??'';body=r.body??'';evidence=''}}>
            {r.kind} {r.version} · {r.target}<span>{r.stable?'Stabil':r.state}</span>
          </button>
        {:else}<p>Belum ada kandidat rilis.</p>{/each}
        <h3>Validasi terakhir</h3>
        {#each snapshot.jobs??[] as job}
          <article>{job.state} · <small>{job.release_id}</small></article>
        {:else}<p>Belum ada pekerjaan.</p>{/each}
      </section>
      <section>
        {#if selected}
          <h2>{selected.kind} {selected.version}</h2>
          <label>Ringkasan<input bind:value={summary} maxlength="160"></label>
          <label>Catatan rilis<textarea rows="5" maxlength="3000" bind:value={body}></textarea></label>
          <button disabled={busy||!reason.trim()||!summary.trim()||!body.trim()||selected.state==='withdrawn'} onclick={()=>save('notes',{id:selected?.id??"",summary,body})}>Simpan catatan</button>
          {#if !selected.stable && selected.state==='ready'}
            {#if selected.kind==='modpack'}
              <p>Pastikan dunia dan versi server cocok. Perubahan kanal hanya mengalihkan unduhan klien.</p>
              <label>Referensi cadangan dunia yang sudah diperiksa<input bind:value={evidence}></label>
            {/if}
            <fieldset disabled={busy||!selected.summary||!reason.trim()||(selected.kind==='modpack'&&!evidence.trim())}>
              {#if !selected.last_published}
              <button onclick={()=>save('promote',{id:selected?.id??"",evidence})}>Terbitkan</button>
              {:else}
              <button class="plain" onclick={()=>save('rollback',{id:selected?.id??"",evidence})}>Kembalikan ke versi ini</button>
              {/if}
            </fieldset>
          {/if}
        {:else}<p>Pilih rilis untuk mengatur kanal dan catatan.</p>{/if}
      </section>
    {/if}
    <section>
      <h2>Server Kazoku</h2>
      <label>Pengumuman pemeliharaan<input maxlength="240" placeholder="Kosongkan untuk mengakhiri" bind:value={maintenance}></label>
      <fieldset disabled={busy||!reason.trim()}>
        <button onclick={()=>save('maintenance',{body:maintenance})}>Simpan pengumuman</button>
      </fieldset>
      <h3>Sambungan launcher</h3>
      <label>Alamat server Minecraft<input maxlength="253" placeholder="mc.example.net:25565" bind:value={address}></label>
      <label>Link undangan Discord<input maxlength="200" inputmode="url" placeholder="https://discord.gg/kode" bind:value={discord}></label>
      <p><small>Dipakai untuk status, jumlah pemain, dan tombol Discord di launcher. Kolom kosong memakai nilai dari api.env.</small></p>
      <fieldset disabled={busy||!reason.trim()}>
        <button onclick={()=>save('connections',{address,discord})}>Simpan sambungan</button>
      </fieldset>
    </section>
  </div>
{/if}
<style>
.grid{margin-top:1rem;grid-template-columns:repeat(auto-fit,minmax(min(100%,390px),1fr))}
fieldset{border:0;padding:0;margin:1rem 0}
textarea{padding:10px;border-radius:6px;border:1px solid #bdb1a3;font:inherit;width:100%}
</style>
