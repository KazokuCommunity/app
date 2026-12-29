<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../Icon.svelte'
  import { t } from '../i18n'
  let { title, close, children }: { title: string; close: () => void; children: Snippet } = $props()
  const id = $props.id()
  let box: HTMLElement
  const items = () => [...box.querySelectorAll<HTMLElement>('button,input,textarea,a[href],[tabindex="0"]')].filter(item => !item.hasAttribute('disabled') && item.offsetParent)
  // Fokus tinggal di dalam jendela, lalu kembali ke tombol yang membukanya.
  $effect(() => {
    const before = document.activeElement as HTMLElement | null
    if (!box.contains(document.activeElement)) (items().find(item => !item.classList.contains('modal-close')) ?? box).focus()
    document.body.style.overflow = 'hidden'
    return () => { document.body.style.overflow = ''; before?.focus() }
  })
  function key(event: KeyboardEvent) {
    if (event.key === 'Escape') { event.preventDefault(); close() }
    if (event.key !== 'Tab') return
    const list = items(), first = list[0], last = list.at(-1)
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last?.focus() }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first?.focus() }
  }
</script>
<div class="shade" role="presentation" onpointerdown={event => { if (event.target === event.currentTarget) close() }}>
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby={id} tabindex="-1" bind:this={box} onkeydown={key}>
    <header><h2 {id}>{title}</h2><button type="button" class="icon modal-close" aria-label={t('Close', 'Tutup')} onclick={close}><Icon name="close" /></button></header>
    {@render children()}
  </div>
</div>
