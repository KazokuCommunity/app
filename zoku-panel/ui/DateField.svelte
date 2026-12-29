<script lang="ts">
  import Icon from '../Icon.svelte'
  import { outside } from './outside'
  import { locale, t } from '../i18n'
  /** Tanggal dalam bentuk "2026-12-29", atau kosong. */
  let { label, value = $bindable('') }: { label: string; value?: string } = $props()
  const id = $props.id()
  const text = (date: Date) => [date.getFullYear(), String(date.getMonth() + 1).padStart(2, '0'), String(date.getDate()).padStart(2, '0')].join('-')
  const parse = (value: string) => new Date(value + 'T00:00')
  const today = text(new Date())
  let open = $state(false), month = $state(new Date()), cursor = $state(today)
  let grid = $state<HTMLElement>()
  const shown = $derived(value ? parse(value).toLocaleDateString(locale, { dateStyle: 'medium' }) : t('Any time', 'Kapan saja'))
  const days = $derived.by(() => {
    const first = new Date(month.getFullYear(), month.getMonth(), 1)
    // Minggu dimulai hari Senin.
    const start = new Date(first); start.setDate(1 - (first.getDay() + 6) % 7)
    return Array.from({ length: 42 }, (_, index) => { const day = new Date(start); day.setDate(start.getDate() + index); return { day, key: text(day) } })
  })
  function show() { cursor = value || today; month = parse(cursor); open = true; focusSoon() }
  function focusSoon() { requestAnimationFrame(() => grid?.querySelector<HTMLElement>('[tabindex="0"]')?.focus()) }
  function turn(step: number) { month = new Date(month.getFullYear(), month.getMonth() + step, 1); cursor = text(month) }
  function pick(day: string) { value = day; open = false }
  function key(event: KeyboardEvent) {
    const steps: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }
    if (event.key === 'Escape') { event.stopPropagation(); open = false; return }
    if (!(event.key in steps)) return
    event.preventDefault()
    const next = parse(cursor); next.setDate(next.getDate() + steps[event.key])
    cursor = text(next); month = next; focusSoon()
  }
</script>
<div class="field">
  <span class="label" id={id}>{label}</span>
  <div class="select" {@attach outside(() => open = false)}>
    <button type="button" class="control" aria-haspopup="dialog" aria-expanded={open} aria-labelledby={id + ' ' + id + '-value'} onclick={() => open ? open = false : show()}>
      <span id={id + '-value'} class={{ muted: !value }}>{shown}</span><Icon name="calendar" size={16} />
    </button>
    {#if open}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div class="popover calendar" role="dialog" aria-label={label} tabindex="-1" onkeydown={key}>
        <header><button type="button" class="icon" aria-label={t('Previous month', 'Bulan sebelumnya')} onclick={() => turn(-1)}><Icon name="back" /></button>
          <b aria-live="polite">{month.toLocaleDateString(locale, { month: 'long', year: 'numeric' })}</b>
          <button type="button" class="icon" aria-label={t('Next month', 'Bulan berikutnya')} onclick={() => turn(1)}><Icon name="next" /></button></header>
        <div class="days" bind:this={grid}>
          {#each t('Mon Tue Wed Thu Fri Sat Sun', 'Sen Sel Rab Kam Jum Sab Min').split(' ') as name}<span>{name}</span>{/each}
          {#each days as { day, key } (key)}
            <button type="button" tabindex={key === cursor ? 0 : -1} class={{ other: day.getMonth() !== month.getMonth(), today: key === today }} aria-pressed={key === value}
              aria-label={day.toLocaleDateString(locale, { dateStyle: 'long' })} onclick={() => pick(key)}>{day.getDate()}</button>
          {/each}
        </div>
        <footer><button type="button" class="link" onclick={() => pick('')}>{t('Clear', 'Kosongkan')}</button><button type="button" class="link" onclick={() => pick(today)}>{t('Today', 'Hari ini')}</button></footer>
      </div>
    {/if}
  </div>
</div>
