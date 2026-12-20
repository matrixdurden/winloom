// ad: Galaxy
// ad.tr: Gökada
// param core "Core" "Çekirdek": #ffd2a0
// param arms "Arms" "Kollar": #5f7dff
// param gas "Gas" "Gaz": #ff4f9a
// param speed "Speed" "Hız": 1.0 [0, 4]
// param density "Stars" "Yıldız": 1.0 [0.3, 2]
// param mouse "Follow the mouse" "Fareye tepki": on
// param music "Follow the music" "Müziğe tepki": 0.0 [0, 1]
//
// Eğik duran, ağır ağır dönen bir sarmal gökada. Kollar logaritmik sarmal; toz şeritleri ve gaz bulutları
// kollara sarılan gürültüden. Öndeki yıldızlar üç derinlikte, fareyle hafifçe kayar.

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

float fbm(vec2 p) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 5; i++) {
        s += a * noise(p);
        p = mat2(1.6, 1.2, -1.2, 1.6) * p + 9.1;
        a *= 0.5;
    }
    return s;
}

vec3 starfield(vec2 p, float scale, float amount) {
    vec2 g = p * scale, id = floor(g), f = fract(g) - 0.5;
    float h = hash(id);
    if (h > amount) return vec3(0.0);
    vec2 c = (vec2(hash(id + 5.0), hash(id + 9.0)) - 0.5) * 0.7;
    float d = length(f - c), big = hash(id + 2.0);
    float tw = 0.75 + 0.25 * sin(iTime * (0.5 + big) + h * 600.0);
    vec3 tint = mix(vec3(1.0, 0.80, 0.62), vec3(0.70, 0.82, 1.0), hash(id + 7.0));
    return tint * (smoothstep(0.10 * big + 0.03, 0.0, d) + 0.012 * big / (d * d * 40.0 + 0.05) * smoothstep(0.5, 0.2, d)) * tw * (0.3 + big * big);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    vec2 m = iMouse.x > 0.0 && mouse > 0.5 ? iMouse.xy / iResolution.xy - 0.5 : vec2(0.0);
    float bass = music > 0.0 ? pow(texture(iAudio, vec2(0.012, 0.25)).r, 2.0) * music : 0.0;

    vec3 col = vec3(0.006, 0.007, 0.016);
    col += mix(arms, gas, fbm(uv * 1.3 + 4.0)) * 0.05 * pow(fbm(uv * 1.7 + 1.0), 2.0);
    col += starfield(uv + m * 0.010, 60.0, 0.10 * density) * 0.55;
    col += starfield(uv + m * 0.022 + 3.0, 28.0, 0.10 * density) * 0.9;

    // Gökadanın düzlemi: eğilip yassılaştırılır.
    vec2 p = uv - vec2(0.06, 0.02) + m * 0.016;
    p = mat2(0.906, 0.423, -0.423, 0.906) * p;
    vec2 q = vec2(p.x, p.y * 2.35) * 1.65;
    float r = length(q), a = atan(q.y, q.x);
    float turn = iTime * 0.012 * speed;
    float spin = a - 2.6 * log(r + 0.06) - turn * 6.2831853;
    vec2 w = vec2(cos(a - turn * 6.28 - 1.7 * log(r + 0.1)), sin(a - turn * 6.28 - 1.7 * log(r + 0.1))) * (r * 3.4 + 0.5);
    float cloud = fbm(w * 1.4), dust = fbm(w * 2.6 + 8.0);
    float arm = pow(0.5 + 0.5 * cos(spin * 2.0 + cloud * 2.2), 2.0);
    float disc = exp(-r * 2.5) * smoothstep(1.7, 0.3, r);
    vec3 body = mix(arms * arms, core * core, exp(-r * 3.4));
    vec3 light = body * disc * (0.22 + 2.4 * arm * cloud) * (1.0 + bass);
    light += gas * gas * disc * arm * smoothstep(0.52, 0.78, dust) * 1.7;
    light *= 1.0 - 0.80 * smoothstep(0.42, 0.72, dust) * smoothstep(0.08, 0.35, r) * (1.0 - arm * 0.45);
    // Kollardaki genç yıldızlar.
    vec2 s = w * 26.0;
    light += vec3(0.8, 0.9, 1.0) * step(0.965, hash(floor(s))) * smoothstep(0.45, 0.1, length(fract(s) - 0.5)) * disc * (0.3 + arm) * 1.5 * density;
    float nucleus = length(vec2(p.x, p.y * 1.5));
    light += core * core * (0.85 * exp(-nucleus * 15.0) + 0.16 * exp(-nucleus * 4.5)) * (1.0 + 1.4 * bass);
    col += light * 1.35;

    col += starfield(uv + m * 0.05 + 7.0, 9.0, 0.16 * density) * 1.3;
    col = sqrt(1.0 - exp(-col * 1.9));
    col *= 1.0 - 0.22 * dot(uv, uv);
    col += (hash(fragCoord + fract(iTime) * 71.0) - 0.5) / 140.0;
    fragColor = vec4(col, 1.0);
}
