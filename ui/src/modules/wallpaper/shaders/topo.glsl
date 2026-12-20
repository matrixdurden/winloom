// ad: Topography
// ad.tr: Topografya
// param line "Lines" "Çizgiler": @accent
// param ground "Ground" "Zemin": @back
// param density "Line density" "Çizgi sıklığı": 1.0 [0.4, 2.5]
// param speed "Speed" "Hız": 1.0 [0, 4]
// param relief "Relief" "Kabartma": 0.6 [0, 1]
// param mouse "Follow the mouse" "Fareye tepki": on
// param music "Follow the music" "Müziğe tepki": 0.0 [0, 1]
//
// Yavaşça değişen bir arazinin eşyükselti haritası. Her beşinci çizgi kalın. Fare altında bir tepe yükselir.

float hash(vec3 p) {
    p = fract(p * 0.1031 + 0.13735);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}

float noise(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    vec2 e = vec2(0, 1);
    return mix(mix(mix(hash(i), hash(i + e.yxx), f.x), mix(hash(i + e.xyx), hash(i + e.yyx), f.x), f.y),
               mix(mix(hash(i + e.xxy), hash(i + e.yxy), f.x), mix(hash(i + e.xyy), hash(i + e.yyy), f.x), f.y), f.z);
}

float bass = 0.0;

float land(vec2 p) {
    float t = iTime * 0.025 * speed;
    float h = noise(vec3(p * 1.5 + 3.0, t)) * 0.62 + noise(vec3(p * 3.1 + 11.0, t * 1.4)) * 0.27 + noise(vec3(p * 6.4, t * 1.8)) * 0.11;
    if (iMouse.x > 0.0 && mouse > 0.5) {
        vec2 m = p - (iMouse.xy - 0.5 * iResolution.xy) / iResolution.y;
        h += 0.22 * exp(-dot(m, m) * 22.0);
    }
    return h + bass * 0.25 * exp(-dot(p, p) * 3.0);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    if (music > 0.0) bass = pow(texture(iAudio, vec2(0.012, 0.25)).r, 2.0) * music;
    const float e = 0.003;
    float h = land(uv);
    vec2 d = vec2(land(uv + vec2(e, 0.0)) - h, land(uv + vec2(0.0, e)) - h) / e;

    float n = 26.0 * density;
    float v = h * n;
    // Çizgi kalınlığı eğimden bağımsız: değeri, pikseldeki değişimine böl.
    float w = max(length(d) * n / iResolution.y, 1e-4);
    float near = abs(fract(v + 0.5) - 0.5) / w;
    float major = step(mod(floor(v + 0.5), 5.0), 0.5);
    float scale = iResolution.y / 1080.0;
    float ink = smoothstep(mix(0.75, 1.35, major) * scale + 0.6, mix(0.75, 1.35, major) * scale - 0.4, near) * mix(0.38, 0.95, major);
    // Düz yerde çizgiler yığılmasın.
    ink *= smoothstep(0.0, 0.25, length(d));

    float band = floor(v) / n;
    float light = dot(normalize(vec3(-d * 0.55, 1.0)), normalize(vec3(-0.5, 0.6, 0.75)));
    vec3 col = ground * mix(1.0, 0.72 + 0.62 * light, relief);
    col = mix(col, line, (band - 0.35) * 0.30 * relief);
    col = mix(col, line, ink);
    col *= 1.0 - 0.12 * dot(uv, uv);
    fragColor = vec4(col + (hash(vec3(fragCoord, 1.0)) - 0.5) / 200.0, 1.0);
}
