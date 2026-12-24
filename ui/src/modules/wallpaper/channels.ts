// Shader kanallarının kaynakları: her biri bir doku ve onu canlı tutan şey (video, müzik, kamera, tuşlar…).
// Aynı kaynağı isteyen iki kanal aynı dokuyu paylaşır.
import { t } from '$lib/app.svelte'
import type { Channel } from './format'
import { texture, type Tex } from './gl'
import { stockCube, stockTexture, stockVolume } from './stock'

export interface Inputs {
  /** İmleç, CSS pikseli (sol üstten); yoksa `null`. */
  mouse: [x: number, y: number] | null
  /** Sol düğme basılı mı. */
  down: boolean
  /** Basılı tuşlar (`keyCode`). */
  keys: ReadonlySet<number>
  audio: Uint8Array<ArrayBuffer> | null
  weather: number[]
}

export interface Feed {
  tex: Tex
  /** Kareden önce: doku değiştiyse `true`. */
  pull?: (i: Inputs) => boolean
  /** iChannelTime. */
  time?: () => number
  play?: (on: boolean) => void
  rewind?: () => void
  /** Ses düzeyi ve hız. */
  tune?: (volume: number, rate: number) => void
  free?: () => void
  ready?: Promise<unknown>
}

export interface Options {
  /** Kullanıcının dosyasının adresi. */
  url: (file: string) => string | undefined
  /** Çizimi durdurmayan sorun: dosya yok, izin verilmedi. */
  trouble: (text: string) => void
}

/** Hoparlöre giden yol. Yalnızca ses gerekince açılır. */
export class Speaker {
  ctx = new AudioContext()
  gain = this.ctx.createGain()
  constructor() {
    this.gain.connect(this.ctx.destination)
  }
}

export class Bank {
  private feeds = new Map<string, Feed>()
  private speakerNow: Speaker | null = null
  private on = false
  private volume = 0
  private rate = 1
  /** Tarayıcı bilgisayarın çaldığını veremez; tayfı Rust gönderir. */
  readonly audio: Tex

  constructor(
    private gl: WebGL2RenderingContext,
    private o: Options,
  ) {
    this.audio = texture(gl, gl.TEXTURE_2D, [512, 2, 1])
    this.sound(this.audio, null)
  }

  get speaker() {
    return (this.speakerNow ??= new Speaker())
  }

  get(c: Channel): Feed {
    const key = `${c.kind} ${c.arg} ${c.flip}`
    let f = this.feeds.get(key)
    if (!f) {
      f = this.make(c)
      f.tune?.(this.volume, this.rate)
      if (this.on) f.play?.(true)
      this.feeds.set(key, f)
    }
    return f
  }
  /** Bütün dosyalar yüklendi (ya da yüklenemedi). */
  ready = () => Promise.all([...this.feeds.values()].map((f) => f.ready))
  pull = (i: Inputs) => [...this.feeds.values()].map((f) => f.pull?.(i) ?? false).some(Boolean)
  play(on: boolean) {
    this.on = on
    this.feeds.forEach((f) => f.play?.(on))
    if (this.speakerNow) on ? this.speakerNow.ctx.resume() : this.speakerNow.ctx.suspend()
  }
  rewind = () => this.feeds.forEach((f) => f.rewind?.())
  tune(volume: number, rate: number) {
    ;[this.volume, this.rate] = [volume, rate]
    this.feeds.forEach((f) => f.tune?.(volume, rate))
    if (this.speakerNow) this.speakerNow.gain.gain.value = volume
  }
  destroy() {
    this.play(false)
    this.feeds.forEach((f) => f.free?.())
    this.speakerNow?.ctx.close()
  }

