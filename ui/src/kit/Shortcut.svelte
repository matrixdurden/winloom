<!-- Bir modül işinin genel kısayolu; Ayarlar › Kısayollar'daki listenin aynısını düzenler. -->
<script lang="ts">
  import { app, setPrefs } from '$lib/app.svelte'
  import KeyInput from './KeyInput.svelte'
  let { module, method, args = {}, label }: { module: string; method: string; args?: unknown; label: string } = $props()
  const same = (a: unknown, b: unknown) => JSON.stringify(a ?? {}) === JSON.stringify(b ?? {})
  const list = $derived(app.snap.prefs.shortcuts)
  const at = $derived(list.findIndex((s) => s.module === module && s.method === method && same(s.args, args)))
  function save(keys: string) {
    const rest = list.filter((_, i) => i !== at)
    return setPrefs({ shortcuts: $state.snapshot(keys ? [...rest, { module, method, args, keys }] : rest) as typeof list })
  }
</script>

<KeyInput {label} value={list[at]?.keys ?? ''} error={app.snap.shortcut_errors[at]} onchange={save} />
