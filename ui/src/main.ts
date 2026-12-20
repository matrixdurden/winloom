import '@fontsource-variable/hanken-grotesk'
import '@fontsource-variable/jetbrains-mono'
import './app.css'
import { mount, type Component } from 'svelte'
import { start } from '$lib/app.svelte'

// Rust'ın açtığı ek pencereler (dock, duvar kâğıdı…) hangi görünüm olduklarını söyler; ana pencere söylemez.
const view = (window as { __VIEW__?: string }).__VIEW__ ?? new URLSearchParams(location.search).get('view')
const windows = import.meta.glob<{ default: Component }>('./windows/*.svelte')

async function load(): Promise<Component> {
  if (!view) return (await import('./shell/App.svelte')).default
  document.documentElement.dataset.view = view
  return (await windows[`./windows/${view}.svelte`]()).default
}

await start(!view)
mount(await load(), { target: document.getElementById('app')! })
