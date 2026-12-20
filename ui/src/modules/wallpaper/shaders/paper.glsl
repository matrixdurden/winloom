// ad: Paper
// ad.tr: Kâğıt
// param theme "Theme" "Tema": charcoal [charcoal/kömür, pine/çam, night/gece, coffee/kahve, ember/kor, own/kendi renklerim]
// param left "Left colour" "Sol renk": @raised
// param right "Right colour" "Sağ renk": @accent
// param speed "Breathing" "Nefes": 1.0 [0, 3]
// param grain "Film grain" "Film tanesi": 1.0 [0, 2]
//
// Kâğıt kesimi gibi üst üste binen katmanlar: solda iç içe yuvarlak dikdörtgenler, sağda yarım daireli bir
// pist. Her katman bir alttakine gölge düşürür; katman aralıkları çok yavaş soluk alır. Üstüne bir saat ve
// bir söz koymak için: Parçacıklar.

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031 + 0.13735);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float sdRBox(vec2 p, vec2 c, vec2 b, float r) {
    vec2 q = abs(p - c) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

// Pist: c merkezli yarım daire, sağa doğru sonsuz. İçeride negatif.
float sdTrack(vec2 p, vec2 c, float R) {
    vec2 q = p - c;
    return length(vec2(min(q.x, 0.0), q.y)) - R;
}

void colours(out vec3 a, out vec3 b) {
    int i = int(theme + 0.5);
    if (i == 1) { a = vec3(0.070, 0.085, 0.078); b = vec3(0.235, 0.345, 0.275); }
    else if (i == 2) { a = vec3(0.055, 0.070, 0.115); b = vec3(0.160, 0.205, 0.330); }
    else if (i == 3) { a = vec3(0.330, 0.255, 0.205); b = vec3(0.640, 0.530, 0.430); }
    else if (i == 4) { a = vec3(0.080, 0.078, 0.078); b = vec3(0.870, 0.300, 0.115); }
    else if (i == 5) { a = left; b = right; }
    else { a = vec3(0.075, 0.075, 0.077); b = vec3(0.135, 0.135, 0.140); }
}

// Bir katmanın tonu: k. basamak, basamak içinde f (0 iç kenar, 1 dış kenar). Üstteki katman iç kenara sıkı
// bir temas gölgesi ve daha geniş bir gölge düşürür; dış kenar ışığı yakalayıp incecik parlar.
float stepTone(float k, float f, float bw) {
    float contact = exp(-f * bw / 0.0055);
    float ambient = exp(-f * bw / 0.022);
    float rim = exp(-(1.0 - f) * bw / 0.0025);
    return (1.0 + 0.045 * k + 0.03 * f) * (1.0 - 0.42 * contact - 0.22 * ambient) + 0.06 * rim;
}

// Katman yığını: u çekirdek kenarından dışa mesafe. Basamak kenarları piksel örtüsüne göre yumuşatılır.
vec3 stack(float u, vec3 base, float bw, float px) {
    float k = floor(u / bw), f = fract(u / bw);
    float v, next, prev, toNext, toPrev;
    float core = 1.06;
    if (u < 0.0) {
        v = core + 0.06 * exp(u / 0.0025); next = stepTone(0.0, 0.0, bw); prev = v;
        toNext = -u; toPrev = bw;
    } else {
        v = stepTone(k, f, bw);
        next = stepTone(k + 1.0, 0.0, bw);
        prev = k == 0.0 ? core + 0.06 : stepTone(k - 1.0, 1.0, bw);
        toNext = (1.0 - f) * bw; toPrev = f * bw;
    }
    v = mix(next, v, clamp(toNext / px + 0.5, 0.0, 1.0));
    v = mix(prev, v, clamp(toPrev / px + 0.5, 0.0, 1.0));
    return base * v;
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    float aspect = iResolution.x / iResolution.y;
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    vec3 a, b;
    colours(a, b);
    float t = iTime * 0.13 * speed;
    float px = 1.0 / iResolution.y;
    float bwA = 0.05 + 0.006 * sin(t), bwB = 0.05 + 0.006 * sin(t * 0.8 + 2.0);

    float dA = sdRBox(uv, vec2(-0.30 * aspect, 0.02 + 0.006 * sin(t * 0.7)), vec2(0.11, 0.065), 0.04);
    vec3 col = stack(dA, a, bwA, px);
    const float R = 0.40;
    float dB = sdTrack(uv, vec2(0.07 * aspect + 0.008 * sin(t * 0.6 + 1.0), 0.0), R);
    vec3 over = stack(R - 0.09 + dB, b, bwB, px);
    float out_ = max(dB, 0.0);
    col *= 1.0 - 0.45 * exp(-out_ / 0.012) - 0.35 * exp(-out_ / 0.06);
    col = mix(col, over, clamp(-dB / px + 0.5, 0.0, 1.0));

    col *= 1.0 + 0.10 * (uv.y - uv.x * 0.5);
    col *= 1.0 - 0.22 * dot(uv, uv);
    col += (hash12(fragCoord) - 0.5) * 0.03 * grain;
    fragColor = vec4(col, 1.0);
}
