<script lang="ts" module>
  export const ICONS = {
    search: 'M11 4a7 7 0 100 14 7 7 0 000-14zM16 16l4 4',
    back: 'M19 12H5M11 6l-6 6 6 6',
    chev: 'M9 6l6 6-6 6',
    close: 'M6 6l12 12M18 6L6 18',
    filter: 'M4 6h16M7 12h10M10 18h4',
    warn: 'M12 4l9 16H3zM12 10v4M12 17h.01',
    bad: 'M12 3a9 9 0 100 18 9 9 0 000-18zM9 9l6 6M15 9l-6 6',
    think: 'M12 3a9 9 0 100 18 9 9 0 000-18zM12 7v5l3 2',
    read: 'M5 4h9l5 5v11H5zM14 4v5h5M9 13h6M9 16h6',
    change: 'M4 20l4-1L19 8l-3-3L5 16zM14 7l3 3',
    run: 'M4 6l6 6-6 6M12 18h8',
    web: 'M12 3a9 9 0 100 18 9 9 0 000-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18',
    helper: 'M9 5a3 3 0 100 6 3 3 0 000-6zM3 20c0-4 3-6 6-6s6 2 6 6M17 8v6M14 11h6',
    plan: 'M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01',
    other: 'M4 5h16v14H4zM4 9h16',
    said: 'M4 5h16v11H10l-5 4v-4H4z',
  } as const;
</script>

<script lang="ts">
  let { name }: { name: keyof typeof ICONS } = $props();
</script>

<svg class="ac-ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d={ICONS[name]} /></svg>
