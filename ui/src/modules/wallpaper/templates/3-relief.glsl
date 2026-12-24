// ad: Picture in 3D
// ad.tr: 3B resim
// iChannel0: texture tiles
// param depth "Depth" "Derinlik": 0.5 [0, 1]
// param turn "Turning" "Dönüş": 1.0 [0, 3]

// Resmin parlak yerleri yükselir. Kendi resmin için iChannel0 kutusuna tıkla.
float height(vec2 p) {
    vec2 s = iChannelResolution[0].xy;
    vec2 uv = p / vec2(s.x / s.y, 1.0) + 0.5;
    return dot(textureLod(iChannel0, uv, 2.5).rgb, vec3(0.3, 0.59, 0.11)) * 0.22 * depth;
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 q = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    vec2 a = 0.35 * vec2(sin(iTime * 0.3 * turn), cos(iTime * 0.23 * turn));
    if (iMouse.x > 0.0) a = (iMouse.xy / iResolution.xy - 0.5) * vec2(1.4, 1.0);

    vec3 ro = vec3(sin(a.x) * 0.95, sin(a.y) * 0.95, 0.95);
    vec3 f = normalize(-ro), r = normalize(cross(f, vec3(0, 1, 0))), u = cross(r, f);
    vec3 rd = normalize(f * 1.45 + r * q.x + u * q.y);

    // En yüksek yerden tabana kadar adım adım in, yüzeyi geçince araya bak.
    float top = 0.23 * depth, t = (top - ro.z) / rd.z, dt = -(top + 0.001) / rd.z / 48.0, was = 0.0;
    for (int i = 0; i < 48; i++) {
        vec3 p = ro + rd * t;
        float over = p.z - height(p.xy);
        if (over < 0.0) { t -= dt * over / (over - was); break; }
        was = over;
        t += dt;
    }
    vec3 p = ro + rd * t;
    vec2 e = vec2(0.004, 0.0), s = iChannelResolution[0].xy;
    vec3 n = normalize(vec3(height(p.xy - e) - height(p.xy + e), height(p.xy - e.yx) - height(p.xy + e.yx), 2.0 * e.x));
    vec3 l = normalize(vec3(-0.5, 0.7, 0.8));
    vec3 col = texture(iChannel0, p.xy / vec2(s.x / s.y, 1.0) + 0.5).rgb;
    col *= 0.35 + 0.85 * max(dot(n, l), 0.0);
    col += 0.25 * pow(max(dot(reflect(rd, n), l), 0.0), 30.0);
    fragColor = vec4(col, 1.0);
}
