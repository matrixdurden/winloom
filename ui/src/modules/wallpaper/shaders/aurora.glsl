// ad: Aurora
// ad.tr: Kutup ışığı
// param low "Lower colour" "Alt renk": #38ffb2
// param high "Upper colour" "Üst renk": #8a4dff
// param speed "Speed" "Hız": 1.0 [0, 3]
// param density "Strength" "Yoğunluk": 1.0 [0.3, 2]
// param stars "Stars" "Yıldız": 1.0 [0, 2]
// param music "Follow the music" "Müziğe tepki": 0.0 [0, 1]
//
// Karlı dağların ve donmuş bir gölün üstünde kıvrılan ışık perdeleri. Her perde, alt kenarı gürültüyle
// kıvrılan ve yukarı doğru sönen dikey ışınlardan oluşur; göl aynı gökyüzünü dalgalı yansıtır.

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031 + 0.13735);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

float ridge(float x) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) {
        s += a * (1.0 - abs(noise(vec2(x, float(i) * 7.3)) * 2.0 - 1.0));
        x = x * 2.1 + 3.7;
        a *= 0.5;
    }
    return s;
}

vec3 sky(vec2 p, float bass) {
    vec3 col = mix(vec3(0.020, 0.050, 0.090), vec3(0.006, 0.010, 0.030), smoothstep(-0.2, 0.6, p.y));
    vec2 g = p * 85.0;
    vec2 id = floor(g);
    float h = hash(id);
    vec2 at = vec2(hash(id + 7.7), hash(id + 31.1)) * 0.6 + 0.2;
    float tw = 0.6 + 0.4 * sin(iTime * (0.6 + h * 2.0) + h * 90.0);
    col += step(0.94, h) * smoothstep(0.06 + 1.6 * fract(h * 331.0) * 0.07, 0.02, length(fract(g) - at)) * tw * stars * smoothstep(-0.15, 0.2, p.y);

    float t = iTime * 0.05 * speed;
    for (int i = 0; i < 4; i++) {
        float k = float(i);
        float x = p.x * (0.9 + k * 0.22) + k * 5.1;
        float fold = noise(vec2(x * 1.3 + t * 1.7, t + k)) - 0.5;
        float base = -0.06 + k * 0.075 + 0.34 * fold + 0.05 * sin(x * 5.0 + t * 4.0 + k);
        float y = p.y - base;
        // Işınlar: perdenin kıvrımıyla birlikte kayan ince dikey çizgiler.
        float u = x * 9.0 + fold * 16.0;
        float ray = 0.35 + 0.45 * noise(vec2(u, t * 5.0 + k)) + 0.35 * noise(vec2(u * 4.3, t * 8.0 - k));
        float tall = 0.10 + 0.26 * ray * (1.0 + bass);
        float light = smoothstep(-0.008, 0.035, y) * exp(-max(y, 0.0) / tall);
        float where = smoothstep(0.18, 0.62, noise(vec2(x * 0.9 - t * 1.3, k * 3.1 + t * 0.7)));
        vec3 c = mix(low, high, smoothstep(0.0, 0.42, y + 0.05 * k));
        col += c * light * ray * where * density * (0.62 - 0.08 * k) * (1.0 + 1.2 * bass);
    }
    return col;
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float bass = 0.0;
    if (music > 0.0) {
        float b = (texture(iAudio, vec2(0.008, 0.25)).r + texture(iAudio, vec2(0.02, 0.25)).r) * 0.5;
        bass = b * b * music;
    }
    const float shore = -0.27;
    bool lake = uv.y < shore;
    vec2 p = uv;
    float deep = shore - uv.y;
    if (lake) {
        p.y = 2.0 * shore - uv.y;
        float wave = noise(vec2(uv.x * 9.0, deep * 60.0 + iTime * 0.35)) - 0.5;
        p += vec2(wave * 0.02, wave * 0.05) * smoothstep(0.0, 0.2, deep);
    }
    vec3 col = sky(p, bass);
    float px = 1.5 / iResolution.y;
    float far = shore + 0.015 + 0.20 * ridge(p.x * 1.1 + 2.0) * (0.55 + 0.45 * smoothstep(0.1, 0.7, abs(p.x)));
    float near = shore + 0.10 * ridge(p.x * 2.3 + 9.0) * smoothstep(0.15, 0.8, abs(p.x + 0.1));
    vec3 glow = mix(low, high, 0.3) * density;
    float snow = smoothstep(0.35, 1.0, (p.y - shore) / max(far - shore, 0.01)) * noise(p * vec2(34.0, 20.0));
    col = mix(col, vec3(0.012, 0.024, 0.042) + glow * (0.012 + 0.07 * snow), smoothstep(px, -px, p.y - far));
    col = mix(col, vec3(0.005, 0.010, 0.018) + glow * 0.006, smoothstep(px, -px, p.y - near));
    if (lake) col = col * mix(0.75, 0.45, smoothstep(0.0, 0.25, deep)) + vec3(0.004, 0.010, 0.016);
    col += glow * 0.05 * exp(-abs(uv.y - shore) * 45.0);
    col = 1.0 - exp(-col * 1.55);
    col += (hash(fragCoord + fract(iTime) * 61.0) - 0.5) / 160.0;
    fragColor = vec4(col, 1.0);
}
