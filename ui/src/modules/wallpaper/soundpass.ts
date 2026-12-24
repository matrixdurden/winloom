// `mainSound`: sesi ekran kartı üretir. Parçalar hâlinde hesaplanır, çalma anından biraz önce sıraya konur.
import type { Speaker } from './channels'
import type { At } from './gl'

const [W, H] = [512, 128]

export class SoundPass {
  private tex: WebGLTexture
  private fbo: WebGLFramebuffer
  private playing: AudioBufferSourceNode[] = []
  /** Sıradaki parçanın ilk örneği ve sesin 0. anının `ctx` saatindeki yeri. */
  private next = 0
  private zero = 0

  constructor(
    private gl: WebGL2RenderingContext,
    private prog: { program: WebGLProgram; at: At },
    private speaker: Speaker,
  ) {
    this.tex = gl.createTexture()!
    this.fbo = gl.createFramebuffer()!
    gl.bindTexture(gl.TEXTURE_2D, this.tex)
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA32F, W, H)
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo)
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.tex, 0)
  }

  /** Görüntünün anına oturtur. */
  seek(time: number) {
    this.stop()
    const { ctx } = this.speaker
    this.next = Math.max(0, Math.round(time * ctx.sampleRate))
    this.zero = ctx.currentTime + 0.08 - time
  }

  stop() {
    this.playing.forEach((s) => s.stop())
    this.playing = []
  }

  /** Karede en çok bir parça: çizim takılmasın. `bind`: kanallar ve tekdüze değerler. */
  fill(time: number, bind: () => void) {
    const { gl, prog, speaker } = this
    const { ctx, gain } = speaker
    if (ctx.state !== 'running') return
    if (Math.abs(ctx.currentTime - this.zero - time) > 0.4) this.seek(time)
    if (this.next / ctx.sampleRate + this.zero > ctx.currentTime + 1.2) return
    gl.useProgram(prog.program)
    bind()
    gl.uniform1i(prog.at('winloomSample'), this.next)
    gl.uniform1f(prog.at('iSampleRate'), ctx.sampleRate)
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo)
    gl.viewport(0, 0, W, H)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    const px = new Float32Array(W * H * 4)
    gl.readPixels(0, 0, W, H, gl.RGBA, gl.FLOAT, px)
    const b = ctx.createBuffer(2, W * H, ctx.sampleRate)
    for (const side of [0, 1]) {
      const d = b.getChannelData(side)
      for (let i = 0; i < d.length; i++) d[i] = Math.max(-1, Math.min(1, px[i * 4 + side] || 0))
    }
    const s = ctx.createBufferSource()
    s.buffer = b
    s.connect(gain)
    const at = this.zero + this.next / ctx.sampleRate
    s.start(Math.max(at, ctx.currentTime), Math.max(0, ctx.currentTime - at))
    s.onended = () => (this.playing = this.playing.filter((x) => x !== s))
    this.playing.push(s)
    this.next += W * H
  }
}
