// ad: Photos
// ad.tr: Fotoğraflar
// param change "Transition" "Geçiş": mix [mix/karışık, fade/yumuşak, zoom/yakınlaş, dissolve/çözül, wipe/süpür, circle/daire, slide/kaydır, blur/bulanık, glitch/bozulma, pixel/piksel]
// param motion "Slow motion" "Yavaş hareket": on
// param place "Fit" "Yerleşim": cover [cover/doldur, contain/sığdır]
// param dark "Dim" "Karartma": 0.0 [0, 0.7]
// param vignette "Vignette" "Kenar gölgesi": 0.3 [0, 1]
//
// Kendi fotoğrafların: winloom'da seçtiğin klasörden, seçtiğin aralıkla döner. Her fotoğraf
// ekrandayken yavaşça yakınlaşıp kayar (Ken Burns); "sığdır"da kırpılmaz, arkasını kendisinin
// bulanık hali doldurur. Geçişler: yumuşak, içinden yakınlaşma, mürekkep gibi çözülme, süpürme,
// daire, itme, bulanıklaşma, bozulma ve piksel. "Karışık" her geçişte birini seçer.
// Klasör seçilmeden önce yer tutucu çizilir.

float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031 + 0.13735);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash12(i), hash12(i + vec2(1.0, 0.0)), u.x),
               mix(hash12(i + vec2(0.0, 1.0)), hash12(i + vec2(1.0, 1.0)), u.x), u.y);
}

float fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 5; i++) {
        v += a * noise(p);
        p = p * 2.03 + 17.0;
        a *= 0.5;
    }
    return v;
}

// Ekranın 0..1 koordinatından fotoğrafınkine: doldur (kırpar) ya da sığdır (boşluk bırakır);
// hareket açıksa ekrandayken yavaşça yakınlaşır ya da uzaklaşır ve bir yöne kayar.
vec2 fit(vec2 uv, vec4 info, float age, bool contain, bool motion) {
    float sa = iResolution.x / iResolution.y;
    float ia = max(info.x, 1.0) / max(info.y, 1.0);
    vec2 span;
    if (contain) {
        span = sa > ia ? vec2(sa / ia, 1.0) : vec2(1.0, ia / sa);
    } else {
        span = sa > ia ? vec2(1.0, ia / sa) : vec2(sa / ia, 1.0);
    }
    vec2 c = vec2(0.5);
    if (motion) {
        float t = clamp(age / (iPhotoHold + 4.0), 0.0, 1.0);
        float z = info.w < 0.5 ? mix(1.0, 1.12, t) : mix(1.12, 1.0, t);
        span /= z;
        float a = info.w * 6.2831853;
        vec2 slack = max(0.5 - 0.5 * span, vec2(0.0));
        c += vec2(cos(a), sin(a)) * slack * (t * 2.0 - 1.0) * 0.85;
    }
    return c + (uv - 0.5) * span;
}

vec3 photo_at(int k, vec2 p, float lod) {
    return k == 0 ? textureLod(iPhoto0, p, lod).rgb : textureLod(iPhoto1, p, lod).rgb;
}

// k. fotoğraf (0 ekrandaki, 1 gelen) ekranın `uv` noktasında; `lod` ile bulanık.
vec3 shot(int k, vec2 uv, float lod) {
    vec4 info = k == 0 ? iPhotoInfo0 : iPhotoInfo1;
    float age = k == 0 ? iPhotoAge0 : iPhotoAge1;
    bool contain = place > 0.5;
    vec2 p = fit(uv, info, age, contain, motion > 0.5);
    vec3 col = photo_at(k, p, lod);
    if (contain) {
        // Kenarlar dışını aynı fotoğrafın bulanık, koyulaştırılmış hali doldurur.
        vec2 edge = min(p, 1.0 - p);
        float inside = smoothstep(0.0, 0.004, min(edge.x, edge.y));
        vec3 bg = photo_at(k, fit(uv, info, age, false, false), 6.5) * 0.5;
        col = mix(bg, col, inside);
    }
    return col;
}

