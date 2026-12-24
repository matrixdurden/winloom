// ad: 3D scene
// ad.tr: 3B sahne
// param tint "Colour" "Renk": @accent
// param ground "Ground" "Zemin": #3a4152
// param turn "Turning" "Dönüş": 1.0 [0, 4]

//--- common
// Şekiller: noktanın yüzeye uzaklığı. Birleştir: min(a, b), kes: max(a, -b), yumuşak birleştir: blend.
float sphere(vec3 p, float r) { return length(p) - r; }
float box(vec3 p, vec3 b, float r) { vec3 q = abs(p) - b + r; return length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0) - r; }
float torus(vec3 p, vec2 t) { return length(vec2(length(p.xz) - t.x, p.y)) - t.y; }
float capsule(vec3 p, vec3 a, vec3 b, float r) { vec3 q = p - a, s = b - a; return length(q - s * clamp(dot(q, s) / dot(s, s), 0.0, 1.0)) - r; }
float blend(float a, float b, float k) { float h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
mat2 rot(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }

// Hedefe bakan kamera; q: ekran noktası, zoom: büyütme.
vec3 camera(vec3 from, vec3 to, vec2 q, float zoom) {
    vec3 f = normalize(to - from), r = normalize(cross(f, vec3(0, 1, 0))), u = cross(r, f);
    return normalize(f * zoom + r * q.x + u * q.y);
}

//--- image
// Sahne: x uzaklık, y malzeme (0 zemin, 1 renkli, 2 beyaz).
vec2 map(vec3 p) {
    vec2 d = vec2(p.y, 0.0);
    vec3 q = p - vec3(0.0, 0.95, 0.0);
    q.xz *= rot(iTime * 0.4 * turn);
    q.xy *= rot(0.5);
    float cube = max(box(q, vec3(0.6), 0.06), -sphere(q, 0.74));
    if (cube < d.x) d = vec2(cube, 1.0);
    float core = sphere(q, 0.36 + 0.03 * sin(iTime * 2.0));
    if (core < d.x) d = vec2(core, 2.0);
    float ring = torus(p - vec3(0.0, 0.07, 0.0), vec2(1.5, 0.07));
    if (ring < d.x) d = vec2(ring, 2.0);
    return d;
}

vec3 normal(vec3 p) {
    const vec2 e = vec2(1, -1) * 0.0008;
    return normalize(e.xyy * map(p + e.xyy).x + e.yyx * map(p + e.yyx).x + e.yxy * map(p + e.yxy).x + e.xxx * map(p + e.xxx).x);
}

float shadow(vec3 p, vec3 l) {
    float s = 1.0, t = 0.03;
    for (int i = 0; i < 28 && t < 5.0; i++) {
        float d = map(p + l * t).x;
        s = min(s, 10.0 * d / t);
        if (s < 0.01) break;
        t += clamp(d, 0.03, 0.3);
    }
    return clamp(s, 0.0, 1.0);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 q = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    // Kamera fareyle sahnenin çevresinde döner.
    vec2 m = iMouse.x > 0.0 ? iMouse.xy / iResolution.xy : vec2(0.5 + 0.05 * iTime * turn, 0.45);
    float a = 6.2831 * m.x;
    vec3 ro = vec3(4.0 * sin(a), 0.6 + 3.0 * m.y, 4.0 * cos(a));
    vec3 rd = camera(ro, vec3(0.0, 0.7, 0.0), q, 1.7);

    vec3 sky = mix(vec3(0.62, 0.7, 0.82), vec3(0.2, 0.28, 0.45), clamp(rd.y * 1.5, 0.0, 1.0));
    vec3 col = sky;
    float t = 0.5;
    vec2 d = vec2(0.0);
    for (int i = 0; i < 90 && t < 24.0; i++) {
        d = map(ro + rd * t);
        if (d.x < 0.0006 * t) break;
        t += d.x;
    }
    if (t < 24.0) {
        vec3 p = ro + rd * t, n = normal(p), l = normalize(vec3(0.6, 0.8, 0.35));
        vec3 body = d.y < 0.5 ? ground * (0.85 + 0.15 * mod(floor(p.x) + floor(p.z), 2.0)) : d.y < 1.5 ? tint : vec3(0.95);
        float sun = max(dot(n, l), 0.0) * shadow(p + n * 0.002, l);
        float near = clamp(map(p + n * 0.15).x / 0.15, 0.0, 1.0);
        col = body * (sun * vec3(1.25, 1.15, 1.0) + (0.5 + 0.5 * n.y) * vec3(0.32, 0.38, 0.5) * near);
        col += 0.4 * sun * pow(max(dot(reflect(rd, n), l), 0.0), 40.0);
        col = mix(col, sky, smoothstep(8.0, 24.0, t));
    }
    fragColor = vec4(pow(col, vec3(0.85)), 1.0);
}
