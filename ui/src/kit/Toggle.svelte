<script lang="ts">
  let { on, label, disabled = false, onchange }: { on: boolean; label: string; disabled?: boolean; onchange: (on: boolean) => void } = $props()
</script>

<button role="switch" aria-checked={on} aria-label={label} {disabled} onclick={() => onchange(!on)}><span></span></button>

<style>
  button { width: 40px; height: 23px; border-radius: 12px; background: var(--off); position: relative; transition: background var(--fast); }
  button[aria-checked='true'] { background: var(--accent); }
  button:disabled { opacity: 0.5; }
  span { position: absolute; top: 3px; left: 3px; width: 17px; height: 17px; border-radius: 9px; background: var(--solid); transition: transform var(--slow) cubic-bezier(0.3, 1.3, 0.5, 1); }
  button[aria-checked='true'] span { transform: translateX(17px); background: var(--on-accent); }
</style>
