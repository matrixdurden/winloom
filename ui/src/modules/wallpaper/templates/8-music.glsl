// ad: Music
// ad.tr: Müzik
// iChannel0: audio
// param low "Bass" "Bas": @accent
// param high "Treble" "Tiz": @vpn

// Bilgisayarda ne çalıyorsa. Bir dosya için iChannel0 kutusundan müzik seç.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec3 col = vec3(0.02, 0.02, 0.03);
    float n = 64.0, i = floor(uv.x * n), f = fract(uv.x * n);
    float v = texture(iChannel0, vec2(pow((i + 0.5) / n, 1.6) * 0.8, 0.25)).x;
    vec3 c = mix(low, high, i / n);
    float bar = smoothstep(0.1, 0.14, f) * smoothstep(0.9, 0.86, f);
    float y = abs(uv.y - 0.42), side = uv.y > 0.42 ? 1.0 : 0.3;
    col += c * bar * side * smoothstep(0.004, 0.0, y - v * 0.42 - 0.004);
    float w = texture(iChannel0, vec2(uv.x, 0.75)).x - 0.5;
    col += 0.5 * high * smoothstep(0.012, 0.0, abs(uv.y - 0.86 - w * 0.18));
    fragColor = vec4(col, 1.0);
}
