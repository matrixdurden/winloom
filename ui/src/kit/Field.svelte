<script lang="ts">
  interface Props { value: string; label: string; placeholder?: string; type?: 'text' | 'time' | 'date' | 'search' | 'number' | 'password'; wide?: boolean; list?: string[]; onchange?: (v: string) => void; oninput?: (v: string) => void; onenter?: () => void }
  let { value = $bindable(), label, placeholder, type = 'text', wide = false, list, onchange, oninput, onenter }: Props = $props()
  const id = $props.id()
</script>

<input class={{ wide }} {type} {placeholder} aria-label={label} list={list ? id : undefined} spellcheck="false" autocomplete="off" bind:value
  oninput={(e) => oninput?.(e.currentTarget.value)} onchange={(e) => onchange?.(e.currentTarget.value)} onkeydown={(e) => e.key === 'Enter' && onenter?.()} />
{#if list}<datalist {id}>{#each list as x}<option value={x}></option>{/each}</datalist>{/if}

<style>
  input { height: 2.15rem; min-width: 0; width: 220px; padding: 0 12px; border-radius: var(--r-s); background: var(--raised); border: 1px solid var(--line); font-size: 0.94rem; user-select: text; cursor: text; }
  input[type='time'], input[type='date'] { width: auto; }
  input[type='number'] { width: 96px; }
  input.wide { width: 100%; }
  input::placeholder { color: var(--faint); }
  input:focus-visible { outline-offset: 0; }
</style>
