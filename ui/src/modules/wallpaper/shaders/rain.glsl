// ad: Rainy window
// ad.tr: Yağmurlu cam
// param warm "Warm lights" "Sıcak ışıklar": #ffb061
// param cool "Cool lights" "Soğuk ışıklar": #4f8dff
// param density "Rain" "Yağmur": 1.0 [0.2, 2]
// param speed "Speed" "Hız": 1.0 [0.3, 2]
// param mist "Mist" "Buğu": 0.6 [0, 1]
// param real "Rain like outside" "Dışarıdaki kadar yağsın": off
//
// Gece, yağmurda bir pencere: camın ardında bulanık şehir ışıkları, camda süzülen damlalar. Damla arkasını
// ters ve net gösterir; ardında bıraktığı iz buğuyu siler. `real` açıkken miktar bulunduğun yerin havasından.

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031 + 0.13735);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

vec3 hash3(float n) {
    return fract(sin(vec3(n, n + 1.7, n + 4.1)) * vec3(43758.5453, 22578.1459, 19642.3490));
}

// Şehir: her ışık bulanıklıkla büyüyüp solan bir daire.
vec3 town(vec2 p, float blur) {
    vec3 col = mix(vec3(0.012, 0.014, 0.028), vec3(0.003, 0.004, 0.011), smoothstep(-0.3, 0.45, p.y));
    col += vec3(0.085, 0.040, 0.018) * exp(-abs(p.y + 0.12) * 6.0);
    for (int i = 0; i < 34; i++) {
        vec3 r = hash3(float(i) * 3.17);
        float near = float(i) / 34.0;
        vec2 c = vec2((r.x - 0.5) * 2.1, -0.30 + r.y * r.y * 0.62);
        // Öndekiler trafik: yavaşça geçer, arkadakiler durur.
        if (i > 25) c = vec2(mod(r.x * 2.4 + iTime * speed * (r.z - 0.5) * 0.07, 2.4) - 1.2, -0.31 + r.y * 0.07);
        float R = mix(0.012, 0.030, near) + blur * mix(0.030, 0.062, r.z);
        float d = length(p - c);
        float disc = smoothstep(R, R * 0.72, d) * (0.72 + 0.28 * smoothstep(0.4 * R, R, d));
        vec3 tint = mix(warm, cool, step(0.62, r.y + 0.25 * r.z - 0.1));
        if (i > 25) tint = r.z > 0.5 ? vec3(1.0, 0.16, 0.10) : vec3(1.0, 0.92, 0.78);
        float flick = 0.85 + 0.15 * sin(iTime * (0.5 + r.x) + r.y * 40.0);
        col += tint * tint * disc * flick * (0.05 + 0.012 / (R * 22.0 + 0.05)) * 3.2;
    }
    return col;
}

// Süzülen damlalar: (arkayı kaydırma, damla örtüsü, sildiği iz).
vec4 drops(vec2 p, float size, float amount, float seed) {
    vec2 g = vec2(size, size * 0.28);
    float col = floor(p.x * g.x);
    float shift = hash(vec2(col, seed));
    float t = iTime * speed * (0.035 + 0.05 * shift);
    float y = p.y * g.y + t * g.y + shift * 13.0;
    vec2 id = vec2(col, floor(y));
    vec2 f = vec2(fract(p.x * g.x) - 0.5, fract(y));
    float r = hash(id + seed);
    if (r > amount) return vec4(0.0);
    // Damla hücresinde duraksayıp hızlanarak iner.
    float ph = fract(iTime * speed * (0.10 + 0.10 * r) + r * 9.0);
    float fall = 0.86 - 0.72 * (ph - 0.16 * sin(ph * 12.566) * 0.8);
    float sway = (r - 0.5) * 0.5 + 0.07 * sin(f.y * 13.0 + r * 30.0) * (1.0 - 2.0 * abs(r - 0.5));
    vec2 q = vec2(f.x - sway, (f.y - fall) * g.x / g.y);
    q.y *= q.y > 0.0 ? 0.62 : 1.0;
    float rad = 0.13 + 0.13 * r * 1.5;
    float body = smoothstep(rad, rad * 0.55, length(q));
    float life = smoothstep(0.0, 0.06, ph) * smoothstep(1.0, 0.93, ph);
    float trail = smoothstep(rad * 0.85, rad * 0.3, abs(f.x - sway)) * smoothstep(fall, fall + 0.05, f.y) * smoothstep(0.98, 0.55, f.y);
    // İzde kalan boncuklar.
    vec2 b = vec2(f.x - sway, (fract(f.y * 9.0) - 0.5) / 9.0 * g.x / g.y);
    float bead = smoothstep(0.075, 0.03, length(b)) * trail * step(0.4, hash(vec2(floor(f.y * 9.0), r)));
    return vec4(q * body * life + b * bead * 1.4, max(body * life, bead), trail * life);
}

// Yerinde duran küçük damlacıklar.
vec3 specks(vec2 p, float amount) {
    vec2 id = floor(p * 46.0), f = fract(p * 46.0) - 0.5;
    float r = hash(id + 3.0);
    vec2 c = vec2(hash(id + 11.0), hash(id + 23.0)) - 0.5;
    float life = fract(r * 17.0 + iTime * 0.035 * speed);
    float m = smoothstep(0.20, 0.08, length(f - c * 0.5)) * step(r, amount * 0.45) * smoothstep(0.0, 0.1, life) * smoothstep(1.0, 0.5, life);
    return vec3((f - c * 0.5) * m, m);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float amount = density * 0.42;
    if (real > 0.5) amount *= iWeather.y * 1.6 + 0.08;
    vec4 a = drops(uv, 9.0, amount, 1.0);
    vec4 b = drops(uv * 1.0 + 3.3, 17.0, amount * 0.8, 5.0);
    vec3 s = specks(uv, density);
    float body = max(max(a.z, b.z), s.z);
    float wiped = max(max(a.w, b.w), body);
    vec2 bend = a.xy * 0.75 + b.xy * 0.5 + s.xy * 0.35;
    float blur = mix(0.35 + 0.65 * mist, 0.16, wiped);
    vec3 col = town(uv - bend * 0.9, blur);
    // Buğu: camın ışığı yayan sütlü katı.
    col = mix(col, col * 0.86 + vec3(0.006, 0.008, 0.013), mist * (1.0 - wiped));
    // Damlanın üst kenarı koyu, alt kenarı parlak.
    col *= 1.0 + body * clamp(-(a.y + b.y + s.y) * 3.2, -0.45, 0.8);
    col += vec3(0.5, 0.6, 0.8) * 0.05 * body;
    col *= 1.0 - 0.28 * dot(uv, uv);
    col = sqrt(1.0 - exp(-col * 1.7));
    col += (hash(fragCoord + fract(iTime) * 53.0) - 0.5) / 120.0;
    fragColor = vec4(col, 1.0);
}
