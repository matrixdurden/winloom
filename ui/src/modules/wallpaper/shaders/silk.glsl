// ad: Silk
// ad.tr: İpek
// param tone1 "Colour" "Renk": #c2185b
// param tone2 "Second colour" "İkinci renk": #2b1a6b
// param shine "Sheen" "Parlaklık": 1.0 [0, 2]
// param speed "Speed" "Hız": 1.0 [0, 3]
// param density "Folds" "Kıvrım": 1.0 [0.5, 2]
// param mouse "Follow the mouse" "Fareye tepki": on
// param music "Follow the music" "Müziğe tepki": 0.0 [0, 1]
//
// Yavaşça dalgalanan ipek kumaş. Yükseklik alanı kendi üstüne bükülen sinüslerden; ışık, alanın eğiminden
// hesaplanır: kıvrım sırtları parlar, aralar derinleşir. Fare kumaşı içeri bastırır.

float lift = 0.0;

float height(vec2 p) {
    float t = iTime * 0.12 * speed;
    vec2 q = p * 1.5 * density;
    q += 0.55 * vec2(sin(q.y * 1.1 + t), cos(q.x * 0.9 - t * 0.8));
    q += 0.33 * vec2(sin(q.y * 2.3 - t * 1.3 + 1.0), cos(q.x * 1.9 + t * 1.1));
    q += 0.17 * vec2(sin(q.y * 4.1 + t * 1.7), cos(q.x * 3.7 - t * 1.5 + 2.0));
    float h = sin(q.x * 2.4 + q.y * 1.3) * 0.5 + 0.28 * sin(q.x * 4.6 - q.y * 2.9 + t) + 0.12 * sin(q.x * 9.0 + q.y * 5.0 - t * 2.0);
    if (iMouse.x > 0.0 && mouse > 0.5) {
        vec2 m = (iMouse.xy - 0.5 * iResolution.xy) / iResolution.y;
        h -= 0.9 * exp(-dot(p - m, p - m) * 26.0);
    }
    return h * (1.0 + lift);
}

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031 + 0.13735);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    if (music > 0.0) {
        float b = texture(iAudio, vec2(0.012, 0.25)).r;
        lift = b * b * music * 0.6;
    }
    const float e = 0.004;
    float h = height(uv);
    vec2 d = vec2(height(uv + vec2(e, 0.0)) - h, height(uv + vec2(0.0, e)) - h) / e;
    vec3 n = normalize(vec3(-d * 0.30, 1.0));
    vec3 l = normalize(vec3(-0.45, 0.60, 0.65));
    float dif = max(dot(n, l), 0.0);
    // Kumaşın parıltısı ipliğe dik yönde uzar: yansıma bir yönde yumuşak, ötekinde dar.
    vec3 half_ = normalize(l + vec3(0.0, 0.0, 1.0));
    float th = dot(normalize(vec3(1.0, 0.35, d.x * 0.2)), half_);
    float sheen = pow(max(1.0 - th * th, 0.0), 14.0) * pow(max(dot(n, half_), 0.0), 18.0);
    float rim = pow(1.0 - n.z, 2.0);

    vec3 base = mix(tone2, tone1, smoothstep(-0.8, 0.9, h + 0.25 * sin(uv.x * 1.3 + uv.y)));
    base *= base; // sRGB → doğrusal, kabaca
    vec3 col = base * (0.10 + 1.05 * dif * dif) + base * rim * 0.9;
    col += mix(base, vec3(1.0), 0.55) * sheen * 0.55 * shine;
    col *= 0.55 + 0.45 * smoothstep(-1.0, 0.3, h);
    col *= 1.0 - 0.25 * dot(uv, uv);
    col = sqrt(1.0 - exp(-col * 1.8));
    col += (hash(fragCoord + fract(iTime) * 37.0) - 0.5) / 140.0;
    fragColor = vec4(col, 1.0);
}
