// ad: Night city
// ad.tr: Gece şehri
// param light "Windows" "Pencereler": #ffc27a
// param neon "Neon" "Neon": @accent
// param haze "Haze" "Sis": #2a2350
// param speed "Speed" "Hız": 1.0 [0, 4]
// param tall "Height" "Yükseklik": 1.0 [0.4, 1.8]
// param rain "Wet streets" "Islak sokaklar": 0.6 [0, 1]
// param mouse "Look with the mouse" "Fareyle bak": on
//
// Bitmeyen bir şehrin caddesinde ağır bir uçuş. Yapılar bir ızgarada durur; ışın ızgarayı hücre hücre geçer
// (DDA), her hücrede tek bir kutuya bakar. Islak yol aynı şehri bir kez daha, kısa bir ışınla yansıtır.

float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031 + 0.137);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

vec3 sky(vec3 d) {
    float up = max(d.y, 0.0);
    vec3 c = mix(haze * 1.15 + neon * 0.1, haze * 0.12, smoothstep(0.0, 0.55, up));
    vec2 s = d.xy / max(d.z, 0.1) * 90.0;
    float star = hash(floor(s));
    return c + step(0.992, star) * smoothstep(0.4, 0.1, length(fract(s) - 0.5)) * smoothstep(0.1, 0.5, up) * 0.6;
}

// Yolun ortası (x = 0) boş kalır; hücre 1 birim.
vec3 trace(vec3 ro, vec3 rd, int steps, out float dist) {
    vec2 cell = floor(ro.xz), dir = sign(rd.xz), inv = 1.0 / max(abs(rd.xz), 1e-4);
    vec2 side = (dir * (cell - ro.xz) + 0.5 * dir + 0.5) * inv;
    dist = 1e3;
    for (int i = 0; i < steps; i++) {
        float id = hash(cell);
        bool road = cell.x == 0.0 || cell.x == -1.0;
        float h = road ? 0.0 : (0.35 + 2.6 * id * id + 1.1 * smoothstep(1.0, 5.0, abs(cell.x + 0.5)) * hash(cell + 7.0)) * tall;
        vec3 mid = vec3(cell.x + 0.5, 0.5 * h, cell.y + 0.5), size = vec3(0.3 + 0.14 * hash(cell + 3.0), 0.5 * h, 0.3 + 0.14 * hash(cell + 5.0));
        vec3 m = 1.0 / rd, k = abs(m) * size, a = -m * (ro - mid) - k, b = -m * (ro - mid) + k;
        float near = max(max(a.x, a.y), a.z), far = min(min(b.x, b.y), b.z);
        if (h > 0.0 && near < far && near > 0.0) {
            dist = near;
            vec3 p = ro + rd * near;
            if (a.y >= max(a.x, a.z)) return haze * 0.12 + neon * 0.05;
            bool onX = a.x > a.z;
            float u = onX ? p.z : p.x;
            vec2 w = vec2(u * 16.0, p.y * 14.0), g = floor(w), f = fract(w) - 0.5;
            float blur = clamp(near * 0.14, 0.0, 1.0);
            float lit = step(0.62, hash(g + cell * 17.0 + (onX ? 0.0 : 91.0))) * (0.4 + 0.6 * hash(g + cell));
            float pane = smoothstep(0.36, 0.26, abs(f.x)) * smoothstep(0.34, 0.24, abs(f.y));
            float glow = mix(lit * pane, 0.13, blur);
            vec3 c = haze * (onX ? 0.13 : 0.08) + mix(light, neon, step(0.8, id)) * glow * 1.15;
            // Bazı çatıların kenarında neon şerit.
            c += step(0.55, hash(cell + 11.0)) * neon * smoothstep(0.035 + 0.01 * near, 0.0, h - p.y) * 1.4;
            return c;
        }
        if (min(side.x, side.y) > 40.0) break;
        if (side.x < side.y) { side.x += inv.x; cell.x += dir.x; }
        else { side.y += inv.y; cell.y += dir.y; }
    }
    return sky(rd);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 q = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float t = iTime * speed;
    vec2 look = vec2(0.16 * sin(t * 0.07), -0.1 + 0.05 * sin(t * 0.09));
    if (iMouse.x > 0.0 && mouse > 0.5) look += (iMouse.xy / iResolution.xy - 0.5) * vec2(0.7, 0.35);
    vec3 ro = vec3(0.25 * sin(t * 0.11), 0.95 + 0.2 * sin(t * 0.13), t * 0.35);
    vec3 f = normalize(vec3(sin(look.x), look.y, cos(look.x)));
    vec3 r = normalize(cross(vec3(0, 1, 0), f)), up = cross(f, r);
    vec3 rd = normalize(f * 1.15 + r * q.x + up * q.y);

    float d;
    vec3 c = trace(ro, rd, 44, d);
    float road = rd.y < 0.0 ? -ro.y / rd.y : 1e3;
    if (road < d) {
        d = road;
        vec3 p = ro + rd * d;
        float far;
        vec3 n = normalize(vec3((hash(floor(p.xz * 60.0)) - 0.5) * 0.03, 1.0, 0.0));
        vec3 seen = trace(p + vec3(0, 0.001, 0), reflect(rd, n), 14, far);
        float fres = 0.12 + 0.88 * pow(1.0 + rd.y, 4.0);
        c = haze * 0.09 + seen * fres * rain;
        // Arabalar: gidenler kırmızı, gelenler beyaz.
        float way = p.x > 0.0 ? 1.0 : -1.0, lane = abs(abs(p.x) - 0.45);
        float z = p.z * 0.7 - way * t * 0.9, id = hash(vec2(floor(z), way));
        float car = step(0.35, id) * smoothstep(0.16, 0.0, abs(fract(z) - 0.5)) * smoothstep(0.1, 0.0, abs(lane - 0.07));
        c += car * (way > 0.0 ? vec3(1.0, 0.16, 0.1) : vec3(1.0, 0.92, 0.75)) * 1.3;
        c += neon * 0.35 * smoothstep(0.03 + 0.004 * d, 0.0, abs(abs(p.x) - 0.95));
    }
    float fog = 1.0 - exp(-d * d * 0.009);
    c = mix(c, haze * 1.1 + neon * 0.1, d > 900.0 ? 0.0 : fog);
    c *= 1.0 - 0.3 * dot(q, q);
    fragColor = vec4(pow(max(c, 0.0), vec3(0.9)), 1.0);
}
