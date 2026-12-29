<script module lang="ts">
  const paths = {
    home: 'M4 11 12 4l8 7v9h-5v-6H9v6H4z',
    cube: 'm12 3 8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9',
    players: 'M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7ZM2.5 20v-1.5A4.5 4.5 0 0 1 7 14h4a4.5 4.5 0 0 1 4.5 4.500V20M16 4.500a3.5 3.5 0 0 1 0 6.200M18 14.300a4.5 4.5 0 0 1 3.5 4.200V20',
    rocket: 'M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4',
    server: 'M4 4h16v6H4zM4 14h16v6H4zM8 7h.01M8 17h.01',
    key: 'M8 19a4 4 0 1 0 0-8 4 4 0 0 0 0 8ZM11 12l8-8M16 7l3 3',
    shield: 'M12 3 20 6v6c0 5-3.500 7.800-8 9-4.500-1.200-8-4-8-9V6zM9 12l2.200 2.200L15.500 10',
    finger: 'M7 17c.8-2 1-3.400 1-5a4 4 0 0 1 8 0c0 1 0 2.400-.3 4M12 12c0 3-.4 5.600-1.700 8M5 14c.3-1 .4-1.700.4-2.500A6.600 6.600 0 0 1 17 7.200M18.600 11c.1 2.700-.1 5-.8 7.400',
    list: 'M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01',
    logout: 'M10 4H5v16h5M14 16l4-4-4-4M9 12h9',
    refresh: 'M20 7v5h-5M4 17v-5h5M6 8a7 7 0 0 1 11.6-2L20 9M4 15l2.4 3A7 7 0 0 0 18 16',
    close: 'm6 6 12 12M18 6 6 18',
    copy: 'M9 9h11v11H9zM5 15H4V4h11v1',
    check: 'm5 12 5 5 9-10',
    down: 'm6 9 6 6 6-6', back: 'm15 5-7 7 7 7', next: 'm9 5 7 7-7 7',
    calendar: 'M4 6h16v14H4zM4 10h16M8 3v4M16 3v4',
    upload: 'M12 16V4M7 9l5-5 5 5M4 20h16',
    file: 'M6 3h8l5 5v13H6zM14 3v5h5',
    search: 'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14ZM16 16l5 5',
    plus: 'M12 5v14M5 12h14',
    menu: 'M4 7h16M4 12h16M4 17h16',
    trash: 'M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14',
  }
  export type IconName = keyof typeof paths
</script>
<script lang="ts">
  let { name, size = 19 }: { name: IconName; size?: number } = $props()
</script>
<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={paths[name]} /></svg>
