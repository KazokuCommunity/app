<script lang="ts">
  import changelog from '../CHANGELOG.md?raw'
  import { releaseNotes, renderNotes } from '../release-notes'
  import { lang } from './i18n'

  const serverNotes = renderNotes(releaseNotes(changelog, 'server'))
</script>

<section class="server-notes">
  {#if lang === 'en'}<p class="muted">Release notes are written in Indonesian.</p>{/if}
  {@html serverNotes}
</section>

<style>
  .server-notes :global(h2) { margin: 1.5rem 0 .5rem; }
  .server-notes :global(p) { margin: 0 0 .75rem; }
  .server-notes :global(ul) { display: grid; gap: .4rem; margin: 0; padding-inline-start: 1.2rem; }
  .server-notes :global(code) { overflow-wrap: anywhere; }
</style>
