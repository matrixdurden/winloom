// ad: Kilim
// ad.tr: Kilim
// param ground "Ground" "Zemin": @back
// param first "First colour" "Birinci renk": @accent
// param second "Second colour" "İkinci renk": @vpn
// param third "Third colour" "Üçüncü renk": @dpi
// param size "Pattern size" "Desen boyu": 1.0 [0.5, 2]
// param speed "Speed" "Hız": 1.0 [0, 4]
// param mouse "Follow the mouse" "Fareye tepki": on
//
// Dokunan bir kilim: basamaklı baklavalar, göz ve koçboynuzu motifleri, aralarında ince su kuşakları.
// Desen ilmek ilmek hesaplanır; renkler uzaktan gelen bir dalgayla ağır ağır yer değiştirir. Her ilmek
// çözgü ve atkıyla gölgelenir, fare geçtiği yerdeki ilmekleri kabartır.

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031 + 0.13735);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

const vec2 TILE = vec2(48.0, 40.0);

// İlmeğin rengi: 0 zemin, 1..3 renkler.
int motif(vec2 c, float phase) {
    float row = floor(c.y / TILE.y);
    vec2 p = mod(c + vec2(mod(row, 2.0) * TILE.x * 0.5, 0.0), TILE) - TILE * 0.5;
    vec2 a = abs(p + 0.5);
    // Kuşak: sıralar arasında testere dişi su yolu.
    float edge = TILE.y * 0.5 - a.y;
    if (edge < 1.0) return 1;
    if (edge < 4.0) return abs(mod(c.x, 6.0) - 3.0) < edge - 0.5 ? 3 : 0;
    // Basamaklı baklava: ikişer ilmeklik basamaklar.
    vec2 s = floor(a / 2.0);
    float d = s.x * 0.72 + s.y;
    int ring = int(floor(d / 1.6));
    if (d > 11.0) {
        // Baklavaların arasındaki koçboynuzu.
        vec2 q = vec2(TILE.x * 0.5 - a.x, a.y);
        if (q.x < 1.0 && q.y < 9.0) return 2;
        if (q.y >= 5.0 && q.y < 7.0 && q.x < 6.0) return 2;
        if (q.x >= 4.0 && q.x < 6.0 && q.y >= 2.0 && q.y < 7.0) return 2;
        return 0;
    }
    if (ring == 0) return 2;
    int k = (ring + int(phase)) % 4;
    return k;
}

vec3 dye(int k) {
    return k == 0 ? ground : k == 1 ? first : k == 2 ? second : third;
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float knots = 150.0 / size;
    vec2 g = uv * knots * vec2(1.0, 0.94) + TILE * vec2(0.5, 0.5);
    vec2 c = floor(g), f = fract(g);

    // Dalga: bütün bir motif birlikte renk değiştirir, sırası ilmek ilmek.
    float t = iTime * 0.035 * speed;
    float row = floor(c.y / TILE.y);
    vec2 tile = vec2(floor((c.x + mod(row, 2.0) * TILE.x * 0.5) / TILE.x), row);
    float wave = t + hash(tile + 3.0) * 3.0;
    float inside = fract(wave), step_ = floor(wave);
    float order = hash(c * 0.37 + 1.0) * 0.5 + 0.5 * fract(c.y / TILE.y);
    float change = smoothstep(0.82, 1.0, inside);
    vec3 col = dye(motif(c, mod(step_ + (order < change ? 1.0 : 0.0), 4.0)));

    // Yün: her ilmek boyayı biraz farklı tutar.
    col *= 0.90 + 0.16 * hash(c + 17.0) + 0.05 * sin(c.y * 0.9);
    // Atkı çözgünün üstünden ve altından geçer: ilmek yatayda bombeli, kenarları koyu.
    float over = mod(c.x + c.y, 2.0);
    float bulge = sin(f.y * 3.14159) * (0.72 + 0.28 * sin(f.x * 3.14159));
    float lift = 0.0;
    if (iMouse.x > 0.0 && mouse > 0.5) {
        vec2 m = uv - (iMouse.xy - 0.5 * iResolution.xy) / iResolution.y;
        lift = exp(-dot(m, m) * 30.0);
    }
    col *= mix(0.66, 1.06 + 0.22 * lift, pow(bulge, 0.6)) * (0.97 + 0.05 * over);
    col += col * (hash(fragCoord) - 0.5) * 0.10;

    // Pencereden vuran ışık, çok yavaş gezinir.
    float sun = dot(uv, normalize(vec2(0.8, -0.6))) + 0.35 * sin(iTime * 0.04 * speed);
    col *= 0.80 + 0.30 * exp(-sun * sun * 5.0);
    col *= 1.0 - 0.16 * dot(uv, uv);
    fragColor = vec4(col, 1.0);
}
