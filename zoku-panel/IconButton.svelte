<script lang="ts">
  type Icon = 'search' | 'refresh' | 'logout' | 'plus' | 'invite' | 'close'

  let { icon, label, type = 'button', disabled = false, primary = false, onclick }: {
    icon: Icon
    label: string
    type?: 'button' | 'submit'
    disabled?: boolean
    primary?: boolean
    onclick?: (event: MouseEvent) => void
  } = $props()
</script>

<button
  class={['icon-button', !primary && 'plain']}
  {type}
  {disabled}
  {onclick}
  aria-label={label}
  title={label}
>
  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
    {#if icon === 'search'}
      <circle cx="10.5" cy="10.5" r="5.5" />
      <path d="m15 15 4.5 4.5" />
    {:else if icon === 'refresh'}
      <path d="M20 7v5h-5M4 17v-5h5" />
      <path d="M6 8a7 7 0 0 1 11.6-2L20 9M4 15l2.4 3A7 7 0 0 0 18 16" />
    {:else if icon === 'logout'}
      <path d="M10 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h4m4-4 4-4-4-4m-5 4h9" />
    {:else if icon === 'plus'}
      <path d="M12 5v14M5 12h14" />
    {:else if icon === 'invite'}
      <circle cx="9" cy="8" r="3" />
      <path d="M3 20v-2a4 4 0 0 1 4-4h4a4 4 0 0 1 4 4v2m4-13v6m-3-3h6" />
    {:else}
      <path d="m6 6 12 12M18 6 6 18" />
    {/if}
  </svg>
</button>

<style>
  .icon-button {
    display: inline-grid;
    place-items: center;
    flex: 0 0 auto;
    inline-size: 44px;
    min-block-size: 44px;
    padding: 0;
    vertical-align: middle;
  }

  .icon-button.plain {
    border-color: #ded5c4;
    background: #fffdf8;
  }

  .icon-button.plain:hover:not(:disabled) {
    border-color: #ba8f80;
    background: #f9eadf;
  }
</style>
