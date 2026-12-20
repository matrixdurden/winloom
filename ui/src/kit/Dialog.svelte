<script lang="ts">
  import { X } from '@lucide/svelte'
  import type { Snippet } from 'svelte'
  import { t } from '$lib/app.svelte'
  import Button from './Button.svelte'
  let { title, onclose, children, foot }: { title: string; onclose: () => void; children: Snippet; foot?: Snippet } = $props()
  const open = (node: HTMLDialogElement) => node.showModal()
</script>

<dialog {@attach open} aria-label={title} oncancel={(e) => { e.preventDefault(); onclose() }} onmousedown={(e) => e.target === e.currentTarget && onclose()}>
  <div class="box">
    <header><h2>{title}</h2><Button kind="ghost" icon={X} label={t('Close', 'Kapat')} onclick={onclose} /></header>
    <div class="body">{@render children()}</div>
    {#if foot}<footer>{@render foot()}</footer>{/if}
  </div>
</dialog>

<style>
  dialog { padding: 0; border: 1px solid var(--line); border-radius: calc(var(--r) + 4px); background: var(--float); color: var(--text); width: min(560px, calc(100vw - 48px)); max-height: calc(100vh - 64px); box-shadow: 0 24px 70px rgb(0 0 0 / 0.45); overflow: hidden; }
  dialog::backdrop { background: rgb(0 0 0 / 0.5); }
  .box { display: flex; flex-direction: column; max-height: calc(100vh - 66px); }
  header { display: flex; align-items: center; padding: 14px 12px 8px 22px; }
  h2 { flex: 1; font-size: 1.15rem; font-weight: 610; }
  .body { padding: 8px 22px 22px; overflow: auto; display: flex; flex-direction: column; gap: 18px; }
  footer { display: flex; justify-content: flex-end; gap: 10px; padding: 14px 22px; border-top: 1px solid var(--line); }
</style>
