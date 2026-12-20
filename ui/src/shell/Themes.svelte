<script lang="ts">
  import { Download, Palette, RotateCcw, Upload } from '@lucide/svelte'
  import { app, setTheme, t, toast } from '$lib/app.svelte'
  import { presets, readTheme, tokens, type Theme } from '$lib/theme'
  import { Button, Color, Page, Row, Section, Seg, Select, Slider, Toggle } from '$kit'

  const th = $derived(app.theme)
  const pct = (v: number) => (app.snap.turkish ? `%${Math.round(v * 100)}` : `${Math.round(v * 100)}%`)
  const vars = (p: Theme) =>
    Object.entries(tokens({ ...p, backdrop: 'solid' }))
      .filter(([k]) => /solid|side|surface|line|accent|vpn|dpi|off/.test(k))
      .map(([k, v]) => `${k}:${v}`)
      .join(';')
  const same = (p: Theme) => (Object.keys(p) as (keyof Theme)[]).every((k) => p[k] === th[k])
  const hues = `linear-gradient(to right, ${Array.from({ length: 13 }, (_, i) => `oklch(0.6 0.11 ${i * 30})`).join(',')})`

  function save() {
    const a = document.createElement('a')
    a.href = URL.createObjectURL(new Blob([JSON.stringify(th, null, 2)], { type: 'application/json' }))
    a.download = `${th.name.toLocaleLowerCase('tr')}.winloom-tema.json`
    a.click()
    toast(t('Saved to Downloads', 'İndirilenler klasörüne kaydedildi'))
  }
  async function load(e: Event & { currentTarget: HTMLInputElement }) {
    const input = e.currentTarget
    const file = input.files?.[0]
    if (!file) return
    try {
      const v = JSON.parse(await file.text())
      if (typeof v?.accent !== 'string') throw 0
      setTheme(readTheme(v))
    } catch {
      toast(t('This file is not a winloom theme', 'Bu dosya bir winloom teması değil'), true)
    }
    input.value = ''
  }
  let picker: HTMLInputElement
</script>

