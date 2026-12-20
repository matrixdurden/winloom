<!-- Satır: solda ad ve açıklaması, sağda denetim. `onclick` verilirse satırın kendisi düğmedir. -->
<script lang="ts">
  import type { Component, Snippet } from 'svelte'
  interface Props {
    title: string
    sub?: string
    bad?: boolean
    icon?: Component<any>
    /** Simge yerine resim (uygulamanın kendi simgesi gibi). */
    lead?: Snippet
    onclick?: () => void
    active?: boolean
    children?: Snippet
    below?: Snippet
  }
  let { title, sub, bad = false, icon: Icon, lead, onclick, active = false, children, below }: Props = $props()
</script>

<div class={['row', { active }]}>
  {#snippet text()}
    {#if lead}{@render lead()}{:else if Icon}<span class="icon"><Icon size={19} strokeWidth={1.75} /></span>{/if}
    <span class="text">
      <span class="title">{title}</span>
      {#if sub}<span class={['sub', { bad }]}>{sub}</span>{/if}
    </span>
  {/snippet}
  <div class="line">
    {#if onclick}
      <button class="main" {onclick}>{@render text()}</button>
    {:else}
      <div class="main">{@render text()}</div>
    {/if}
    {#if children}<div class="ctl">{@render children()}</div>{/if}
  </div>
  {#if below}<div class="below">{@render below()}</div>{/if}
</div>

<style>
  .line { display: flex; align-items: stretch; gap: 16px; padding-right: 16px; min-height: 46px; }
  .main { flex: 1; min-width: 130px; display: flex; align-items: center; gap: 13px; padding: var(--pad) 0 var(--pad) 16px; }
  button.main:hover .title { color: var(--accent); }
  .active .title { color: var(--accent); }
  .icon { color: var(--muted); display: flex; }
  .text { min-width: 0; display: flex; flex-direction: column; }
  .title { font-weight: 510; overflow-wrap: anywhere; }
  .sub { color: var(--muted); font-size: 0.89rem; overflow-wrap: anywhere; }
  .sub.bad { color: var(--bad); }
  .ctl { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; justify-content: flex-end; padding: 6px 0; }
  .below { padding: 0 16px calc(var(--pad) + 4px); }
</style>
