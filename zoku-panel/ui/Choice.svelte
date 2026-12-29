<script lang="ts" generics="T extends string">
  let { label, value = $bindable(), options }: { label: string; value: T; options: { value: T; title: string; text: string; note?: string }[] } = $props()
  const id = $props.id()
  let group: HTMLElement
  function key(event: KeyboardEvent, index: number) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key]
    if (!step) return
    event.preventDefault()
    const next = (index + step + options.length) % options.length
    value = options[next].value
    ;(group.children[next] as HTMLElement).focus()
  }
</script>
<div class="field">
  <span class="label" {id}>{label}</span>
  <div class="choice" role="radiogroup" aria-labelledby={id} bind:this={group}>
    {#each options as item, index (item.value)}
      <button type="button" role="radio" aria-checked={item.value === value} tabindex={item.value === value ? 0 : -1}
        onclick={() => value = item.value} onkeydown={event => key(event, index)}>
        <b>{item.title}</b><span>{item.text}</span>{#if item.note}<small>{item.note}</small>{/if}
      </button>
    {/each}
  </div>
</div>
