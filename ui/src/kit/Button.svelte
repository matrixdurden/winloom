<script lang="ts">
  import type { Component, Snippet } from 'svelte'
  interface Props {
    kind?: 'normal' | 'primary' | 'ghost' | 'danger'
    icon?: Component<any>
    label?: string
    disabled?: boolean
    /** Uzun süren iş: bitene kadar düğme basılmaz ve döner. */
    onclick?: () => unknown
    children?: Snippet
  }
  let { kind = 'normal', icon: Icon, label, disabled = false, onclick, children }: Props = $props()
  let busy = $state(false)
  async function press() {
    const r = onclick?.()
    if (!(r instanceof Promise)) return
    const late = setTimeout(() => (busy = true), 150)
    try {
      await r
    } finally {
      clearTimeout(late)
      busy = false
    }
  }
</script>

<button class={[kind, { square: !children }]} disabled={disabled || busy} aria-label={label} title={label} onclick={press}>
  {#if busy}<span class="spin"></span>{:else if Icon}<Icon size={16} strokeWidth={1.9} />{/if}
  {@render children?.()}
</button>

<style>
  button { display: inline-flex; align-items: center; justify-content: center; gap: 8px; height: 2.15rem; padding: 0 13px; border-radius: var(--r-s); font-weight: 520; font-size: 0.94rem; white-space: nowrap; background: var(--raised); border: 1px solid var(--line); transition: background var(--fast), opacity var(--fast); }
  button:hover { background: color-mix(in oklab, var(--raised) 88%, var(--text)); }
  button:active { opacity: 0.8; }
  button:disabled { opacity: 0.5; }
  .square { width: 2.15rem; padding: 0; }
  .primary { background: var(--accent); color: var(--on-accent); border-color: transparent; }
  .primary:hover { background: color-mix(in oklab, var(--accent) 88%, var(--text)); }
  .ghost { background: transparent; border-color: transparent; color: var(--muted); }
  .ghost:hover { background: var(--hover); color: var(--text); }
  .danger { color: var(--bad); }
  .spin { width: 14px; height: 14px; border-radius: 50%; border: 2px solid currentColor; border-right-color: transparent; animation: spin 0.8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
