<script lang="ts">
  import { Minus, Square, X } from '@lucide/svelte'
  import { onMount } from 'svelte'
  import { app, go, manifests, module, t } from '$lib/app.svelte'
  import { inApp } from '$lib/bridge'
  import Home from './Home.svelte'
  import Modules from './Modules.svelte'
  import Palette from './Palette.svelte'
  import Settings from './Settings.svelte'
  import Sidebar from './Sidebar.svelte'
  import Themes from './Themes.svelte'

  let palette = $state(false)
  const shell = { home: Home, modules: Modules, themes: Themes, settings: Settings } as const
  const active = $derived(app.page in shell ? null : manifests[app.page])

  // Açık sayfanın modülü kapatılırsa modüller sayfasına dön.
  $effect(() => {
    if (active && !module(app.page)?.on) go('modules')
  })

  const win = async (f: 'minimize' | 'toggleMaximize' | 'close') => {
    if (inApp) await (await import('@tauri-apps/api/window')).getCurrentWindow()[f]()
  }
  // Pencere tema uygulandıktan ve ilk çizimden sonra görünür: beyaz parlama olmaz.
  onMount(async () => {
    if (inApp) {
      const w = (await import('@tauri-apps/api/window')).getCurrentWindow()
      await w.show()
      await w.setFocus().catch(() => {})
    }
  })
  function key(e: KeyboardEvent) {
    if (e.ctrlKey && !e.altKey && !e.shiftKey && e.code === 'KeyK') {
      e.preventDefault()
      palette = !palette
    }
  }
</script>

<svelte:window onkeydown={key} oncontextmenu={(e) => import.meta.env.PROD && e.preventDefault()} />

<div class="shell">
  <Sidebar onsearch={() => (palette = true)} />
  <main>
    <div class="top" data-tauri-drag-region>
      <button aria-label={t('Minimize', 'Küçült')} onclick={() => win('minimize')}><Minus size={16} /></button>
      <button aria-label={t('Maximize', 'Büyüt')} onclick={() => win('toggleMaximize')}><Square size={13} /></button>
      <button class="x" aria-label={t('Close', 'Kapat')} onclick={() => win('close')}><X size={17} /></button>
    </div>
    <div class="content">
      {#if active}
        {#key app.page}
          {#await active.page() then { default: Page }}
            <Page m={module(app.page)} />
          {/await}
        {/key}
      {:else}
        {const Page = $derived(shell[app.page as keyof typeof shell] ?? Home)}
        <Page />
      {/if}
    </div>
  </main>
</div>

{#if palette}<Palette onclose={() => (palette = false)} />{/if}

<div class="toasts" aria-live="polite">
  {#each app.toasts as x (x.id)}<div class={{ bad: x.bad }}>{x.text}</div>{/each}
</div>

<style>
  .shell { height: 100%; display: flex; background: var(--bg); }
  main { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .top { height: 38px; flex: none; display: flex; justify-content: flex-end; }
  .top button { width: 44px; display: grid; place-items: center; color: var(--muted); transition: background var(--fast); }
  .top button:hover { background: var(--hover); color: var(--text); }
  .top .x:hover { background: #c42b1c; color: #fff; }
  .content { flex: 1; min-height: 0; }
  .toasts { position: fixed; right: 20px; bottom: 20px; display: flex; flex-direction: column; gap: 8px; z-index: 20; max-width: 420px; }
  .toasts div { padding: 11px 16px; border-radius: var(--r-s); background: var(--float); border: 1px solid var(--line); box-shadow: 0 10px 30px rgb(0 0 0 / 0.3); overflow-wrap: anywhere; }
  .toasts .bad { border-color: color-mix(in oklab, var(--bad) 60%, transparent); }
</style>
