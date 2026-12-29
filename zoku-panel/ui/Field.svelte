<script lang="ts">
  import { untrack } from 'svelte'
  let { label, value = $bindable(''), hint = '', check, placeholder = '', max, lines = 1, mode, secret = false, autofocus = false, mono = false }: {
    label: string; value?: string; hint?: string; placeholder?: string; max?: number; lines?: number
    /** Pesan galat, atau kosong bila isinya benar. */
    check?: (value: string) => string
    mode?: 'email' | 'url' | 'numeric'; secret?: boolean; autofocus?: boolean; mono?: boolean
  } = $props()
  const id = $props.id()
  let touched = $state(false)
  const problem = $derived(touched ? check?.(value) ?? '' : '')
  const near = $derived(max !== undefined && value.length > max * .8)
  const shared = $derived({
    id, placeholder, maxlength: max, autocomplete: 'off' as const, spellcheck: lines > 1, inputmode: mode,
    'aria-invalid': problem ? true : undefined, 'aria-describedby': problem || hint ? id + '-hint' : undefined,
    onblur: () => { if (value) touched = true },
  })
  // Hanya sekali saat muncul, supaya fokus tidak direbut lagi.
  const focus = (node: HTMLElement) => untrack(() => { if (autofocus) node.focus() })
</script>

<div class="field">
  <label class="label" for={id}>{label}</label>
  {#if lines > 1}<textarea class="control" rows={lines} style:--lines={lines} bind:value {...shared} {@attach focus}></textarea>
  {:else}<input class={['control', mono && 'mono']} type={secret ? 'password' : 'text'} bind:value {...shared} {@attach focus}>{/if}
  {#if problem || hint || near}
    <p class={['hint', problem && 'problem']} id={id + '-hint'}><span role={problem ? 'alert' : undefined}>{problem || hint}</span>{#if near}<span class="count">{value.length}/{max}</span>{/if}</p>
  {/if}
</div>
