<script lang="ts" generics="T extends string">
  import Icon from '../Icon.svelte'
  import { outside } from './outside'
  let { value = $bindable(), options, label, onchange }: { value: T; options: { value: T; label: string; hint?: string }[]; label: string; onchange?: (value: T) => void } = $props()

  const id = $props.id()
  let open = $state(false), active = $state(0), typed = '', timer = 0
  let list = $state<HTMLElement>()
  const chosen = $derived(options.find(item => item.value === value) ?? options[0])

  function show() { open = true; active = Math.max(0, options.findIndex(item => item.value === value)) }
  function pick(index: number) {
    value = options[index].value; open = false
    onchange?.(value)
  }
  function key(event: KeyboardEvent) {
    const last = options.length - 1
    if (!open) {
      if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(event.key)) { event.preventDefault(); show() }
      return
    }
    const moves: Record<string, number> = { ArrowDown: Math.min(last, active + 1), ArrowUp: Math.max(0, active - 1), Home: 0, End: last }
    if (event.key in moves) { event.preventDefault(); active = moves[event.key] }
    else if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); pick(active) }
    else if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); open = false }
    else if (event.key === 'Tab') open = false
    else if (event.key.length === 1) {
      // Mengetik huruf melompat ke pilihan yang diawali huruf itu.
      clearTimeout(timer); typed += event.key.toLowerCase()
      timer = window.setTimeout(() => typed = '', 600)
      const found = options.findIndex(item => item.label.toLowerCase().startsWith(typed))
      if (found >= 0) active = found
    }
  }
  $effect(() => { if (open) list?.children[active]?.scrollIntoView({ block: 'nearest' }) })
</script>

<div class="field">
  <span class="label" id={id + '-label'}>{label}</span>
  <div class="select" {@attach outside(() => open = false)}>
    <button type="button" class="control" role="combobox" aria-haspopup="listbox" aria-expanded={open} aria-controls={id + '-list'}
      aria-labelledby={id + '-label ' + id + '-value'} aria-activedescendant={open ? id + '-' + active : undefined}
      onclick={() => open ? open = false : show()} onkeydown={key}>
      <span id={id + '-value'}>{chosen.label}</span><Icon name="down" size={16} />
    </button>
    {#if open}
      <div class="popover options" role="listbox" id={id + '-list'} aria-labelledby={id + '-label'} bind:this={list}>
        {#each options as item, index (item.value)}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_interactive_supports_focus -->
          <div role="option" id={id + '-' + index} aria-selected={item.value === value} class={{ active: index === active }}
            onclick={() => pick(index)} onpointermove={() => active = index}>
            <span>{item.label}{#if item.hint}<small>{item.hint}</small>{/if}</span>
            {#if item.value === value}<Icon name="check" size={16} />{/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