vec2 dir4(float s) {
    return s < 0.25 ? vec2(1.0, 0.0) : s < 0.5 ? vec2(-1.0, 0.0) : s < 0.75 ? vec2(0.0, 1.0) : vec2(0.0, -1.0);
}

vec3 transition(vec2 uv, float m, int kind) {
    float e = m * m * (3.0 - 2.0 * m);
    float seed = iPhotoInfo1.w;
    float aspect = iResolution.x / iResolution.y;
    float bell = sin(3.14159265 * m);

    if (kind == 2) {
        // İçinden yakınlaşma: giden büyüyüp bulanıklaşır, gelen biraz yakından yerine oturur.
        vec2 ua = 0.5 + (uv - 0.5) / (1.0 + 0.35 * e);
        vec2 ub = 0.5 + (uv - 0.5) * (0.8 + 0.2 * e);
        return mix(shot(0, ua, bell * 2.5), shot(1, ub, bell * 2.5), e);
    }
    if (kind == 3) {
        // Mürekkep gibi çözülme, sınırında sıcak bir parıltı.
        float n = fbm(uv * vec2(aspect, 1.0) * 3.0 + seed * 40.0);
        float th = mix(-0.1, 1.1, e);
        float mask = smoothstep(th - 0.05, th + 0.05, n);
        float glow = (1.0 - smoothstep(0.0, 0.05, abs(n - th))) * bell;
        return mix(shot(1, uv, 0.0), shot(0, uv, 0.0), mask) + vec3(1.0, 0.62, 0.35) * glow * 0.45;
    }
    if (kind == 4) {
        // Yumuşak kenarlı süpürme, yönü her geçişte farklı.
        float a = seed * 6.2831853;
        vec2 dir = vec2(cos(a), sin(a));
        vec2 q = (uv - 0.5) * vec2(aspect, 1.0);
        float reach = 0.5 * (abs(dir.x) * aspect + abs(dir.y));
        float d = dot(q, dir) / reach * 0.5 + 0.5;
        float w = 0.12;
        float mask = smoothstep(mix(-w, 1.0 + w, e) - w, mix(-w, 1.0 + w, e) + w, d);
        return mix(shot(1, uv, 0.0), shot(0, uv, 0.0), mask);
    }
    if (kind == 5) {
        // Daire: rastgele bir noktadan açılır, kenarında ince ışık.
        vec2 c = vec2(0.2 + 0.6 * fract(seed * 7.13), 0.2 + 0.6 * fract(seed * 3.71));
        float dist = length((uv - c) * vec2(aspect, 1.0));
        float r = e * (aspect + 1.0) * 0.75;
        float mask = smoothstep(r - 0.02, r + 0.02, dist);
        float ring = (1.0 - smoothstep(0.0, 0.03, abs(dist - r))) * bell;
        return mix(shot(1, uv, 0.0), shot(0, uv, 0.0), mask) + vec3(ring * 0.35);
    }
    if (kind == 6) {
        // İtme: gelen, gideni ekrandan iter.
        vec2 dir = dir4(seed);
        vec2 p = uv + dir * e;
        bool first = p.x >= 0.0 && p.x <= 1.0 && p.y >= 0.0 && p.y <= 1.0;
        vec3 col = first ? shot(0, p, 0.0) : shot(1, p - dir, 0.0);
        float seam = 1.0 - smoothstep(0.0, 0.025, min(abs(dot(p, abs(dir))), abs(dot(p, abs(dir)) - 1.0)));
        return col * (1.0 - 0.35 * seam * bell);
    }
    if (kind == 7) {
        // Bulanıklaşıp netleşme.
        float lod = bell * 6.0;
        return mix(shot(0, uv, lod), shot(1, uv, lod), e);
    }
    if (kind == 8) {
        // Bozulma: bloklar karışır, satırlar kayar, renk kanalları ayrılır.
        float step_ = floor(m * 16.0);
        vec2 cell = floor(uv * vec2(10.0, 26.0));
        bool second = hash12(cell + step_ * 7.31) < e;
        float shift = (hash12(vec2(cell.y, step_)) - 0.5) * 0.09 * bell;
        vec2 p = vec2(uv.x + shift, uv.y);
        float split = 0.008 * bell;
        int k = second ? 1 : 0;
        vec3 col = vec3(shot(k, p + vec2(split, 0.0), 0.0).r, shot(k, p, 0.0).g, shot(k, p - vec2(split, 0.0), 0.0).b);
        float scan = 0.85 + 0.15 * sin(uv.y * iResolution.y * 1.5);
        return mix(col, col * scan, bell);
    }
    if (kind == 9) {
        // Pikselleşip dağılma.
        float cells = mix(1.0, 56.0, bell);
        vec2 q = (floor(uv * iResolution.xy / cells) + 0.5) * cells / iResolution.xy;
        return mix(shot(0, q, 0.0), shot(1, q, 0.0), smoothstep(0.35, 0.65, m));
    }
    return mix(shot(0, uv, 0.0), shot(1, uv, 0.0), e);
}

