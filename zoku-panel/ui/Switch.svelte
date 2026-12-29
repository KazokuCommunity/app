<script lang="ts">
  let { checked = $bindable(false), label }: { checked?: boolean; label: string } = $props()
</script>
<button type="button" class="switch" role="switch" aria-checked={checked} onclick={() => checked = !checked}><i aria-hidden="true"></i>{label}</button>
