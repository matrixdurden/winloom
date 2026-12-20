<!-- Sağ tık menüsü: açık pencereler, uygulamanın atlama listesi, dock işleri. Oklar, Enter ve Esc çalışır. -->
<script lang="ts" module>
  export type Send = (method: string, args?: object) => Promise<unknown>
</script>

<script lang="ts">
  import { Activity, AppWindow, ExternalLink, File, FolderOpen, List, Lock, LockOpen, OctagonX, Pin, PinOff, Settings, ShieldCheck, X } from '@lucide/svelte'
  import type { Component } from 'svelte'
  import { call, t } from '$lib/app.svelte'
  import type { Item, MenuData } from '../../modules/dock/types'

  let { item, locked, close, send }: { item: Item | null; locked: boolean; close: () => void; send: Send } = $props()

  interface Line { icon: Component<any>; text: string; run: () => unknown; img?: string; bad?: boolean }
  let data = $state.raw<MenuData | null>(null)
  $effect(() => {
    if (item) call<MenuData>('dock', 'menu', { id: item.id }).then((d) => (data = d))
  })

  const groups = $derived.by((): Line[][] => {
    const settings: Line = { icon: Settings, text: t('Dock settings', 'Dock ayarları'), run: () => send('show', { page: 'dock' }) }
    if (!item)
      return [
        [{ icon: Activity, text: t('Task Manager', 'Görev Yöneticisi'), run: () => send('open', { path: 'C:\\Windows\\System32\\Taskmgr.exe' }) }],
        [{ icon: locked ? LockOpen : Lock, text: locked ? t('Unlock icons', 'Simgelerin kilidini aç') : t('Lock icons', 'Simgeleri kilitle'), run: () => send('config', { locked: !locked }) }, settings],
      ]
    if (!data) return []
    const { id, name, target } = item
    const d = data
    const jump = (own: boolean): Line[] => d.jumps.filter((j) => j.own === own).map((j) => ({ icon: own ? List : File, text: j.title, run: () => send('jump', { entry: j }) }))
    const many = d.windows.length > 1
    const lines: (Line | false | null | '')[][] = [
      many ? d.windows.slice(0, 12).map((w) => ({ icon: AppWindow, text: w.title, run: () => send('activate', { hwnd: w.hwnd }) })) : [],
      jump(true),
      jump(false),
      [
        d.open && { icon: ExternalLink, img: item.icon ?? undefined, text: name, run: () => send('launch', { id }) },
        d.admin && { icon: ShieldCheck, text: t('Run as administrator', 'Yönetici olarak çalıştır'), run: () => send('admin', { path: d.admin }) },
        d.location && { icon: FolderOpen, text: t('Open file location', 'Dosya konumunu aç'), run: () => send('location', { path: d.location }) },
      ],
      [
        d.pin && { icon: Pin, text: t('Keep in dock', 'Dock’ta tut'), run: () => send('pin', { target }) },
        d.unpin && { icon: PinOff, text: t('Remove from dock', 'Dock’tan kaldır'), run: () => send('unpin', { id }) },
        d.windows.length > 0 && { icon: X, text: many ? t(`Close all windows (${d.windows.length})`, `Bütün pencereleri kapat (${d.windows.length})`) : t('Close window', 'Pencereyi kapat'), run: () => send('close_all', { id }) },
        d.kill && { icon: OctagonX, bad: true, text: t('Force quit', 'Zorla kapat'), run: () => send('kill', { id }) },
      ],
      [settings],
    ]
    return lines.map((g) => g.filter((x): x is Line => !!x)).filter((g) => g.length)
  })

  let root = $state<HTMLElement>()
  function pick(l: Line) {
    close()
    l.run()
  }
  function key(e: KeyboardEvent) {
    const all = [...(root?.querySelectorAll('button') ?? [])]
    const at = all.indexOf(document.activeElement as HTMLButtonElement)
    const to = { ArrowDown: at + 1, ArrowUp: at < 0 ? -1 : at - 1, Home: 0, End: -1 }[e.key]
    if (to === undefined || !all.length) return
    e.preventDefault()
    all.at(to % all.length)?.focus()
  }
</script>

<svelte:window onkeydown={key} />

<div class="menu" role="menu" bind:this={root}>
  {#if item}<p>{item.name}</p>{/if}
  {#each groups as g}
    <div role="group">
      {#each g as l}
        {const Icon = $derived(l.icon)}
        <button role="menuitem" class={{ bad: l.bad }} onclick={() => pick(l)} onpointerenter={(e) => e.currentTarget.focus({ preventScroll: true })}>
          {#if l.img}<img src={l.img} alt="" />{:else}<Icon size={16} strokeWidth={1.8} />{/if}<span>{l.text}</span>
        </button>
      {/each}
    </div>
  {/each}
</div>

<style>
  .menu { width: max-content; min-width: 216px; max-width: 340px; max-height: 640px; overflow: auto; padding: 5px; font-size: 13.5px; }
  p { padding: 7px 10px 8px; font-weight: 620; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  p + div, div + div { border-top: 1px solid var(--line); padding-top: 5px; margin-top: 5px; }
  button { display: flex; align-items: center; gap: 11px; width: 100%; height: 32px; padding: 0 10px; border-radius: var(--r-s); }
  button:focus { background: var(--hover); outline: none; }
  button :global(svg) { color: var(--muted); }
  img { width: 18px; height: 18px; margin: 0 -1px; }
  span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bad, .bad :global(svg) { color: var(--bad); }
</style>
