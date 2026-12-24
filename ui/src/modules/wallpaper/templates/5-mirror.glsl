// ad: Mirror in the sky
// ad.tr: Gökteki ayna
// iChannel0: cubemap sunset
// param turn "Turning" "Dönüş": 1.0 [0, 4]
// param glass "Glass" "Cam": 0.0 [0, 1]

// Çevre bir küp haritası: hazırlardan birini ya da kendi 360° fotoğrafını seç.
mat2 rot(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }

float map(vec3 p) {
    p.xz *= rot(iTime * 0.25 * turn);
    p.xy *= rot(iTime * 0.17 * turn);
    // Üç kez dolanan düğüm.
    float a = atan(p.z, p.x);
    vec2 q = vec2(length(p.xz) - 1.0, p.y);
    q *= rot(a * 1.5);
    q.x = abs(q.x) - 0.36;
    return (length(q) - 0.21) * 0.7;
}

vec3 normal(vec3 p) {
    const vec2 e = vec2(1, -1) * 0.001;
    return normalize(e.xyy * map(p + e.xyy) + e.yyx * map(p + e.yyx) + e.yxy * map(p + e.yxy) + e.xxx * map(p + e.xxx));
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 q = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    vec2 m = iMouse.x > 0.0 ? iMouse.xy / iResolution.xy - 0.5 : vec2(0.03 * iTime * turn, 0.05);
    vec3 ro = 4.3 * vec3(sin(m.x * 4.0), 0.9 * m.y, cos(m.x * 4.0));
    vec3 f = normalize(-ro), r = normalize(cross(f, vec3(0, 1, 0))), u = cross(r, f);
    vec3 rd = normalize(f * 1.6 + r * q.x + u * q.y);

    vec3 col = texture(iChannel0, rd).rgb;
    float t = 2.2, d = 1.0;
    for (int i = 0; i < 110 && t < 6.5; i++) {
        d = map(ro + rd * t);
        if (d < 0.0006 * t) break;
        t += d;
    }
    if (d < 0.004) {
        vec3 n = normal(ro + rd * t);
        float fres = 0.08 + 0.92 * pow(1.0 - max(dot(n, -rd), 0.0), 5.0);
        vec3 mirror = texture(iChannel0, reflect(rd, n)).rgb;
        vec3 through = texture(iChannel0, refract(rd, n, 0.72)).rgb * vec3(0.85, 0.95, 1.0);
        col = mix(mirror * vec3(0.95, 0.93, 0.9), mix(through, mirror, fres), glass);
    }
    fragColor = vec4(col, 1.0);
}
