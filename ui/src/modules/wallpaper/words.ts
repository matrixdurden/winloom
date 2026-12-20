// Parçacıkların yazıları.
import { app, t } from '$lib/app.svelte'
import type { Weather, Widget } from './list'

export interface WidgetText { big: string; small: string; week: string[]; lead: number; count: number }

export function sky(code: number): string {
  if (code === 0) return t('Clear', 'Açık')
  if (code === 1) return t('Mostly clear', 'Az bulutlu')
  if (code === 2) return t('Partly cloudy', 'Parçalı bulutlu')
  if (code === 3) return t('Overcast', 'Kapalı')
  if (code <= 48) return t('Fog', 'Sisli')
  if (code <= 57) return t('Drizzle', 'Çiseliyor')
  if ((code >= 71 && code <= 77) || code === 85 || code === 86) return t('Snow', 'Karlı')
  if (code >= 95) return t('Thunderstorm', 'Gök gürültülü')
  return t('Rain', 'Yağmurlu')
}

const two = (n: number) => String(n).padStart(2, '0')

export function tell(w: Widget, now: Date, weather: Weather | null): WidgetText {
  const lang = app.snap.turkish ? 'tr-TR' : 'en-GB'
  const out: WidgetText = { big: '', small: '', week: [], lead: 0, count: 0 }
  if (w.kind === 'clock') {
    const h = w.twelve ? now.getHours() % 12 || 12 : now.getHours()
    out.big = `${w.twelve ? h : two(h)}:${two(now.getMinutes())}${w.seconds ? `:${two(now.getSeconds())}` : ''}`
  } else if (w.kind === 'date') {
    out.big = now.toLocaleDateString(lang, { day: 'numeric', month: 'long' })
    out.small = now.toLocaleDateString(lang, { weekday: 'long' })
  } else if (w.kind === 'calendar') {
    out.big = now.toLocaleDateString(lang, { month: 'long', year: 'numeric' })
    out.week = t('M T W T F S S', 'P S Ç P C C P').split(' ')
    out.lead = (new Date(now.getFullYear(), now.getMonth(), 1).getDay() + 6) % 7
    out.count = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate()
  } else if (w.kind === 'weather') {
    out.big = weather ? `${Math.round(weather.temp)}°` : '–'
    out.small = weather ? sky(weather.code) : t('Asking…', 'Soruluyor…')
  } else if (w.kind === 'text') {
    const lines = w.text.split('\n').filter((x) => x.trim())
    const mins = Math.floor((now.getTime() - now.getTimezoneOffset() * 60000) / 60000)
    const turn = { off: 0, ten: Math.floor(mins / 10), hour: Math.floor(mins / 60), day: Math.floor(mins / 1440) }[w.turn]
    // Sırayla dönmüyorsa bütün satırlar birlikte durur.
    out.big = w.turn === 'off' ? lines.join('\n') : (lines[turn % lines.length] ?? '')
    if (!out.big) out.big = t('Your words', 'Yazın')
  } else if (w.kind === 'countdown') {
    const left = w.until ? new Date(`${w.until}T00:00`).getTime() - now.getTime() : 0
    const days = Math.ceil(left / 864e5)
    out.big = days > 1 ? t(`${days} days`, `${days} gün`) : days === 1 ? t('Tomorrow', 'Yarın') : days === 0 ? t('Today', 'Bugün') : t(`${-days} days ago`, `${-days} gün önce`)
    out.small = w.text
  }
  return out
}
