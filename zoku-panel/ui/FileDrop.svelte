<script lang="ts">
  import Icon from '../Icon.svelte'
  import { megabytes } from '../shared'
  let { label, file = $bindable(), accept, limit, hint, percent = null }: { label: string; file?: File; accept: string; limit: number; hint: string; percent?: number | null } = $props()
  const id = $props.id()
  let input: HTMLInputElement
  let over = $state(false), problem = $state('')

  function take(next?: File | null) {
    if (!next) return
    const right = accept.split(',').some(end => next.name.toLowerCase().endsWith(end))
    problem = !right ? 'Berkas ini bukan ' + accept.split(',').join(' atau ') + '.' : !next.size ? 'Berkas ini kosong.'
      : next.size > limit ? 'Berkas ini ' + megabytes(next.size) + ', lebih besar dari batas ' + megabytes(limit) + '.' : ''
    file = problem ? undefined : next
  }
  function drop(event: DragEvent) { event.preventDefault(); over = false; take(event.dataTransfer?.files[0]) }
</script>

<div class="field">
  <span class="label" id={id}>{label}</span>
  <input type="file" hidden {accept} bind:this={input} onchange={() => { take(input.files?.[0]); input.value = '' }}>
  {#if file}
    <div class="file">
      <Icon name="file" />
      <span class="grow"><b class="break">{file.name}</b><small>{percent === null ? megabytes(file.size) : percent < 100 ? 'Mengunggah ' + percent + '%' : 'Menyimpan di server…'}</small></span>
      {#if percent === null}<button type="button" class="icon" aria-label="Ganti berkas" data-tip="Ganti berkas" onclick={() => input.click()}><Icon name="refresh" /></button>
        <button type="button" class="icon" aria-label="Lepas berkas" data-tip="Lepas" onclick={() => file = undefined}><Icon name="close" /></button>{/if}
      {#if percent !== null}<span class="meter" role="progressbar" aria-valuenow={percent} aria-valuemin="0" aria-valuemax="100" aria-label="Kemajuan unggahan"><i style:width={percent + '%'}></i></span>{/if}
    </div>
  {:else}
    <button type="button" class={['drop', over && 'over']} aria-labelledby={id + ' ' + id + '-text'} onclick={() => input.click()}
      ondragover={event => { event.preventDefault(); over = true }} ondragleave={() => over = false} ondrop={drop}>
      <Icon name="upload" size={22} /><span id={id + '-text'}><b>Pilih berkas</b> atau seret ke sini</span><small>{hint}</small>
    </button>
  {/if}
  {#if problem}<p class="hint problem" role="alert">{problem}</p>{/if}
</div>
