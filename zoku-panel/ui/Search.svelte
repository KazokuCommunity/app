<script lang="ts">
  import Icon from '../Icon.svelte'
  import { t } from '../i18n'
  let { label, value = $bindable(''), busy = false, search }: { label: string; value?: string; busy?: boolean; search: () => void } = $props()
</script>
<form class="search" role="search" onsubmit={event => { event.preventDefault(); search() }}>
  <Icon name="search" size={16} />
  <input class="control" type="text" aria-label={label} placeholder={label} maxlength="254" autocomplete="off" bind:value onkeydown={event => { if (event.key === 'Escape' && value) { value = ''; search() } }}>
  {#if value}<button type="button" class="icon" aria-label={t('Clear search', 'Hapus pencarian')} onclick={() => { value = ''; search() }}><Icon name="close" size={15} /></button>{/if}
  <button disabled={busy}>{t('Search', 'Cari')}</button>
</form>
