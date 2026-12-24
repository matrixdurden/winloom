// ad: Cloud
// ad.tr: Bulut
// iChannel0: volume grey
// iChannel1: texture blue nearest
// param speed "Speed" "Hız": 1.0 [0, 4]
// param dense "Density" "Yoğunluk": 1.0 [0.3, 2]

// 3B gürültü dokusunun içinden geçen ışın; yoğunluk ışığı yutar.
float cloud(vec3 p) {
    vec3 q = p * 0.055 + vec3(iTime * 0.012 * speed, 0.0, iTime * 0.02 * speed);
    float n = textureLod(iChannel0, q, 0.0).x * 0.55 + textureLod(iChannel0, q * 2.1, 0.0).x * 0.28 + textureLod(iChannel0, q * 4.3, 0.0).x * 0.17;
    return clamp((n - 0.47 - 0.11 * abs(p.y)) * 5.0 * dense, 0.0, 1.0);
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 q = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    vec2 m = iMouse.x > 0.0 ? iMouse.xy / iResolution.xy - 0.5 : vec2(0.0);
    vec3 rd = normalize(vec3(q.x + m.x * 0.8, q.y + 0.06 + m.y * 0.5, 1.2)), sun = normalize(vec3(0.5, 0.35, 0.8));
    vec3 sky = mix(vec3(0.95, 0.62, 0.45), vec3(0.2, 0.33, 0.62), clamp(rd.y * 1.6 + 0.35, 0.0, 1.0));
    sky += vec3(1.0, 0.7, 0.4) * pow(max(dot(rd, sun), 0.0), 40.0);

    vec4 sum = vec4(0.0);
    // Adımların başlangıcı mavi gürültüyle kaydırılır: basamak izi kalmaz.
    float t = 1.0 + 0.32 * texture(iChannel1, fragCoord / iChannelResolution[1].xy).x;
    for (int i = 0; i < 56 && sum.a < 0.98; i++) {
        vec3 p = rd * t;
        float d = cloud(p);
        if (d > 0.01) {
            float lit = clamp(d - cloud(p + sun * 0.5), 0.0, 1.0);
            vec3 c = mix(vec3(0.38, 0.36, 0.5), vec3(1.15, 0.9, 0.72), 0.25 + lit);
            float a = d * 0.32;
            sum += vec4(c * a, a) * (1.0 - sum.a);
        }
        t += 0.32;
    }
    fragColor = vec4(sky * (1.0 - sum.a) + sum.rgb, 1.0);
}
