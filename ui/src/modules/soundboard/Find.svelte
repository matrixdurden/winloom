<script lang="ts">
  import { untrack } from 'svelte'
  import { Check, Pause, Play, Plus } from '@lucide/svelte'
  import { call, command, run, t, toast } from '$lib/app.svelte'
  import { Button, Empty, Field, Note, Row, Section } from '$kit'
  import type { BoardState } from './types'
  let { s, category }: { s: BoardState; category: string } = $props()

  type Found = { name: string; url: string }
  let query = $state('')
  let found = $state.raw<Found[] | null>(null)
  let error = $state('')
  let asked = 0
  async function search() {
    const n = ++asked
    error = ''
    try {
      const r = await call<Found[]>('soundboard', 'search', { query })
      if (n === asked) found = r
    } catch (e) {
      if (n === asked) [found, error] = [[], String(e)]
    }
  }
  let typing: ReturnType<typeof setTimeout> | undefined
  function typed() {
    clearTimeout(typing)
    typing = setTimeout(search, 450)
  }

  // Ön dinleme yalnızca burada çalar, mikrofona gitmez.
  const player = new Audio()
  let hearing = $state<string | null>(null)
  player.onended = () => (hearing = null)
  async function hear(f: Found) {
    player.pause()
    if (hearing === f.url) return void (hearing = null)
    hearing = f.url
    const src = await run<string>('soundboard', 'preview', { url: f.url })
    if (hearing !== f.url) return
    if (!src) return void (hearing = null)
    player.src = src
    player.volume = (s.config.ear / 100) ** 2
    await player.play().catch(() => {
      if (hearing !== f.url) return
      hearing = null
      toast(t('This sound could not be played', 'Bu ses çalınamadı'), true)
    })
  }
  $effect(() => {
    untrack(() => void search())
    return () => {
      clearTimeout(typing)
      hearing = null
      player.pause()
    }
  })

  let taken = $state<string[]>([])
  async function take(f: Found) {
    if ((await run('soundboard', 'take', { ...f, category })) !== undefined) taken.push(f.url)
  }
</script>

<Field wide type="search" label={t('Search Myinstants', 'Myinstants’ta ara')} placeholder={t('Search Myinstants', 'Myinstants’ta ara')} bind:value={query} oninput={typed} onenter={search} />
{#if error}<Note tone="bad">{error}{#snippet end()}<Button onclick={search}>{t('Try again', 'Yeniden dene')}</Button>{/snippet}</Note>{/if}
<Section title={query.trim() ? t('Results', 'Sonuçlar') : t('Popular now', 'Şu an popüler')}>
  {#snippet end()}<Button kind="ghost" onclick={() => command('open', { target: 'https://www.myinstants.com' })}>myinstants.com</Button>{/snippet}
  {#each found ?? [] as f (f.url)}
    {const on = $derived(hearing === f.url)}
    <Row title={f.name} active={on} icon={on ? Pause : Play} onclick={() => hear(f)}>
      {#if taken.includes(f.url)}<span class="done"><Check size={16} />{t('Added', 'Eklendi')}</span>
      {:else}<Button icon={Plus} onclick={() => take(f)}>{t('Add', 'Ekle')}</Button>{/if}
    </Row>
  {:else}
    <Empty>{found ? t('Nothing found.', 'Bir şey bulunamadı.') : t('Searching…', 'Aranıyor…')}</Empty>
  {/each}
</Section>

<style>
  .done { display: flex; align-items: center; gap: 6px; color: var(--good); font-size: 0.92rem; }
</style>
