// Sahte arka uç: ?lang=en ile İngilizce özetler (README görüntüleri için).
const english = new URLSearchParams(location.search).get('lang') === 'en'

export const tr = (turkish: string, en: string) => (english ? en : turkish)
