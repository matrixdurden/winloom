// ad: Sound
// ad.tr: Ses
// param tint "Colour" "Renk": @accent

//--- common
// Sekizlik adımlarla dönen bir ezgi; görüntü de ses de aynı notayı bilir.
float note(float t) {
    int i = int(mod(floor(t * 4.0), 8.0));
    int bar = int(mod(floor(t / 2.0), 4.0));
    int n = int[8](0, 7, 12, 15, 19, 15, 12, 7)[i] + int[4](0, -4, 3, -2)[bar];
    return 220.0 * exp2(float(n) / 12.0);
}

//--- image
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 q = (fragCoord - 0.5 * iResolution.xy) / iResolution.y;
    vec3 col = vec3(0.0);
    for (int i = 0; i < 6; i++) {
        float t = iTime - float(i) * 0.25, age = fract(iTime * 4.0) * 0.25 + float(i) * 0.25;
        float k = log2(note(t) / 220.0);
        vec2 p = vec2(k * 0.55 - 0.3, 0.16 * sin(k * 9.0));
        col += tint * exp(-age * 2.5) * smoothstep(0.012, 0.0, abs(length(q - p) - age * 0.35));
    }
    fragColor = vec4(col, 1.0);
}

//--- sound
// Ses düzeyi "Ayarları"ndaki Ses sürgüsünden; başta sessizdir.
vec2 mainSound(in int samp, float time) {
    vec2 s = vec2(0.0);
    for (int i = 0; i < 4; i++) {
        float t = time - float(i) * 0.375;
        if (t < 0.0) break;
        float f = note(t), a = exp(-fract(t * 4.0) * 0.25 * 9.0) * min(1.0, fract(t * 4.0) * 40.0);
        float ph = 6.2831 * f * fract(t / 4.0) * 4.0;
        float v = (sin(ph + 1.4 * sin(ph * 2.0) * a)) * a * pow(0.45, float(i));
        s += v * (i % 2 == 0 ? vec2(0.6, 1.0) : vec2(1.0, 0.6));
    }
    return s * 0.3;
}