  /** 512 tayf, 512 dalga değeri. */
  sound(to: Tex, data: Uint8Array<ArrayBuffer> | null) {
    const { gl } = this
    gl.bindTexture(gl.TEXTURE_2D, to.tex)
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, 512, 2, 0, gl.RED, gl.UNSIGNED_BYTE, data ?? new Uint8Array(1024).fill(128, 512))
  }

  private dot(): Tex {
    const { gl } = this
    const x = texture(gl)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([0, 0, 0, 255]))
    x.mips = true
    return x
  }

  private make(c: Channel): Feed {
    const { gl } = this
    const missing = (name: string) => (this.o.trouble(t(`${name} is not there; choose the file again`, `${name} yerinde yok; dosyayı yeniden seç`)), { tex: this.dot() })
    switch (c.kind) {
      case 'noise':
      case 'texture': {
        const tex = stockTexture(gl, c.kind === 'noise' ? 'noise' : c.arg)
        return tex ? { tex } : missing(c.arg || c.kind)
      }
      case 'volume':
        return { tex: stockVolume(gl, c.arg) }
      case 'cubemap': {
        const tex = stockCube(gl, c.arg || 'studio')
        if (tex) return { tex }
        const url = this.o.url(c.arg)
        const f: Feed = { tex: stockCube(gl, 'studio')! }
        if (!url) return missing(c.arg), f
        const pano = this.dot()
        f.ready = this.picture(url, pano, true, c.arg).then(() => {
          const made = stockCube(gl, '', pano)!
          gl.deleteTexture(f.tex.tex)
          gl.deleteTexture(pano.tex)
          f.tex = made
        })
        return f
      }
      case 'image': {
        const url = this.o.url(c.arg)
        if (!url) return missing(c.arg || t('The picture', 'Resim'))
        const tex = this.dot()
        return { tex, ready: this.picture(url, tex, c.flip, c.arg) }
      }
      case 'video': {
        const url = this.o.url(c.arg)
        return url ? this.film(c, (v) => ((v.src = url), () => {})) : missing(c.arg || 'Video')
      }
      case 'webcam':
        return this.film(c, (v) => {
          let live = true
          const stop = () => (v.srcObject as MediaStream | null)?.getTracks().forEach((x) => x.stop())
          navigator.mediaDevices.getUserMedia({ video: true }).then(
            (s) => {
              v.srcObject = s
              if (live) v.play().catch(() => {})
              else stop()
            },
            () => this.o.trouble(t('The camera could not be opened', 'Kamera açılamadı')),
          )
          return () => ((live = false), stop())
        })
      case 'music':
      case 'mic':
        return this.heard(c)
      case 'audio':
        return { tex: this.audio }
      case 'keyboard': {
        const tex = texture(gl, gl.TEXTURE_2D, [256, 3, 1])
        const d = new Uint8Array(768)
        const send = () => {
          gl.bindTexture(gl.TEXTURE_2D, tex.tex)
          gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, 256, 3, 0, gl.RED, gl.UNSIGNED_BYTE, d)
          return true
        }
        send()
        return {
          tex,
          // Satırlar: basılı, bu karede basıldı, aç/kapa.
          pull: ({ keys }) => {
            let changed = false
            for (let k = 0; k < 256; k++) {
              const now = keys.has(k) ? 255 : 0
              const hit = now && !d[k] ? 255 : 0
              if (now === d[k] && hit === d[256 + k]) continue
              if (hit) d[512 + k] ^= 255
              ;[d[k], d[256 + k], changed] = [now, hit, true]
            }
            return changed && send()
          },
        }
      }
      default:
        return { tex: this.dot() }
    }
  }

  private async picture(url: string, to: Tex, flip: boolean, name: string) {
    const { gl } = this
    try {
      const blob = await (await fetch(url)).blob()
      const o: ImageBitmapOptions = { imageOrientation: flip ? 'flipY' : 'from-image', premultiplyAlpha: 'none' }
      let image = await createImageBitmap(blob, o)
      const k = 4096 / Math.max(image.width, image.height)
      if (k < 1) image = await createImageBitmap(blob, { ...o, resizeWidth: Math.round(image.width * k), resizeHeight: Math.round(image.height * k), resizeQuality: 'high' })
      if (gl.isContextLost()) return
      gl.bindTexture(gl.TEXTURE_2D, to.tex)
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image)
      gl.generateMipmap(gl.TEXTURE_2D)
      to.size = [image.width, image.height, 1]
      image.close()
    } catch {
      this.o.trouble(t(`${name} could not be opened`, `${name} açılamadı`))
    }
  }

  /** Video ya da kamera. Görüntü sayfada değil dokuda durur: masaüstü simgelerinin arkasında ayrı bir
   *  video katmanı açılmaz, shader nasıl görünüyorsa o da öyle görünür. */
  private film(c: Channel, open: (v: HTMLVideoElement) => () => void): Feed {
    const { gl } = this
    const camera = c.kind === 'webcam'
    const tex = this.dot()
    tex.mips = false
    const v = document.createElement('video')
    v.crossOrigin = 'anonymous'
    v.loop = v.muted = v.playsInline = true
    v.preload = 'auto'
    let shut = camera ? () => {} : open(v)
    let [want, fresh, tried, gone] = [false, false, 0, false]
    const arrived = () => {
      fresh = true
      if (!gone) v.requestVideoFrameCallback(arrived)
    }
    v.requestVideoFrameCallback(arrived)
    const start = () => ((tried = performance.now()), v.play().catch(() => {}))
    const ready = camera
      ? Promise.resolve()
      : new Promise<void>((done) => {
          v.onloadeddata = () => ((fresh = true), done())
          v.onerror = () => {
            // Dosya yerindeyse sorun biçimidir.
            if (!gone) this.o.trouble(v.error?.code === MediaError.MEDIA_ERR_NETWORK ? t('The video could not be read', 'Video okunamadı') : t('Windows cannot play this video’s format; MP4 (H.264) and WebM always work', 'Windows bu videonun biçimini oynatamıyor; MP4 (H.264) ve WebM her zaman çalışır'))
            done()
          }
        })
    return {
      tex,
      ready,
      time: () => v.currentTime,
      rewind: () => camera || (v.currentTime = 0),
      tune: (volume, rate) => {
        v.volume = Math.min(1, volume)
        v.muted = !volume
        if (!camera) v.playbackRate = rate
      },
      play: (on) => {
        if (camera && on !== want) on ? (shut = open(v)) : shut()
        want = on
        if (on) start()
        else v.pause()
      },
      pull: () => {
        // Sistem kendiliğinden durdurduysa (uyku, ses aygıtının değişmesi) yeniden başlar.
        if (want && v.paused && performance.now() - tried > 1500) start()
        if (!fresh || v.readyState < 2) return false
        fresh = false
        gl.bindTexture(gl.TEXTURE_2D, tex.tex)
        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, c.flip)
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, v)
        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false)
        tex.size = [v.videoWidth, v.videoHeight, 1]
        if (c.filter === 'mipmap') gl.generateMipmap(gl.TEXTURE_2D)
        return true
      },
      free: () => {
        gone = true
        shut()
        v.pause()
        v.srcObject = null
        v.removeAttribute('src')
        v.load()
      },
    }
  }

  /** Müzik dosyası ya da mikrofon: tayfı ve dalgası dokuya yazılır. */
  private heard(c: Channel): Feed {
    const { gl } = this
    const tex = texture(gl, gl.TEXTURE_2D, [512, 2, 1])
    this.sound(tex, null)
    const { ctx, gain } = this.speaker
    gain.gain.value = this.volume
    const ear = ctx.createAnalyser()
    ear.fftSize = 2048
    const [freq, wave, d] = [new Uint8Array(1024), new Uint8Array(2048), new Uint8Array(1024)]
    const pull = () => {
      ear.getByteFrequencyData(freq)
      ear.getByteTimeDomainData(wave)
      d.set(freq.subarray(0, 512))
      d.set(wave.subarray(0, 512), 512)
      this.sound(tex, d)
      return true
    }
    if (c.kind === 'mic') {
      let stream: MediaStream | null = null
      let want = false
      const stop = () => (stream?.getTracks().forEach((x) => x.stop()), (stream = null))
      const play = (on: boolean) => {
        if (on === want) return
        want = on
        if (!on) return void stop()
        navigator.mediaDevices.getUserMedia({ audio: true }).then(
          (s) => {
            if (!want) return s.getTracks().forEach((x) => x.stop())
            stream = s
            ctx.createMediaStreamSource(s).connect(ear)
          },
          () => this.o.trouble(t('The microphone could not be opened', 'Mikrofon açılamadı')),
        )
      }
      return { tex, pull, play, free: stop }
    }
    const url = this.o.url(c.arg)
    if (!url) {
      this.o.trouble(t(`${c.arg || 'The music'} is not there; choose the file again`, `${c.arg || 'Müzik'} yerinde yok; dosyayı yeniden seç`))
      return { tex }
    }
    const a = new Audio()
    a.crossOrigin = 'anonymous'
    a.loop = true
    a.src = url
    a.onerror = () => a.src && this.o.trouble(t(`${c.arg} could not be played`, `${c.arg} çalınamadı`))
    ctx.createMediaElementSource(a).connect(ear)
    ear.connect(gain)
    return { tex, pull, time: () => a.currentTime, rewind: () => (a.currentTime = 0), play: (on) => (on ? void a.play().catch(() => {}) : a.pause()), free: () => ((a.onerror = null), a.pause(), a.removeAttribute('src'), a.load()) }
  }
}
