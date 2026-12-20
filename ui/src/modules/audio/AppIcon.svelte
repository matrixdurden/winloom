<!-- Uygulamanın kendi simgesi; bir kez istenir, sonra bellekten gelir. -->
<script module lang="ts">
  import { call } from '$lib/app.svelte'
  const cache = new Map<string, Promise<string | null>>()
  function icon(path: string) {
    let p = cache.get(path)
    if (!p) cache.set(path, (p = call<string | null>('audio', 'icon', { path }).catch(() => null)))
    return p
  }
</script>

<script lang="ts">
  import { AppWindow, BellRing } from '@lucide/svelte'
  let { path }: { path: string } = $props()
</script>

<span>
  {#if !path}<BellRing size={19} strokeWidth={1.75} />
  {:else}
    {#await icon(path) then src}
      {#if src}<img {src} alt="" width="24" height="24" />{:else}<AppWindow size={19} strokeWidth={1.75} />{/if}
    {/await}
  {/if}
</span>

<style>
  span { flex: none; width: 24px; height: 24px; display: grid; place-items: center; color: var(--muted); }
</style>