<Page icon={Palette} name={t('Appearance', 'Görünüm')}>
  <Section title={t('Themes', 'Temalar')} plain>
    <div class="presets">
      {#each presets as p (p.name)}
        <button aria-pressed={same(p)} onclick={() => setTheme(p)}>
          <span class="mini" style={vars(p)}>
            <span class="side"></span>
            <span class="threads"><i style="--c:var(--vpn);--w:82%"></i><i style="--c:var(--off);--w:46%"></i><i style="--c:var(--dpi);--w:68%"></i><i style="--c:var(--accent);--w:30%"></i></span>
          </span>
          {p.name}
        </button>
      {/each}
    </div>
  </Section>

  <Section title={t('Colors', 'Renkler')}>
    <Row title={t('Light or dark', 'Açık ya da koyu')}>
      <Seg label={t('Light or dark', 'Açık ya da koyu')} value={th.scheme} onchange={(scheme) => setTheme({ scheme })} options={[{ value: 'dark', name: t('Dark', 'Koyu') }, { value: 'light', name: t('Light', 'Açık') }, { value: 'system', name: 'Windows' }]} />
    </Row>
    <Row title={t('Accent', 'Vurgu')} sub={t('Buttons, switches and the selected tab', 'Düğmeler, anahtarlar ve seçili sekme')}>
      <Color label={t('Accent', 'Vurgu')} value={th.accent} oninput={(accent) => setTheme({ accent })} />
    </Row>
    <Row title={t('Background color', 'Zemin rengi')}>
      <Slider label={t('Background color', 'Zemin rengi')} value={th.hue} max={360} step={1} track={hues} text="{Math.round(th.hue)}°" oninput={(hue) => setTheme({ hue })} />
    </Row>
    <Row title={t('Color strength', 'Rengin yoğunluğu')}>
      <Slider label={t('Color strength', 'Rengin yoğunluğu')} value={th.tint} text={pct(th.tint)} oninput={(tint) => setTheme({ tint })} />
    </Row>
    <Row title={t('Depth', 'Derinlik')} sub={t('How dark a dark theme is, how bright a light one', 'Koyu temanın ne kadar koyu, açık temanın ne kadar açık olduğu')}>
      <Slider label={t('Depth', 'Derinlik')} value={th.depth} text={pct(th.depth)} oninput={(depth) => setTheme({ depth })} />
    </Row>
    <Row title={t('Layer contrast', 'Katman karşıtlığı')}>
      <Slider label={t('Layer contrast', 'Katman karşıtlığı')} value={th.contrast} text={pct(th.contrast)} oninput={(contrast) => setTheme({ contrast })} />
    </Row>
    <Row title={t('VPN thread', 'VPN ipliği')} sub={t('The color of VPN in the weekly weave', 'Haftalık dokumada VPN’in rengi')}>
      <Color label={t('VPN thread', 'VPN ipliği')} value={th.vpn} oninput={(vpn) => setTheme({ vpn })} />
    </Row>
    <Row title={t('DPI thread', 'DPI ipliği')}>
      <Color label={t('DPI thread', 'DPI ipliği')} value={th.dpi} oninput={(dpi) => setTheme({ dpi })} />
    </Row>
  </Section>

  <Section title={t('Shape and type', 'Biçim ve yazı')}>
    <Row title={t('Window material', 'Pencere malzemesi')} sub={t('Mica takes the color of your wallpaper, acrylic shows what is behind', 'Mica duvar kâğıdının rengini alır, akrilik arkasını gösterir')}>
      <Seg label={t('Window material', 'Pencere malzemesi')} value={th.backdrop} onchange={(backdrop) => setTheme({ backdrop })} options={[{ value: 'solid', name: t('Solid', 'Düz') }, { value: 'mica', name: 'Mica' }, { value: 'acrylic', name: t('Acrylic', 'Akrilik') }]} />
    </Row>
    <Row title={t('Corners', 'Köşeler')}>
      <Slider label={t('Corners', 'Köşeler')} value={th.radius} max={24} step={1} text="{th.radius} px" oninput={(radius) => setTheme({ radius })} />
    </Row>
    <Row title={t('Spacing', 'Aralıklar')}>
      <Slider label={t('Spacing', 'Aralıklar')} value={th.density} text={pct(th.density)} oninput={(density) => setTheme({ density })} />
    </Row>
    <Row title={t('Weave pattern', 'Dokuma deseni')} sub={t('On the sidebar and the weekly plan', 'Kenar çubuğunda ve haftalık düzende')}>
      <Slider label={t('Weave pattern', 'Dokuma deseni')} value={th.weave} text={pct(th.weave)} oninput={(weave) => setTheme({ weave })} />
    </Row>
    <Row title={t('Font', 'Yazı tipi')}>
      <Select label={t('Font', 'Yazı tipi')} value={th.font} onchange={(font) => setTheme({ font })} options={[{ value: 'hanken', name: 'Hanken Grotesk' }, { value: 'segoe', name: 'Segoe UI' }, { value: 'mono', name: 'JetBrains Mono' }]} />
    </Row>
    <Row title={t('Size', 'Boyut')}>
      <Slider label={t('Size', 'Boyut')} value={th.scale} min={0.85} max={1.3} step={0.05} text={pct(th.scale)} oninput={(scale) => setTheme({ scale })} />
    </Row>
    <Row title={t('Sidebar', 'Kenar çubuğu')}>
      <Seg label={t('Sidebar', 'Kenar çubuğu')} value={th.sidebar} onchange={(sidebar) => setTheme({ sidebar })} options={[{ value: 'wide', name: t('Wide', 'Geniş') }, { value: 'narrow', name: t('Icons only', 'Yalnızca simgeler') }]} />
    </Row>
    <Row title={t('Animations', 'Hareketler')}>
      <Toggle label={t('Animations', 'Hareketler')} on={th.motion} onchange={(motion) => setTheme({ motion })} />
    </Row>
  </Section>

  <Section title={t('Share', 'Paylaş')}>
    <Row title={t('Theme file', 'Tema dosyası')} sub={t('Everything above, in one small file', 'Yukarıdakilerin hepsi, tek küçük dosyada')}>
      <Button icon={Download} onclick={save}>{t('Save', 'Kaydet')}</Button>
      <Button icon={Upload} onclick={() => picker.click()}>{t('Open', 'Aç')}</Button>
      <Button icon={RotateCcw} onclick={() => setTheme(presets[0])}>{t('Reset', 'Sıfırla')}</Button>
      <input bind:this={picker} type="file" accept=".json" hidden onchange={load} />
    </Row>
  </Section>
</Page>

<style>
  .presets { display: grid; grid-template-columns: repeat(auto-fill, minmax(132px, 1fr)); gap: 14px; }
  .presets button { display: flex; flex-direction: column; gap: 8px; color: var(--muted); font-size: 0.93rem; }
  .presets button:hover, .presets button[aria-pressed='true'] { color: var(--text); }
  .mini { display: flex; height: 78px; border-radius: var(--r); background: var(--solid); border: 1px solid var(--line); overflow: hidden; }
  button[aria-pressed='true'] .mini { outline: 2px solid var(--accent); outline-offset: 2px; }
  .side { width: 26%; background: var(--side); border-right: 1px solid var(--line); }
  .threads { flex: 1; display: flex; flex-direction: column; justify-content: center; gap: 7px; padding: 0 12px; }
  i { height: 7px; border-radius: 4px; width: var(--w); background: var(--c); }
</style>
