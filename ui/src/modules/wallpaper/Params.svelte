<!-- Duvar kâğıdının kendi ayarları, satır satır. -->
<script lang="ts">
  import { t } from '$lib/app.svelte'
  import { Color, Row, Seg, Select, Slider, Toggle } from '$kit'
  import { rgb } from './engine'
  import type { Param, Value, Values } from './format'
  let { params, values, onset }: { params: Param[]; values: Values; onset: (id: string, v: Value) => void } = $props()

  const hex = (v: string) => '#' + rgb(v).map((x) => Math.round(x * 255).toString(16).padStart(2, '0')).join('')
  const roles = () => [
    { value: '', name: t('My own', 'Kendi rengim') },
    { value: '@accent', name: t('Theme: accent', 'Tema: vurgu') },
    { value: '@vpn', name: t('Theme: second', 'Tema: ikinci') },
    { value: '@dpi', name: t('Theme: third', 'Tema: üçüncü') },
    { value: '@back', name: t('Theme: ground', 'Tema: zemin') },
    { value: '@raised', name: t('Theme: light ground', 'Tema: açık zemin') },
    { value: '@text', name: t('Theme: text', 'Tema: yazı') },
  ]
  const shown = (p: Param, v: number) => (p.min === 0 && p.max === 1 ? `${Math.round(v * 100)}%` : v.toFixed(p.max - p.min > 12 ? 0 : 2))
</script>

{#each params as p (p.id)}
  {const v = $derived(values[p.id])}
  {const name = $derived(t(p.name.en, p.name.tr))}
  <Row title={name}>
    {#if p.kind === 'slider'}
      <Slider label={name} min={p.min} max={p.max} step={(p.max - p.min) / 100} value={Number(v)} text={shown(p, Number(v))} oninput={(x) => onset(p.id, x)} />
    {:else if p.kind === 'toggle'}
      <Toggle label={name} on={Number(v) > 0.5} onchange={(x) => onset(p.id, x ? 1 : 0)} />
    {:else if p.kind === 'color'}
      <Select label={name} options={roles()} value={String(v).startsWith('@') ? String(v) : ''} onchange={(x) => onset(p.id, x || hex(String(v)))} />
      {#if !String(v).startsWith('@')}<Color label={name} value={hex(String(v))} oninput={(x) => onset(p.id, x)} />{/if}
    {:else if p.options.length <= 4}
      <Seg label={name} value={Number(v)} options={p.options.map((o, i) => ({ value: i, name: t(o.en, o.tr) }))} onchange={(x) => onset(p.id, x)} />
    {:else}
      <Select label={name} value={Number(v)} options={p.options.map((o, i) => ({ value: i, name: t(o.en, o.tr) }))} onchange={(x) => onset(p.id, x)} />
    {/if}
  </Row>
{/each}