float rbox(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + r;
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Klasör seçilmeden: üst üste üç fotoğraf kartı.
vec3 placeholder(vec2 frag) {
    vec2 uv = frag / iResolution.xy;
    vec2 p = (frag - 0.5 * iResolution.xy) / iResolution.y;
    vec3 col = mix(vec3(0.06, 0.05, 0.11), vec3(0.19, 0.10, 0.21), clamp(uv.y + 0.25 * uv.x, 0.0, 1.0));
    vec2 g = p - vec2(0.3, 0.2);
    col += vec3(0.9, 0.5, 0.7) * 0.07 * exp(-4.0 * dot(g, g));
    for (int i = 0; i < 3; i++) {
        float fi = float(i) - 1.0;
        float a = fi * 0.16;
        vec2 q = mat2(cos(a), sin(a), -sin(a), cos(a)) * (p - vec2(fi * 0.06, fi * -0.01));
        float d = rbox(q, vec2(0.16, 0.11), 0.012);
        float shadow = smoothstep(0.05, -0.03, rbox(q + vec2(0.0, 0.015), vec2(0.16, 0.11), 0.012));
        col = mix(col, col * 0.45, shadow * 0.55);
        float inner = rbox(q, vec2(0.145, 0.095), 0.006);
        float hill = q.y + 0.025 * sin(q.x * 28.0 + fi * 2.0) + 0.02;
        vec3 picture = mix(vec3(0.30, 0.42, 0.60), vec3(0.92, 0.62, 0.48), smoothstep(-0.12, 0.1, q.y));
        picture = mix(vec3(0.16, 0.22, 0.20), picture, smoothstep(-0.004, 0.004, hill));
        vec3 card = inner < 0.0 ? picture : vec3(0.94, 0.92, 0.89);
        col = mix(col, card, smoothstep(0.002, -0.002, d));
    }
    return col;
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec3 col;
    if (iPhotoInfo0.z < 0.5) {
        col = placeholder(fragCoord);
    } else if (iPhotoMix <= 0.0) {
        col = shot(0, uv, 0.0);
    } else {
        int kind = int(change + 0.5);
        if (kind == 0) {
            kind = 1 + int(min(floor(iPhotoInfo1.w * 9.0), 8.0));
        }
        col = transition(uv, iPhotoMix, kind);
    }
    vec2 v = (uv - 0.5) * vec2(iResolution.x / iResolution.y, 1.0);
    col *= 1.0 - vignette * 0.7 * smoothstep(0.35, 1.05, length(v));
    col *= 1.0 - dark;
    fragColor = vec4(col, 1.0);
}
