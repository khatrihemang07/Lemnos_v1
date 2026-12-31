<script lang="ts" module>
  const MAC = {
    home: ['M4 11l8-7 8 7v9h-5v-6H9v6H4z'],
    chat: ['M4 5h16v11H10l-5 4v-4H4z'],
    activity: ['M3 12h4l3-7 4 14 3-7h4'],
    analysis: ['M5 20v-8M12 20V4M19 20v-11'],
    settings: ['M4 7h9M17 7h3M4 17h3M11 17h9', 'M17 7a2 2 0 11-4 0 2 2 0 014 0M11 17a2 2 0 11-4 0 2 2 0 014 0'],
    side: ['M6 5h12a2 2 0 012 2v10a2 2 0 01-2 2H6a2 2 0 01-2-2V7a2 2 0 012-2zM10 5v14'],
    arrowDown: ['M12 5v14M6 13l6 6 6-6'],
    panel: ['M6 5h12a2 2 0 012 2v10a2 2 0 01-2 2H6a2 2 0 01-2-2V7a2 2 0 012-2zM14 5v14'],
    down: ['M7 10l5 5 5-5'],
    close: ['M6 6l12 12M18 6L6 18'],
    back: ['M20 12H5M11 6l-6 6 6 6'],
    more: ['M12 5h.01M12 12h.01M12 19h.01'],
    send: ['M12 19V5M6 11l6-6 6 6'],
    plus: ['M12 5v14M5 12h14'],
    check: ['M5 13l4 4L19 7'],
    box: ['M4 5h16v4H4zM6 9v10h12V9M10 13h4'],
    read: ['M6 3h8l4 4v14H6zM14 3v4h4'],
    edit: ['M4 20h4L19 9l-4-4L4 16zM13 7l4 4'],
    run: ['M5 7l5 5-5 5M12 18h7'],
    think: ['M12 4a6 6 0 013 11v2H9v-2a6 6 0 013-11zM10 20h4'],
    web: ['M12 3a9 9 0 100 18 9 9 0 000-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18'],
  };
  export type IconName = keyof typeof MAC | 'sideOn' | 'panelOn';
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg class="ic" viewBox="0 0 24 24" aria-hidden="true">
  {#if name === 'sideOn'}
    <path d={MAC.side[0]} />
    <path style="fill: currentColor" d="M10 5v14H6a2 2 0 01-2-2V7a2 2 0 012-2z" />
  {:else if name === 'panelOn'}
    <path d={MAC.panel[0]} />
    <path style="fill: currentColor" d="M14 5v14h4a2 2 0 002-2V7a2 2 0 00-2-2z" />
  {:else}
    {#each MAC[name] as d (d)}<path {d} />{/each}
  {/if}
</svg>
