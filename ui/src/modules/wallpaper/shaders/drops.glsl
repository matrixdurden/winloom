// ad: Drops
// ad.tr: Damlalar
// param one "Colour" "Renk": @accent
// param two "Second colour" "İkinci renk": @vpn
// param ground "Ground" "Zemin": @back
// param speed "Speed" "Hız": 1.0 [0, 3]
// param size "Size" "Boyut": 1.0 [0.5, 1.6]
// param metal "Metal" "Metal": 0.55 [0, 1]
// param mouse "Follow the mouse" "Fareye tepki": on
//
// Birbirine karışıp ayrılan sıvı metal damlalar. Gerçek üç boyut: her piksel için ışın, damlaların ortak
// yüzeyine kadar yürür (raymarching); yansıyan yer yumuşak kutu ışıkları olan bir stüdyodur.

const int N = 6;
vec4 ball[N];

float join2(float a, float b, float k) {
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

float map(vec3 p) {
    float d = 1e3;
    for (int i = 0; i < N; i++) d = join2(d, length(p - ball[i].xyz) - ball[i].w, 0.9);
    return d;
}

vec3 normal(vec3 p) {
    const vec2 e = vec2(1.0, -1.0) * 0.002;
    return normalize(e.xyy * map(p + e.xyy) + e.yyx * map(p + e.yyx) + e.yxy * map(p + e.yxy) + e.xxx * map(p + e.xxx));
}

vec3 room(vec3 d) {
    vec3 c = mix(ground * 0.6, ground * 1.5 + 0.03, 0.5 + 0.5 * d.y);
    c += one * 1.3 * smoothstep(0.25, 0.95, dot(d, normalize(vec3(-0.7, 0.55, 0.45))));
    c += two * 1.1 * smoothstep(0.3, 0.98, dot(d, normalize(vec3(0.85, -0.1, 0.5))));
    vec2 q = abs(vec2(d.x - 0.15, d.z - 0.1) / max(d.y, 0.05)) - vec2(0.55, 0.16);
    c += step(0.0, d.y) * smoothstep(0.1, -0.05, max(q.x, q.y)) * 1.1;
    return c;
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 q = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    float t = iTime * speed * 0.35;
    for (int i = 0; i < N; i++) {
        float k = float(i) * 2.399;
        ball[i] = vec4(1.75 * sin(t * (0.7 + 0.13 * float(i)) + k), 0.95 * sin(t * (0.9 - 0.07 * float(i)) + k * 1.7), 0.7 * cos(t * 0.8 + k * 2.3), (0.42 + 0.22 * fract(k * 3.7)) * size);
    }
    vec3 ro = vec3(0.0, 0.0, 5.2), rd = normalize(vec3(q, -1.35));
    if (iMouse.x > 0.0 && mouse > 0.5) {
        vec2 m = (iMouse.xy - 0.5 * iResolution.xy) / iResolution.y;
        // İmlecin altındaki damla.
        ball[0] = mix(ball[0], vec4(m * 3.85, 0.3, 0.5 * size), 0.8);
    }

    vec3 back = mix(ground, ground + 0.05 * one + 0.03 * two, smoothstep(0.9, 0.0, length(q)));
    vec3 col = back * (1.0 - 0.25 * dot(q, q));
    float d = 0.0, s = 3.0, near = 1e3;
    for (int i = 0; i < 64 && s < 8.0; i++) {
        d = map(ro + rd * s);
        near = min(near, d);
        if (d < 0.0008 * s) { d = 0.0; break; }
        s += d;
    }
    if (d < 0.02) {
        vec3 p = ro + rd * s, n = normal(p), r = reflect(rd, n);
        float f = pow(1.0 - max(dot(n, -rd), 0.0), 4.0);
        vec3 body = mix(one, two, smoothstep(-1.4, 1.4, p.x + p.y * 0.6));
        float light = 0.5 + 0.5 * dot(n, normalize(vec3(-0.4, 0.8, 0.5)));
        vec3 matte = body * light * light + 0.25 * body * pow(max(dot(r, normalize(vec3(-0.4, 0.8, 0.5))), 0.0), 24.0);
        vec3 shiny = room(r) * mix(body * 1.2, vec3(1.0), 0.25 + 0.75 * f);
        vec3 c = mix(matte, shiny, mix(0.12, 0.95, metal)) + f * 0.35 * room(r);
        // Kenar pikselleri zeminle karışır.
        col = mix(c, col, smoothstep(0.0, 0.02, d));
    } else {
        col += (one * 0.5 + two * 0.5) * 0.1 * exp(-near * 5.0);
    }
    fragColor = vec4(pow(max(col, 0.0), vec3(0.95)), 1.0);
}
