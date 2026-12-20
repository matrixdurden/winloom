<!-- Kısayol kutusu: tıkla, tuşlara bas. Esc vazgeçer, Geri tuşu siler. `mouse`: fare tuşları da olur. -->
<script lang="ts">
  import { t } from '$lib/app.svelte'
  import { combo, pretty } from '$lib/keys'
  let { value, label, mouse = false, error = null, onchange }: { value: string; label: string; mouse?: boolean; error?: string | null; onchange: (v: string) => void } = $props()
  let listening = $state(false)
  function key(e: KeyboardEvent) {
    if (!listening) return
    e.preventDefault()
    e.stopPropagation()
    if (e.key === 'Escape') return void (listening = false)
    if (e.key === 'Backspace') return done('')
    const c = combo(e)
    if (c) done(c)
  }
  function down(e: MouseEvent) {
    const name = ['', 'MouseMiddle', '', 'Mouse4', 'Mouse5'][e.button]
    if (listening && mouse && name) {
      e.preventDefault()
      done(name)
    }
  }
  function done(v: string) {
    listening = false
    onchange(v)
  }
</script>

<button class={{ listening, bad: error }} aria-label={label} title={error ?? label} onclick={() => (listening = true)} onkeydown={key} onmousedown={down} onblur={() => (listening = false)}>
  {#if listening}<span>{t('Press the keys…', 'Tuşlara bas…')}</span>
  {:else if value}{#each pretty(value) as k}<kbd>{k}</kbd>{/each}
  {:else}<span>{t('Set keys', 'Tuş ata')}</span>{/if}
</button>

<style>
  button { display: inline-flex; align-items: center; gap: 4px; height: 2.15rem; padding: 0 9px; border-radius: var(--r-s); border: 1px dashed var(--line); color: var(--muted); font-size: 0.9rem; }
  button:hover { background: var(--hover); }
  .listening { border: 1px solid var(--accent); color: var(--text); }
  .bad { border: 1px solid var(--bad); }
  kbd { font: 500 0.82rem var(--font); color: var(--text); background: var(--raised); border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 5px; padding: 1px 7px; }
</style>
